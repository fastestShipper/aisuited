//! Agrupaciones aditivas para el Resumen. Los bits de cada decisión proceden del
//! mismo catálogo que los filtros. Las modificaciones y su resumen se confirman
//! en la misma transacción, también si otra versión escribe manos sin metadatos.
use rusqlite::{Connection, Transaction, TransactionBehavior};

use super::{LibraryResult, StudyFilter};

const KEYS: &str = "site,game,format,currency,tournament,opportunities,cases";
const SUMS: &[(&str, &str)] = &[
    ("n", "INTEGER"),
    ("net", "REAL"),
    ("sd_net", "REAL"),
    ("nsd_net", "REAL"),
    ("bb_net", "REAL"),
    ("sd_bb", "REAL"),
    ("nsd_bb", "REAL"),
    ("known_bb", "INTEGER"),
    ("known_sd", "INTEGER"),
    ("bets", "INTEGER"),
    ("calls", "INTEGER"),
    ("aggressive", "INTEGER"),
    ("decisions", "INTEGER"),
];

fn exists(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='trigger' AND name='study_fact_insert_v1')", [], |r| r.get(0))
}

pub(super) fn init(db: &Connection) -> LibraryResult<()> {
    if exists(db)? {
        return Ok(());
    }
    let tx = Transaction::new_unchecked(db, TransactionBehavior::Immediate)?;
    if !exists(&tx)? {
        initialize(&tx)?;
    }
    tx.commit()?;
    Ok(())
}

fn initialize(tx: &Transaction<'_>) -> LibraryResult<()> {
    let columns = SUMS
        .iter()
        .map(|(n, t)| format!("{n} {t} NOT NULL"))
        .collect::<Vec<_>>()
        .join(",");
    let names = SUMS.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    let totals = names
        .iter()
        .map(|n| format!("SUM({n})"))
        .collect::<Vec<_>>()
        .join(",");
    let updates = names
        .iter()
        .map(|n| format!("{n}={n}+excluded.{n}"))
        .collect::<Vec<_>>()
        .join(",");
    let positive = names.join(",");
    let negative = names
        .iter()
        .map(|n| format!("-{n}"))
        .collect::<Vec<_>>()
        .join(",");
    let streets = ["s.flop", "s.turn", "s.river"];
    let combined = |expr: &str| streets.map(|s| expr.replace('$', s)).join("+");
    let bets = combined("(instr($,'b')>0)+(instr($,'r')>0)");
    let calls = combined("(instr($,'c')>0)");
    let aggressive = combined("(instr($,'b')>0 OR instr($,'r')>0)");
    let decisions = combined("($!='')");
    tx.execute_batch(&format!("
        CREATE TABLE IF NOT EXISTS study_rollup_v1(
          site TEXT NOT NULL,game TEXT NOT NULL,format TEXT NOT NULL,currency TEXT NOT NULL,
          tournament TEXT NOT NULL,opportunities INTEGER NOT NULL,cases INTEGER NOT NULL,
          {columns}, PRIMARY KEY({KEYS})) WITHOUT ROWID;
        CREATE VIEW IF NOT EXISTS study_contributions_v1 AS
          SELECT h.id AS hand_id,COALESCE(s.site,'unknown') AS site,h.game,
            COALESCE(s.format,'unknown') AS format,COALESCE(s.currency,'unknown') AS currency,
            COALESCE(s.tournament,'unknown') AS tournament,COALESCE(s.opportunities,-1) AS opportunities,
            COALESCE(s.cases,0) AS cases,1 AS n,h.result AS net,
            CASE WHEN s.showdown THEN h.result ELSE 0 END AS sd_net,
            CASE WHEN NOT s.showdown THEN h.result ELSE 0 END AS nsd_net,
            COALESCE(h.result/s.big_blind,0) AS bb_net,
            CASE WHEN s.showdown THEN COALESCE(h.result/s.big_blind,0) ELSE 0 END AS sd_bb,
            CASE WHEN NOT s.showdown THEN COALESCE(h.result/s.big_blind,0) ELSE 0 END AS nsd_bb,
            (s.big_blind IS NOT NULL) AS known_bb,(s.showdown IS NOT NULL) AS known_sd,
            COALESCE({bets},0) AS bets,COALESCE({calls},0) AS calls,
            COALESCE({aggressive},0) AS aggressive,COALESCE({decisions},0) AS decisions
          FROM hands h LEFT JOIN hero_study s ON s.hand_id=h.id;
        DELETE FROM study_rollup_v1;
        INSERT INTO study_rollup_v1 SELECT {KEYS},{totals} FROM study_contributions_v1 GROUP BY {KEYS};
    "))?;
    let delta = |id: &str, sign: &str| {
        format!(
        "INSERT INTO study_rollup_v1 SELECT {KEYS},{sign} FROM study_contributions_v1 WHERE hand_id={id}
         ON CONFLICT({KEYS}) DO UPDATE SET {updates};")
    };
    let remove = |id: &str| {
        format!(
            "{} DELETE FROM study_rollup_v1 WHERE ({KEYS}) IN
         (SELECT {KEYS} FROM study_contributions_v1 WHERE hand_id={id}) AND n=0;",
            delta(id, &negative)
        )
    };
    // El registro de hands se inserta antes de hero_study. Transferir exactamente
    // una contribución provisional al recibir las decisiones del historial original.
    let known = format!("UPDATE study_rollup_v1 SET n=n-1,net=net-(SELECT result FROM hands WHERE id=NEW.hand_id)
         WHERE site='unknown' AND game=(SELECT game FROM hands WHERE id=NEW.hand_id)
         AND format='unknown' AND currency='unknown' AND tournament='unknown' AND opportunities=-1 AND cases=0;
         {}",delta("NEW.hand_id",&positive));
    for (name, event, code) in [
        (
            "study_hand_insert_v1",
            "AFTER INSERT ON hands",
            delta("NEW.id", &positive),
        ),
        (
            "study_hand_delete_v1",
            "BEFORE DELETE ON hands",
            remove("OLD.id"),
        ),
        (
            "study_hand_update_before_v1",
            "BEFORE UPDATE OF result,game ON hands",
            remove("OLD.id"),
        ),
        (
            "study_hand_update_after_v1",
            "AFTER UPDATE OF result,game ON hands",
            delta("NEW.id", &positive),
        ),
        ("study_fact_insert_v1", "AFTER INSERT ON hero_study", known),
        (
            "study_fact_delete_before_v1",
            "BEFORE DELETE ON hero_study",
            remove("OLD.hand_id"),
        ),
        (
            "study_fact_delete_after_v1",
            "AFTER DELETE ON hero_study",
            delta("OLD.hand_id", &positive),
        ),
        (
            "study_fact_update_before_v1",
            "BEFORE UPDATE ON hero_study",
            remove("OLD.hand_id"),
        ),
        (
            "study_fact_update_after_v1",
            "AFTER UPDATE ON hero_study",
            delta("NEW.hand_id", &positive),
        ),
    ] {
        tx.execute_batch(&format!(
            "CREATE TRIGGER IF NOT EXISTS {name} {event} BEGIN {code} END;"
        ))?;
    }
    Ok(())
}

/// Solo las dimensiones conservadas en el agregado pueden tomar este camino.
pub(super) fn eligible(filter: &StudyFilter, sql: &str) -> LibraryResult<bool> {
    if !matches!(
        filter.group_by.as_deref(),
        Some("game" | "site" | "format" | "currency" | "tournament")
    ) {
        return Ok(false);
    }
    let represented = StudyFilter {
        site: filter.site.clone(),
        game: filter.game.clone(),
        format: filter.format.clone(),
        currency: filter.currency.clone(),
        tournament: filter.tournament.clone(),
        ..Default::default()
    };
    Ok(represented.selection()?.sql == sql)
}

pub(super) fn counts_sql(predicate: &str) -> String {
    format!(
        "SELECT NULLIF(s.opportunities,-1),s.cases,SUM(s.n) FROM study_rollup_v1 s
        {} AND s.n>0 GROUP BY s.opportunities,s.cases",
        predicate.replace("h.game", "s.game")
    )
}

pub(super) fn groups_sql(dimensions: &str, predicate: &str) -> String {
    format!(
        "SELECT {}, SUM(s.n), SUM(net),100.0*SUM(bb_net)/NULLIF(SUM(known_bb),0),
        SUM(sd_net),SUM(nsd_net),SUM(known_bb),SUM(known_sd),'',SUM(bb_net),SUM(sd_bb),SUM(nsd_bb),
        1.0*SUM(bets)/NULLIF(SUM(calls),0),100.0*SUM(aggressive)/NULLIF(SUM(decisions),0)
        FROM study_rollup_v1 s {} AND s.n>0 GROUP BY 1,2,3,4,5,6,7,8,16
        ORDER BY 9 DESC,1,2,3,4,5,6,7,8,16 LIMIT ? OFFSET ?",
        dimensions.replace("h.game", "s.game"),
        predicate.replace("h.game", "s.game")
    )
}
