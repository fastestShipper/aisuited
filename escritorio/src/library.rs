#[path = "marcas.rs"]
pub mod marcas;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params, types::ValueRef};
use serde::{Deserialize, Serialize};

use crate::replay::{FinishedHand, Replay};
use crate::sources::{Record, expand_paths, read_records};

#[path = "analisis.rs"]
pub mod analisis;
#[path = "biblioteca.rs"]
pub mod biblioteca;

pub const IDENTITY_MISMATCH: &str =
    "La biblioteca pertenece a otro jugador. Selecciona solo historiales del jugador de esta biblioteca.";
pub const DEFAULT_PAGE_SIZE: u32 = 100;
const MAX_PAGE_SIZE: u32 = 200;
const MAX_REPLAY_BYTES: usize = 64 << 20;

pub type LibraryResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCounts {
    pub added: usize,
    pub duplicates: usize,
    pub skipped: usize,
    pub summaries: usize,
    /// manos ya guardadas cuya hora se corrigió al reimportarlas (ver `store_hand`)
    pub retimed: usize,
    pub issues: Vec<ImportIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportIssue {
    /// el archivo; vacío en la línea que agrupa los de otros archivos
    pub file: String,
    pub reason: String,
    /// en un aviso del lector, cuántas manos (se conservan): `reason` lo dice con `{0}`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hands: Option<usize>,
    /// en un aviso del lector, una mano de ejemplo (`Sala #mano`, y la línea si la hay)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

const MAX_ISSUES: usize = 12;

fn issue_file(name: &str) -> String {
    let basename = name.rsplit(['/', '\\', '!']).next().unwrap_or(name);
    basename.chars().filter(|c| !c.is_control()).take(120).collect()
}

pub(crate) fn import_issue(issues: &mut Vec<ImportIssue>, name: &str, reason: &str) {
    if issues.len() >= MAX_ISSUES { return; }
    let file = issue_file(name);
    if issues.iter().any(|i| i.file == file && i.reason == reason) { return; }
    issues.push(ImportIssue { file, reason: reason.to_owned(), hands: None, example: None });
}

/// Un aviso del lector sobre manos que se conservan: una línea por archivo y aviso, con el
/// número de manos. Pasado el tope de líneas, los demás archivos se suman en una sola línea
/// por aviso (`file` vacío), para que una importación grande no llene la pantalla.
pub(crate) fn import_warning(issues: &mut Vec<ImportIssue>, name: &str, reason: &str, hands: usize, example: Option<&str>) {
    if hands == 0 { return; }
    let mut file = issue_file(name);
    if !issues.iter().any(|i| i.file == file && i.reason == reason) && issues.len() >= MAX_ISSUES {
        file.clear();
    }
    if let Some(issue) = issues.iter_mut().find(|i| i.file == file && i.reason == reason) {
        issue.hands = Some(issue.hands.unwrap_or(0) + hands);
        return;
    }
    let example = example.map(|e| e.chars().filter(|c| !c.is_control()).take(160).collect());
    issues.push(ImportIssue { file, reason: reason.to_owned(), hands: Some(hands), example });
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandSummary {
    pub id: String,
    pub game: String,
    pub hero: String,
    pub hero_cards: Vec<String>,
    pub result: f64,
    #[serde(flatten)]
    pub units: Units,
}

/// En qué están los montos de una mano y cómo pasarlos a bb: fichas en torneo, moneda en cash
/// (los montos se guardan así) y la ciega grande del nivel. La interfaz elige cuál mostrar.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Units {
    /// "tournament" o "cash"; vacío si la mano no tiene fila de estudio
    pub format: String,
    /// "chips" en torneo; en cash, la moneda ("USD"...) o "unknown"
    pub currency: String,
    /// la ciega grande del nivel, si se conoce
    pub bb: Option<f64>,
    /// la ciega grande es supuesta (la mano no la dice y se tomó lo pagado): los bb pueden salir
    /// inflados. Es el aviso del lector al importar (`sources::WARNING_ASSUMED_BLIND`).
    pub bb_assumed: bool,
}

/// Metadatos del nivel, sin identificadores ni cartas mostradas por otros jugadores.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableInfo {
    pub positions: Vec<&'static str>,
    pub level: Option<i64>,
    pub sb: Option<f64>,
    pub ante: Option<f64>,
    pub max_seats: Option<i32>,
    pub button_seat: Option<i32>,
    pub sitting_out: Vec<bool>,
}

/// Una mano para el replayer: la repetición guardada, la unidad de sus montos y la mesa (stacks
/// y apuestas) después de cada paso.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandView {
    #[serde(flatten)]
    pub replay: Replay,
    #[serde(flatten)]
    pub info: TableInfo,
    #[serde(flatten)]
    pub units: Units,
    /// paralelo a `steps`
    pub table: Vec<crate::replay::Mesa>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub id: String,
    pub step: u32,
}

pub struct Library {
    connection: Connection,
}

impl Library {
    pub fn open_profile(directory: &Path) -> LibraryResult<Self> {
        create_profile(directory)?;
        Self::open(&directory.join("biblioteca.sqlite3"))
    }

    pub fn open(path: &Path) -> LibraryResult<Self> {
        #[cfg(unix)]
        make_database_private(path)?;

        Self::from_connection(Connection::open(path)?)
    }

    fn from_connection(connection: Connection) -> LibraryResult<Self> {
        connection.busy_timeout(Duration::from_secs(5))?;
        register_local_time(&connection)?;
        connection.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS hands (
                id TEXT PRIMARY KEY,
                played_at INTEGER NOT NULL,
                game TEXT NOT NULL,
                hero TEXT NOT NULL,
                hero_cards TEXT NOT NULL,
                result REAL NOT NULL,
                river_call_lost INTEGER NOT NULL,
                step_count INTEGER NOT NULL,
                replay BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS gg_legacy_ids (
                hand_id TEXT PRIMARY KEY REFERENCES hands(id) ON DELETE CASCADE,
                native_id TEXT UNIQUE NOT NULL
            );
            CREATE INDEX IF NOT EXISTS hands_chronological ON hands (played_at, id);
            CREATE INDEX IF NOT EXISTS hands_river_call_lost ON hands (played_at, id) WHERE river_call_lost = 1;
            CREATE TABLE IF NOT EXISTS study_mark (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                hand_id TEXT NOT NULL REFERENCES hands (id),
                step INTEGER NOT NULL CHECK (step >= 0)
            );
            ",
        )?;
        marcas::init(&connection)?;
        analisis::init(&connection)?;
        biblioteca::init(&connection)?;
        migrate_local_time(&connection)?;
        Ok(Self { connection })
    }

    pub fn import_paths(&mut self, paths: &[PathBuf]) -> LibraryResult<ImportCounts> {
        let plan = expand_paths(paths)?;
        let mut counts = ImportCounts { skipped: plan.skipped, ..ImportCounts::default() };
        if plan.skipped > 0 {
            import_issue(&mut counts.issues, "Selección", "Comprueba el acceso a las carpetas y selecciona los archivos originales sin enlaces.");
        }
        if plan.files.is_empty() { return Ok(counts); }
        let mut issues = std::mem::take(&mut counts.issues);
        self.auto_backup_if_due()?;
        let transaction = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut identity = transaction.query_row(
            "SELECT hero FROM hands ORDER BY played_at, id LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        ).optional()?.map(|hero| normalized_identity(&hero));
        if identity.is_none() { identity = biblioteca::summary_identity(&transaction)?; }
        {
            let mut insert = transaction.prepare(
                "INSERT INTO hands (id, played_at, game, hero, hero_cards, result, river_call_lost, step_count, replay)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT (id) DO NOTHING",
            )?;
            let mut sessions = false;
            for path in &plan.files {
                let mut outcome = Ok(());
                let skipped = read_records(path, &mut issues, &mut |record| {
                    if outcome.is_err() { return; }
                    outcome = match record {
                        Record::Summary(summary) => {
                            biblioteca::store_summary(&transaction, &summary, &mut identity)
                                .map(|changed| counts.summaries += usize::from(changed))
                        }
                        Record::Hand(hand) => {
                            let hero = normalized_identity(&hand.replay.hero);
                            if *identity.get_or_insert_with(|| hero.clone()) != hero {
                                Err(IDENTITY_MISMATCH.into())
                            } else {
                                store_hand(&transaction, &mut insert, &mut counts, hand, &mut sessions)
                            }
                        }
                    };
                });
                outcome?;
                counts.skipped += skipped;
            }
            // Las sesiones se agrupan por hora, sala, formato, moneda y torneo: si una mano
            // guardada cambió alguno, se rehacen una sola vez al final.
            if sessions || counts.retimed > 0 {
                analisis::sesiones::rebuild(&transaction)?;
            }
        }
        transaction.commit()?;
        counts.issues = issues;
        Ok(counts)
    }

    pub fn list_hands(
        &self,
        river_call_lost: bool,
        offset: Option<u32>,
        limit: Option<u32>,
    ) -> LibraryResult<Vec<HandSummary>> {
        // La página se elige primero y solo sus manos se cruzan con la fila de estudio: saltar
        // muchas páginas cuesta lo mismo que antes.
        let sql = format!(
            "SELECT h.id, h.game, h.hero, h.hero_cards, h.result, s.format, s.currency, s.big_blind
             FROM (SELECT id, game, hero, hero_cards, result, played_at FROM hands {}
                   ORDER BY played_at, id LIMIT ?1 OFFSET ?2) h
             LEFT JOIN hero_study s ON s.hand_id = h.id ORDER BY h.played_at, h.id",
            if river_call_lost { "WHERE river_call_lost = 1" } else { "" }
        );
        let mut statement = self.connection.prepare(&sql)?;
        let limit = limit.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE);
        let mut rows = statement.query(params![limit, offset.unwrap_or_default()])?;
        let mut hands = read_summaries(&mut rows)?;
        self.mark_assumed_blinds(&mut hands)?;
        Ok(hands)
    }

    /// Anota en una página de manos cuáles tienen la ciega grande supuesta (`Units::bb_assumed`).
    pub(crate) fn mark_assumed_blinds(&self, hands: &mut [HandSummary]) -> LibraryResult<()> {
        if hands.is_empty() {
            return Ok(());
        }
        let ids = serde_json::to_string(&hands.iter().map(|hand| hand.id.as_str()).collect::<Vec<_>>())?;
        let mut statement = self.connection.prepare_cached(
            "SELECT hand_id, data FROM hand_extras WHERE hand_id IN (SELECT value FROM json_each(?1))",
        )?;
        let mut rows = statement.query([ids])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            if analisis::recalculo::bb_supuesta(row.get_ref(1)?) {
                for hand in hands.iter_mut().filter(|hand| hand.id == id) {
                    hand.units.bb_assumed = true;
                }
            }
        }
        Ok(())
    }

    /// La unidad de los montos de una mano (ver `Units`).
    pub fn hand_units(&self, id: &str) -> LibraryResult<Units> {
        Ok(self.units_and_table(id, None)?.0)
    }

    fn units_and_table(&self, id: &str, replay: Option<&Replay>) -> LibraryResult<(Units, TableInfo)> {
        let mut statement = self.connection.prepare_cached(
            "SELECT s.format, s.currency, s.big_blind, x.data FROM hands h
             LEFT JOIN hero_study s ON s.hand_id = h.id LEFT JOIN hand_extras x ON x.hand_id = h.id
             WHERE h.id = ?1",
        )?;
        let mut rows = statement.query([id])?;
        let row = rows.next()?.ok_or("Esta mano no está en la biblioteca.")?;
        let extras = match row.get_ref(3)? {
            ValueRef::Blob(block) => analisis::recalculo::decode_extras(block),
            _ => None,
        };
        let positions = replay.zip(extras.as_ref())
            .and_then(|(r, e)| crate::reconstruir::reconstruir(r, e))
            .map(|hand| crate::modelo::posiciones(&hand))
            .unwrap_or_default();
        let info = match extras.as_ref().filter(|_| replay.is_some()) {
            Some(e) => TableInfo {
                positions,
                level: (e.is_tournament && e.level > 0).then_some(e.level),
                sb: (e.sb > 0.0).then_some(e.sb),
                ante: (e.ante > 0.0).then_some(e.ante),
                max_seats: (e.max_seats > 0).then_some(e.max_seats),
                button_seat: (e.button_seat > 0).then_some(e.button_seat),
                sitting_out: e.players.iter().map(|p| p.sitting_out).collect(),
            },
            None => TableInfo::default(),
        };
        Ok((Units {
            format: row.get::<_, Option<String>>(0)?.unwrap_or_default(),
            currency: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            bb: valid_big_blind(row.get(2)?),
            bb_assumed: extras.is_some_and(|e| e.bb_supuesta),
        }, info))
    }

    /// La mano como la abre el replayer: repetición, unidad y mesa en cada paso.
    pub fn hand_view(&self, id: &str) -> LibraryResult<HandView> {
        let replay = self.get_hand(id)?;
        let (units, info) = self.units_and_table(id, Some(&replay))?;
        let table = crate::replay::mesa(&replay);
        Ok(HandView { replay, units, info, table })
    }

    pub fn get_hand(&self, id: &str) -> LibraryResult<Replay> {
        let mut statement = self.connection.prepare("SELECT replay FROM hands WHERE id = ?1")?;
        let mut rows = statement.query([id])?;
        let row = rows.next()?.ok_or("Esta mano no está en la biblioteca.")?;
        match row.get_ref(0)? {
            ValueRef::Text(json) => Ok(serde_json::from_slice(json)?),
            ValueRef::Blob(block) => decode_replay(block),
            _ => Err("La repetición de esta mano tiene un formato desconocido.".into()),
        }
    }

    /// Consultas propias del conector MCP (`crate::mcp`), siempre dentro de este crate.
    pub(crate) fn conexion(&self) -> &Connection {
        &self.connection
    }

    pub fn save_mark(&self, id: &str, step: u32) -> LibraryResult<()> {
        self.auto_backup_if_due()?;
        let transaction = self.connection.unchecked_transaction()?;
        let updated = transaction.execute(
            "INSERT INTO study_mark (singleton, hand_id, step)
             SELECT 1, id, ?2 FROM hands WHERE id = ?1 AND ?2 < step_count
             ON CONFLICT (singleton) DO UPDATE SET hand_id = excluded.hand_id, step = excluded.step",
            params![id, step],
        )?;
        if updated == 0 {
            return Err("El paso no pertenece a una mano de la biblioteca.".into());
        }
        transaction.execute("INSERT INTO review_marks(hand_id,step,changed)
             VALUES(?1,?2,(SELECT COALESCE(MAX(changed),0)+1 FROM review_marks))
             ON CONFLICT(hand_id,step) DO UPDATE SET status='pending',changed=excluded.changed",params![id,step])?;
        transaction.commit()?;
        Ok(())
    }

}

/// Aviso de una sola vez sobre la hora de las manos ya guardadas (ver `migrate_local_time`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeNotice {
    /// manos de iPoker cuya hora se corrigió sola
    pub ipoker: u64,
    /// manos de GGPoker guardadas antes: si alguna vino de un archivo renombrado, reimportarla
    /// corrige su hora
    pub gg: u64,
}

const LOCAL_TIME_MIGRATION: &str = "hora-local";

impl Library {
    /// El aviso pendiente sobre la hora de las manos importadas antes de esta versión.
    pub fn time_notice(&self) -> LibraryResult<Option<TimeNotice>> {
        let notice: Option<String> = self.connection.query_row(
            "SELECT notice FROM library_migrations WHERE name = ?1",
            [LOCAL_TIME_MIGRATION],
            |row| row.get(0),
        ).optional()?.flatten();
        Ok(notice.and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok()).map(|v| TimeNotice {
            ipoker: v["ipoker"].as_u64().unwrap_or(0),
            gg: v["gg"].as_u64().unwrap_or(0),
        }))
    }

    pub fn dismiss_time_notice(&self) -> LibraryResult<()> {
        self.connection.execute(
            "UPDATE library_migrations SET notice = NULL WHERE name = ?1",
            [LOCAL_TIME_MIGRATION],
        )?;
        Ok(())
    }
}

/// `aisuited_hora_local(instante)`: la hora de la pared de este equipo (micros desde
/// 0001-01-01) con el desfase de ese instante, para los meses y los días que ve el jugador.
/// Solo se usa en consultas, nunca en el esquema (vistas, índices o disparadores), para que la
/// biblioteca se siga abriendo con cualquier SQLite.
fn register_local_time(db: &Connection) -> rusqlite::Result<()> {
    use rusqlite::functions::FunctionFlags;
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    db.create_scalar_function("aisuited_sala", 1, flags, |ctx| {
        Ok(ctx.get::<Option<String>>(0)?.as_deref().and_then(crate::modelo::site_from_str))
    })?;
    db.create_scalar_function("aisuited_pko", 1, flags, |ctx| {
        let title = ctx.get::<String>(0)?.to_ascii_lowercase();
        let mut previous = "";
        for word in title.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            if word == "pko" || (previous == "progressive" && matches!(word, "ko" | "knockout")) {
                return Ok(true);
            }
            previous = word;
        }
        Ok(false)
    })?;
    // Lee la repetición de una mano que aún no tiene su fila en `hand_spot` (importada por una
    // versión anterior y todavía sin recalcular). Así funcionan también las copias anteriores.
    db.create_scalar_function("aisuited_spot", 6, flags, |ctx| {
        let bb = valid_big_blind(ctx.get(1)?);
        let bounds = (ctx.get::<u32>(2)?, ctx.get::<u32>(3)?, ctx.get::<u32>(4)?);
        let three_bet: Option<bool> = ctx.get(5)?;
        let replay: Replay = match ctx.get_raw(0) {
            ValueRef::Blob(block) => decode_replay(block).map_err(rusqlite::Error::UserFunctionError)?,
            ValueRef::Text(json) => serde_json::from_slice(json)
                .map_err(|e| rusqlite::Error::UserFunctionError(Box::new(e)))?,
            _ => return Ok(None),
        };
        Ok(Spot::of(&replay).matches(bb, bounds, three_bet))
    })?;
    db.create_scalar_function("aisuited_details", 5, flags, |ctx| {
        let filters: Vec<String> = serde_json::from_str(&ctx.get::<String>(4)?)
            .map_err(|e| rusqlite::Error::UserFunctionError(Box::new(e)))?;
        let replay = match ctx.get_raw(0) {
            ValueRef::Blob(block) => decode_replay(block).map_err(rusqlite::Error::UserFunctionError)?,
            ValueRef::Text(json) => serde_json::from_slice(json)
                .map_err(|e| rusqlite::Error::UserFunctionError(Box::new(e)))?,
            _ => return Ok(false),
        };
        let extras = match ctx.get_raw(2) {
            ValueRef::Blob(block) => analisis::recalculo::decode_extras(block),
            _ => None,
        };
        Ok(crate::detalles::matches(&replay, valid_big_blind(ctx.get(1)?), extras.as_ref(),
            ctx.get::<Option<String>>(3)?.as_deref(), &filters))
    })?;
    db.create_scalar_function("aisuited_wager", 3, flags, |ctx| {
        let query = ctx.get::<String>(2)?;
        let Some(wager) = crate::apuestas::Wager::parse(&query) else {return Ok(false)};
        let replay = match ctx.get_raw(0) {
            ValueRef::Blob(block) => decode_replay(block).map_err(rusqlite::Error::UserFunctionError)?,
            ValueRef::Text(json) => serde_json::from_slice(json)
                .map_err(|e| rusqlite::Error::UserFunctionError(Box::new(e)))?,
            _ => return Ok(false),
        };
        Ok(wager.matches(&replay, valid_big_blind(ctx.get(1)?)))
    })?;
    db.create_scalar_function("aisuited_hora_local", 1, flags, |ctx| {
        Ok(crate::lectores::hora::local_del_sistema(ctx.get::<i64>(0)?))
    })
}

/// Una sola vez por biblioteca (y por copia restaurada): hasta la 0.3.0 el lector de iPoker
/// guardaba la hora del XML, que es la de la PC donde se jugó, como si fuera UTC. Esa hora de la
/// pared se pasa a UTC con la zona de este equipo, igual que al importarla ahora, y las sesiones
/// se recalculan. Las de GG sin el nombre de la sesión no se distinguen de las demás de GG: se
/// corrigen al reimportarlas (`store_hand`) y el aviso lo explica.
/// Registro de las migraciones hechas en la biblioteca: `hora-local` y, por cada versión de las
/// definiciones ya aplicada, `definiciones-N` (`analisis::recalculo`). Un solo texto para
/// crearla: SQLite guarda el SQL tal cual y `copias::verify` lo compara.
pub(crate) const LIBRARY_MIGRATIONS: &str = "CREATE TABLE IF NOT EXISTS library_migrations(
            name TEXT PRIMARY KEY, applied_at INTEGER NOT NULL, notice TEXT)";

fn migrate_local_time(db: &Connection) -> LibraryResult<()> {
    const DONE: &str = "SELECT EXISTS(SELECT 1 FROM library_migrations WHERE name = ?1)";
    db.execute_batch(LIBRARY_MIGRATIONS)?;
    let done = |c: &Connection| c.query_row(DONE, [LOCAL_TIME_MIGRATION], |row| row.get::<_, bool>(0));
    if done(db)? {
        return Ok(());
    }
    // Otra instancia (la app y el conector MCP) puede haberla hecho mientras esperábamos.
    let tx = rusqlite::Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    if done(&tx)? {
        tx.commit()?;
        return Ok(());
    }
    // Los id de iPoker son «h3-» y el número de la mano en hexadecimal (sala 3); el tramo usa la
    // clave primaria. Por orden de número, como al leer el XML: la hora que se repite al atrasar
    // el reloj es la de después del cambio si la de antes quedaría detrás de la mano anterior.
    let mut walls: Vec<(i64, String, i64)> = Vec::new();
    {
        let mut q = tx.prepare("SELECT id, played_at FROM hands WHERE id >= 'h3-' AND id < 'h3.'")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let number = i64::from_str_radix(&id[3..], 16).unwrap_or(i64::MAX);
            walls.push((number, id, row.get(1)?));
        }
    }
    walls.sort_unstable();
    let ipoker = walls.len();
    {
        let mut update = tx.prepare("UPDATE hands SET played_at = ?2 WHERE id = ?1")?;
        let mut previous: Option<i64> = None;
        for (_, id, wall) in &walls {
            let (utc, _) = crate::lectores::hora::con_zona(crate::lectores::hora::Zona::Sistema, *wall, previous);
            update.execute(params![id, utc])?;
            previous = Some(previous.map_or(utc, |p| p.max(utc)));
        }
    }
    let gg: i64 = tx.query_row("SELECT COUNT(*) FROM hands WHERE id >= 'h16-' AND id < 'h16.'", [], |row| row.get(0))?;
    if ipoker > 0 {
        analisis::sesiones::rebuild(&tx)?;
    }
    let notice = (ipoker > 0 || gg > 0).then(|| serde_json::json!({"ipoker": ipoker, "gg": gg}).to_string());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    tx.execute(
        "INSERT INTO library_migrations(name, applied_at, notice) VALUES (?1, ?2, ?3)",
        params![LOCAL_TIME_MIGRATION, now, notice],
    )?;
    tx.commit()?;
    Ok(())
}

/// Columnas: id, game, hero, hero_cards, result y, de `hero_study` (pueden faltar), format,
/// currency y big_blind. La ciega supuesta se anota aparte (`mark_assumed_blinds`).
fn read_summary(row: &rusqlite::Row<'_>) -> LibraryResult<HandSummary> {
    let cards: String = row.get(3)?;
    Ok(HandSummary {
        id: row.get(0)?,
        game: row.get(1)?,
        hero: row.get(2)?,
        hero_cards: serde_json::from_str(&cards)?,
        result: row.get(4)?,
        units: Units {
            format: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            currency: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
            bb: valid_big_blind(row.get(7)?),
            bb_assumed: false,
        },
    })
}

/// Lo que leen de la repetición los filtros de pila, bote y bote 3bet: la pila inicial del
/// jugador propio, el bote antes del primer cobro (ya ajustado por devoluciones) y las subidas
/// preflop. Se guarda en `hand_spot` al importar, y por lotes en las bibliotecas anteriores
/// (`recalculo`), para que un filtro no descomprima cada repetición. La ciega grande se aplica
/// al consultar: si cambia en `hero_study`, la fila sigue valiendo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    hero_stack: Option<f64>,
    pot: Option<f64>,
    preflop_raises: i64,
}

impl Spot {
    pub(crate) fn of(replay: &Replay) -> Self {
        let raises = replay.steps.iter().take_while(|s| s.street == "preflop")
            .filter(|s| s.action.starts_with("Sube")).count();
        Self {
            hero_stack: replay.seats.iter().find(|p| p.name == replay.hero).map(|p| p.stack),
            pot: replay.steps.iter().take_while(|s| s.action != "Cobra del bote").last().map(|s| s.pot),
            preflop_raises: i64::try_from(raises).unwrap_or(i64::MAX),
        }
    }

    pub(crate) fn store(&self, db: &Connection, id: &str) -> LibraryResult<()> {
        db.prepare_cached(
            "INSERT INTO hand_spot(hand_id,hero_stack,pot,preflop_raises) VALUES(?1,?2,?3,?4)
             ON CONFLICT(hand_id) DO NOTHING",
        )?
        .execute(params![id, self.hero_stack, self.pot, self.preflop_raises])?;
        Ok(())
    }

    /// La condición de `StudyFilter` sobre la pila (`lo`–`hi`), el bote mínimo (`pot`) y el bote
    /// 3bet; 0 es «sin condición». `analisis::spot_condition` repite exactamente lo mismo en SQL.
    fn matches(&self, bb: Option<f64>, (lo, hi, pot): (u32, u32, u32), three_bet: Option<bool>) -> Option<bool> {
        if hi > 0 || pot > 0 {
            let bb = bb?;
            if hi > 0 {
                let stack = self.hero_stack? / bb;
                if stack + 1e-8 < f64::from(lo) || stack > f64::from(hi) + 1e-8 {
                    return Some(false);
                }
            }
            if pot > 0 && self.pot? / bb + 1e-8 < f64::from(pot) {
                return Some(false);
            }
        }
        if three_bet.is_some_and(|required| (self.preflop_raises == 2) != required) {
            return Some(false);
        }
        Some(true)
    }
}

fn valid_big_blind(bb: Option<f64>) -> Option<f64> {
    bb.filter(|bb| bb.is_finite() && *bb > 0.0)
}

fn read_summaries(rows: &mut rusqlite::Rows<'_>) -> LibraryResult<Vec<HandSummary>> {
    let mut hands = Vec::new();
    while let Some(row) = rows.next()? {
        hands.push(read_summary(row)?);
    }
    Ok(hands)
}

// Las versiones anteriores omitían el prefijo de GG. Si la repetición coincide,
// conserva su clave y sus marcas. Una clave antigua solo admite un ID nativo.
fn resolve_gg_id(db: &Connection, replay: &mut Replay) -> LibraryResult<()> {
    if !replay.id.starts_with("h16-") { return Ok(()); }
    let Some((legacy, _)) = replay.id.rsplit_once('-') else { return Ok(()) };
    if legacy == "h16" { return Ok(()); }
    let mut select = db.prepare_cached(
        "SELECT g.native_id, CASE WHEN g.native_id IS NULL THEN h.replay END
         FROM hands h LEFT JOIN gg_legacy_ids g ON g.hand_id=h.id WHERE h.id=?1"
    )?;
    let mut rows = select.query([legacy])?;
    let Some(row) = rows.next()? else { return Ok(()) };
    if let Some(native) = row.get::<_, Option<String>>(0)? {
        if native == replay.id { replay.id = legacy.to_owned(); }
        return Ok(());
    }
    let mut old: Replay = match row.get_ref(1)? {
        ValueRef::Text(json) => serde_json::from_slice(json)?,
        ValueRef::Blob(block) => decode_replay(block)?,
        _ => return Err("Formato de repetición desconocido.".into()),
    };
    old.id.clone_from(&replay.id);
    if old == *replay {
        db.prepare_cached("INSERT INTO gg_legacy_ids(hand_id,native_id) VALUES(?1,?2)")?
            .execute(params![legacy, replay.id])?;
        replay.id = legacy.to_owned();
    }
    Ok(())
}

fn store_hand(
    db: &rusqlite::Transaction<'_>,
    statement: &mut rusqlite::Statement<'_>,
    counts: &mut ImportCounts,
    mut hand: FinishedHand,
    sessions: &mut bool,
) -> LibraryResult<()> {
    resolve_gg_id(db, &mut hand.replay)?;
    let replay = &hand.replay;
    let json = serde_json::to_vec(replay)?;
    if json.len() > MAX_REPLAY_BYTES {
        return Err("La repetición de esta mano excede el tamaño admitido.".into());
    }
    let block = lz4_flex::block::compress_prepend_size(&json);
    let hero_cards = serde_json::to_string(&replay.hero_cards)?;
    let step_count = i64::try_from(replay.steps.len())?;
    let inserted = statement.execute(params![
        replay.id,
        hand.played_at,
        replay.game,
        replay.hero,
        hero_cards,
        hand.result,
        hand.river_call_lost,
        step_count,
        block,
    ])?;
    // Reimportar corrige la hora de una mano guardada con otra convención (GG sin el nombre de
    // la sesión o PokerStars sin zona, antes leídas como UTC). Solo si es la misma mano: mismo
    // id, resultado, cartas y número de pasos.
    if inserted == 0 {
        counts.retimed += db.prepare_cached(
            "UPDATE hands SET played_at = ?2 WHERE id = ?1 AND played_at <> ?2
             AND result = ?3 AND hero_cards = ?4 AND step_count = ?5",
        )?.execute(params![replay.id, hand.played_at, hand.result, hero_cards, step_count])?;
    }
    if inserted != 0 {
        hand.study.store(db, &replay.id)?;
        Spot::of(replay).store(db, &replay.id)?;
        hand.allin.store(db, &replay.id)?;
        analisis::recalculo::store_extras(db, &replay.id, &hand.extras)?;
        if let Some(entry) = &hand.tournament {
            biblioteca::store_entry(db, entry)?;
        }
    } else if matches_stored_hand(db, &hand)? {
        // Reimportar una mano ya guardada completa lo que le falte: las dimensiones de las
        // bibliotecas del primer hito, los datos complementarios de versiones anteriores y las
        // estadísticas que no se pudieron recalcular cuando cambió una definición.
        let stored = analisis::Facts::load(db, &replay.id)?;
        if let analisis::Upsert::Updated { sessions: true } = hand.study.upsert(db, &replay.id, stored.as_ref())? {
            *sessions = true;
        }
        hand.allin.store(db, &replay.id)?;
        Spot::of(replay).store(db, &replay.id)?;
        analisis::recalculo::store_extras(db, &replay.id, &hand.extras)?;
        db.prepare_cached("DELETE FROM derived_kept WHERE hand_id=?1")?.execute([&replay.id])?;
        if let Some(entry) = &hand.tournament {
            biblioteca::store_entry(db, entry)?;
        }
    }
    counts.added += inserted;
    counts.duplicates += 1 - inserted;
    Ok(())
}

// Repeated IDs must never attach unrelated metadata to the original saved replay. Solo se
// revisan las manos a las que les falta algo: reimportar una mano completa no cuesta nada.
fn matches_stored_hand(db: &Connection, hand: &FinishedHand) -> LibraryResult<bool> {
    let mut q = db.prepare_cached(
        "SELECT replay FROM hands WHERE id = ?1 AND played_at = ?2 AND result = ?3
         AND (NOT EXISTS (SELECT 1 FROM hero_study WHERE hand_id = ?1)
          OR NOT EXISTS (SELECT 1 FROM hero_allin_ev WHERE hand_id = ?1)
          OR NOT EXISTS (SELECT 1 FROM hand_extras WHERE hand_id = ?1)
          OR EXISTS (SELECT 1 FROM derived_kept WHERE hand_id = ?1))"
    )?;
    let mut rows = q.query(params![hand.replay.id, hand.played_at, hand.result])?;
    let Some(row) = rows.next()? else { return Ok(false) };
    let stored: Replay = match row.get_ref(0)? {
        ValueRef::Text(json) => serde_json::from_slice(json)?,
        ValueRef::Blob(block) => decode_replay(block)?,
        _ => return Err("Formato de repetición desconocido.".into()),
    };
    Ok(stored == hand.replay)
}

pub(crate) fn decode_replay(block: &[u8]) -> LibraryResult<Replay> {
    // LZ4 usa cuatro bytes little-endian para indicar el tamaño del JSON.
    let (header, compressed) = block
        .split_first_chunk::<4>()
        .ok_or("La repetición comprimida está incompleta.")?;
    let size = usize::try_from(u32::from_le_bytes(*header))?;
    if size == 0 || size > MAX_REPLAY_BYTES {
        return Err("La repetición comprimida excede el tamaño admitido.".into());
    }

    let mut json = vec![0; size];
    let decoded = lz4_flex::block::decompress_into(compressed, &mut json)
        .map_err(|_| "La repetición de esta mano está dañada.")?;
    if decoded != size {
        return Err("La repetición de esta mano está dañada.".into());
    }
    Ok(serde_json::from_slice(&json)?)
}

fn normalized_identity(hero: &str) -> String {
    hero.trim().to_lowercase()
}

#[cfg(unix)]
fn create_profile(directory: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    fs::DirBuilder::new().recursive(true).mode(0o700).create(directory)?;
    fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn create_profile(directory: &Path) -> std::io::Result<()> {
    fs::create_dir_all(directory)
}

#[cfg(unix)]
fn make_database_private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))
}
