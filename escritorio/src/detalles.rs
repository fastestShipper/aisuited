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
            | "vsset" | "vsflush" | "fourBetPot" | "squeezePot" | "delayedCbet" | "limpBehind"
            | "callRaise" | "missedStraight" | "missedDraw" | "heroCall" | "heroFold" | "limpCall"
            | "limpRaise" | "riverBluff" | "facingSqueeze" | "callSqueeze" | "foldSqueeze"
            | "callFourBet" | "noFlop" | "bvb",
            None,
            None,
        ) => true,
        ("multiway" | "headsUp", Some("flop" | "turn" | "river"), None) => true,
        ("players", Some(v), None) => v.len() == 1 && "3456789".contains(v),
        ("potGt" | "potLt", Some(v), None) => number(v, 5),
        (
            "open" | "limper" | "vs3bet",
            Some("btn" | "sb" | "bb" | "co" | "mp1" | "mp2" | "ep" | "utg"),
            None,
        ) => true,
        ("called" | "shoveCalled", Some("preflop" | "flop" | "turn" | "river" | "any"), None) => {
            true
        }
        ("facingDonk", Some("flop" | "turn" | "river" | "any"), None) => true,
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
            "topPair" | "secondPair" | "overpair" | "set" | "flush" | "aceHigh" | "twoPair"
            | "trips" | "threeKind" | "straight" | "fullHouse",
            Some("flop" | "turn" | "river" | "last"),
            None,
        ) => true,
        (
            "flushDraw" | "straightDraw" | "oesd" | "gutshot",
            Some("flop" | "turn" | "any"),
            None,
        ) => true,
        ("facingXR" | "facingRaise", Some("flop" | "turn" | "river" | "any"), None) => true,
        ("facingOverbet", Some("flop" | "turn" | "river" | "any"), None) => true,
        ("facingProbe", Some("turn" | "river" | "any"), None) => true,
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
            } else if ((kind == "open" && raises == 1 && !others_called)
                || (kind == "vs3bet" && raises == 2))
                && position(hand, extra, &s.actor, arg)
            {
                // `vs3bet`: la segunda subida (el 3bet o el squeeze) la hizo un rival en esa posición
                // y el jugador decidió frente a ella, sin otra subida en medio.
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

/// Botes y líneas preflop que se leen del orden de las acciones:
/// `fourBetPot` (exactamente tres subidas, como el bote 3bet son dos), `squeezePot` (una subida, al
/// menos un call y otra subida), las dos con el jugador dentro cuando llegó la subida (la hizo o la
/// enfrentó); `limpBehind` (limp propio tras el limp de otro) y `callRaise` (call propio a una sola subida).
fn preflop_pot(hand: &Replay, kind: &str) -> bool {
    let mut raises = 0;
    let mut limpers = 0;
    let mut callers = 0;
    let mut folded = false;
    let mut squeeze = false;
    let mut four = false;
    let mut limped = false;
    // El jugador abrió o pagó la apertura (puede enfrentar un squeeze) o hizo el 3bet (puede enfrentar un 4bet).
    let mut in_open = false;
    let mut three = false;
    let mut facing: Option<&str> = None;
    for s in hand.steps.iter().take_while(|s| s.street == "preflop") {
        let own = s.actor == hand.hero;
        if own && decision(s) {
            if let Some(f) = facing.take() {
                let verb = action(s);
                let hit = match kind {
                    "facingSqueeze" => f == "squeeze",
                    "callSqueeze" => f == "squeeze" && verb == "Iguala",
                    "foldSqueeze" => f == "squeeze" && verb == "Se retira",
                    "callFourBet" => f == "four" && verb == "Iguala",
                    _ => false,
                };
                if hit {
                    return true;
                }
            }
        }
        match action(s) {
            "Sube" => {
                if own && limped && kind == "limpRaise" {
                    return true;
                }
                raises += 1;
                if own {
                    in_open |= raises == 1;
                    three |= raises == 2;
                } else if raises == 2 && callers > 0 && in_open && !folded {
                    facing = Some("squeeze");
                } else if raises == 3 && three && !folded {
                    facing = Some("four");
                }
                let present = own || !folded;
                squeeze |= raises == 2 && callers > 0 && present;
                four |= raises == 3 && present;
            }
            "Iguala" => {
                if own && kind == "limpBehind" && raises == 0 && limpers > 0
                    || own && kind == "callRaise" && raises == 1
                    || own && kind == "limpCall" && limped && raises > 0
                {
                    return true;
                }
                limped |= own && raises == 0;
                in_open |= own && raises == 1;
                if raises == 0 && !own {
                    limpers += 1;
                }
                if raises == 1 {
                    callers += 1;
                }
            }
            "Se retira" if own => folded = true,
            _ => {}
        }
    }
    match kind {
        "squeezePot" => squeeze,
        "fourBetPot" => four && raises == 3,
        _ => false,
    }
}

const STREETS: [&str; 4] = ["preflop", "flop", "turn", "river"];

/// Quién sigue en la mano al empezar la calle: los que jugaron el preflop menos los que se retiraron
/// antes. `None` si la mano no llegó a esa calle.
fn players_at<'a>(hand: &'a Replay, street: &str) -> Option<Vec<&'a str>> {
    let index = STREETS.iter().position(|s| *s == street)?;
    if index == 0 || !hand.steps.iter().any(|s| s.street == street) {
        return None;
    }
    let mut players: Vec<&str> = Vec::new();
    for s in hand.steps.iter().filter(|s| s.street == "preflop") {
        if (decision(s) || action(s).starts_with("Pone")) && !players.contains(&s.actor.as_str()) {
            players.push(&s.actor);
        }
    }
    let folded: std::collections::HashSet<&str> = hand
        .steps
        .iter()
        .filter(|s| STREETS[..index].contains(&s.street.as_str()) && action(s) == "Se retira")
        .map(|s| s.actor.as_str())
        .collect();
    Some(
        players
            .into_iter()
            .filter(|p| !folded.contains(p))
            .collect(),
    )
}

fn table(hand: &Replay, kind: &str, arg: &str) -> bool {
    let street = if kind == "players" { "flop" } else { arg };
    let Some(live) = players_at(hand, street) else {
        return false;
    };
    if !live.contains(&hand.hero.as_str()) {
        return false;
    }
    match kind {
        "multiway" => live.len() >= 3,
        "headsUp" => live.len() == 2,
        _ => arg.parse::<usize>().is_ok_and(|n| live.len() == n),
    }
}

/// C-bet retrasada: el jugador hizo la última subida preflop, nadie apostó en el flop
/// (el jugador pasó) y en el turn el jugador fue el primero en apostar.
fn delayed_cbet(hand: &Replay) -> bool {
    let pre = hand.steps.iter().take_while(|s| s.street == "preflop");
    if pre
        .filter(|s| action(s) == "Sube")
        .last()
        .map(|s| s.actor.as_str())
        != Some(hand.hero.as_str())
    {
        return false;
    }
    let flop = hand
        .steps
        .iter()
        .filter(|s| s.street == "flop" && decision(s));
    let mut checked = false;
    for s in flop {
        if aggression(s) {
            return false;
        }
        checked |= s.actor == hand.hero && action(s) == "Pasa";
    }
    checked
        && hand
            .steps
            .iter()
            .find(|s| s.street == "turn" && s.actor == hand.hero && decision(s))
            .is_some_and(|s| action(s) == "Apuesta")
}

/// Ciega contra ciega: todos se retiran hasta la ciega pequeña, que entra (completa o sube), y el
/// jugador es una de las dos ciegas.
fn blind_vs_blind(hand: &Replay) -> bool {
    let blind = |name: &str| {
        hand.steps
            .iter()
            .find(|s| s.street == "preflop" && action(s) == name)
            .map(|s| s.actor.as_str())
    };
    let (Some(sb), Some(bb)) = (
        blind("Pone la ciega pequeña"),
        blind("Pone la ciega grande"),
    ) else {
        return false;
    };
    if hand.hero != sb && hand.hero != bb {
        return false;
    }
    for s in hand
        .steps
        .iter()
        .filter(|s| s.street == "preflop" && decision(s))
    {
        if s.actor == sb {
            return action(s) != "Se retira";
        }
        if action(s) != "Se retira" {
            return false;
        }
    }
    false
}

/// El bote antes del primer cobro, como el filtro de bote mínimo.
fn final_pot(hand: &Replay, kind: &str, arg: &str, bb: Option<f64>) -> bool {
    let (Some(unit), Some(pot)) = (
        bb,
        hand.steps
            .iter()
            .take_while(|s| s.action != "Cobra del bote")
            .last()
            .map(|s| s.pot),
    ) else {
        return false;
    };
    let n = arg.parse::<f64>().unwrap_or_default();
    if kind == "potGt" {
        pot / unit > n + 1e-8
    } else {
        pot / unit < n - 1e-8
    }
}

/// Escalera con estas cartas (el as también cuenta bajo).
fn straight(mask: u16) -> bool {
    let m = u32::from(mask) << 1 | u32::from(mask >> 12 & 1);
    m & m >> 1 & m >> 2 & m >> 3 & m >> 4 != 0
}
fn ranks(cards: &[cartas::Card]) -> u16 {
    cards.iter().fold(0, |m, c| m | 1 << c.0)
}

/// Proyecto de escalera en el flop o en el turn (falta una carta y la escalera no sería solo de la
/// mesa) que no se completó con las cartas propias en el river.
fn missed_straight(hole: &[cartas::Card], board: &[cartas::Card]) -> bool {
    if hole.len() != 2 || board.len() != 5 {
        return false;
    }
    let own = ranks(hole);
    let draw = |n: usize| {
        let table = ranks(&board[..n]);
        !straight(own | table)
            && (0..13).any(|r| straight(own | table | 1 << r) && !straight(table | 1 << r))
    };
    let table = ranks(board);
    (draw(3) || draw(4)) && !(straight(own | table) && !straight(table))
}

/// Proyectos en una calle con al menos una carta propia y sin la mano hecha: color (cuatro del mismo
/// palo), escalera (una carta la completa y no sería solo de la mesa), abierta (dos o más valores la
/// completan) o gutshot (uno solo).
fn draw(hole: &[cartas::Card], board: &[cartas::Card], kind: &str) -> bool {
    if !(3..=4).contains(&board.len()) {
        return false;
    }
    if kind == "flushDraw" {
        return hole
            .iter()
            .any(|h| hole.iter().chain(board).filter(|c| c.1 == h.1).count() == 4);
    }
    let own = ranks(hole);
    let table = ranks(board);
    if straight(own | table) {
        return false;
    }
    let outs = (0..13)
        .filter(|&r| straight(own | table | 1 << r) && !straight(table | 1 << r))
        .count();
    match kind {
        "oesd" => outs >= 2,
        "gutshot" => outs == 1,
        _ => outs >= 1,
    }
}

/// Hero call: el jugador pagó en el river, cobró el bote y tenía como mucho una pareja.
/// Hero fold: se retiró en el river frente a una apuesta con al menos dobles parejas que mejoran la
/// mesa en dos categorías o más (no basta con la pareja de la mesa).
fn river_decision(hand: &Replay, kind: &str, extras: Option<&Extras>) -> bool {
    use cartas::*;
    if extras.is_some_and(|e| !e.extra_boards.is_empty()) {
        return false;
    }
    let Some(last) = hand
        .steps
        .iter()
        .filter(|s| s.street == "river" && s.actor == hand.hero && decision(s))
        .last()
    else {
        return false;
    };
    let (Some(hole), Some(board)) = (parse_cards(&hand.hero_cards), parse_cards(&last.board))
    else {
        return false;
    };
    if hole.len() != 2 || board.len() != 5 {
        return false;
    }
    let all: Vec<Card> = hole.iter().chain(&board).copied().collect();
    let own = categoria(valor(&all));
    if kind == "riverBluff" {
        // Farol: apostó o subió en el river sin mejorar la mano de la mesa (como mucho, dobles parejas).
        return own <= DOBLE_PAR
            && own == categoria(valor(&board))
            && hand
                .steps
                .iter()
                .any(|s| s.street == "river" && s.actor == hand.hero && aggression(s));
    }
    if kind == "heroCall" {
        action(last) == "Iguala"
            && own <= PAR
            && hand
                .steps
                .iter()
                .any(|s| s.actor == hand.hero && s.action == "Cobra del bote")
    } else {
        action(last) == "Se retira" && own >= DOBLE_PAR && own >= categoria(valor(&board)) + 2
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
    // El último que apostó o subió en alguna calle anterior (el agresor que no siguió apostando).
    let mut aggressor: Option<&String> = None;
    for round in ["preflop", "flop", "turn", "river"] {
        let mut last: Option<&Step> = None;
        let mut checks = std::collections::HashSet::new();
        let mut facing_xr = false;
        let mut facing_cbet = false;
        let mut facing_probe = false;
        let mut facing_overbet = false;
        let mut own_aggression = false;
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
                        ("foldXR", "Se retira")
                            | ("callXR", "Iguala")
                            | ("raiseXR", "Sube")
                            | ("facingXR", "Se retira" | "Iguala" | "Sube")
                    )
                {
                    return true;
                }
                // Le resubieron: apostó o subió en esta calle y vuelve a decidir frente a una subida ajena.
                if kind == "facingRaise"
                    && own_aggression
                    && last.is_some_and(|a| a.actor != hand.hero && action(a) == "Sube")
                {
                    return true;
                }
                if kind == "xrCbet" && facing_cbet && checks.contains(&step.actor) && verb == "Sube"
                {
                    return true;
                }
                // Decide frente al probe o al overbet de un rival, sin otra subida en medio.
                if kind == "facingProbe" && facing_probe
                    || kind == "facingOverbet" && facing_overbet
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
            // Me pagaron: un rival iguala la última apuesta o subida del jugador en esta calle
            // (`shoveCalled`: esa apuesta o subida era all-in).
            if requested
                && (kind == "called" || kind == "shoveCalled")
                && !own
                && verb == "Iguala"
                && last.is_some_and(|l| {
                    l.actor == hand.hero
                        && aggression(l)
                        && (kind == "called" || l.action.ends_with(" (all-in)"))
                })
            {
                return true;
            }
            // Donk en contra: un rival apuesta primero en la calle cuando el jugador llevó la
            // iniciativa en la anterior y todavía no ha hablado en esta.
            if requested
                && kind == "facingDonk"
                && round != "preflop"
                && !own
                && verb == "Apuesta"
                && last.is_none()
                && prev == Some(&hand.hero)
                && !checks.contains(&hand.hero)
            {
                return true;
            }
            if aggression(step) {
                own_aggression |= own;
                facing_xr = !own
                    && verb == "Sube"
                    && checks.contains(&step.actor)
                    && last.is_some_and(|l| l.actor == hand.hero);
                facing_cbet = !own && verb == "Apuesta" && prev == Some(&step.actor);
                // Probe: en el turn o el river, tras una calle sin apuestas, apuesta primero
                // un rival que no era el agresor de antes.
                facing_probe = !own
                    && verb == "Apuesta"
                    && last.is_none()
                    && matches!(round, "turn" | "river")
                    && prev.is_none()
                    && aggressor.is_some_and(|a| a != &step.actor);
                // Overbet: una apuesta mayor que el bote que había antes de ella.
                let before = step.pot - step.amount;
                facing_overbet =
                    !own && verb == "Apuesta" && before > 0.0 && step.amount > before + 1e-8;
                last = Some(step);
            }
        }
        prev = last.map(|s| &s.actor);
        if prev.is_some() {
            aggressor = prev;
        }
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
    let board = table.clone();
    if matches!(kind, "flushDraw" | "straightDraw" | "oesd" | "gutshot") {
        return draw(&hole, &board, kind);
    }
    table.extend_from_slice(&hole);
    let value = valor(&table);
    let category = categoria(value);
    match kind {
        "set" => pair && category == TRIO && (value >> 16) & 15 == u32::from(hole[0].0),
        "flush" => category == COLOR,
        "aceHigh" => category == CARTA_ALTA && (value >> 16) & 15 == 12,
        "overpair" => pair && hole[0].0 > ranks[0] && category == PAR,
        // Dobles parejas con las dos cartas propias, trío con una carta propia y pareja en la mesa;
        // escalera y full que no están ya en la mesa sola.
        "twoPair" => !pair && category == DOBLE_PAR && hole.iter().all(|c| ranks.contains(&c.0)),
        "trips" => {
            !pair && category == TRIO && hole.iter().any(|c| u32::from(c.0) == (value >> 16) & 15)
        }
        "threeKind" => {
            category == TRIO && hole.iter().any(|c| u32::from(c.0) == (value >> 16) & 15)
        }
        "straight" => category == ESCALERA && !straight(self::ranks(&board)),
        "fullHouse" => category == FULL && (board.len() < 5 || categoria(valor(&board)) != FULL),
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
                || matches!(
                    kind,
                    "vsset"
                        | "vsflush"
                        | "vsPair"
                        | "missedFlush"
                        | "missedStraight"
                        | "missedDraw"
                )
        })
        .map(|s| &s.board)
    else {
        return false;
    };
    if kind == "missedStraight" || kind == "missedDraw" {
        let straight = cartas::parse_cards(&hand.hero_cards)
            .zip(cartas::parse_cards(board))
            .is_some_and(|(hole, table)| missed_straight(&hole, &table));
        if straight || kind == "missedStraight" {
            return straight;
        }
    }
    if kind == "missedFlush" || kind == "missedDraw" {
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
            "open" | "limper" | "vs3bet" | "raiseTo" | "cold3" | "fiveBet" | "jam3" | "jam4"
            | "defend" | "raisedAfterLimp" | "srp" | "uncontested" => {
                preflop(hand, kind, arg, bb, extra)
            }
            "set" | "overpair" | "topPair" | "secondPair" | "flush" | "aceHigh" | "vsPair"
            | "vsflush" | "vsset" | "missedFlush" | "missedStraight" | "missedDraw" | "twoPair"
            | "trips" | "threeKind" | "straight" | "fullHouse" => cards(hand, kind, arg, extra),
            // Un proyecto sin calle: en el flop o en el turn.
            "flushDraw" | "straightDraw" | "oesd" | "gutshot" => {
                if arg == "any" {
                    cards(hand, kind, "flop", extra) || cards(hand, kind, "turn", extra)
                } else {
                    cards(hand, kind, arg, extra)
                }
            }
            "fourBetPot" | "squeezePot" | "limpBehind" | "callRaise" | "limpCall" | "limpRaise"
            | "facingSqueeze" | "callSqueeze" | "foldSqueeze" | "callFourBet" => {
                preflop_pot(hand, kind)
            }
            // La mano terminó antes del flop para el jugador: se retiró preflop o no hubo flop.
            "noFlop" => {
                hand.steps.iter().any(|s| {
                    s.street == "preflop" && s.actor == hand.hero && action(s) == "Se retira"
                }) || !hand.steps.iter().any(|s| s.street == "flop")
            }
            "bvb" => blind_vs_blind(hand),
            "multiway" | "headsUp" | "players" => table(hand, kind, arg),
            "delayedCbet" => delayed_cbet(hand),
            "potGt" | "potLt" => final_pot(hand, kind, arg, bb),
            "heroCall" | "heroFold" | "riverBluff" => river_decision(hand, kind, extra),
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
    fn mesa(street: &str, actor: &str, action: &str, board: &[&str], pot: f64) -> Step {
        let mut s = step(street, actor, action, 0., pot);
        s.board = board.iter().map(|c| c.to_string()).collect();
        s
    }
    #[test]
    fn botes_de_squeeze_y_4bet_limp_detras_y_respuestas_a_la_subida() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "V", "Sube", 5., 8.),
            step("preflop", "S", "Iguala", 5., 13.),
            step("preflop", "H", "Sube", 20., 33.),
            step("preflop", "V", "Se retira", 0., 33.),
            step("preflop", "S", "Iguala", 15., 48.),
        ];
        assert!(hit(&h, "squeezePot"));
        assert!(!hit(&h, "fourBetPot"));
        assert!(!hit(&h, "callRaise"));
        h.steps = vec![
            step("preflop", "V", "Sube", 5., 8.),
            step("preflop", "H", "Sube", 15., 23.),
            step("preflop", "V", "Sube", 35., 58.),
            step("preflop", "H", "Iguala", 20., 78.),
        ];
        assert!(hit(&h, "fourBetPot"));
        assert!(!hit(&h, "squeezePot"));
        // Con un 5bet ya no es un bote 4bet.
        h.steps.insert(3, step("preflop", "H", "Sube", 80., 138.));
        assert!(!hit(&h, "fourBetPot"));
        h.steps = vec![
            step("preflop", "V", "Iguala", 2., 5.),
            step("preflop", "H", "Iguala", 2., 7.),
            step("preflop", "B", "Sube", 8., 15.),
            step("preflop", "V", "Se retira", 0., 15.),
            step("preflop", "H", "Iguala", 6., 21.),
        ];
        assert!(hit(&h, "limpBehind"));
        assert!(hit(&h, "limpCall"));
        assert!(hit(&h, "callRaise"));
        assert!(!hit(&h, "limpRaise"));
        h.steps[4].action = "Sube".into();
        assert!(hit(&h, "limpRaise"));
        assert!(!hit(&h, "limpCall"));
        // El primer limp no es un limp detrás.
        h.steps.remove(0);
        assert!(!hit(&h, "limpBehind"));
    }
    #[test]
    fn cuenta_los_jugadores_al_empezar_cada_calle_con_el_jugador_dentro() {
        let mut h = hand();
        let flop = ["Kc", "7d", "2s"];
        h.steps = vec![
            step("preflop", "V", "Sube", 5., 8.),
            step("preflop", "S", "Iguala", 5., 13.),
            step("preflop", "B", "Se retira", 0., 13.),
            step("preflop", "H", "Iguala", 5., 18.),
            mesa("flop", "V", "Pasa", &flop, 18.),
            mesa("flop", "S", "Pasa", &flop, 18.),
            mesa("flop", "H", "Pasa", &flop, 18.),
            mesa("turn", "V", "Apuesta", &["Kc", "7d", "2s", "3h"], 28.),
            mesa("turn", "S", "Se retira", &["Kc", "7d", "2s", "3h"], 28.),
            mesa("turn", "H", "Iguala", &["Kc", "7d", "2s", "3h"], 38.),
            mesa("river", "V", "Pasa", &["Kc", "7d", "2s", "3h", "9c"], 38.),
        ];
        assert!(hit(&h, "multiway:flop"));
        assert!(hit(&h, "players:3"));
        assert!(!hit(&h, "players:4"));
        assert!(!hit(&h, "headsUp:flop"));
        assert!(hit(&h, "multiway:turn"));
        assert!(hit(&h, "headsUp:river"));
        assert!(!hit(&h, "multiway:river"));
        // Si el jugador ya no está, el bote no es suyo.
        h.steps[3].action = "Se retira".into();
        assert!(!hit(&h, "multiway:flop"));
        // Una calle que no se jugó no cuenta.
        h.steps.truncate(7);
        assert!(!hit(&h, "headsUp:turn"));
    }
    #[test]
    fn la_cbet_retrasada_y_el_bote_final_siguen_su_criterio() {
        let mut h = hand();
        let flop = ["Kc", "7d", "2s"];
        let turn = ["Kc", "7d", "2s", "3h"];
        h.steps = vec![
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Iguala", 3., 11.),
            mesa("flop", "V", "Pasa", &flop, 11.),
            mesa("flop", "H", "Pasa", &flop, 11.),
            mesa("turn", "V", "Pasa", &turn, 11.),
            mesa("turn", "H", "Apuesta", &turn, 18.),
            mesa("turn", "V", "Iguala", &turn, 211.),
            step("river", "H", "Cobra del bote", 211., 0.),
        ];
        assert!(hit(&h, "delayedCbet"));
        // El bote final es el de antes de cobrarlo: 211 fichas con ciega grande de 2 son 105,5 bb.
        assert!(hit(&h, "potGt:105"));
        assert!(!hit(&h, "potGt:106"));
        assert!(hit(&h, "potLt:106"));
        assert!(!hit(&h, "potLt:105"));
        h.steps[3].action = "Apuesta".into();
        assert!(!hit(&h, "delayedCbet"));
        h.steps[3].action = "Pasa".into();
        h.steps[0].actor = "V".into();
        h.steps[1].actor = "H".into();
        assert!(!hit(&h, "delayedCbet"));
    }
    #[test]
    fn proyectos_y_manos_hechas_usan_las_cartas_propias() {
        let mut h = hand();
        h.hero_cards = vec!["9h".into(), "8h".into()];
        let con = |h: &mut Replay, board: &[&str], k: &str| {
            h.steps = vec![mesa("flop", "H", "Pasa", board, 10.)];
            hit(h, k)
        };
        assert!(con(&mut h, &["7c", "6d", "2s"], "oesd:flop"));
        assert!(con(&mut h, &["7c", "6d", "2s"], "straightDraw:flop"));
        assert!(!con(&mut h, &["7c", "6d", "2s"], "gutshot:flop"));
        assert!(con(&mut h, &["6c", "5d", "2s"], "gutshot:flop"));
        assert!(con(&mut h, &["Kh", "4h", "2s"], "flushDraw:flop"));
        assert!(con(&mut h, &["Kh", "4h", "2s"], "flushDraw:any"));
        assert!(!con(&mut h, &["Kh", "4h", "2h"], "flushDraw:flop"));
        assert!(con(&mut h, &["7c", "6d", "5s"], "straight:flop"));
        assert!(!con(&mut h, &["7c", "6d", "5s"], "oesd:flop"));
        assert!(con(&mut h, &["9c", "8d", "2s"], "twoPair:flop"));
        assert!(!con(&mut h, &["9c", "2d", "2s"], "twoPair:flop"));
        assert!(con(&mut h, &["9c", "9d", "2s"], "trips:flop"));
        assert!(con(&mut h, &["9c", "9d", "2s"], "threeKind:flop"));
        assert!(con(&mut h, &["9c", "9d", "8s"], "fullHouse:flop"));
        assert!(!con(&mut h, &["Ac", "Ad", "As"], "threeKind:flop"));
        h.hero_cards = vec!["7h".into(), "7d".into()];
        assert!(con(&mut h, &["7c", "Kd", "2s"], "threeKind:flop"));
        assert!(!con(&mut h, &["7c", "Kd", "2s"], "trips:flop"));
        // La escalera de la mesa no es del jugador.
        h.hero_cards = vec!["Ah".into(), "Ad".into()];
        h.steps = vec![mesa(
            "river",
            "H",
            "Pasa",
            &["5c", "6d", "7s", "8c", "9d"],
            10.,
        )];
        assert!(!hit(&h, "straight:river"));
    }
    #[test]
    fn el_proyecto_fallido_mira_el_river_y_no_la_mano_hecha() {
        let mut h = hand();
        h.hero_cards = vec!["9h".into(), "8h".into()];
        h.steps = vec![
            mesa("flop", "H", "Pasa", &["7c", "6d", "2s"], 10.),
            mesa("turn", "H", "Pasa", &["7c", "6d", "2s", "Kc"], 10.),
            mesa("river", "H", "Pasa", &["7c", "6d", "2s", "Kc", "2d"], 10.),
        ];
        assert!(hit(&h, "missedStraight"));
        assert!(hit(&h, "missedDraw"));
        assert!(!hit(&h, "missedFlush"));
        h.steps[2].board[4] = "5h".into();
        assert!(!hit(&h, "missedStraight"));
        assert!(!hit(&h, "missedDraw"));
    }
    #[test]
    fn hero_call_hero_fold_farol_y_resubidas_en_la_misma_calle() {
        let mut h = hand();
        let river = ["Kc", "7d", "2s", "3h", "9c"];
        h.hero_cards = vec!["7h".into(), "4d".into()];
        h.steps = vec![
            mesa("river", "V", "Apuesta", &river, 30.),
            mesa("river", "H", "Iguala", &river, 40.),
            step("river", "H", "Cobra del bote", 40., 0.),
        ];
        assert!(hit(&h, "heroCall"));
        h.steps.pop();
        assert!(!hit(&h, "heroCall"));
        // Hero fold: dobles parejas o más, dos categorías por encima de la mesa.
        h.hero_cards = vec!["Kh".into(), "7c".into()];
        h.steps = vec![
            mesa("river", "V", "Apuesta", &river, 30.),
            mesa("river", "H", "Se retira", &river, 30.),
        ];
        assert!(hit(&h, "heroFold"));
        h.hero_cards = vec!["Kh".into(), "4c".into()];
        assert!(!hit(&h, "heroFold"));
        // Farol: apuesta en el river sin mejorar la mesa.
        h.hero_cards = vec!["Ah".into(), "Qd".into()];
        h.steps = vec![
            mesa("river", "H", "Apuesta", &river, 30.),
            mesa("river", "V", "Iguala", &river, 40.),
        ];
        assert!(hit(&h, "riverBluff"));
        assert!(hit(&h, "called:river"));
        h.hero_cards = vec!["Kh".into(), "Qd".into()];
        assert!(!hit(&h, "riverBluff"));
        // Un check-raise pagado también es «me pagaron».
        h.steps = vec![
            mesa("river", "H", "Pasa", &river, 30.),
            mesa("river", "V", "Apuesta", &river, 40.),
            mesa("river", "H", "Sube", &river, 70.),
            mesa("river", "V", "Iguala", &river, 90.),
        ];
        assert!(hit(&h, "called:river"));
        assert!(!hit(&h, "facingRaise:river"));
        // Le resubieron: apostó y vuelve a decidir frente a una subida.
        h.steps = vec![
            mesa("flop", "H", "Apuesta", &["Kc", "7d", "2s"], 14.),
            mesa("flop", "V", "Sube", &["Kc", "7d", "2s"], 30.),
            mesa("flop", "H", "Se retira", &["Kc", "7d", "2s"], 30.),
        ];
        assert!(hit(&h, "facingRaise:flop"));
        assert!(hit(&h, "facingRaise:any"));
        assert!(!hit(&h, "facingRaise:turn"));
        h.steps[0].action = "Pasa".into();
        assert!(!hit(&h, "facingRaise:flop"));
    }
    #[test]
    fn me_pagaron_en_preflop_y_all_in_pagado() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Iguala", 5., 13.),
            mesa("flop", "V", "Pasa", &["Kc", "7d", "2s"], 13.),
            mesa("flop", "H", "Apuesta (all-in)", &["Kc", "7d", "2s"], 27.),
            mesa("flop", "V", "Se retira", &["Kc", "7d", "2s"], 27.),
        ];
        assert!(hit(&h, "called:preflop"));
        assert!(hit(&h, "called:any"));
        assert!(!hit(&h, "called:flop"));
        // El all-in no se pagó: el call fue a la subida preflop.
        assert!(!hit(&h, "shoveCalled:any"));
        h.steps[4].action = "Iguala".into();
        assert!(hit(&h, "shoveCalled:flop"));
        assert!(hit(&h, "shoveCalled:any"));
        assert!(!hit(&h, "shoveCalled:preflop"));
        // Un limp pagado no es «me pagaron».
        h.steps[0].action = "Iguala".into();
        assert!(!hit(&h, "called:preflop"));
    }
    #[test]
    fn probe_y_overbet_en_contra() {
        let mut h = hand();
        let flop = ["Kc", "7d", "2s"];
        let turn = ["Kc", "7d", "2s", "9h"];
        let apuesta = |actor: &str, action: &str, amount: f64, pot: f64| {
            let mut s = mesa("turn", actor, action, &turn, pot);
            s.amount = amount;
            s
        };
        h.steps = vec![
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Iguala", 5., 13.),
            mesa("flop", "V", "Pasa", &flop, 13.),
            mesa("flop", "H", "Pasa", &flop, 13.),
            apuesta("V", "Apuesta", 7., 20.),
            apuesta("H", "Iguala", 7., 27.),
        ];
        // El flop se pasó entero y el rival, que no era el agresor, apuesta primero en el turn.
        assert!(hit(&h, "facingProbe:turn"));
        assert!(hit(&h, "facingProbe:any"));
        assert!(!hit(&h, "facingProbe:river"));
        // 7 en un bote de 13 no es overbet; 20 sí.
        assert!(!hit(&h, "facingOverbet:any"));
        h.steps[4] = apuesta("V", "Apuesta", 20., 33.);
        h.steps[5] = apuesta("H", "Iguala", 20., 53.);
        assert!(hit(&h, "facingOverbet:turn"));
        assert!(hit(&h, "facingOverbet:any"));
        assert!(!hit(&h, "facingOverbet:flop"));
        // Si hubo c-bet en el flop, la apuesta del turn no es un probe.
        h.steps[3] = mesa("flop", "H", "Apuesta", &flop, 20.);
        h.steps.insert(4, mesa("flop", "V", "Iguala", &flop, 27.));
        assert!(!hit(&h, "facingProbe:any"));
        // El agresor que pasó el flop y apuesta el turn hace una c-bet retrasada, no un probe.
        h.steps.remove(4);
        h.steps[3] = mesa("flop", "H", "Pasa", &flop, 13.);
        h.steps[0].actor = "V".into();
        h.steps[1].actor = "H".into();
        assert!(!hit(&h, "facingProbe:turn"));
        // El overbet propio no es un overbet en contra.
        h.steps[4] = apuesta("H", "Apuesta", 20., 33.);
        h.steps[5] = apuesta("V", "Iguala", 20., 53.);
        assert!(!hit(&h, "facingOverbet:any"));
        assert!(
            valid("facingProbe:turn") && !valid("facingProbe:flop") && valid("facingOverbet:flop")
        );
    }
    #[test]
    fn donk_en_contra_squeeze_enfrentado_y_call_al_4bet() {
        let mut h = hand();
        let flop = ["Kc", "7d", "2s"];
        h.steps = vec![
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Iguala", 5., 13.),
            mesa("flop", "V", "Apuesta", &flop, 20.),
            mesa("flop", "H", "Iguala", &flop, 27.),
        ];
        assert!(hit(&h, "facingDonk:flop"));
        assert!(hit(&h, "facingDonk:any"));
        // Si el jugador pasó antes, la apuesta del rival no es un donk.
        h.steps.insert(2, mesa("flop", "H", "Pasa", &flop, 13.));
        assert!(!hit(&h, "facingDonk:any"));
        // Sin la iniciativa preflop tampoco.
        h.steps.remove(2);
        h.steps[0].actor = "V".into();
        h.steps[1].actor = "H".into();
        assert!(!hit(&h, "facingDonk:flop"));
        h.steps = vec![
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "S", "Iguala", 5., 13.),
            step("preflop", "V", "Sube", 20., 33.),
            step("preflop", "H", "Iguala", 15., 48.),
        ];
        assert!(hit(&h, "facingSqueeze"));
        assert!(hit(&h, "callSqueeze"));
        assert!(!hit(&h, "foldSqueeze"));
        h.steps[3].action = "Se retira".into();
        assert!(hit(&h, "foldSqueeze"));
        // El que pagó la apertura también enfrenta el squeeze.
        h.steps[0].actor = "S".into();
        h.steps[1].actor = "H".into();
        h.steps[3].actor = "S".into();
        h.steps.push(step("preflop", "H", "Iguala", 15., 63.));
        assert!(hit(&h, "callSqueeze"));
        // Sin call entre la apertura y el 3bet no hay squeeze.
        h.steps = vec![
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Sube", 15., 23.),
            step("preflop", "H", "Iguala", 10., 33.),
        ];
        assert!(!hit(&h, "facingSqueeze"));
        h.steps = vec![
            step("preflop", "V", "Sube", 5., 8.),
            step("preflop", "H", "Sube", 15., 23.),
            step("preflop", "V", "Sube", 35., 58.),
            step("preflop", "H", "Iguala", 20., 78.),
        ];
        assert!(hit(&h, "callFourBet"));
        h.steps[3].action = "Se retira".into();
        assert!(!hit(&h, "callFourBet"));
    }
    #[test]
    fn sin_ver_el_flop_y_ciega_contra_ciega() {
        let mut h = hand();
        h.steps = vec![
            step("preflop", "S", "Pone la ciega pequeña", 1., 1.),
            step("preflop", "B", "Pone la ciega grande", 2., 3.),
            step("preflop", "H", "Se retira", 0., 3.),
            step("preflop", "V", "Se retira", 0., 3.),
            step("preflop", "S", "Sube", 5., 8.),
            step("preflop", "B", "Iguala", 4., 12.),
            mesa("flop", "S", "Pasa", &["Kc", "7d", "2s"], 12.),
        ];
        assert!(hit(&h, "noFlop"));
        assert!(!hit(&h, "bvb"));
        h.hero = "B".into();
        assert!(hit(&h, "bvb"));
        assert!(!hit(&h, "noFlop"));
        h.hero = "S".into();
        assert!(hit(&h, "bvb"));
        // Si alguien entra antes de la ciega pequeña, ya no es ciega contra ciega.
        h.steps[3].action = "Iguala".into();
        assert!(!hit(&h, "bvb"));
        // Sin flop, nadie vio el flop.
        h.steps.truncate(6);
        assert!(hit(&h, "noFlop"));
    }
    #[test]
    fn los_detalles_nuevos_solo_aceptan_sus_argumentos() {
        for k in [
            "fourBetPot",
            "squeezePot",
            "delayedCbet",
            "limpBehind",
            "callRaise",
            "limpCall",
            "limpRaise",
            "missedStraight",
            "missedDraw",
            "heroCall",
            "heroFold",
            "riverBluff",
            "multiway:turn",
            "headsUp:river",
            "players:3",
            "potGt:100",
            "potLt:15",
            "twoPair:last",
            "threeKind:flop",
            "flushDraw:any",
            "gutshot:turn",
            "facingXR:any",
            "facingRaise:flop",
        ] {
            assert!(valid(k), "{k}");
        }
        for k in [
            "fourBetPot:flop",
            "multiway:preflop",
            "headsUp",
            "players:2",
            "players:10",
            "potGt:",
            "potGt:-5",
            "flushDraw:river",
            "oesd:last",
            "facingRaise:preflop",
            "riverBluff:river",
        ] {
            assert!(!valid(k), "{k}");
        }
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
    fn el_3bet_del_rival_se_busca_por_su_posicion() {
        // CO (H) abre, el BTN (V) hace 3bet, las ciegas se retiran y H paga.
        let mut h = hand();
        h.steps = vec![
            step("preflop", "S", "Pone la ciega pequeña", 1., 1.),
            step("preflop", "B", "Pone la ciega grande", 2., 3.),
            step("preflop", "H", "Sube", 5., 8.),
            step("preflop", "V", "Sube", 15., 23.),
            step("preflop", "S", "Se retira", 0., 23.),
            step("preflop", "B", "Se retira", 0., 23.),
            step("preflop", "H", "Iguala", 10., 33.),
        ];
        let mut extras = Extras {
            button_seat: 2,
            ..Default::default()
        };
        extras.players.resize_with(4, Default::default);
        for (player, position) in extras.players.iter_mut().zip(["CO", "BTN", "SB", "BB"]) {
            player.position = position.into();
        }
        let con = |h: &Replay, k: &str| {
            assert!(valid(k));
            matches(h, Some(2.), Some(&extras), None, &[k.to_string()])
        };
        assert!(con(&h, "vs3bet:btn"));
        assert!(!con(&h, "vs3bet:co"));
        assert!(!con(&h, "vs3bet:sb"));
        // La apertura fue propia: no es «vs open» de nadie.
        assert!(!con(&h, "open:btn"));
        // La SB también decide frente a ese 3bet, aunque llegue en frío.
        h.hero = "S".into();
        assert!(con(&h, "vs3bet:btn"));
        // El que abre y luego enfrenta el 3bet de otro: la BB resube y el BTN decide.
        h.hero = "V".into();
        h.steps = vec![
            step("preflop", "S", "Pone la ciega pequeña", 1., 1.),
            step("preflop", "B", "Pone la ciega grande", 2., 3.),
            step("preflop", "H", "Se retira", 0., 3.),
            step("preflop", "V", "Sube", 5., 8.),
            step("preflop", "S", "Se retira", 0., 8.),
            step("preflop", "B", "Sube", 18., 26.),
            step("preflop", "V", "Se retira", 0., 26.),
        ];
        assert!(con(&h, "vs3bet:bb"));
        assert!(!con(&h, "vs3bet:btn"));
        // Quien se retiró antes de la apertura no enfrentó el 3bet.
        h.hero = "H".into();
        assert!(!con(&h, "vs3bet:bb"));
        assert!(!valid("vs3bet"));
        assert!(!valid("vs3bet:hj"));
        assert!(!valid("vs3bet:btn:2"));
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
