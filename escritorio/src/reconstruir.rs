//! Una mano guardada vuelve a ser el `Hand` normalizado que produjo el lector, sin el archivo
//! original. La repetición (`Replay`) ya guarda asientos, stacks, cartas propias, mesa y cada
//! acción con su monto; `Extras` guarda lo demás (botón, ciegas del encabezado, torneo, cartas
//! mostradas por los rivales, jugadores sentados afuera...). Con las dos partes, la derivación
//! común (`modelo::derivar::derive`) rehace acciones, botes y posiciones igual que al importar.
//!
//! Las manos importadas antes de que existiera `Extras` se reconstruyen con lo que deja ver su
//! fila de `hero_study`; ese camino propone candidatos y el recálculo solo acepta el que
//! reproduce lo guardado (ver `analisis::recalculo`).

use serde::{Deserialize, Serialize};

use crate::modelo::derivar::{StreetRaw, derive};
use crate::modelo::{
    BET, BLIND_BB, BLIND_BUTTON, BLIND_LIVE_ANTE, BLIND_SB, BLIND_STRADDLE, CALL, CHECK, FOLD,
    Hand, Player, RAISE, Tournament, TournamentResult, site_slug,
};
use crate::replay::Replay;

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

fn is_zero_i(value: &i64) -> bool {
    *value == 0
}

/// Lo que la repetición no guarda de una mano. Los jugadores siguen el orden de `Replay::seats`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Extras {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub site: String,
    #[serde(skip_serializing_if = "is_false")]
    pub is_tournament: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub table_name: String,
    #[serde(skip_serializing_if = "is_zero_i")]
    pub table_number: i64,
    pub max_seats: i32,
    #[serde(skip_serializing_if = "is_zero")]
    pub ante: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub sb: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub bb: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub button_blind: f64,
    #[serde(skip_serializing_if = "is_zero_i")]
    pub level: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub currency: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tournament: Option<Tournament>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_time: Option<String>,
    pub button_seat: i32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_boards: Vec<Vec<String>>,
    #[serde(skip_serializing_if = "is_false")]
    pub flipout: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub bomb_pot: bool,
    /// La mano no dice su ciega grande y se tomó lo pagado (el aviso «ciega supuesta» del
    /// lector, `lectores::Avisos::ciega_supuesta`): sus montos en bb pueden salir inflados. Lo
    /// anota la importación; las manos guardadas antes de este dato no lo tienen.
    #[serde(skip_serializing_if = "is_false")]
    pub bb_supuesta: bool,
    pub players: Vec<PlayerExtras>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PlayerExtras {
    /// Etiqueta del lector; la derivación rehace la de las ciegas y el botón.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub position: String,
    #[serde(skip_serializing_if = "is_false")]
    pub sitting_out: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_cards: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub won_pots: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "is_zero")]
    pub bounty: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<TournamentResult>,
    #[serde(skip_serializing_if = "is_zero")]
    pub cashout: f64,
}

impl Extras {
    pub(crate) fn from_hand(hand: &Hand) -> Self {
        Self {
            site: hand.site.clone(),
            is_tournament: hand.is_tournament,
            table_name: hand.table_name.clone(),
            table_number: hand.table_number,
            max_seats: hand.max_seats,
            ante: hand.ante,
            sb: hand.sb,
            bb: hand.bb,
            button_blind: hand.button_blind,
            level: hand.level,
            currency: hand.currency.clone(),
            tournament: hand.tournament.clone(),
            start_time: hand.start_time.clone(),
            end_time: hand.end_time.clone(),
            local_time: hand.local_time.clone(),
            button_seat: hand.button_seat,
            extra_boards: hand.extra_boards.clone(),
            flipout: hand.flipout,
            bomb_pot: hand.bomb_pot,
            bb_supuesta: false,
            players: hand
                .players
                .iter()
                .map(|p| PlayerExtras {
                    position: p.position.clone(),
                    sitting_out: p.sitting_out,
                    shown_cards: p.shown_cards.clone(),
                    won_pots: p.won_pots.clone(),
                    bounty: p.bounty,
                    result: p.result.clone(),
                    cashout: p.cashout,
                })
                .collect(),
        }
    }
}

/// Juego, límite, cartas propias y Hi/Lo de la etiqueta publicada (`sources::supported_game`).
fn game_of(label: &str) -> Option<(&'static str, &'static str, u8, bool)> {
    Some(match label {
        "NLHE" => ("Holdem", "NL", 2, false),
        "PLO4" => ("Omaha", "PL", 4, false),
        "PLO5" => ("Omaha", "PL", 5, false),
        "PLO6" => ("Omaha", "PL", 6, false),
        "PLO4 Hi/Lo" => ("Omaha", "PL", 4, true),
        _ => return None,
    })
}

/// Sala y número de mano del identificador `h{sala:x}-{número:x}`.
pub(crate) fn parse_id(id: &str) -> Option<(u16, i64)> {
    let (site, number) = id.strip_prefix('h')?.split_once('-')?;
    let site = u16::from_str_radix(site, 16).ok().filter(|s| *s != 0)?;
    let number = match number.split_once('-') {
        Some((n, p)) if site == 22 && (1..=32).contains(&p.len())
            && p.bytes().all(|b| b.is_ascii_uppercase()) => n,
        Some(_) => return None,
        None => number,
    };
    let number = i64::from_str_radix(number, 16).ok().filter(|n| *n > 0)?;
    Some((site, number))
}

/// Lo que dicen los pasos de la repetición, por jugador y por calle.
struct Steps {
    antes: Vec<f64>,
    blinds: Vec<Vec<(i64, f64)>>,
    won: Vec<f64>,
    streets: Vec<StreetRaw>,
    board: Vec<String>,
    cash_drop: f64,
}

fn read_steps(replay: &Replay) -> Option<Steps> {
    let n = replay.seats.len();
    let mut out = Steps {
        antes: vec![0.0; n],
        blinds: vec![Vec::new(); n],
        won: vec![0.0; n],
        streets: Vec::new(),
        board: replay.steps.last().map(|s| s.board.clone()).unwrap_or_default(),
        cash_drop: 0.0,
    };
    let player = |name: &str| replay.seats.iter().position(|s| s.name == name);
    for (index, step) in replay.steps.iter().enumerate() {
        let street = ["preflop", "flop", "turn", "river"]
            .iter()
            .position(|s| *s == step.street)?;
        let action = step.action.strip_suffix(" (all-in)").unwrap_or(&step.action);
        let voluntary = match action {
            "Se retira" => Some(FOLD),
            "Iguala" => Some(CALL),
            "Sube" => Some(RAISE),
            "Pasa" => Some(CHECK),
            "Apuesta" => Some(BET),
            _ => None,
        };
        if let Some(kind) = voluntary {
            let i = player(&step.actor)?;
            if out.streets.last().is_none_or(|(s, _)| *s != street as i64) {
                out.streets.push((street as i64, Vec::new()));
            }
            let seat = replay.seats[i].seat;
            out.streets.last_mut()?.1.push((seat, kind, step.amount));
            continue;
        }
        let blind = match action {
            "Pone la ciega pequeña" => Some(BLIND_SB),
            "Pone la ciega grande" => Some(BLIND_BB),
            "Pone la ciega del botón" => Some(BLIND_BUTTON),
            "Pone el ante vivo" => Some(BLIND_LIVE_ANTE),
            "Pone el straddle" => Some(BLIND_STRADDLE),
            _ => None,
        };
        match (action, blind) {
            (_, Some(kind)) => out.blinds[player(&step.actor)?].push((kind, step.amount)),
            ("Pone el ante", None) => out.antes[player(&step.actor)?] += step.amount,
            ("Cobra del bote", None) => out.won[player(&step.actor)?] += step.amount,
            ("La sala añade fichas al bote", None) if index == 0 => out.cash_drop = step.amount,
            ("Se reparten cartas comunitarias" | "Recupera la apuesta no igualada", None) => {}
            // «Pone fichas» y cualquier texto desconocido: no se sabe qué ciega fue.
            _ => return None,
        }
    }
    Some(out)
}

/// La mano normalizada de una repetición y sus datos complementarios.
pub(crate) fn reconstruir(replay: &Replay, extras: &Extras) -> Option<Hand> {
    let (site_id, game_number) = parse_id(&replay.id)?;
    let (game, limit, hole_count, hi_lo) = game_of(&replay.game)?;
    if extras.players.len() != replay.seats.len() || replay.hero_cards.len() != usize::from(hole_count) {
        return None;
    }
    let steps = read_steps(replay)?;
    let mut hero_found = false;
    let players = replay
        .seats
        .iter()
        .zip(&extras.players)
        .enumerate()
        .map(|(i, (seat, more))| {
            let is_hero = seat.name == replay.hero;
            hero_found |= is_hero;
            Player {
                seat: seat.seat,
                name: seat.name.clone(),
                stack: seat.stack,
                ante: steps.antes[i],
                blinds: steps.blinds[i].clone(),
                hole_cards: is_hero.then(|| replay.hero_cards.clone()),
                shown_cards: more.shown_cards.clone(),
                is_hero,
                sitting_out: more.sitting_out,
                won: steps.won[i],
                won_pots: more.won_pots.clone(),
                bounty: more.bounty,
                result: more.result.clone(),
                position: more.position.clone(),
                cashout: more.cashout,
                ..Player::default()
            }
        })
        .collect();
    if !hero_found {
        return None;
    }
    let mut hand = Hand {
        gg_prefix: replay.id.split('-').nth(2).unwrap_or_default().to_owned(),
        game_number,
        site_id,
        site: if extras.site.is_empty() { site_slug(site_id).to_owned() } else { extras.site.clone() },
        game: game.to_owned(),
        hole_count,
        hi_lo,
        limit: limit.to_owned(),
        is_tournament: extras.is_tournament,
        table_name: extras.table_name.clone(),
        table_number: extras.table_number,
        max_seats: extras.max_seats,
        ante: extras.ante,
        sb: extras.sb,
        bb: extras.bb,
        button_blind: extras.button_blind,
        level: extras.level,
        currency: extras.currency.clone(),
        tournament: extras.tournament.clone(),
        start_time: extras.start_time.clone(),
        end_time: extras.end_time.clone(),
        local_time: extras.local_time.clone(),
        button_seat: extras.button_seat,
        players,
        board: steps.board,
        extra_boards: extras.extra_boards.clone(),
        flipout: extras.flipout,
        cash_drop: steps.cash_drop,
        bomb_pot: extras.bomb_pot,
        ..Hand::default()
    };
    derive(&mut hand, &steps.streets);
    Some(hand)
}

/// Lo que la fila de `hero_study` dice de una mano importada antes de `Extras`.
#[derive(Debug, Clone, Default)]
pub(crate) struct LegacyFacts {
    pub format: String,
    pub currency: String,
    pub tournament: String,
    pub stake: String,
    pub big_blind: Option<f64>,
    pub table_size: usize,
}

/// Datos complementarios posibles de una mano antigua, del más probable al menos probable: el
/// botón y los jugadores sentados afuera no se guardaban y se deducen de las ciegas. El
/// recálculo acepta el primero que reproduce lo guardado.
pub(crate) fn candidatos_antiguos(replay: &Replay, facts: &LegacyFacts) -> Vec<Extras> {
    let Some((site_id, _)) = parse_id(&replay.id) else { return Vec::new() };
    let Some(steps) = read_steps(replay) else { return Vec::new() };
    let n = replay.seats.len();
    let tournament = facts.format == "tournament";
    let mut base = Extras {
        is_tournament: tournament,
        max_seats: i32::try_from(n).unwrap_or(0),
        bb: facts.big_blind.unwrap_or(0.0),
        players: vec![PlayerExtras::default(); n],
        ..Extras::default()
    };
    if tournament {
        let (buyin, currency) = facts
            .stake
            .split_once(' ')
            .and_then(|(amount, currency)| Some((amount.parse::<f64>().ok()?, currency.to_owned())))
            .unwrap_or((0.0, String::new()));
        base.currency = currency.clone();
        base.tournament = Some(Tournament {
            site_id,
            id: facts.tournament.parse().unwrap_or(0),
            currency,
            buyin_total: buyin,
            ..Tournament::default()
        });
    } else {
        base.currency = if facts.currency == "unknown" { String::new() } else { facts.currency.clone() };
        if let Some((sb, bb)) = facts.stake.split_once('/') {
            base.sb = sb.parse().unwrap_or(0.0);
            base.bb = bb.parse().unwrap_or(base.bb);
        }
    }
    if base.bb == 0.0 {
        base.button_blind = steps.blinds.iter().flatten()
            .filter(|(kind, _)| *kind == BLIND_BUTTON)
            .map(|(_, amount)| *amount)
            .fold(0.0, f64::max);
    }

    // Jugadores sentados afuera: los que solo pusieron fichas obligatorias o se retiraron sin
    // fichas. Solo se marcan si faltan exactamente esos para el tamaño de mesa guardado.
    let voluntary: Vec<bool> = replay
        .seats
        .iter()
        .map(|seat| {
            replay.steps.iter().any(|s| {
                s.actor == seat.name
                    && matches!(
                        s.action.strip_suffix(" (all-in)").unwrap_or(&s.action),
                        "Iguala" | "Sube" | "Pasa" | "Apuesta"
                    )
            })
        })
        .collect();
    let mut sitting_sets: Vec<Vec<usize>> = Vec::new();
    let missing = n.checked_sub(facts.table_size).unwrap_or(usize::MAX);
    if missing == 0 {
        sitting_sets.push(Vec::new());
    } else if missing != usize::MAX {
        let candidates: Vec<usize> = (0..n)
            .filter(|&i| !voluntary[i] && replay.seats[i].name != replay.hero)
            .collect();
        if candidates.len() == missing {
            sitting_sets.push(candidates);
        } else if missing == 1 {
            sitting_sets.extend(candidates.into_iter().map(|i| vec![i]));
        }
    }

    let mut out = Vec::new();
    for sitting in sitting_sets {
        let mut extras = base.clone();
        for &i in &sitting {
            extras.players[i].sitting_out = true;
        }
        for button in button_candidates(replay, &steps, &sitting) {
            let mut e = extras.clone();
            e.button_seat = button;
            out.push(e);
            if out.len() >= 24 {
                return out;
            }
        }
    }
    out
}

/// Asientos posibles del botón: el que precede a la ciega pequeña (en heads-up, la propia
/// ciega pequeña) y después el resto, en orden.
fn button_candidates(replay: &Replay, steps: &Steps, sitting: &[usize]) -> Vec<i32> {
    let mut seats: Vec<(i32, usize)> =
        replay.seats.iter().enumerate().map(|(i, s)| (s.seat, i)).collect();
    seats.sort_unstable();
    let dealt: Vec<(i32, usize)> =
        seats.iter().copied().filter(|(_, i)| !sitting.contains(i)).collect();
    let poster = |bit: i64| {
        dealt.iter().position(|&(_, i)| steps.blinds[i].iter().any(|(kind, _)| kind & bit != 0))
    };
    let k = dealt.len();
    let mut out = Vec::new();
    if k >= 2 {
        let guess = match (poster(BLIND_SB), poster(BLIND_BB)) {
            (Some(sb), _) if k == 2 => Some(sb),
            (Some(sb), _) => Some((sb + k - 1) % k),
            (None, Some(bb)) if k == 2 => Some((bb + 1) % k),
            (None, Some(bb)) => Some((bb + k - 2) % k),
            _ => None,
        };
        if let Some(g) = guess {
            out.push(dealt[g].0);
        }
    }
    for (seat, _) in seats {
        if !out.contains(&seat) {
            out.push(seat);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::analisis::Facts;
    use crate::lectores::{ParseOptions, ParseStats, parse_named};
    use crate::replay::FinishedHand;

    /// Todas las manos sintéticas del repositorio, normalizadas por los lectores, y las de la
    /// carpeta `AISUITED_RECONSTRUIR_MANOS` si se indica (para ensayar con más manos sintéticas).
    fn fixture_hands() -> Vec<Hand> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut dirs = vec![root.join("tests/fixtures"), root.join("../qa/fixtures")];
        dirs.extend(std::env::var_os("AISUITED_RECONSTRUIR_MANOS").map(std::path::PathBuf::from));
        let mut files: Vec<_> = dirs
            .iter()
            .flat_map(|dir| std::fs::read_dir(dir).unwrap())
            .map(|e| e.unwrap().path())
            .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("txt" | "xml")))
            .collect();
        files.sort();
        let mut hands = Vec::new();
        for path in files {
            let bytes = std::fs::read(&path).unwrap();
            let text = crate::lectores::decode_bytes(&bytes);
            let name = path.file_name().unwrap().to_str().unwrap();
            parse_named(name, &text, &ParseOptions::default(), &mut ParseStats::default(), &mut |h, _| hands.push(h));
        }
        assert!(hands.len() >= 15, "{}", hands.len());
        hands
    }

    fn hero(hand: &Hand) -> &Player {
        hand.players.iter().find(|p| p.is_hero).unwrap()
    }

    #[test]
    fn la_repeticion_y_sus_datos_complementarios_rehacen_la_misma_mano() {
        let mut checked = 0;
        for hand in fixture_hands() {
            let Ok(finished) = FinishedHand::from_history(hand.clone()) else { continue };
            let extras = Extras::from_hand(&hand);
            // Pasa también por el formato guardado.
            let extras: Extras = serde_json::from_slice(&serde_json::to_vec(&extras).unwrap()).unwrap();
            let rebuilt = reconstruir(&finished.replay, &extras).expect("se reconstruye");
            let id = &finished.replay.id;
            assert_eq!(crate::replay::steps(&rebuilt), finished.replay.steps, "{id}");
            assert_eq!(Facts::from_hand(&rebuilt, hero(&rebuilt)), Facts::from_hand(&hand, hero(&hand)), "{id}");
            assert_eq!(rebuilt.actions.len(), hand.actions.len(), "{id}");
            for (a, b) in rebuilt.actions.iter().zip(&hand.actions) {
                assert_eq!((a.street, a.seat, a.kind, a.all_in), (b.street, b.seat, b.kind, b.all_in), "{id}");
                assert!((a.amount - b.amount).abs() < 1e-9 && (a.raise_to - b.raise_to).abs() < 1e-9, "{id}");
            }
            for (a, b) in rebuilt.players.iter().zip(&hand.players) {
                assert_eq!((a.seat, &a.position, a.preflop_order, a.sitting_out), (b.seat, &b.position, b.preflop_order, b.sitting_out), "{id}");
                assert!((a.net - b.net).abs() < 1e-9 && (a.invested - b.invested).abs() < 1e-9, "{id}");
            }
            assert_eq!(
                crate::library::analisis::equidad::Assessment::from_finished(rebuilt).resultado(),
                crate::library::analisis::equidad::Assessment::from_finished(hand).resultado(),
                "{id}"
            );
            checked += 1;
        }
        assert!(checked >= 15, "{checked}");
    }

    #[test]
    fn una_mano_antigua_solo_se_acepta_si_reproduce_lo_guardado() {
        let (mut exact, mut total) = (0, 0);
        for hand in fixture_hands() {
            let Ok(finished) = FinishedHand::from_history(hand.clone()) else { continue };
            total += 1;
            let original = Facts::from_hand(&hand, hero(&hand));
            let legacy = original.legacy();
            let found = candidatos_antiguos(&finished.replay, &legacy).into_iter().find_map(|extras| {
                let rebuilt = reconstruir(&finished.replay, &extras)?;
                let facts = Facts::from_hand(&rebuilt, hero(&rebuilt));
                (facts == original && crate::replay::steps(&rebuilt) == finished.replay.steps).then_some(facts)
            });
            if found.is_some() {
                exact += 1;
            } else {
                eprintln!("no se reproduce: {}", finished.replay.id);
            }
        }
        eprintln!("manos antiguas reproducidas: {exact} de {total}");
        // Las manos de ejemplo cubren ciegas muertas, straddles, heads-up y sentados afuera.
        assert!(exact * 10 >= total * 9, "{exact} de {total}");
    }

    #[test]
    fn rechaza_identificadores_y_textos_desconocidos() {
        assert_eq!(parse_id("h1-a2fb"), Some((1, 0xa2fb)));
        assert_eq!(parse_id("h0-a2fb"), None);
        assert_eq!(parse_id("x1-a2fb"), None);
        assert_eq!(parse_id("h1-"), None);
        let replay = Replay {
            id: "h1-1".into(),
            game: "NLHE".into(),
            hero: "Yo".into(),
            hero_cards: vec!["As".into(), "Kd".into()],
            seats: vec![crate::replay::Seat { name: "Yo".into(), seat: 1, stack: 1.0 }],
            steps: vec![crate::replay::Step {
                street: "preflop".into(),
                actor: "Yo".into(),
                action: "Pone fichas".into(),
                amount: 1.0,
                board: vec![],
                pot: 1.0,
            }],
        };
        let extras = Extras { players: vec![PlayerExtras::default()], ..Extras::default() };
        assert!(reconstruir(&replay, &extras).is_none());
    }
}
