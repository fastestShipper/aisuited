//! Sesiones personales pospartida. Una pausa superior a treinta minutos separa cash;
//! un torneo conserva todas sus manos aunque se reanude otro día.
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::{Facts, Library, LibraryResult, StudyFilter};
use crate::util::UNIX_EPOCH_MICROS;

const GAP: i64 = 30 * 60 * 1_000_000;
const PREVIOUS: &str = "SELECT id,first_at,last_at,hands,result FROM study_sessions
    WHERE site=? AND game=? AND format=? AND currency=? AND tournament=? AND first_at<=?
    ORDER BY first_at DESC LIMIT 1";
const NEXT: &str = "SELECT id,first_at,last_at,hands,result FROM study_sessions
    WHERE site=? AND game=? AND format=? AND currency=? AND tournament=? AND first_at>?
    ORDER BY first_at LIMIT 1";

pub(super) fn init(db: &Connection) -> LibraryResult<()> {
    const EXISTS: &str =
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='study_sessions')";
    let exists =
        |connection: &Connection| connection.query_row(EXISTS, [], |row| row.get::<_, bool>(0));
    if exists(db)? {
        return Ok(());
    }
    // Otra instancia puede haber terminado la migración mientras esperábamos.
    let tx = rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
    if exists(&tx)? {
        tx.commit()?;
        return Ok(());
    }
    tx.execute_batch(
        "CREATE TABLE study_sessions(
        id INTEGER PRIMARY KEY, site TEXT NOT NULL, game TEXT NOT NULL, format TEXT NOT NULL,
        currency TEXT NOT NULL, tournament TEXT NOT NULL, first_at INTEGER NOT NULL,
        last_at INTEGER NOT NULL, hands INTEGER NOT NULL, result REAL NOT NULL,
        UNIQUE(site,game,format,currency,tournament,first_at));
        CREATE INDEX study_sessions_recent ON study_sessions(last_at DESC,id DESC);",
    )?;
    build(&tx)?;
    tx.commit()?;
    Ok(())
}

/// Vuelve a calcular todas las sesiones desde las manos: hace falta cuando cambia la hora de
/// manos ya guardadas (ver `Library::from_connection` y la reimportación) o cuando un
/// recálculo cambia la sala, el formato, la moneda o el torneo de alguna mano.
pub(crate) fn rebuild(db: &Connection) -> LibraryResult<()> {
    db.execute("DELETE FROM study_sessions", [])?;
    build(db)
}

fn build(db: &Connection) -> LibraryResult<()> {
    db.execute("WITH source AS (
          SELECT s.site, CASE WHEN s.format='tournament' THEN '' ELSE h.game END game,
            s.format,s.currency,s.tournament,h.played_at,h.id,h.result
          FROM hero_study s JOIN hands h ON h.id=s.hand_id
          WHERE s.format='cash' OR (s.format='tournament' AND s.tournament!='')
        ), previous AS (
          SELECT *,LAG(played_at) OVER
            (PARTITION BY site,game,format,currency,tournament ORDER BY played_at,id) prior FROM source
        ), numbered AS (
          SELECT *,SUM(CASE WHEN format='cash' AND played_at-prior>?1 THEN 1 ELSE 0 END) OVER
           (PARTITION BY site,game,format,currency,tournament ORDER BY played_at,id ROWS UNBOUNDED PRECEDING) part
          FROM previous
        ) INSERT INTO study_sessions(site,game,format,currency,tournament,first_at,last_at,hands,result)
           SELECT site,game,format,currency,tournament,MIN(played_at),MAX(played_at),COUNT(*),SUM(result)
           FROM numbered GROUP BY site,game,format,currency,tournament,part", [GAP])?;
    Ok(())
}

struct Range {
    id: i64,
    first: i64,
    last: i64,
    hands: i64,
    result: f64,
}
fn read_range(row: &rusqlite::Row<'_>) -> rusqlite::Result<Range> {
    Ok(Range {
        id: row.get(0)?,
        first: row.get(1)?,
        last: row.get(2)?,
        hands: row.get(3)?,
        result: row.get(4)?,
    })
}

pub(super) fn insert(db: &Connection, facts: &Facts, hand_id: &str) -> LibraryResult<()> {
    if facts.format == "tournament" && facts.tournament.is_empty() {
        // Las fichas de torneos sin identificador nunca se suman entre eventos.
        return Ok(());
    }
    let (game, time, result): (String, i64, f64) = db
        .prepare_cached("SELECT game,played_at,result FROM hands WHERE id=?")?
        .query_row([hand_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let tour = facts.format == "tournament";
    let group_game = if tour { "" } else { &game };
    let nearest = |sql| -> rusqlite::Result<Option<Range>> {
        db.prepare_cached(sql)?
            .query_row(
                params![
                    facts.site,
                    group_game,
                    facts.format,
                    facts.currency,
                    facts.tournament,
                    time
                ],
                read_range,
            )
            .optional()
    };
    let previous = nearest(PREVIOUS)?.filter(|r| tour || time.saturating_sub(r.last) <= GAP);
    let next = if previous.as_ref().is_some_and(|r| time <= r.last || tour) {
        None
    } else {
        nearest(NEXT)?.filter(|r| tour || r.first.saturating_sub(time) <= GAP)
    };
    let range = match (previous, next) {
        (None, None) => {
            db.prepare_cached(
                "INSERT INTO study_sessions(site,game,format,currency,tournament,
                first_at,last_at,hands,result) VALUES(?,?,?,?,?,?,?,1,?)",
            )?
            .execute(params![
                facts.site,
                group_game,
                facts.format,
                facts.currency,
                facts.tournament,
                time,
                time,
                result
            ])?;
            return Ok(());
        }
        (Some(one), None) | (None, Some(one)) => one,
        (Some(mut older), Some(newer)) => {
            // Un archivo tardío puede unir dos intervalos previamente disjuntos.
            db.prepare_cached("DELETE FROM study_sessions WHERE id=?")?
                .execute([newer.id])?;
            older.last = newer.last;
            older.hands += newer.hands;
            older.result += newer.result;
            older
        }
    };
    db.prepare_cached(
        "UPDATE study_sessions SET first_at=?,last_at=?,hands=?,result=? WHERE id=?",
    )?
    .execute(params![
        range.first.min(time),
        range.last.max(time),
        range.hands + 1,
        range.result + result,
        range.id
    ])?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySession {
    pub site: String,
    pub game: String,
    pub format: String,
    pub currency: String,
    pub tournament: String,
    /// Límites en segundos Unix; `to` es exclusivo, como StudyFilter.
    pub from: i64,
    pub to: i64,
    pub hands: u64,
    pub result: Option<f64>,
    /// el resultado en bb: cada mano con la ciega grande de su nivel, como el bb/100
    pub result_bb: Option<f64>,
    /// manos sin ciega grande conocida, que no cuentan en `result_bb`
    pub hands_without_bb: u64,
    pub filter: StudyFilter,
}

impl Library {
    pub fn study_sessions(
        &self,
        offset: Option<u32>,
        limit: Option<u32>,
    ) -> LibraryResult<Vec<StudySession>> {
        let mut statement = self.connection.prepare_cached(
            "SELECT site,game,format,currency,tournament,first_at,last_at,hands,result FROM study_sessions
             ORDER BY last_at DESC,id DESC LIMIT ?1 OFFSET ?2")?;
        let mut rows = statement.query(params![
            limit.unwrap_or(12).clamp(1, 100),
            offset.unwrap_or(0)
        ])?;
        // Las manos de una sesión son las de su clave entre su primera y su última mano: las
        // sesiones de una misma clave no se solapan.
        let mut in_bb = self.connection.prepare_cached(
            "SELECT SUM(h.result/s.big_blind), COUNT(*)-COUNT(s.big_blind)
             FROM hands h JOIN hero_study s ON s.hand_id=h.id
             WHERE h.played_at BETWEEN ?1 AND ?2 AND s.site=?3 AND s.format=?4 AND s.currency=?5
               AND s.tournament=?6 AND (?7='' OR h.game=?7)")?;
        let mut output = Vec::new();
        while let Some(row) = rows.next()? {
            let site: String = row.get(0)?;
            let game: String = row.get(1)?;
            let format: String = row.get(2)?;
            let currency: String = row.get(3)?;
            let tournament: String = row.get(4)?;
            let (first, last): (i64, i64) = (row.get(5)?, row.get(6)?);
            let (result_bb, without_bb): (Option<f64>, i64) = in_bb.query_row(
                params![first, last, site, format, currency, tournament, game],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let from = (first - UNIX_EPOCH_MICROS).div_euclid(1_000_000);
            let to = (last - UNIX_EPOCH_MICROS).div_euclid(1_000_000) + 1;
            let hands = u64::try_from(row.get::<_, i64>(7)?)?;
            let result = if currency == "unknown" {
                None
            } else {
                Some(row.get(8)?)
            };
            let filter = StudyFilter {
                site: Some(site.clone()),
                game: (!game.is_empty()).then(|| game.clone()),
                format: Some(format.clone()),
                currency: Some(currency.clone()),
                tournament: Some(tournament.clone()),
                from: Some(from),
                to: Some(to),
                ..StudyFilter::default()
            };
            output.push(StudySession {
                site,
                game,
                format,
                currency,
                tournament,
                from,
                to,
                hands,
                result,
                result_bb: result_bb.filter(|bb| bb.is_finite()).map(crate::util::round10),
                hands_without_bb: u64::try_from(without_bb).unwrap_or(0),
                filter,
            });
        }
        Ok(output)
    }
}
