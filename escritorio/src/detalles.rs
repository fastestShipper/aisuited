//! Condiciones de la mano propia que no se pueden deducir de un contador.
//! Nunca se infieren cartas ocultas, intenciones ni la fase de un torneo.
use crate::library::analisis::cartas;
use crate::reconstruir::Extras;
use crate::replay::{Replay, Step};

fn number(s: &str, n: usize) -> bool {
    !s.is_empty() && s.len() <= n && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn valid(s: &str) -> bool {
    let mut fields = s.split(':');
    let kind = fields.next().unwrap_or_default();
    let arg = fields.next();
    let size = fields.next();
    if fields.next().is_some() {
        return false;
    }
    match (kind, arg, size) {
        (
            "utg" | "spin" | "ip" | "oop" | "srp" | "callTop" | "callSecond" | "cold3" | "fiveBet"
            | "jam3" | "jam4" | "uncontested" | "defend" | "raisedAfterLimp" | "missedFlush"
            | "vsset" | "vsflush",
            None,
            None,
        ) => true,
        (
            "open" | "limper",
            Some("btn" | "sb" | "bb" | "co" | "mp1" | "mp2" | "ep" | "utg"),
            None,
        ) => true,
        ("called", Some("flop" | "turn" | "river"), None) => true,
        ("donk", Some("turn" | "river"), None) => true,
        (
            "foldShove" | "raiseShove" | "facingShove",
            Some("preflop" | "flop" | "turn" | "river" | "any"),
            None,
        ) => true,
        (
            "xrCbet" | "foldXR" | "callXR" | "raiseXR",
            Some("flop" | "turn" | "river" | "any"),
            None,
        ) => true,
        (
            "topPair" | "secondPair" | "overpair" | "set" | "flush" | "aceHigh",
            Some("flop" | "turn" | "river" | "last"),
            None,
        ) => true,
        ("vsPair", Some(v), None) => v.len() == 1 && "23456789TJQKA".contains(v),
        ("gt" | "lt", Some(v), None) => number(v, 5),
        ("raiseTo", Some(v), None) => number(v, 7),
        ("bet" | "cbet", Some("flop" | "turn" | "river" | "any"), Some(v)) => {
            matches!(v, "1/3" | "2/3") || v.strip_suffix('%').is_some_and(|s| number(s, 5))
        }
        _ => false,
    }
}

fn action(s: &Step) -> &str {
    s.action.trim_end_matches(" (all-in)")
}
fn decision(s: &Step) -> bool {
    matches!(
        action(s),
        "Iguala" | "Se retira" | "Pasa" | "Sube" | "Apuesta"
    )
}
fn aggression(s: &Step) -> bool {
    matches!(action(s), "Sube" | "Apuesta")
}

fn is_utg(hand: &Replay, name: &str) -> bool {
    let mut first = None;
    let mut players = std::collections::HashSet::new();
    for s in hand.steps.iter().take_while(|s| s.street == "preflop") {
        if action(s) == "Pone el straddle" {
            return false;
        }
        if decision(s) {
            first.get_or_insert(s.actor.as_str());
            players.insert(s.actor.as_str());
        }
        if action(s).starts_with("Pone la ciega") {
            players.insert(s.actor.as_str());
        }
    }
    players.len() >= 4 && first == Some(name)
}

fn position(hand: &Replay, extra: Option<&Extras>, name: &str, requested: &str) -> bool {
    if requested == "utg" {
        return is_utg(hand, name);
    }
    let Some(h) = extra.and_then(|e| crate::reconstruir::reconstruir(hand, e)) else {
        return false;
    };
    h.players
        .iter()
        .zip(crate::modelo::posiciones(&h))
        .any(|(p, pos)| p.name == name && pos.eq_ignore_ascii_case(requested))
}

// ¿Hablaría el jugador al final entre los que siguen en la mano tras el preflop?
fn in_position(hand: &Replay, extra: &Extras) -> Option<bool> {
    let button = extra.button_seat;
    if button <= 0 || extra.players.len() != hand.seats.len() {
        return None;
    }
    let mut live =
        hand.seats
            .iter()
            .zip(&extra.players)
            .filter(|(p, x)| {
                !x.sitting_out
                    && !hand.steps.iter().any(|s| {
                        s.street == "preflop" && s.actor == p.name && action(s) == "Se retira"
                    })
            })
            .map(|(p, _)| p)
            .collect::<Vec<_>>();
    if live.len() < 2 || !live.iter().any(|p| p.name == hand.hero) {
        return None;
    }
    live.sort_by_key(|p| (p.seat <= button, p.seat));
    Some(live.last()?.name == hand.hero)
}

fn preflop(hand: &Replay, kind: &str, arg: &str, bb: Option<f64>, extra: Option<&Extras>) -> bool {
    let mut raises = 0;
    let mut paid = 0.0;
    let mut entered = false;
    let mut limped = false;
    let mut others_called = false;
    for (index, s) in hand
        .steps
        .iter()
        .take_while(|s| s.street == "preflop")
        .enumerate()
    {
        let own = s.actor == hand.hero;
        if own
            && matches!(
                action(s),
                "Iguala"
                    | "Sube"
                    | "Pone la ciega grande"
                    | "Pone la ciega pequeña"
                    | "Pone el straddle"
            )
        {
            paid += s.amount;
        }
        if action(s) == "Sube" {
            raises += 1;
            if own {
                if kind == "raiseTo"
                    && bb.is_some_and(|unit| {
                        (paid / unit * 100.0 - arg.parse::<f64>().unwrap_or_default()).abs() < 1e-6
                    })
                {
                    return true;
                }
                if s.action.ends_with(" (all-in)")
                    && matches!((kind, raises), ("fiveBet", 4) | ("jam3", 2) | ("jam4", 3))
                {
                    return true;
                }
            } else if kind == "raisedAfterLimp" && limped {
                return true;
            } else if kind == "open"
                && raises == 1
                && !others_called
                && position(hand, extra, &s.actor, arg)
            {
                return hand.steps[index + 1..]
                    .iter()
                    .take_while(|t| {
                        t.street == "preflop" && (action(t) != "Sube" || t.actor == hand.hero)
                    })
                    .any(|t| t.actor == hand.hero && decision(t));
            }
        }
        if action(s) == "Iguala" {
            if own {
                if raises == 0 {
                    limped = true;
                }
                if kind == "cold3" && raises == 2 && !entered {
                    return true;
                }
            } else {
                others_called = true;
                if kind == "limper" && raises == 0 && position(hand, extra, &s.actor, arg) {
                    return true;
                }
            }
        }
        if own && decision(s) {
            if kind == "defend"
                && !entered
                && matches!(action(s), "Iguala" | "Sube")
                && raises == if action(s) == "Sube" { 2 } else { 1 }
            {
                return true;
            }
            entered = true;
        }
    }
    match kind {
        "srp" => raises == 1,
        "uncontested" => {
            raises == 1 && !others_called && !hand.steps.iter().any(|s| s.street != "preflop")
        }
        _ => false,
    }
}

fn matches_bet(s: &Step, size: &str) -> bool {
    let before = s.pot - s.amount;
    let fraction = match size {
        "1/3" => 1.0 / 3.0,
        "2/3" => 2.0 / 3.0,
        v => v.trim_end_matches('%').parse::<f64>().unwrap_or_default() / 100.0,
    };
    before > 0.0 && (s.amount - before * fraction).abs() < 1e-8
}

fn line(hand: &Replay, kind: &str, street: &str, size: &str) -> bool {
    let mut prev = None;
    for round in ["preflop", "flop", "turn", "river"] {
        let mut last: Option<&Step> = None;
        let mut checks = std::collections::HashSet::new();
        let mut facing_xr = false;
        let mut facing_cbet = false;
        let requested = street == round || street == "any";
        for step in hand
            .steps
            .iter()
            .filter(|s| s.street == round && decision(s))
        {
            let own = step.actor == hand.hero;
            let verb = action(step);
            if verb == "Pasa" {
                checks.insert(&step.actor);
            }
            if requested && own {
                if last.is_some_and(|a| a.actor != hand.hero && a.action.ends_with(" (all-in)"))
                    && matches!(
                        (kind, verb),
                        ("foldShove", "Se retira")
                            | ("raiseShove", "Sube")
                            | ("facingShove", "Iguala" | "Sube" | "Se retira")
                    )
                {
                    return true;
                }
                if facing_xr
                    && matches!(
                        (kind, verb),
                        ("foldXR", "Se retira") | ("callXR", "Iguala") | ("raiseXR", "Sube")
                    )
                {
                    return true;
                }
                if kind == "xrCbet" && facing_cbet && checks.contains(&step.actor) && verb == "Sube"
                {
                    return true;
                }
                if verb == "Apuesta" {
                    if kind == "donk"
                        && prev.is_some_and(|p| p != &hand.hero && !checks.contains(p))
                    {
                        return true;
                    }
                    if (kind == "bet" || kind == "cbet" && prev == Some(&hand.hero))
                        && matches_bet(step, size)
                    {
                        return true;
                    }
                }
            }
            if requested
                && kind == "called"
                && !own
                && verb == "Iguala"
                && last.is_some_and(|l| l.actor == hand.hero && action(l) == "Apuesta")
            {
                return true;
            }
            if aggression(step) {
                facing_xr = !own
                    && verb == "Sube"
                    && checks.contains(&step.actor)
                    && last.is_some_and(|l| l.actor == hand.hero);
                facing_cbet = !own && verb == "Apuesta" && prev == Some(&step.actor);
                last = Some(step);
            }
        }
        prev = last.map(|s| &s.actor);
    }
    false
}

fn made(cards: &[String], board: &[String], kind: &str) -> bool {
    use cartas::*;
    let (Some(hole), Some(mut table)) = (parse_cards(cards), parse_cards(board)) else {
        return false;
    };
    if hole.len() != 2 || !(3..=5).contains(&table.len()) {
        return false;
    }
    let mut ranks: Vec<_> = table.iter().map(|c| c.0).collect();
    ranks.sort_unstable_by(|a, b| b.cmp(a));
    ranks.dedup();
    let pair = hole[0].0 == hole[1].0;
    table.extend_from_slice(&hole);
    let value = valor(&table);
    let category = categoria(value);
    match kind {
        "set" => pair && category == TRIO && (value >> 16) & 15 == u32::from(hole[0].0),
        "flush" => category == COLOR,
        "aceHigh" => category == CARTA_ALTA && (value >> 16) & 15 == 12,
        "overpair" => pair && hole[0].0 > ranks[0] && category == PAR,
        "secondPair" | "topPair" => {
            !pair
                && category == PAR
                && ranks
                    .get(usize::from(kind == "secondPair"))
                    .is_some_and(|r| hole.iter().any(|c| c.0 == *r))
        }
        _ => false,
    }
}

fn cards(hand: &Replay, kind: &str, arg: &str, extras: Option<&Extras>) -> bool {
    if hand.hero_cards.len() != 2 || extras.is_some_and(|e| !e.extra_boards.is_empty()) {
        return false;
    }
    let Some(board) = hand
        .steps
        .iter()
        .rev()
        .find(|s| {
            arg == "last"
                || arg == s.street
                || matches!(kind, "vsset" | "vsflush" | "vsPair" | "missedFlush")
        })
        .map(|s| &s.board)
    else {
        return false;
    };
    if kind == "missedFlush" {
        if board.len() != 5 {
            return false;
        }
        return hand
            .hero_cards
            .iter()
            .filter_map(|c| c.as_bytes().get(1))
            .any(|suit| {
                let count = |n| {
                    hand.hero_cards
                        .iter()
                        .chain(board[..n].iter())
                        .filter(|c| c.as_bytes().get(1) == Some(suit))
                        .count()
                };
                (count(3) == 4 || count(4) == 4) && count(5) == 4
            });
    }
    if matches!(kind, "vsPair" | "vsset" | "vsflush") {
        return extras.is_some_and(|extra| {
            extra.players.iter().zip(&hand.seats).any(|(p, seat)| {
                seat.name != hand.hero
                    && p.shown_cards.as_ref().is_some_and(|shown| {
                        if kind == "vsPair" {
                            shown.len() == 2 && shown.iter().all(|c| c.starts_with(arg))
                        } else {
                            made(shown, board, if kind == "vsset" { "set" } else { "flush" })
                        }
                    })
            })
        });
    }
    made(&hand.hero_cards, board, kind)
}

pub(crate) fn matches(
    hand: &Replay,
    bb: Option<f64>,
    extra: Option<&Extras>,
    title: Option<&str>,
    filters: &[String],
) -> bool {
    filters.iter().all(|filter| {
        let mut parts = filter.split(':');
        let kind = parts.next().unwrap_or_default();
        let arg = parts.next().unwrap_or_default();
        let size = parts.next().unwrap_or_default();
        match kind {
            "spin" => title
                .into_iter()
                .chain(extra.map(|e| e.table_name.as_str()))
                .any(|n| {
                    n.to_ascii_lowercase()
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|word| matches!(word, "spin" | "spins" | "spinandgo" | "spingo"))
                }),
            "callTop" | "callSecond" => hand.steps.iter().any(|s| {
                s.actor == hand.hero
                    && action(s) == "Iguala"
                    && made(
                        &hand.hero_cards,
                        &s.board,
                        if kind == "callTop" {
                            "topPair"
                        } else {
                            "secondPair"
                        },
                    )
            }),
            "utg" => is_utg(hand, &hand.hero),
            "ip" | "oop" => extra.and_then(|e| in_position(hand, e)) == Some(kind == "ip"),
            "lt" | "gt" => bb.is_some_and(|unit| {
                hand.seats
                    .iter()
                    .find(|p| p.name == hand.hero)
                    .is_some_and(|p| {
                        let n = arg.parse::<f64>().unwrap_or_default();
                        if kind == "lt" {
                            p.stack / unit < n - 1e-8
                        } else {
                            p.stack / unit > n + 1e-8
                        }
                    })
            }),
            "open" | "limper" | "raiseTo" | "cold3" | "fiveBet" | "jam3" | "jam4" | "defend"
            | "raisedAfterLimp" | "srp" | "uncontested" => preflop(hand, kind, arg, bb, extra),
            "set" | "overpair" | "topPair" | "secondPair" | "flush" | "aceHigh" | "vsPair"
            | "vsflush" | "vsset" | "missedFlush" => cards(hand, kind, arg, extra),
            _ => line(hand, kind, arg, size),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::Seat;

    fn hand() -> Replay {
        Replay {
            id: "h1-1".into(),
            game: "NLHE".into(),
            hero: "H".into(),
            hero_cards: vec!["Ah".into(), "Qh".into()],
            seats: ["H", "V", "S", "B"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| Seat {
                    seat: i as i32 + 1,
                    name: name.into(),
                    stack: 19.5,
                })
                .collect(),
            steps: vec![],
        }
    }
    fn step(street: &str, actor: &str, action: &str, amount: f64, pot: f64) -> Step {
        Step {
            street: street.into(),
            actor: actor.into(),
            action: action.into(),
            amount,
            pot,
            board: vec![],
        }
    }
    fn hit(h: &Replay, k: &str) -> bool {
        assert!(valid(k));
        matches(h, Some(2.), None, None, &[k.to_string()])
    }
    #[test]
    fn menos_de_diez_incluye_nueve_y_tres_cuartos_pero_no_diez() {
        let mut h = hand();
        assert!(hit(&h, "lt:10"));
        assert!(hit(&h, "gt:9"));
        h.seats[0].stack = 20.;
        assert!(!hit(&h, "lt:10"));
        assert!(!hit(&h, "gt:10"));
        assert!(!matches(&h, None, None, None, &["gt:9".into()]));
    }
    #[test]
    fn distingue_el_total_subido_el_nivel_de_resubida_y_el_all_in_posterior() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "H", "Pone la ciega pequeña", 1., 1.),
            step("preflop", "B", "Pone la ciega grande", 2., 3.),
            step("preflop", "H", "Sube", 4., 7.),
            step("preflop", "B", "Sube", 9., 16.),
            step("preflop", "H", "Sube", 10., 26.),
            step("preflop", "B", "Iguala", 4., 30.),
            step("flop", "H", "Apuesta (all-in)", 4.5, 34.5),
        ];
        assert!(hit(&h, "raiseTo:250"));
        assert!(!hit(&h, "raiseTo:200"));
        assert!(!hit(&h, "jam4"));
        h.steps[4].action = "Sube (all-in)".into();
        assert!(hit(&h, "jam4"));
        assert!(!hit(&h, "jam3"));
        assert!(!hit(&h, "fiveBet"));
    }
    #[test]
    fn comprueba_quien_apuesta_y_quien_responde_en_la_misma_calle() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "V", "Sube", 5., 8.),
            step("preflop", "H", "Iguala", 3., 11.),
            step("flop", "H", "Pasa", 0., 11.),
            step("flop", "V", "Apuesta", 5., 16.),
            step("flop", "H", "Sube", 13., 29.),
            step("flop", "V", "Iguala", 8., 37.),
            step("turn", "V", "Apuesta", 13., 50.),
            step("turn", "H", "Iguala", 13., 63.),
            step("river", "V", "Apuesta (all-in)", 8., 71.),
            step("river", "H", "Se retira", 0., 71.),
        ];
        assert!(hit(&h, "xrCbet:flop"));
        assert!(!hit(&h, "xrCbet:turn"));
        assert!(hit(&h, "foldShove:river"));
        assert!(hit(&h, "facingShove:any"));
        assert!(!hit(&h, "foldShove:turn"));
        assert!(!hit(&h, "called:turn"));
        h.hero = "V".into();
        assert!(hit(&h, "donk:turn"));
        assert!(hit(&h, "called:turn"));
        assert!(hit(&h, "callXR:any"));
        assert!(!hit(&h, "foldXR:any"));
        assert!(!hit(&h, "foldShove:any"));
        assert!(!hit(&h, "donk:river"));
    }
    #[test]
    fn fraccion_del_bote_y_apuesta_de_continuacion_son_condiciones_distintas() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "H", "Sube", 6., 9.),
            step("preflop", "V", "Iguala", 3., 12.),
            step("flop", "H", "Apuesta", 4., 16.),
        ];
        assert!(hit(&h, "cbet:any:1/3"));
        assert!(!hit(&h, "bet:flop:33%"));
        h.steps[0].actor = "V".into();
        assert!(!hit(&h, "cbet:flop:1/3"));
        assert!(hit(&h, "bet:flop:1/3"));
    }
    #[test]
    fn las_cartas_corresponden_a_la_calle_del_call_y_solo_se_comparan_cartas_mostradas() {
        let mut h = hand();
        let mut turn = step("turn", "H", "Iguala", 4., 18.);
        turn.board = ["Kh", "Qd", "2h", "7c"].map(String::from).to_vec();
        let mut river = step("river", "H", "Pasa", 0., 18.);
        river.board = turn.board.clone();
        river.board.push("Ad".into());
        h.steps = vec![turn, river];
        assert!(hit(&h, "secondPair:turn"));
        assert!(hit(&h, "callSecond"));
        assert!(!hit(&h, "callTop"));
        assert!(!hit(&h, "secondPair:last"));
        assert!(hit(&h, "missedFlush"));
        assert!(!hit(&h, "vsPair:K"));
        let mut extras = Extras::default();
        extras.players.resize_with(4, Default::default);
        extras.players[1].shown_cards = Some(vec!["Kd".into(), "Ks".into()]);
        assert!(matches(
            &h,
            None,
            Some(&extras),
            None,
            &["vsPair:K".into(), "vsset".into()]
        ));
        h.steps[1].board[4] = "4h".into();
        assert!(!hit(&h, "missedFlush"));
        assert!(hit(&h, "flush:last"));
    }
    #[test]
    fn utg_y_posicion_dependen_del_orden_y_los_folds() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "S", "Pone la ciega pequeña", 1., 1.),
            step("preflop", "B", "Pone la ciega grande", 2., 3.),
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Se retira", 0., 8.),
            step("preflop", "S", "Se retira", 0., 8.),
            step("preflop", "B", "Iguala", 3., 11.),
        ];
        let mut extras = Extras {
            button_seat: 2,
            ..Default::default()
        };
        extras.players.resize_with(4, Default::default);
        assert!(hit(&h, "utg"));
        assert!(hit(&h, "srp"));
        assert!(!hit(&h, "uncontested"));
        assert_eq!(in_position(&h, &extras), Some(true));
        h.steps[3].action = "Iguala".into();
        assert_eq!(in_position(&h, &extras), Some(false));
        h.hero = "B".into();
        assert!(matches(
            &h,
            Some(2.),
            Some(&extras),
            None,
            &["open:utg".into(), "defend".into()]
        ));
        assert!(!hit(&h, "utg"));
        assert!(!hit(&h, "spin"));
        assert!(matches(
            &h,
            Some(2.),
            Some(&extras),
            Some("Spin & Go"),
            &["spin".into()]
        ));
    }
}
