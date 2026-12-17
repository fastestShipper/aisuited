//! Índice local de decisiones personales. Las máscaras corresponden al orden estable de
//! catalogo.json. Sólo se añaden identificadores al final; cambiar el orden exige migración.
#[path = "sesiones.rs"]
pub mod sesiones;
#[path = "curva.rs"]
pub mod curva;

#[path = "analisis/equidad.rs"]
pub(crate) mod equidad;
#[path = "analisis/rendimiento.rs"]
mod rendimiento;
#[path = "analisis/recalculo.rs"]
pub mod recalculo;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use rusqlite::{Connection, params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use super::{DEFAULT_PAGE_SIZE, HandSummary, Library, LibraryResult, MAX_PAGE_SIZE};
use crate::modelo::{CALL, CHECK, FOLD, Hand, Player, RAISE, site_slug};
use crate::lectores::hora::utc_del_sistema;
use crate::util::{MICROS_PER_DAY, UNIX_EPOCH_MICROS, days0001_from_civil, round10};

// Funciones puras y evaluador del motor aiSuited 92f9736 (escritorio/LICENSE-MOTOR).
#[allow(dead_code)]
#[path = "analisis/builtins.rs"]
mod builtins;
#[allow(dead_code)]
#[path = "analisis/cartas.rs"]
pub(crate) mod cartas;
#[allow(dead_code)]
#[path = "analisis/context.rs"]
mod context;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Definition {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    group: &'static str,
    minimum_sample: u32,
    function: &'static str,
    positions: Option<&'static str>,
}

enum Rule {
    Builtin(builtins::BuiltinFn),
    CheckRaiseFlop,
    BbCallBtnSteal,
}

struct Metric {
    definition: Definition,
    rule: Rule,
}

fn catalog() -> &'static [Metric] {
    static CATALOG: OnceLock<Vec<Metric>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let definitions: Vec<Definition> =
            serde_json::from_str(include_str!("analisis/catalogo.json"))
                .expect("catálogo incluido");
        assert!(definitions.len() < i64::BITS as usize);
        definitions
            .into_iter()
            .map(|definition| {
                let rule = match definition.function {
                    "sbDefend" => Rule::Builtin(builtins::BuiltinFn::VsSteal {
                        pos: context::pos_bit_of("SB"),
                        acts: (1 << CALL) | (1 << RAISE),
                    }),
                    "bbCallBtnSteal" => Rule::BbCallBtnSteal,
                    "checkRaiseFlop" => Rule::CheckRaiseFlop,
                    name => Rule::Builtin(builtins::funcion(name).expect("función del catálogo")),
                };
                Metric { definition, rule }
            })
            .collect()
    })
}

fn frequency(metric: &Metric, ctx: &context::HandCtx, hero: usize, button: bool) -> (bool, bool) {
    let pos = ctx.players[hero].pos();
    let in_position = match metric.definition.positions {
        None => true,
        Some("BTN") => button,
        Some("TEMPRANAS") => matches!(pos, "EP" | "MP1"),
        Some("ROBO") => matches!(pos, "BTN" | "SB"),
        Some(required) => pos == required,
    };
    if !in_position {
        return (false, false);
    }
    match &metric.rule {
        Rule::Builtin(function) => function.eval(ctx, hero),
        Rule::CheckRaiseFlop => {
            let mut checked = false;
            for event in ctx
                .street_events(1)
                .iter()
                .filter(|e| usize::from(e.p) == hero)
            {
                if checked && event.to_call > context::EPS && event.can_raise {
                    return (true, event.kind == RAISE);
                }
                checked |= event.kind == CHECK;
            }
            (false, false)
        }
        Rule::BbCallBtnSteal => {
            if pos != "BB" {
                return (false, false);
            }
            let pre = ctx.street_events(0);
            let Some(open) = pre.iter().position(|e| e.kind == RAISE) else {
                return (false, false);
            };
            let first = &pre[open];
            let opener = &ctx.players[usize::from(first.p)];
            let heads_up = ctx.players.iter().filter(|p| !p.sitting_out).count() == 2;
            if first.level != 1
                || first.calls != 0
                || !(opener.pos() == "BTN" || heads_up && opener.pos() == "SB")
            {
                return (false, false);
            }
            for event in &pre[open + 1..] {
                if usize::from(event.p) == hero {
                    return (
                        event.to_call > context::EPS,
                        event.to_call > context::EPS && event.kind == CALL,
                    );
                }
                if event.kind != FOLD {
                    break;
                }
            }
            (false, false)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Facts {
    site: String,
    position: String,
    stake: String,
    format: &'static str,
    currency: String,
    tournament: String,
    pub(crate) table_size: usize,
    big_blind: Option<f64>,
    opportunities: i64,
    cases: i64,
    streets: [String; 4],
    showdown: Option<bool>,
    starting_hand: String,
}

impl Facts {
    pub(crate) fn from_hand(hand: &Hand, hero: &Player) -> Self {
        let ctx = context::HandCtx::new(hand, &|_| false);
        let index = ctx.players.iter().position(|p| p.is_hero);
        let table_size = hand.players.iter().filter(|p| !p.sitting_out).count();
        let mut opportunities = 0;
        let mut cases = 0;
        if let Some(i) = index.filter(|_| !ctx.skipped) {
            for (bit, metric) in catalog().iter().enumerate() {
                // La evaluación de la mejor mano expuesta del motor donante solo cubre Hold'em.
                if hand.game != "Holdem" && matches!(metric.definition.function, "wwsf" | "wsd") {
                    continue;
                }
                let (opp, hit) = frequency(metric, &ctx, i, hero.seat == hand.button_seat);
                if opp {
                    opportunities |= 1 << bit;
                    if hit {
                        cases |= 1 << bit;
                    }
                }
            }
        }
        let mut streets = [const { String::new() }; 4];
        for action in hand
            .actions
            .iter()
            .filter(|a| a.seat == hero.seat && !a.is_post())
        {
            let code = match action.kind {
                CALL => 'c',
                RAISE => 'r',
                FOLD => 'f',
                CHECK => 'x',
                crate::modelo::BET => 'b',
                _ => continue,
            };
            streets[usize::from(action.street)].push(code);
        }
        let tournament = hand.tournament.as_ref();
        let stake = if hand.is_tournament {
            tournament
                .filter(|t| t.buyin_total > 0.0 && !t.currency.is_empty())
                .map(|t| format!("{} {}", t.buyin_total, t.currency))
        } else if hand.bb > 0.0 {
            Some(format!("{}/{}", hand.sb, hand.bb))
        } else {
            None
        };
        let position = index
            .map(|i| ctx.players[i].pos())
            .filter(|s| !s.is_empty());
        Self {
            site: site_slug(hand.site_id).to_owned(),
            position: position.unwrap_or("unknown").to_owned(),
            stake: stake.unwrap_or_else(|| "unknown".into()),
            format: if hand.is_tournament {
                "tournament"
            } else {
                "cash"
            },
            currency: if hand.is_tournament {
                "chips".into()
            } else if hand.currency.trim().is_empty() {
                "unknown".into()
            } else {
                hand.currency.clone()
            },
            tournament: tournament
                .filter(|t| t.id > 0)
                .map(|t| t.id.to_string())
                .unwrap_or_default(),
            table_size,
            opportunities,
            cases,
            streets,
            big_blind: (hand.bb > 0.0 && hand.bb.is_finite()).then_some(hand.bb),
            showdown: index.map(|i| ctx.players[i].went_sd),
            starting_hand: hero
                .hole_cards
                .as_ref()
                .and_then(|cards| cartas::parse_cards(cards))
                .map(|cards| cartas::clase(&cards))
                .unwrap_or_default(),
        }
    }

    pub(crate) fn store(&self, db: &Connection, id: &str) -> LibraryResult<()> {
        let added = db.prepare_cached(
            "INSERT INTO hero_study(hand_id,site,position,stake,format,currency,tournament,table_size,
             big_blind,opportunities,cases,preflop,flop,turn,river,showdown,starting_hand)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(hand_id) DO NOTHING"
        )?.execute(params![id,self.site,self.position,self.stake,self.format,self.currency,self.tournament,
            self.table_size as i64,self.big_blind,self.opportunities,self.cases,self.streets[0],
            self.streets[1],self.streets[2],self.streets[3],self.showdown,self.starting_hand])?;
        if added != 0 {
            sesiones::insert(db, self, id)?;
        }
        Ok(())
    }

    /// La fila guardada de una mano, si la tiene.
    pub(crate) fn load(db: &Connection, id: &str) -> LibraryResult<Option<Self>> {
        let mut q = db.prepare_cached(&format!("SELECT {FACT_COLUMNS} FROM hero_study WHERE hand_id=?"))?;
        let mut rows = q.query([id])?;
        Ok(match rows.next()? {
            Some(row) => Some(Self::from_row(row, 0)?),
            None => None,
        })
    }

    /// Lee las columnas `FACT_COLUMNS` a partir de la columna `first`.
    pub(crate) fn from_row(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<Self> {
        let format: String = row.get(first + 3)?;
        let table_size: i64 = row.get(first + 6)?;
        Ok(Self {
            site: row.get(first)?,
            position: row.get(first + 1)?,
            stake: row.get(first + 2)?,
            // Un formato fuera de los dos conocidos nunca coincide con uno calculado.
            format: match format.as_str() {
                "tournament" => "tournament",
                "cash" => "cash",
                _ => "",
            },
            currency: row.get(first + 4)?,
            tournament: row.get(first + 5)?,
            table_size: usize::try_from(table_size).unwrap_or(usize::MAX),
            big_blind: row.get(first + 7)?,
            opportunities: row.get(first + 8)?,
            cases: row.get(first + 9)?,
            streets: [row.get(first + 10)?, row.get(first + 11)?, row.get(first + 12)?, row.get(first + 13)?],
            showdown: row.get(first + 14)?,
            starting_hand: row.get(first + 15)?,
        })
    }

    /// Escribe la fila si falta o si cambió. Las sesiones se agrupan por sala, formato, moneda y
    /// torneo: si cambia alguno, hay que rehacerlas (`sesiones::rebuild`).
    pub(crate) fn upsert(&self, db: &Connection, id: &str, stored: Option<&Self>) -> LibraryResult<Upsert> {
        let Some(old) = stored else {
            self.store(db, id)?;
            return Ok(Upsert::Inserted);
        };
        if old == self {
            return Ok(Upsert::Same);
        }
        db.prepare_cached(
            "UPDATE hero_study SET site=?2,position=?3,stake=?4,format=?5,currency=?6,tournament=?7,
             table_size=?8,big_blind=?9,opportunities=?10,cases=?11,preflop=?12,flop=?13,turn=?14,
             river=?15,showdown=?16,starting_hand=?17 WHERE hand_id=?1",
        )?
        .execute(params![id,self.site,self.position,self.stake,self.format,self.currency,self.tournament,
            self.table_size as i64,self.big_blind,self.opportunities,self.cases,self.streets[0],
            self.streets[1],self.streets[2],self.streets[3],self.showdown,self.starting_hand])?;
        let sessions = old.site != self.site
            || old.format != self.format
            || old.currency != self.currency
            || old.tournament != self.tournament;
        Ok(Upsert::Updated { sessions })
    }

    /// Lo que no depende de las definiciones y permite reconstruir una mano antigua.
    pub(crate) fn legacy(&self) -> crate::reconstruir::LegacyFacts {
        crate::reconstruir::LegacyFacts {
            format: self.format.to_owned(),
            currency: self.currency.clone(),
            tournament: self.tournament.clone(),
            stake: self.stake.clone(),
            big_blind: self.big_blind,
            table_size: self.table_size,
        }
    }

    /// ¿Coinciden en todo lo que no cambió entre dos versiones de las definiciones? `changed`
    /// son los bits de las estadísticas que sí cambiaron.
    pub(crate) fn same_except(&self, other: &Self, changed: i64) -> bool {
        let keep = !changed;
        self.site == other.site
            && self.position == other.position
            && self.stake == other.stake
            && self.format == other.format
            && self.currency == other.currency
            && self.tournament == other.tournament
            && self.table_size == other.table_size
            && self.big_blind == other.big_blind
            && self.streets == other.streets
            && self.showdown == other.showdown
            && self.starting_hand == other.starting_hand
            && self.opportunities & keep == other.opportunities & keep
            && self.cases & keep == other.cases & keep
    }
}

/// Columnas de `hero_study` en el orden de `Facts::from_row`.
pub(crate) const FACT_COLUMNS: &str = "site,position,stake,format,currency,tournament,table_size,big_blind,opportunities,cases,preflop,flop,turn,river,showdown,starting_hand";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Upsert {
    Inserted,
    Updated { sessions: bool },
    Same,
}

pub(crate) fn init(db: &Connection) -> LibraryResult<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS hero_study (
        hand_id TEXT PRIMARY KEY REFERENCES hands(id) ON DELETE CASCADE,
        site TEXT NOT NULL, position TEXT NOT NULL, stake TEXT NOT NULL, format TEXT NOT NULL,
        currency TEXT NOT NULL, tournament TEXT NOT NULL, table_size INTEGER NOT NULL,
        big_blind REAL, opportunities INTEGER NOT NULL, cases INTEGER NOT NULL,
        preflop TEXT NOT NULL, flop TEXT NOT NULL, turn TEXT NOT NULL, river TEXT NOT NULL, showdown INTEGER, starting_hand TEXT NOT NULL
    ) WITHOUT ROWID;
    CREATE INDEX IF NOT EXISTS hands_study_sample ON hands(game,id,played_at,river_call_lost,result);")?;
    equidad::init(db)?;
    sesiones::init(db)?;
    rendimiento::init(db)?;
    recalculo::init(db)
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct StudyFilter {
    pub hand_ids: Option<Vec<String>>,
    pub game: Option<String>,
    pub site: Option<String>,
    pub position: Option<String>,
    pub stake: Option<String>,
    pub format: Option<String>,
    pub currency: Option<String>,
    pub tournament: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack_bb: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pot_min_bb: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub three_bet_pot: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub named_pko: Option<bool>,
    pub table_size: Option<u32>,
    pub period: Option<String>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub stat: Option<String>,
    pub sample: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wager: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Vec<String>>,
    pub street_actions: BTreeMap<String, String>,
    pub river_call_lost: bool,
    pub outcome: Option<String>,
    pub starting_hand: Option<String>,
    pub all: Vec<StudyFilter>,
    pub any: Vec<StudyFilter>,
    pub exclude: Vec<StudyFilter>,
    pub group_by: Option<String>,
    pub group_offset: Option<u32>,
    pub group_limit: Option<u32>,
}

struct Selection {
    sql: String,
    values: Vec<Value>,
}

impl StudyFilter {
    fn selection(&self) -> LibraryResult<Selection> {
        let predicate = self.predicate(0, &mut 32)?;
        Ok(Selection {
            sql: format!(" WHERE {}", predicate.sql),
            values: predicate.values,
        })
    }

    fn predicate(&self, depth: usize, budget: &mut usize) -> LibraryResult<Selection> {
        if depth > 4 || *budget == 0 {
            return Err(
                "La regla excede el límite de 32 condiciones o cuatro grupos anidados.".into(),
            );
        }
        *budget -= 1;
        let mut parts = Vec::new();
        let mut values = Vec::new();
        for (column, value) in [
            ("h.game", &self.game),
            ("s.site", &self.site),
            ("s.position", &self.position),
            ("s.stake", &self.stake),
            ("s.format", &self.format),
            ("s.currency", &self.currency),
            ("s.tournament", &self.tournament),
            ("s.starting_hand", &self.starting_hand),
        ] {
            if let Some(value) = value {
                if value.len() > 128 {
                    return Err("Valor de filtro demasiado largo.".into());
                }
                parts.push(format!("COALESCE({column},'unknown') = ?"));
                values.push(Value::Text(value.clone()));
            }
        }
        if let Some(ids) = &self.hand_ids {
            if ids.len() > 2000 || ids.iter().any(|id| id.is_empty() || id.len() > 128) {
                return Err("La selección admite hasta 2.000 manos.".into());
            }
            parts.push("h.id IN (SELECT value FROM json_each(?))".into());
            values.push(Value::Text(serde_json::to_string(ids)?));
        }
        if let Some(period) = &self.period {
            let bytes = period.as_bytes();
            if bytes.len() != 7
                || bytes[4] != b'-'
                || !bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit)
            {
                return Err("Periodo mensual inválido.".into());
            }
            let month = period[5..].parse::<u32>()?;
            if !(1..=12).contains(&month) {
                return Err("Mes inválido.".into());
            }
            // El mes de la hora de este equipo, como un tramo de instantes: usa el índice
            // cronológico y coincide con los meses de `groupBy: "period"`.
            let year = period[..4].parse::<i64>()?;
            let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
            let start = |y: i64, m: u32| utc_del_sistema(days0001_from_civil(y, m, 1) * MICROS_PER_DAY);
            parts.push("h.played_at >= ? AND h.played_at < ?".into());
            values.push(Value::Integer(start(year, month)));
            values.push(Value::Integer(start(next_year, next_month)));
        }
        if let Some(size) = self.table_size {
            parts.push("COALESCE(s.table_size,0) = ?".into());
            values.push(Value::Integer(i64::from(size)));
        }
        if matches!((self.from,self.to),(Some(from),Some(to)) if from >= to) {
            return Err("El final del periodo debe ser posterior al inicio.".into());
        }
        for (op, stamp) in [(">=", self.from), ("<", self.to)] {
            if let Some(stamp) = stamp {
                let micros = stamp
                    .checked_mul(1_000_000)
                    .and_then(|v| v.checked_add(UNIX_EPOCH_MICROS))
                    .ok_or("Fecha fuera de rango.")?;
                parts.push(format!("h.played_at {op} ?"));
                values.push(Value::Integer(micros));
            }
        }
        if let Some(id) = &self.stat {
            let bit = catalog()
                .iter()
                .position(|m| m.definition.id == id)
                .ok_or("Estadística desconocida.")?;
            let column = match self.sample.as_deref().unwrap_or("cases") {
                "cases" => "s.cases",
                "opportunities" => "s.opportunities",
                _ => return Err("Muestra desconocida.".into()),
            };
            parts.push(format!("({column} & ?) != 0"));
            values.push(Value::Integer(1 << bit));
        } else if self.sample.is_some() {
            return Err("Elige una estadística para consultar la muestra.".into());
        }
        if let Some(details) = &self.details {
            if !(1..=10).contains(&details.len()) || !details.iter().all(|d| crate::detalles::valid(d)) {
                return Err("Condiciones no admitidas.".into());
            }
            let title = if details.iter().any(|k| k=="spin") {
                "(SELECT name FROM tournaments t WHERE t.site=aisuited_sala(s.site) AND t.id=s.tournament)"
            } else { "NULL" };
            parts.push(format!("aisuited_details((SELECT r.replay FROM hands r WHERE r.rowid=h.rowid),
                s.big_blind,(SELECT data FROM hand_extras x WHERE x.hand_id=h.id),{title},?)"));
            values.push(Value::Text(serde_json::to_string(details)?));
        }
        if let Some(wager) = &self.wager {
            crate::apuestas::Wager::parse(wager).ok_or("Apuesta desconocida.")?;
            parts.push("aisuited_wager((SELECT r.replay FROM hands r WHERE r.rowid=h.rowid),s.big_blind,?)".into());
            values.push(Value::Text(wager.clone()));
        }
        for (street, actions) in &self.street_actions {
            if !matches!(street.as_str(), "preflop" | "flop" | "turn" | "river") {
                return Err("Calle desconocida.".into());
            }
            if actions.is_empty()
                || actions.len() > 32
                || !actions.bytes().all(|c| b"xcrbf".contains(&c))
            {
                return Err("Secuencia de acciones inválida.".into());
            }
            parts.push(format!("instr(s.{street}, ?) > 0"));
            values.push(Value::Text(actions.clone()));
        }
        if self.river_call_lost {
            parts.push("h.river_call_lost = 1".into());
        }
        if let Some(outcome) = self.outcome.as_deref() {
            parts.push(
                match outcome {
                    "won" => "h.result > 0",
                    "lost" => "h.result < 0",
                    "even" => "h.result = 0",
                    _ => return Err("Resultado desconocido.".into()),
                }
                .to_owned(),
            );
        }
        for (rules, join, negate) in [
            (&self.all, " AND ", false),
            (&self.any, " OR ", false),
            (&self.exclude, " OR ", true),
        ] {
            if rules.is_empty() {
                continue;
            }
            let mut children = Vec::new();
            for rule in rules {
                let child = rule.predicate(depth + 1, budget)?;
                children.push(format!("({})", child.sql));
                values.extend(child.values);
            }
            // Una mano antigua sin datos de estudio da NULL: excluir X no debe descartarla
            // (con NOT NULL desaparecía y «excluir X» no era «todas menos X»).
            parts.push(if negate {
                format!("NOT COALESCE(({}), 0)", children.join(join))
            } else {
                format!("({})", children.join(join))
            });
        }
        // Una recompensa también puede ser de un KO fijo o misterioso. Solo cuenta
        // torneos que se identifican explícitamente como progresivos en el nombre.
        if let Some(named) = self.named_pko {
            if !named {
                return Err("Solo se admite buscar PKO identificados.".into());
            }
            parts.push("s.format='tournament' AND EXISTS (
                SELECT 1 FROM tournaments t
                WHERE t.site=aisuited_sala(s.site) AND t.id=s.tournament
                AND aisuited_pko(t.name))".into());
        }
        if self.stack_bb.is_some() || self.pot_min_bb.is_some() || self.three_bet_pot.is_some() {
            let [lo, hi] = self.stack_bb.unwrap_or([0, 0]);
            let pot = self.pot_min_bb.unwrap_or(0);
            if self.stack_bb.is_some() && (lo > hi || hi == 0 || hi > 100000)
                || self.pot_min_bb.is_some() && !(1..=100000).contains(&pot) {
                return Err("Intervalo en bb inválido.".into());
            }
            let three_bet = self.three_bet_pot.map_or(Value::Null, |x| Value::Integer(i64::from(x)));
            parts.push(spot_condition(self, &mut values));
            values.extend([lo.into(), hi.into(), pot.into(), three_bet]);
        }
        let sql = if parts.is_empty() {
            "1".to_owned()
        } else {
            parts.join(" AND ")
        };
        Ok(Selection { sql, values })
    }
}

/// La condición de pila, bote mínimo y bote 3bet: la de `crate::library::Spot::matches` sobre
/// la fila de `hand_spot`, sin descomprimir la repetición. Una mano sin fila (importada por una
/// versión anterior y aún sin recalcular) usa `aisuited_spot` con los cuatro valores que el
/// llamador añade después. Dentro de la subconsulta, NULL pasa a 0; en `predicate` ambos
/// excluyen igual (`exclude` usa `NOT COALESCE(…, 0)`).
fn spot_condition(filter: &StudyFilter, values: &mut Vec<Value>) -> String {
    // La ciega grande válida: positiva y finita (9e999 es infinito en SQLite).
    const BB: &str = "s.big_blind>0 AND s.big_blind<9e999";
    let mut conditions = Vec::new();
    if let Some([lo, hi]) = filter.stack_bb {
        conditions.push(format!(
            "{BB} AND p.hero_stack/s.big_blind+1e-8>=? AND p.hero_stack/s.big_blind<=?+1e-8"
        ));
        values.extend([lo.into(), hi.into()]);
    }
    if let Some(pot) = filter.pot_min_bb {
        conditions.push(format!("{BB} AND p.pot/s.big_blind+1e-8>=?"));
        values.push(pot.into());
    }
    if let Some(required) = filter.three_bet_pot {
        conditions.push("(p.preflop_raises=2)=?".into());
        values.push(Value::Integer(i64::from(required)));
    }
    format!(
        "COALESCE((SELECT COALESCE({},0) FROM hand_spot p WHERE p.hand_id=h.id),
         aisuited_spot((SELECT r.replay FROM hands r WHERE r.rowid=h.rowid),s.big_blind,?,?,?,?))",
        conditions.join(" AND ")
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatResult {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub group: &'static str,
    pub minimum_sample: u32,
    pub cases: u64,
    pub opportunities: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyGroup {
    pub site: String,
    pub game: String,
    pub position: String,
    pub stake: String,
    pub format: String,
    pub currency: String,
    pub tournament: String,
    pub table_size: u32,
    pub hands: u64,
    pub result: Option<f64>,
    pub bb100: Option<f64>,
    pub showdown_result: Option<f64>,
    pub non_showdown_result: Option<f64>,
    pub period: String,
    pub net_bb: Option<f64>,
    pub showdown_bb: Option<f64>,
    pub non_showdown_bb: Option<f64>,
    pub aggression_factor: Option<f64>,
    pub aggression_frequency: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyReport {
    pub hands: u64,
    pub legacy_hands: u64,
    pub stats: Vec<StatResult>,
    pub groups: Vec<StudyGroup>,
    pub has_more_groups: bool,
}

/// Las estadísticas oficiales con su definición, sin consultar ninguna biblioteca.
pub fn stat_catalog() -> Vec<StatResult> {
    catalog()
        .iter()
        .map(|m| StatResult {
            id: m.definition.id,
            label: m.definition.label,
            description: m.definition.description,
            group: m.definition.group,
            minimum_sample: m.definition.minimum_sample,
            cases: 0,
            opportunities: 0,
        })
        .collect()
}

// El mes en la hora de este equipo: `aisuited_hora_local` (registrada en cada conexión, ver
// `Library::from_connection`) pasa el instante a la hora de la pared con el desfase de ese
// instante, y strftime solo le da formato.
const PERIOD: &str = "strftime('%Y-%m',(aisuited_hora_local(h.played_at) - 62135596800000000)/1000000.0,'unixepoch')";
const JOIN: &str = " FROM hands h LEFT JOIN hero_study s ON s.hand_id = h.id";

impl Library {
    pub fn study_count(&self, filter: &StudyFilter) -> LibraryResult<u64> {
        let sel = filter.selection()?;
        let sql = format!("SELECT COUNT(*) {JOIN} {}", sel.sql);
        Ok(u64::try_from(
            self.connection
                .prepare_cached(&sql)?
                .query_row(params_from_iter(sel.values), |r| r.get::<_, i64>(0))?,
        )?)
    }

    pub fn study_report(&self, filter: &StudyFilter) -> LibraryResult<StudyReport> {
        let sel = filter.selection()?;
        let mut stats: Vec<_> = catalog()
            .iter()
            .map(|m| StatResult {
                id: m.definition.id,
                label: m.definition.label,
                description: m.definition.description,
                group: m.definition.group,
                minimum_sample: m.definition.minimum_sample,
                cases: 0,
                opportunities: 0,
            })
            .collect();
        let mut hands = 0;
        let mut legacy_hands = 0;
        // Las manos con idénticas decisiones se suman antes de materializar los contadores.
        let aggregate = rendimiento::eligible(filter, &sel.sql)?;
        let sql = if aggregate {
            rendimiento::counts_sql(&sel.sql)
        } else {
            format!(
                "SELECT s.opportunities,s.cases,COUNT(*) {JOIN} {} GROUP BY 1,2",
                sel.sql
            )
        };
        let mut stmt = self.connection.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(&sel.values))?;
        while let Some(row) = rows.next()? {
            let opportunities: Option<i64> = row.get(0)?;
            let count = u64::try_from(row.get::<_, i64>(2)?)?;
            hands += count;
            let Some(opp) = opportunities else {
                legacy_hands += count;
                continue;
            };
            let hit: i64 = row.get(1)?;
            for (index, stat) in stats.iter_mut().enumerate() {
                let mask = 1_i64 << index;
                if opp & mask != 0 {
                    stat.opportunities += count;
                }
                if hit & mask != 0 {
                    stat.cases += count;
                }
            }
        }
        let group_by = filter.group_by.as_deref();
        let columns = [
            ("site", "COALESCE(s.site,'unknown')"),
            ("game", "h.game"),
            ("position", "COALESCE(s.position,'unknown')"),
            ("stake", "COALESCE(s.stake,'unknown')"),
            ("format", "COALESCE(s.format,'unknown')"),
            ("currency", "COALESCE(s.currency,'unknown')"),
            ("tournament", "COALESCE(s.tournament,'unknown')"),
            ("tableSize", "COALESCE(s.table_size,0)"),
        ];
        if group_by
            .is_some_and(|name| name != "period" && !columns.iter().any(|(key, _)| *key == name))
        {
            return Err("Agrupación desconocida.".into());
        }
        let dimensions = columns
            .map(|(key, expr)| {
                if group_by.is_none()
                    || group_by == Some(key)
                    || matches!(key, "format" | "currency" | "tournament")
                {
                    expr
                } else if key == "site" {
                    "CASE WHEN s.format = 'tournament' THEN s.site ELSE '' END"
                } else if key == "tableSize" {
                    "CAST(0 AS INTEGER)"
                } else {
                    "''"
                }
            })
            .join(",");
        let mut groups = Vec::new();
        let limit = filter.group_limit.unwrap_or(250).clamp(1, 1000);
        let period = if group_by == Some("period") {
            PERIOD
        } else {
            "''"
        };
        // El catálogo expresa AF por mano y calle: una mano con bet y raise aporta
        // dos al numerador; en AFq esa misma calle cuenta una vez.
        let streets = ["s.flop", "s.turn", "s.river"];
        let aggression = streets
            .map(|s| format!("(instr({s},'b')>0)+(instr({s},'r')>0)"))
            .join("+");
        let calls = streets.map(|s| format!("(instr({s},'c')>0)")).join("+");
        let aggressive_streets = streets
            .map(|s| format!("(instr({s},'b')>0 OR instr({s},'r')>0)"))
            .join("+");
        let decisions = streets.map(|s| format!("({s}!='')")).join("+");
        let sql = if aggregate {
            rendimiento::groups_sql(&dimensions, &sel.sql)
        } else {
            format!("SELECT {dimensions},COUNT(*),
                SUM(h.result),100.0*AVG(h.result/s.big_blind),
                SUM(CASE WHEN s.showdown THEN h.result ELSE 0 END),
                SUM(CASE WHEN NOT s.showdown THEN h.result ELSE 0 END),
                COUNT(s.big_blind),COUNT(s.showdown),{period},
                SUM(h.result/s.big_blind),SUM(CASE WHEN s.showdown THEN h.result/s.big_blind ELSE 0 END),
                SUM(CASE WHEN NOT s.showdown THEN h.result/s.big_blind ELSE 0 END),
                1.0*SUM({aggression})/NULLIF(SUM({calls}),0),
                100.0*SUM({aggressive_streets})/NULLIF(SUM({decisions}),0)
            {JOIN} {} GROUP BY 1,2,3,4,5,6,7,8,16 ORDER BY 9 DESC,1,2,3,4,5,6,7,8,16 LIMIT ? OFFSET ?",sel.sql)
        };
        let mut params = sel.values;
        params.extend([
            Value::Integer(i64::from(limit) + 1),
            Value::Integer(i64::from(filter.group_offset.unwrap_or(0))),
        ]);
        let mut stmt = self.connection.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(params))?;
        while let Some(row) = rows.next()? {
            let format: String = row.get(4)?;
            let currency: String = row.get(5)?;
            let tournament: String = row.get(6)?;
            let hands = u64::try_from(row.get::<_, i64>(8)?)?;
            let valid_units = (format == "cash" && currency != "unknown")
                || (format == "tournament" && !tournament.is_empty());
            let valid_sd = valid_units && u64::try_from(row.get::<_, i64>(14)?)? == hands;
            let valid_bb = u64::try_from(row.get::<_, i64>(13)?)? == hands;
            let bb100 = if format == "cash" && valid_bb {
                row.get(10)?
            } else {
                None
            };
            groups.push(StudyGroup {
                site: row.get(0)?,
                game: row.get(1)?,
                position: row.get(2)?,
                stake: row.get(3)?,
                format,
                currency,
                tournament,
                table_size: row.get(7)?,
                hands,
                result: if valid_units {
                    Some(round10(row.get(9)?))
                } else {
                    None
                },
                bb100,
                showdown_result: if valid_sd {
                    Some(round10(row.get(11)?))
                } else {
                    None
                },
                non_showdown_result: if valid_sd {
                    Some(round10(row.get(12)?))
                } else {
                    None
                },
                period: row.get(15)?,
                net_bb: if valid_bb { row.get(16)? } else { None },
                showdown_bb: if valid_bb && valid_sd {
                    row.get(17)?
                } else {
                    None
                },
                non_showdown_bb: if valid_bb && valid_sd {
                    row.get(18)?
                } else {
                    None
                },
                aggression_factor: row.get(19)?,
                aggression_frequency: row.get(20)?,
            });
        }
        let has_more_groups = groups.len() > limit as usize;
        groups.truncate(limit as usize);
        Ok(StudyReport {
            hands,
            legacy_hands,
            stats,
            groups,
            has_more_groups,
        })
    }

    pub fn for_each_study_hand(
        &self,
        filter: &StudyFilter,
        mut visit: impl FnMut(HandSummary) -> LibraryResult<()>,
    ) -> LibraryResult<()> {
        let sel = filter.selection()?;
        let sql = format!(
            "SELECT h.id,h.game,h.hero,h.hero_cards,h.result,s.format,s.currency,s.big_blind {JOIN} {} ORDER BY h.played_at,h.id",
            sel.sql
        );
        let mut stmt = self.connection.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(sel.values))?;
        while let Some(row) = rows.next()? {
            visit(super::read_summary(row)?)?;
        }
        Ok(())
    }

    pub fn study_hands(
        &self,
        filter: &StudyFilter,
        offset: Option<u32>,
        limit: Option<u32>,
    ) -> LibraryResult<Vec<HandSummary>> {
        let sel = filter.selection()?;
        let mut values = sel.values;
        values.extend([
            Value::Integer(i64::from(
                limit.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE),
            )),
            Value::Integer(i64::from(offset.unwrap_or(0))),
        ]);
        let sql = format!(
            "SELECT h.id,h.game,h.hero,h.hero_cards,h.result,s.format,s.currency,s.big_blind {JOIN} {} ORDER BY h.played_at,h.id LIMIT ? OFFSET ?",
            sel.sql
        );
        let mut stmt = self.connection.prepare_cached(&sql)?;
        let mut rows = stmt.query(params_from_iter(values))?;
        let mut hands = super::read_summaries(&mut rows)?;
        self.mark_assumed_blinds(&mut hands)?;
        Ok(hands)
    }
}
