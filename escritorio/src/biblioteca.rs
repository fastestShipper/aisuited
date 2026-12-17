//! Biblioteca local, fuentes elegidas y resultados monetarios documentados del jugador.
use super::{IDENTITY_MISMATCH, ImportCounts, Library, LibraryResult, normalized_identity};
use crate::lectores::resumenes::TournamentRecord;
use crate::modelo::{Hand, site_from_str, site_slug};
use crate::sources::expand_paths;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[path = "copias.rs"]
mod copias;
pub use copias::{BackupInfo, BackupStatus};

pub(crate) fn init(db: &Connection) -> LibraryResult<()> {
    db.execute_batch("
        CREATE TABLE IF NOT EXISTS backup_config(singleton INTEGER PRIMARY KEY CHECK(singleton=1),
             destination TEXT, last_file TEXT, last_at INTEGER, last_error TEXT);
        CREATE TABLE IF NOT EXISTS study_sources(path TEXT PRIMARY KEY);
        CREATE TABLE IF NOT EXISTS study_files(path TEXT PRIMARY KEY, bytes INTEGER NOT NULL, modified TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS study_preferences(singleton INTEGER PRIMARY KEY CHECK(singleton=1), value TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS vocabulary(id TEXT PRIMARY KEY, phrase_key TEXT NOT NULL UNIQUE, phrase TEXT NOT NULL, conditions TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS tournaments(
            site INTEGER NOT NULL, id INTEGER NOT NULL, hero TEXT NOT NULL, name TEXT NOT NULL,
            currency TEXT NOT NULL, investment REAL, returned REAL, place INTEGER,
            entries INTEGER, fee REAL, bounty REAL, ticket TEXT NOT NULL DEFAULT '',
            summary INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(site,id)
        );
        CREATE TABLE IF NOT EXISTS tournament_currency_conflicts(
            site INTEGER NOT NULL, id INTEGER NOT NULL, reported TEXT NOT NULL,
            PRIMARY KEY(site,id,reported), FOREIGN KEY(site,id) REFERENCES tournaments(site,id)
        );
        CREATE TABLE IF NOT EXISTS tournament_adjustments(
            site INTEGER NOT NULL, id INTEGER NOT NULL, currency TEXT NOT NULL,
            investment REAL, returned REAL, PRIMARY KEY(site,id),
            FOREIGN KEY(site,id) REFERENCES tournaments(site,id)
        );")?;
    Ok(())
}

pub(crate) struct TournamentEntry {
    site: u16,
    id: i64,
    hero: String,
    name: String,
    currency: String,
}

impl TournamentEntry {
    pub(crate) fn from_hand(hand: &Hand) -> Option<Self> {
        let tour = hand.tournament.as_ref()?;
        let hero = hand.players.iter().find(|p| p.is_hero)?;
        if !hand.is_tournament || tour.id <= 0 {
            return None;
        }
        Some(Self {
            site: hand.site_id,
            id: tour.id,
            hero: normalized_identity(&hero.name),
            name: tour.name.clone(),
            currency: tour.currency.clone(),
        })
    }
}

pub(crate) struct TournamentSummary {
    entry: TournamentEntry,
    investment: Option<f64>,
    returned: Option<f64>,
    place: Option<i32>,
    entries: i32,
    fee: Option<f64>,
    bounty: Option<f64>,
    ticket: String,
}
impl TournamentSummary {
    /// El resultado monetario de iPoker llega en el <general> de la sesión.
    /// Un valor ausente y un cero explícito tienen significados distintos.
    pub(crate) fn from_ipoker_export(text: &str) -> Option<Self> {
        use crate::lectores::xml::Doc;
        let doc = Doc::parse(text).ok()?;
        if doc.nodes[doc.root].tag != "session" {
            return None;
        }
        let general = doc.find(doc.root, "general")?;
        let field = |key: &str| {
            doc.find(general, key)
                .map(|n| doc.text(n).trim())
                .filter(|s| !s.is_empty())
        };
        let amount = |s: &str| {
            // Aceptar importes explícitos del XML; no convertir «ticket» o
            // «pendiente» en cero con una conversión permisiva.
            let numeric = s
                .trim_start_matches(|c: char| !c.is_ascii_digit() && c != '-' && c != '+')
                .replace(',', "");
            let v = numeric.parse::<f64>().ok()?;
            (v.is_finite() && v >= 0.0).then_some(v)
        };
        let place = field("place")?.parse::<i32>().ok().filter(|n| *n > 0)?;
        let id = field("tournamentcode")?
            .parse::<i64>()
            .ok()
            .filter(|n| *n > 0)?;
        let hero = normalized_identity(field("nickname")?);
        let rebuys = match field("rebuys") {
            None => Some(0u32),
            Some(s) => s.parse::<u32>().ok(),
        };
        let investment = field("totalbuyin")
            .and_then(amount)
            .and_then(|buyin| match rebuys {
                Some(0) => Some(buyin),
                Some(n) => field("totalrebuycost")
                    .and_then(amount)
                    .map(|v| buyin + v * f64::from(n)),
                None => None,
            });
        let paid = field("win").and_then(amount);
        let currency = field("tournamentcurrency")
            .or_else(|| field("currency"))
            .unwrap_or("")
            .to_owned();
        Some(Self {
            entry: TournamentEntry {
                site: crate::modelo::SITE_IPOKER,
                id,
                hero,
                name: field("tournamentname").unwrap_or("").to_owned(),
                currency,
            },
            investment,
            returned: paid,
            place: Some(place),
            entries: 1,
            fee: field("buyin")
                .and_then(|v| v.rsplit_once('+'))
                .and_then(|(_, v)| amount(v.trim())),
            bounty: None,
            ticket: String::new(),
        })
    }
    pub(crate) fn from_record(raw: TournamentRecord) -> Option<Self> {
        let t = raw.tournament;
        let r = raw.result;
        if raw.hero.trim().is_empty() || t.id <= 0 || t.site_id == 0 {
            return None;
        }
        let entries = r.entries.max(1);
        let investment = raw.cost_known.then(|| {
            if r.rebuy_cost > 0.0 {
                t.buyin_total + r.rebuy_cost
            } else {
                t.buyin_total * f64::from(entries)
            }
        });
        let returned = (raw.payout_known && r.prize_ticket.is_empty())
            .then(|| raw.received_total.unwrap_or(r.prize + r.bounty_won));
        if [investment, returned]
            .into_iter()
            .flatten()
            .any(|n| !n.is_finite() || n < 0.0)
        {
            return None;
        }
        Some(Self {
            entry: TournamentEntry {
                site: t.site_id,
                id: t.id,
                name: t.name,
                hero: normalized_identity(&raw.hero),
                currency: t.currency,
            },
            investment,
            returned,
            place: (r.place > 0).then_some(r.place),
            entries,
            fee: raw.cost_known.then_some(t.rake),
            bounty: (r.bounty_won > 0.0).then_some(r.bounty_won),
            ticket: r.prize_ticket,
        })
    }
}

pub(crate) fn summary_identity(db: &Connection) -> LibraryResult<Option<String>> {
    Ok(db
        .query_row("SELECT hero FROM tournaments LIMIT 1", [], |r| r.get(0))
        .optional()?)
}

pub(crate) fn store_entry(tx: &Transaction<'_>, e: &TournamentEntry) -> LibraryResult<()> {
    tx.execute(
        "INSERT INTO tournaments(site,id,hero,name,currency) VALUES(?1,?2,?3,?4,?5)
                ON CONFLICT(site,id) DO NOTHING",
        params![e.site, e.id, e.hero, e.name, e.currency],
    )?;
    Ok(())
}

pub(crate) fn store_summary(
    tx: &Transaction<'_>,
    s: &TournamentSummary,
    identity: &mut Option<String>,
) -> LibraryResult<bool> {
    let e = &s.entry;
    if identity.get_or_insert_with(|| e.hero.clone()) != &e.hero {
        return Err(IDENTITY_MISMATCH.into());
    }
    store_entry(tx, e)?;
    let previous: String = tx
        .query_row(
            "SELECT currency FROM tournaments WHERE site=?1 AND id=?2 AND summary=1",
            params![e.site, e.id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default();
    if !previous.is_empty() && !e.currency.is_empty() && previous != e.currency {
        let changed = tx.execute(
            "INSERT OR IGNORE INTO tournament_currency_conflicts VALUES(?1,?2,?3)",
            params![e.site, e.id, e.currency],
        )?;
        return Ok(changed != 0);
    }
    // Reimportar el mismo resumen no suma entradas, premios ni bounties. Un texto
    // incompleto posterior tampoco borra los importes anteriormente documentados.
    let changed = tx.execute("UPDATE tournaments SET
        name=COALESCE(NULLIF(?3,''), name), currency=COALESCE(NULLIF(?4,''),currency),
        investment=CASE WHEN entries > ?8 THEN investment ELSE COALESCE(?5,investment) END,
        returned=CASE WHEN bounty IS NOT NULL AND ?10 IS NULL THEN returned ELSE COALESCE(?6,returned) END,
        place=COALESCE(?7,place), entries=MAX(COALESCE(entries,1),?8),
        fee=COALESCE(?9,fee), bounty=COALESCE(?10,bounty), ticket=COALESCE(NULLIF(?11,''),ticket), summary=1
        WHERE site=?1 AND id=?2 AND (summary=0 OR
            (NULLIF(?3,'') IS NOT NULL AND name IS NOT ?3) OR
            (NULLIF(?4,'') IS NOT NULL AND currency IS NOT ?4) OR
            (?5 IS NOT NULL AND investment IS NOT ?5 AND ?8>=COALESCE(entries,1)) OR
            (?6 IS NOT NULL AND returned IS NOT ?6 AND (bounty IS NULL OR ?10 IS NOT NULL)) OR
            (?7 IS NOT NULL AND place IS NOT ?7) OR ?8>COALESCE(entries,0) OR
            (?9 IS NOT NULL AND fee IS NOT ?9) OR (?10 IS NOT NULL AND bounty IS NOT ?10) OR
            (NULLIF(?11,'') IS NOT NULL AND ticket IS NOT ?11))",
        params![e.site,e.id,e.name,e.currency,s.investment,s.returned,s.place,s.entries,s.fee,s.bounty,s.ticket])?;
    Ok(changed != 0)
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TournamentRow {
    pub site: String,
    pub id: String,
    pub name: String,
    pub currency: String,
    pub investment: Option<f64>,
    pub returned: Option<f64>,
    pub roi: Option<f64>,
    pub place: Option<i32>,
    pub status: String,
    pub entries: Option<i32>,
    pub fee: Option<f64>,
    pub bounty: Option<f64>,
    pub ticket: String,
    pub official_investment: Option<f64>,
    pub official_returned: Option<f64>,
    pub manual_investment: Option<f64>,
    pub manual_returned: Option<f64>,
}

impl Library {
    pub fn set_tournament_amounts(
        &self,
        site: &str,
        id: &str,
        currency: &str,
        investment: Option<f64>,
        returned: Option<f64>,
    ) -> LibraryResult<()> {
        let site = site_from_str(site).ok_or("Sala desconocida.")?;
        let id: i64 = id
            .parse()
            .map_err(|_| "Identificador de torneo no válido.")?;
        if [investment, returned]
            .into_iter()
            .flatten()
            .any(|v| !v.is_finite() || v < 0.0 || v > 1e12)
        {
            return Err("El importe debe ser finito y no negativo.".into());
        }
        if investment.is_none() && returned.is_none() {
            self.connection.execute(
                "DELETE FROM tournament_adjustments WHERE site=?1 AND id=?2",
                params![site, id],
            )?;
            return Ok(());
        }
        let (documented, cost, prize): (String, Option<f64>, Option<f64>) =
            self.connection.query_row(
                "SELECT currency,investment,returned FROM tournaments WHERE site=?1 AND id=?2",
                params![site, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
        let cur = currency.trim().to_ascii_uppercase();
        if !(3..=5).contains(&cur.len())
            || !cur.bytes().all(|b| b.is_ascii_uppercase())
            || (!documented.is_empty() && documented != cur)
        {
            return Err("Indica la misma moneda que documenta la sala.".into());
        }
        if (cost.is_some() && investment.is_some()) || (prize.is_some() && returned.is_some()) {
            return Err("Solo se pueden completar importes que la sala no ha informado.".into());
        }
        self.connection.execute("INSERT INTO tournament_adjustments VALUES(?1,?2,?3,?4,?5)
            ON CONFLICT(site,id) DO UPDATE SET currency=excluded.currency,investment=excluded.investment,returned=excluded.returned",
            params![site,id,cur,investment,returned])?;
        Ok(())
    }

    pub fn tournament_report(&self) -> LibraryResult<Vec<TournamentRow>> {
        let mut q=self.connection.prepare("SELECT t.site,t.id,t.name,t.currency,t.investment,t.returned,t.place,t.summary,t.entries,t.fee,t.bounty,t.ticket,
                                           a.currency,a.investment,a.returned,
                                           EXISTS(SELECT 1 FROM tournament_currency_conflicts c WHERE c.site=t.site AND c.id=t.id)
                                           FROM tournaments t LEFT JOIN tournament_adjustments a USING(site,id) ORDER BY t.site,t.id DESC")?;
        let rows = q
            .query_map([], |r| {
                let site = site_slug(r.get(0)?).to_string();
                let documented: String = r.get(3)?;
                let official_investment: Option<f64> = r.get(4)?;
                let official_returned: Option<f64> = r.get(5)?;
                let manual_currency: Option<String> = r.get(12)?;
                let manual_investment: Option<f64> = r.get(13)?;
                let manual_returned: Option<f64> = r.get(14)?;
                let currency = if documented.is_empty() {
                    manual_currency.clone().unwrap_or_default()
                } else {
                    documented
                };
                let currency_matches = manual_currency.as_deref().is_none_or(|s| s == currency);
                let differs = |a: Option<f64>, b: Option<f64>| {
                    a.zip(b).is_some_and(|(x, y)| (x - y).abs() > 1e-8)
                };
                let conflict = !currency_matches
                    || differs(official_investment, manual_investment)
                    || differs(official_returned, manual_returned);
                let investment =
                    official_investment.or(manual_investment.filter(|_| currency_matches));
                let returned = official_returned.or(manual_returned.filter(|_| currency_matches));
                let place: Option<i32> = r.get(6)?;
                let summary: bool = r.get(7)?;
                let ticket: String = r.get(11)?;
                let manual = manual_investment.is_some() || manual_returned.is_some();
                let status = if r.get::<_, bool>(15)? {
                    "Resúmenes con monedas incompatibles"
                } else if conflict {
                    "El resumen discrepa del ajuste manual"
                } else if !summary && !manual {
                    "Falta el resumen de la sala"
                } else if !ticket.is_empty() {
                    "Premio no monetario"
                } else if currency.is_empty() {
                    "Moneda sin documentar"
                } else if investment.is_none() {
                    "Inversión sin documentar"
                } else if returned.is_none() {
                    "Premio sin documentar"
                } else if place.is_none() && !manual {
                    "Puesto pendiente"
                } else if investment == Some(0.0) {
                    "Entrada gratuita"
                } else {
                    if manual {
                        "Completado manualmente"
                    } else {
                        "Conciliado"
                    }
                };
                let roi = investment
                    .zip(returned)
                    .filter(|(i, _)| {
                        *i > 0.0 && matches!(status, "Conciliado" | "Completado manualmente")
                    })
                    .map(|(i, w)| 100.0 * (w - i) / i);
                Ok(TournamentRow {
                    site,
                    id: r.get::<_, i64>(1)?.to_string(),
                    name: r.get(2)?,
                    currency,
                    investment,
                    returned,
                    roi,
                    place,
                    status: status.to_owned(),
                    entries: r.get(8)?,
                    fee: r.get(9)?,
                    bounty: r.get(10)?,
                    ticket,
                    official_investment,
                    official_returned,
                    manual_investment,
                    manual_returned,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_preferences(&self) -> LibraryResult<Value> {
        let stored: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM study_preferences WHERE singleton=1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match stored {
            Some(s) => serde_json::from_str(&s)?,
            None => Value::Null,
        })
    }
    pub fn set_preferences(&self, value: &Value) -> LibraryResult<()> {
        let text = serde_json::to_string(value)?;
        if !value.is_object() || text.len() > 1_048_576 {
            return Err("Las preferencias deben ser un objeto JSON de hasta 1 MiB.".into());
        }
        self.connection.execute("INSERT INTO study_preferences VALUES(1,?1) ON CONFLICT(singleton) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",[&text])?;
        Ok(())
    }
    pub fn sources(&self) -> LibraryResult<Vec<String>> {
        let mut q = self
            .connection
            .prepare("SELECT path FROM study_sources ORDER BY path")?;
        Ok(q.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn add_source(&mut self, path: &Path) -> LibraryResult<ImportCounts> {
        if !path.symlink_metadata()?.is_dir() {
            return Err("Elige una carpeta local de historiales terminados.".into());
        }
        let path = path.canonicalize()?;
        let label = path
            .to_str()
            .ok_or("La ruta de la carpeta no se puede guardar.")?
            .to_owned();
        let counts = self.scan_sources(&[path])?;
        self.connection
            .execute("INSERT OR IGNORE INTO study_sources VALUES(?1)", [label])?;
        Ok(counts)
    }
    pub fn remove_source(&self, path: &Path) -> LibraryResult<()> {
        let label = path.to_str().ok_or("Ruta no válida.")?;
        // Windows canonicalizes a drive path with an extended-length prefix.
        // Keep the stored spelling usable even if a disconnected folder has disappeared.
        let canonical = path.canonicalize().ok();
        let normalized = canonical.as_deref().and_then(Path::to_str);
        self.connection.execute(
            "DELETE FROM study_sources WHERE path=?1 OR path=?2",
            rusqlite::params![label, normalized],
        )?;
        Ok(())
    }
    pub fn refresh_sources(&mut self) -> LibraryResult<ImportCounts> {
        let paths: Vec<_> = self.sources()?.into_iter().map(PathBuf::from).collect();
        self.scan_sources(&paths)
    }
    fn scan_sources(&mut self, paths: &[PathBuf]) -> LibraryResult<ImportCounts> {
        let plan = expand_paths(paths)?;
        let mut stamps = Vec::new();
        let mut skipped = plan.skipped;
        {
            let mut find=self.connection.prepare("SELECT EXISTS(SELECT 1 FROM study_files WHERE path=?1 AND bytes=?2 AND modified=?3)")?;
            for path in plan.files {
                let Some((bytes, modified)) = file_stamp(&path) else {
                    skipped += 1;
                    continue;
                };
                let Some(label) = path.to_str() else {
                    skipped += 1;
                    continue;
                };
                if !find.query_row(params![label, bytes, modified], |r| r.get::<_, bool>(0))? {
                    stamps.push((path, bytes, modified));
                }
            }
        }
        let changed: Vec<_> = stamps.iter().map(|(p, _, _)| p.clone()).collect();
        let mut counts = if changed.is_empty() {
            ImportCounts::default()
        } else {
            self.import_paths(&changed)?
        };
        // Si un archivo estaba incompleto, vuelve a comprobar el lote. No memorizar
        // un fallo transitorio como éxito. Los ids de las manos hacen el reintento idempotente.
        if counts.skipped == 0 && !stamps.is_empty() {
            let tx = self.connection.transaction()?;
            for (path, bytes, modified) in stamps {
                if file_stamp(&path) == Some((bytes, modified.clone())) {
                    tx.execute("INSERT INTO study_files(path,bytes,modified) VALUES(?1,?2,?3)
                         ON CONFLICT(path) DO UPDATE SET bytes=excluded.bytes,modified=excluded.modified",
                         params![path.to_str(),bytes,modified])?;
                }
            }
            tx.commit()?;
        }
        counts.skipped += skipped;
        if skipped > 0 {
            super::import_issue(&mut counts.issues, "Carpetas", "Comprueba que las carpetas estén disponibles y que puedas leer sus archivos originales.");
        }
        Ok(counts)
    }
}

fn file_stamp(path: &Path) -> Option<(i64, String)> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    Some((
        i64::try_from(meta.len()).ok()?,
        meta.modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos()
            .to_string(),
    ))
}
