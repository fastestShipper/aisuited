//! Recálculo de los datos derivados cuando cambia una definición de las estadísticas.
//!
//! La biblioteca anota en `library_migrations` cada versión de las definiciones
//! (`builtins::VERSION_DEFINICIONES`) con que terminó de calcular sus filas `hero_study`, como
//! `definiciones-N`; sin ninguna fila es de antes de este registro (versión 0). Al abrir una
//! biblioteca con una versión menor,
//! `init` deja un recálculo pendiente en `derived_progress` y la app lo avanza por lotes con
//! `Library::recalc_step`: cada lote es una transacción que guarda también por dónde va, así que
//! cerrar la app a mitad no pierde nada y la siguiente apertura sigue desde ahí.
//!
//! Cada mano se rehace con lo que ya guarda la biblioteca (`crate::reconstruir`), sin los
//! archivos originales:
//! * las importadas desde esta versión guardan sus datos complementarios (`hand_extras`) y se
//!   recalculan exactamente;
//! * las anteriores se reconstruyen desde la repetición y su fila de estudio, y solo se
//!   actualizan si la reconstrucción reproduce todo lo que no cambió entre las dos versiones.
//!   Si no alcanza lo guardado, la mano conserva su cálculo y queda en `derived_kept` para
//!   avisar en la interfaz; reimportar su historial la actualiza.
//!
//! El mecanismo sirve para otros datos derivados: cada componente tiene nombre y versión
//! (`COMPONENTES`), su fila `nombre-N` en `library_migrations`, su propio avance y su función
//! por mano. El componente `spot` llena `hand_spot` (pila, bote y subidas preflop de cada mano,
//! ver `crate::library::Spot`) en las bibliotecas de antes de la 0.3.3; mientras tanto, los
//! filtros leen la repetición de las manos que aún no tienen su fila.
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params, types::ValueRef};
use serde::Serialize;

use super::{FACT_COLUMNS, Facts, Upsert, builtins, catalog, sesiones};
use crate::library::{Library, LibraryResult, Spot};
use crate::reconstruir::{Extras, candidatos_antiguos, reconstruir};
use crate::replay::Replay;

/// Nombre del componente de las definiciones de las estadísticas.
pub(crate) const DEFINICIONES: &str = "definiciones";
/// Nombre del componente de `hand_spot`.
pub(crate) const SPOT: &str = "spot";
/// Componentes versionados y su versión actual.
const COMPONENTES: &[(&str, u32)] = &[(DEFINICIONES, builtins::VERSION_DEFINICIONES), (SPOT, 1)];
/// Manos leídas por consulta dentro de un lote.
const FILAS: i64 = 512;
const MAX_EXTRAS_BYTES: usize = 1 << 20;

pub(crate) fn init(db: &Connection) -> LibraryResult<()> {
    db.execute_batch(crate::library::LIBRARY_MIGRATIONS)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS hand_extras(
            hand_id TEXT PRIMARY KEY REFERENCES hands(id) ON DELETE CASCADE, data BLOB NOT NULL
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS derived_progress(
            component TEXT PRIMARY KEY, target INTEGER NOT NULL, cursor TEXT NOT NULL,
            done INTEGER NOT NULL, total INTEGER NOT NULL, updated INTEGER NOT NULL,
            sessions INTEGER NOT NULL
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS derived_kept(
            hand_id TEXT PRIMARY KEY REFERENCES hands(id) ON DELETE CASCADE,
            definitions INTEGER NOT NULL, reason TEXT NOT NULL
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS hand_spot(
            hand_id TEXT PRIMARY KEY REFERENCES hands(id) ON DELETE CASCADE,
            hero_stack REAL, pot REAL, preflop_raises INTEGER NOT NULL
        ) WITHOUT ROWID;",
    )?;
    if !COMPONENTES.iter().all(|&(name, current)| up_to_date(db, name, current).unwrap_or(false)) {
        // Otra instancia (el conector MCP) puede estar abriendo la misma biblioteca.
        let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
        for &(name, current) in COMPONENTES {
            plan(&tx, name, current)?;
        }
        tx.commit()?;
    }
    Ok(())
}

/// La versión más alta del componente ya aplicada en la biblioteca (`componente-N`).
fn stored_version(db: &Connection, component: &str) -> rusqlite::Result<Option<u32>> {
    let mut q = db.prepare_cached("SELECT name FROM library_migrations WHERE name GLOB ?1")?;
    let names = q.query_map([format!("{component}-[0-9]*")], |r| r.get::<_, String>(0))?;
    let mut version = None;
    for name in names {
        if let Ok(v) = name?[component.len() + 1..].parse::<u32>() {
            version = version.max(Some(v));
        }
    }
    Ok(version)
}

/// Anota que la biblioteca ya está calculada con la versión `version` del componente.
fn mark_applied(db: &Connection, component: &str, version: u32) -> rusqlite::Result<()> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    db.execute(
        "INSERT OR IGNORE INTO library_migrations(name,applied_at,notice) VALUES(?1,?2,NULL)",
        params![format!("{component}-{version}"), i64::try_from(now).unwrap_or(i64::MAX)],
    )?;
    Ok(())
}

fn up_to_date(db: &Connection, component: &str, current: u32) -> rusqlite::Result<bool> {
    let pending: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM derived_progress WHERE component=?1)", [component], |r| r.get(0))?;
    Ok(!pending && stored_version(db, component)?.is_some_and(|v| v >= current))
}

/// Deja pendiente el recálculo de un componente si la biblioteca lo calculó con una versión
/// anterior. Una biblioteca sin versión anotada es de antes de este mecanismo (versión 0),
/// salvo que esté vacía.
fn plan(tx: &Transaction<'_>, component: &str, current: u32) -> LibraryResult<()> {
    let version = match stored_version(tx, component)? {
        Some(v) => v,
        None => {
            let used: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM hands)", [], |r| r.get(0))?;
            if used {
                0
            } else {
                mark_applied(tx, component, current)?;
                current
            }
        }
    };
    let target: Option<u32> = tx
        .query_row("SELECT target FROM derived_progress WHERE component=?1", [component], |r| r.get(0))
        .optional()?;
    if version >= current {
        // Una versión posterior ya terminó (o la biblioteca viene de una versión más nueva).
        if target.is_some() && target != Some(current) {
            tx.execute("DELETE FROM derived_progress WHERE component=?1", [component])?;
        }
        return Ok(());
    }
    if target != Some(current) {
        // Una pasada a medias hacia otra versión vuelve a empezar con la actual.
        let total: i64 = tx.query_row("SELECT COUNT(*) FROM hands", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO derived_progress(component,target,cursor,done,total,updated,sessions)
             VALUES(?1,?2,'',0,?3,0,0)
             ON CONFLICT(component) DO UPDATE SET target=excluded.target,cursor='',done=0,
             total=excluded.total,updated=0,sessions=0",
            params![component, current, total],
        )?;
    }
    Ok(())
}

/// Bits del catálogo de las estadísticas que cambiaron después de `from` y hasta `to`.
fn changed_mask_in(cambios: &[(u32, &[&str])], from: u32, to: u32) -> i64 {
    let mut mask = 0;
    for &(version, ids) in cambios {
        if version > from && version <= to {
            for id in ids {
                let bit = catalog().iter().position(|m| m.definition.id == *id).expect("estadística del catálogo");
                mask |= 1 << bit;
            }
        }
    }
    mask
}

/// Datos complementarios de una mano, comprimidos como la repetición.
pub(crate) fn store_extras(db: &Connection, id: &str, extras: &Extras) -> LibraryResult<()> {
    let json = serde_json::to_vec(extras)?;
    db.prepare_cached("INSERT INTO hand_extras(hand_id,data) VALUES(?1,?2) ON CONFLICT(hand_id) DO NOTHING")?
        .execute(params![id, lz4_flex::block::compress_prepend_size(&json)])?;
    Ok(())
}

/// Si los datos complementarios guardados de una mano dicen que su ciega grande es supuesta
/// (`Extras::bb_supuesta`). Sin datos, o ilegibles, no lo es.
pub(crate) fn bb_supuesta(data: ValueRef<'_>) -> bool {
    matches!(data, ValueRef::Blob(block) if decode_extras(block).is_some_and(|extras| extras.bb_supuesta))
}

pub(crate) fn decode_extras(block: &[u8]) -> Option<Extras> {
    let (header, _) = block.split_first_chunk::<4>()?;
    if usize::try_from(u32::from_le_bytes(*header)).ok()? > MAX_EXTRAS_BYTES {
        return None;
    }
    let json = lz4_flex::block::decompress_size_prepended(block).ok()?;
    serde_json::from_slice(&json).ok()
}

fn decode_replay(value: ValueRef<'_>) -> Option<Replay> {
    match value {
        ValueRef::Text(json) => serde_json::from_slice(json).ok(),
        ValueRef::Blob(block) => crate::library::decode_replay(block).ok(),
        _ => None,
    }
}

/// Estado del recálculo de las estadísticas.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecalcStatus {
    /// Hay un recálculo por terminar.
    pub pending: bool,
    /// Manos revisadas y total del recálculo en curso.
    pub done: u64,
    pub total: u64,
    /// Manos cuyas estadísticas cambiaron en el recálculo en curso.
    pub updated: u64,
    /// Manos que conservan estadísticas de una versión anterior porque la biblioteca no guarda
    /// lo necesario para recalcularlas. Reimportar sus historiales las actualiza.
    pub kept: u64,
    /// Versión de las definiciones con que está calculada la biblioteca.
    pub version: u32,
    /// El componente de la pasada en curso (`definiciones` o `spot`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
}

/// Lo que se hizo con una mano en el recálculo.
enum Outcome {
    Same,
    Updated { sessions: bool },
    Kept { definitions: u32, reason: &'static str },
    /// Mano sin datos de estudio (primer hito): tiene su propio aviso y nada que recalcular.
    Skipped,
}

/// Recalcula la fila de estudio de una mano. `from` es la versión con que se calculó la fila
/// guardada, `target` la actual y `mask` los bits de las estadísticas que cambiaron entre ambas.
fn definitions_for(
    db: &Connection,
    id: &str,
    replay: Option<Replay>,
    extras: Option<Extras>,
    stored: Option<Facts>,
    (from, target, mask): (u32, u32, i64),
) -> LibraryResult<Outcome> {
    // Si no cambió ninguna definición, lo guardado ya es lo que da la versión actual.
    let kept = |reason| Outcome::Kept { definitions: if mask == 0 { target } else { from }, reason };
    let Some(replay) = replay else { return Ok(kept("La repetición guardada no se puede leer.")) };
    let hero = |hand: &crate::modelo::Hand| hand.players.iter().position(|p| p.is_hero);
    let facts = if let Some(extras) = extras {
        let Some(hand) = reconstruir(&replay, &extras).filter(|h| crate::replay::steps(h) == replay.steps) else {
            return Ok(kept("Los datos guardados de la mano no coinciden con su repetición."));
        };
        let Some(i) = hero(&hand) else { return Ok(kept("Falta el jugador propio.")) };
        Facts::from_hand(&hand, &hand.players[i])
    } else {
        let Some(old) = &stored else { return Ok(Outcome::Skipped) };
        let found = candidatos_antiguos(&replay, &old.legacy()).into_iter().find_map(|extras| {
            let hand = reconstruir(&replay, &extras)?;
            let facts = Facts::from_hand(&hand, &hand.players[hero(&hand)?]);
            (facts.same_except(old, mask) && crate::replay::steps(&hand) == replay.steps).then_some(facts)
        });
        let Some(facts) = found else {
            return Ok(kept("La biblioteca no guarda lo necesario para recalcular esta mano."));
        };
        facts
    };
    Ok(match facts.upsert(db, id, stored.as_ref())? {
        Upsert::Same => Outcome::Same,
        // `Facts::store` ya suma la mano a su sesión.
        Upsert::Inserted => Outcome::Updated { sessions: false },
        Upsert::Updated { sessions } => Outcome::Updated { sessions },
    })
}

/// La primera pasada pendiente de un componente que esta versión conoce. Las de componentes
/// de una versión más nueva de aiSuited se ignoran.
fn next_progress(db: &Connection) -> rusqlite::Result<Option<Progress>> {
    for &(component, _) in COMPONENTES {
        let progress = db
            .query_row(
                "SELECT component,target,cursor,done,total,updated,sessions FROM derived_progress
                 WHERE component=?1",
                [component],
                |r| Ok(Progress {
                    component: r.get(0)?,
                    target: r.get(1)?,
                    cursor: r.get(2)?,
                    done: r.get(3)?,
                    total: r.get(4)?,
                    updated: r.get(5)?,
                    sessions: r.get(6)?,
                }),
            )
            .optional()?;
        if progress.is_some() {
            return Ok(progress);
        }
    }
    Ok(None)
}

struct Progress {
    component: String,
    target: u32,
    cursor: String,
    done: i64,
    total: i64,
    updated: i64,
    sessions: bool,
}

impl Library {
    /// Estado del recálculo, sin trabajar.
    pub fn recalc_status(&self) -> LibraryResult<RecalcStatus> {
        status(&self.connection)
    }

    /// Avanza el recálculo pendiente durante `budget` como mucho (al menos un lote) y confirma
    /// lo hecho junto con el punto de avance.
    pub fn recalc_step(&mut self, budget: Duration) -> LibraryResult<RecalcStatus> {
        self.recalc_step_in(budget, builtins::CAMBIOS_DEFINICIONES, FILAS)
    }

    fn recalc_step_in(
        &mut self,
        budget: Duration,
        cambios: &[(u32, &[&str])],
        filas: i64,
    ) -> LibraryResult<RecalcStatus> {
        let start = Instant::now();
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some(mut progress) = next_progress(&tx)? else {
            drop(tx);
            return self.recalc_status();
        };
        // Cada componente tiene su pasada y su función por lote.
        let spot = progress.component == SPOT;
        debug_assert!(spot || progress.component == DEFINICIONES);
        let library_version = stored_version(&tx, DEFINICIONES)?.unwrap_or(0);
        let finished = loop {
            if spot {
                if spot_batch(&tx, &mut progress, filas)? {
                    break true;
                }
                if start.elapsed() >= budget {
                    break false;
                }
                continue;
            }
            let mut rows = Vec::new();
            {
                let mut q = tx.prepare_cached(&format!(
                    "SELECT h.id,h.replay,x.data,k.definitions,s.hand_id IS NOT NULL,{}
                     FROM hands h LEFT JOIN hand_extras x ON x.hand_id=h.id
                     LEFT JOIN derived_kept k ON k.hand_id=h.id
                     LEFT JOIN hero_study s ON s.hand_id=h.id
                     WHERE h.id>?1 ORDER BY h.id LIMIT ?2",
                    FACT_COLUMNS.split(',').map(|c| format!("s.{c}")).collect::<Vec<_>>().join(",")
                ))?;
                let mut result = q.query(params![progress.cursor, filas])?;
                while let Some(row) = result.next()? {
                    let id: String = row.get(0)?;
                    let replay = decode_replay(row.get_ref(1)?);
                    let extras = match row.get_ref(2)? {
                        ValueRef::Blob(block) => decode_extras(block),
                        _ => None,
                    };
                    let kept: Option<u32> = row.get(3)?;
                    let stored = if row.get::<_, bool>(4)? { Some(Facts::from_row(row, 5)?) } else { None };
                    rows.push((id, replay, extras, kept, stored));
                }
            }
            if rows.is_empty() {
                break true;
            }
            for (id, replay, extras, kept, stored) in rows {
                let from = kept.unwrap_or(library_version);
                let versions = (from, progress.target, changed_mask_in(cambios, from, progress.target));
                match definitions_for(&tx, &id, replay, extras, stored, versions)? {
                    Outcome::Same | Outcome::Skipped => {}
                    Outcome::Updated { sessions } => {
                        progress.updated += 1;
                        progress.sessions |= sessions;
                    }
                    Outcome::Kept { definitions, reason } => {
                        tx.prepare_cached(
                            "INSERT INTO derived_kept(hand_id,definitions,reason) VALUES(?1,?2,?3)
                             ON CONFLICT(hand_id) DO UPDATE SET definitions=excluded.definitions,reason=excluded.reason",
                        )?
                        .execute(params![id, definitions, reason])?;
                        progress.done += 1;
                        progress.cursor = id;
                        continue;
                    }
                }
                if kept.is_some() {
                    tx.prepare_cached("DELETE FROM derived_kept WHERE hand_id=?1")?.execute([&id])?;
                }
                progress.done += 1;
                progress.cursor = id;
            }
            if start.elapsed() >= budget {
                break false;
            }
        };
        if finished {
            if progress.sessions {
                sesiones::rebuild(&tx)?;
            }
            mark_applied(&tx, &progress.component, progress.target)?;
            tx.execute("DELETE FROM derived_progress WHERE component=?1", [&progress.component])?;
        } else {
            tx.execute(
                "UPDATE derived_progress SET cursor=?2,done=?3,updated=?4,sessions=?5 WHERE component=?1",
                params![progress.component, progress.cursor, progress.done, progress.updated, progress.sessions],
            )?;
        }
        tx.commit()?;
        let mut status = self.recalc_status()?;
        if finished {
            // El último lote informa lo que cambió en toda la pasada.
            status.done = u64::try_from(progress.done)?;
            status.total = status.done;
            status.updated = u64::try_from(progress.updated)?;
        }
        Ok(status)
    }

    /// Termina el recálculo pendiente de una vez (pruebas y conector MCP).
    pub fn recalc_all(&mut self) -> LibraryResult<RecalcStatus> {
        loop {
            let status = self.recalc_step(Duration::from_millis(500))?;
            if !status.pending {
                return Ok(status);
            }
        }
    }
}

/// Un lote de la pasada que llena `hand_spot`. Devuelve si ya no quedan manos.
fn spot_batch(tx: &Transaction<'_>, progress: &mut Progress, filas: i64) -> LibraryResult<bool> {
    let mut rows = Vec::new();
    {
        let mut q = tx.prepare_cached("SELECT id,replay FROM hands WHERE id>?1 ORDER BY id LIMIT ?2")?;
        let mut result = q.query(params![progress.cursor, filas])?;
        while let Some(row) = result.next()? {
            rows.push((row.get::<_, String>(0)?, decode_replay(row.get_ref(1)?)));
        }
    }
    let Some((last, _)) = rows.last() else { return Ok(true) };
    progress.cursor.clone_from(last);
    for (id, replay) in &rows {
        // Una repetición ilegible queda sin fila: el filtro la lee como antes.
        if let Some(replay) = replay {
            Spot::of(replay).store(tx, id)?;
        }
    }
    progress.done += i64::try_from(rows.len())?;
    Ok(false)
}

fn status(db: &Connection) -> LibraryResult<RecalcStatus> {
    let version = stored_version(db, DEFINICIONES)?.unwrap_or(0);
    let kept: i64 = db.query_row(
        "SELECT COUNT(*) FROM derived_kept WHERE definitions<?1", [version], |r| r.get(0))?;
    let progress = next_progress(db)?;
    let (done, total, updated) = progress.as_ref().map_or((0, 0, 0), |p| (p.done, p.total, p.updated));
    Ok(RecalcStatus {
        pending: progress.is_some(),
        // Las manos importadas durante el recálculo también se revisan.
        done: u64::try_from(done)?,
        total: u64::try_from(total.max(done))?,
        updated: u64::try_from(updated)?,
        kept: u64::try_from(kept)?,
        version,
        component: progress.map(|p| p.component),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const SESSION: &str = include_str!("../../../qa/fixtures/sesion-sintetica.txt");
    /// La versión 1 corrige el VPIP (solo en estas pruebas).
    const VPIP: &[(u32, &[&str])] = &[(1, &["vpip"])];

    /// `n` manos sintéticas distintas a partir de las cuatro de la sesión de ejemplo.
    fn session(first: usize, n: usize) -> String {
        let template: Vec<_> = SESSION
            .split("PokerStars Hand #")
            .skip(1)
            .map(|hand| hand.split_once(':').unwrap().1.trim_end())
            .collect();
        (first..first + n)
            .map(|i| format!("PokerStars Hand #{}:{}\n\n", 700_000_000_001_u64 + i as u64, template[i % 4]))
            .collect()
    }

    fn import(library: &mut Library, dir: &Path, name: &str, text: &str) -> crate::library::ImportCounts {
        let file = dir.join(name);
        std::fs::write(&file, text).unwrap();
        library.import_paths(&[file]).unwrap()
    }

    type Row = (String, i64, i64, String, i64);

    fn rows(library: &Library) -> Vec<Row> {
        let mut q = library
            .connection
            .prepare("SELECT hand_id,opportunities,cases,position,table_size FROM hero_study ORDER BY hand_id")
            .unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn vpip(library: &Library) -> (u64, u64) {
        let report = library.study_report(&crate::library::analisis::StudyFilter::default()).unwrap();
        let stat = report.stats.iter().find(|s| s.id == "vpip").unwrap();
        (stat.cases, stat.opportunities)
    }

    /// Lo que deja una versión anterior: estadísticas con el VPIP viejo (aquí, borrado),
    /// manos sin datos complementarios y la versión 0 con su recálculo pendiente.
    fn as_previous_version(library: &Library, keep_extras_from: Option<&str>) {
        library
            .connection
            .execute_batch(
                "UPDATE hero_study SET opportunities=opportunities&~1,cases=cases&~1;
                 DELETE FROM library_migrations WHERE name GLOB 'definiciones-*';
                 INSERT INTO derived_progress SELECT 'definiciones',1,'',0,COUNT(*),0,0 FROM hands;",
            )
            .unwrap();
        library
            .connection
            .execute("DELETE FROM hand_extras WHERE hand_id < ?1", [keep_extras_from.unwrap_or("~")])
            .unwrap();
    }

    fn finish(library: &mut Library, filas: i64) -> RecalcStatus {
        loop {
            let status = library.recalc_step_in(Duration::ZERO, VPIP, filas).unwrap();
            if !status.pending {
                return status;
            }
        }
    }

    #[test]
    fn el_registro_de_cambios_nombra_estadisticas_del_catalogo_y_versiones_seguidas() {
        let versions: Vec<u32> = builtins::CAMBIOS_DEFINICIONES.iter().map(|c| c.0).collect();
        assert_eq!(versions, (1..=builtins::VERSION_DEFINICIONES).collect::<Vec<_>>());
        assert_eq!(changed_mask_in(builtins::CAMBIOS_DEFINICIONES, 0, builtins::VERSION_DEFINICIONES), 0);
        let cambios: &[(u32, &[&str])] = &[(1, &[]), (2, &["donk_flop"]), (3, &["vpip", "donk_flop"])];
        let donk = 1 << catalog().iter().position(|m| m.definition.id == "donk_flop").unwrap();
        assert_eq!(changed_mask_in(cambios, 0, 1), 0);
        assert_eq!(changed_mask_in(cambios, 1, 2), donk);
        assert_eq!(changed_mask_in(cambios, 2, 3), donk | 1);
        assert_eq!(changed_mask_in(cambios, 3, 3), 0);
    }

    #[test]
    fn una_biblioteca_de_la_version_anterior_se_abre_y_queda_recalculada() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("biblioteca.sqlite3");
        let mut library = Library::open(&db).unwrap();
        // Una biblioteca nueva nace con la versión actual y nada pendiente.
        assert_eq!(library.recalc_status().unwrap(), RecalcStatus { version: builtins::VERSION_DEFINICIONES, ..Default::default() });
        assert_eq!(import(&mut library, dir.path(), "s.txt", &session(0, 40)).added, 40);
        let expected = rows(&library);
        let mark = library.list_hands(false, None, None).unwrap()[3].id.clone();
        library.save_mark(&mark, 2).unwrap();
        // Así era el esquema de la 0.2.4: sin registro de migraciones ni datos complementarios.
        library
            .connection
            .execute_batch(
                "DROP TABLE hand_extras; DROP TABLE derived_progress; DROP TABLE derived_kept;
                 DROP TABLE library_migrations;",
            )
            .unwrap();
        drop(library);

        let mut library = Library::open(&db).unwrap();
        let status = library.recalc_status().unwrap();
        assert_eq!((status.pending, status.done, status.total, status.version), (true, 0, 40, 0));
        let status = library.recalc_all().unwrap();
        assert_eq!((status.pending, status.done, status.updated, status.kept), (false, 40, 0, 0));
        assert_eq!(status.version, builtins::VERSION_DEFINICIONES);
        assert_eq!(rows(&library), expected);
        // Las manos, la marca y la sesión siguen ahí.
        assert_eq!(library.list_hands(false, None, Some(200)).unwrap().len(), 40);
        assert_eq!(library.resume_mark().unwrap().unwrap().id, mark);
        assert_eq!(library.study_sessions(None, None).unwrap().iter().map(|s| s.hands).sum::<u64>(), 40);
        // Abrirla otra vez no vuelve a recalcular.
        drop(library);
        assert!(!Library::open(&db).unwrap().recalc_status().unwrap().pending);
    }

    #[test]
    fn un_cambio_de_definicion_se_recalcula_en_manos_antiguas_y_nuevas() {
        let dir = tempfile::tempdir().unwrap();
        let mut library = Library::open(&dir.path().join("b.sqlite3")).unwrap();
        import(&mut library, dir.path(), "s.txt", &session(0, 40));
        let expected = rows(&library);
        let correct = vpip(&library);
        assert!(correct.0 > 0);
        // Mitad de manos antiguas (sin datos complementarios) y mitad nuevas.
        let middle = expected[20].0.clone();
        as_previous_version(&library, Some(&middle));
        // Una mano antigua cuya fila no se puede reproducir conserva su cálculo.
        let broken = expected[3].0.clone();
        library.connection.execute("UPDATE hero_study SET table_size=7 WHERE hand_id=?1", [&broken]).unwrap();
        assert_eq!(vpip(&library), (0, 0));

        let status = finish(&mut library, 512);
        assert_eq!((status.done, status.kept, status.version), (40, 1, 1));
        let after = rows(&library);
        for (row, want) in after.iter().zip(&expected) {
            if row.0 == broken {
                assert_eq!((row.1 & 1, row.4), (0, 7));
            } else {
                assert_eq!(row, want);
            }
        }
        // El agregado del Resumen y el cálculo directo dan lo mismo.
        let by_game: crate::library::analisis::StudyFilter = serde_json::from_value(serde_json::json!({"groupBy":"game"})).unwrap();
        let by_position: crate::library::analisis::StudyFilter = serde_json::from_value(serde_json::json!({"groupBy":"position"})).unwrap();
        let counts = |f: &crate::library::analisis::StudyFilter| {
            library.study_report(f).unwrap().stats.iter().map(|s| (s.cases, s.opportunities)).collect::<Vec<_>>()
        };
        assert_eq!(counts(&by_game), counts(&by_position));
        let touched = expected.iter().filter(|r| r.0 != broken && (r.1 | r.2) & 1 != 0).count();
        assert_eq!(status.updated, touched as u64);

        // Reimportar no duplica ni pierde manos y actualiza la que conservaba el cálculo.
        let again = import(&mut library, dir.path(), "s.txt", &session(0, 40));
        assert_eq!((again.added, again.duplicates, again.skipped), (0, 40, 0));
        assert_eq!(rows(&library), expected);
        assert_eq!(vpip(&library), correct);
        assert_eq!(library.recalc_status().unwrap().kept, 0);
        let extras: i64 = library.connection.query_row("SELECT COUNT(*) FROM hand_extras", [], |r| r.get(0)).unwrap();
        assert_eq!(extras, 40);
        assert_eq!(library.list_hands(false, None, Some(200)).unwrap().len(), 40);
    }

    #[test]
    fn un_recalculo_interrumpido_sigue_donde_quedo() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("b.sqlite3");
        let mut library = Library::open(&db).unwrap();
        import(&mut library, dir.path(), "s.txt", &session(0, 40));
        let expected = rows(&library);
        as_previous_version(&library, None);
        let status = library.recalc_step_in(Duration::ZERO, VPIP, 7).unwrap();
        assert_eq!((status.pending, status.done, status.total), (true, 7, 40));
        let fixed = rows(&library).iter().zip(&expected).filter(|(a, b)| a == b).count();
        // La app se cierra a mitad: lo hecho quedó guardado con el punto de avance.
        drop(library);

        let mut library = Library::open(&db).unwrap();
        assert_eq!(rows(&library).iter().zip(&expected).filter(|(a, b)| a == b).count(), fixed);
        let status = library.recalc_status().unwrap();
        assert_eq!((status.pending, status.done, status.version), (true, 7, 0));
        // Las manos importadas durante el recálculo también entran en la pasada.
        assert_eq!(import(&mut library, dir.path(), "n.txt", &session(40, 10)).added, 10);
        let status = finish(&mut library, 7);
        assert_eq!((status.pending, status.done, status.kept, status.version), (false, 50, 0, 1));
        assert_eq!(rows(&library)[..40], expected[..]);
        assert_eq!(library.list_hands(false, None, Some(200)).unwrap().len(), 50);
    }
}
