//! La familia de texto tipo PokerStars (GGPoker, PokerStars, CoinPoker, WPN/ACR).
//! Las líneas son `&str` del texto de la mano; cada patrón es un comparador escrito a mano
//! (sin expresiones regulares) que prueba las alternativas en orden.

use super::builder::*;
use super::tnames::{gg_tournament_info, speed_of};
use super::util::*;
use crate::util::{days0001_from_civil, isoformat_offset, isoformat_utc, round10, fsum, MICROS_PER_DAY};
use crate::modelo::*;
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialect {
    GG,
    PokerStars,
    Coin,
    WPN,
}

pub struct StarsParser<'a> {
    d: Dialect,
    lines: Vec<Cow<'a, str>>,
    b: HandBuilder,
    names: Vec<usize>,
    explicit_uncalled: bool,
    summary_won: Vec<(String, f64)>,
    summary_shows: Vec<(String, Vec<String>)>,
    // GG
    flipout: bool,
    header_ante: bool,
    flipout_name: bool,
    // Coin
    itemized: bool,
    // WPN
    text_total: Option<f64>,
    collected_lines: bool,
    /// líneas de jugadores conocidos que no se entendieron
    avisos: super::Avisos,
}

// ------------------------------------------------------------------ matchers
/// Líneas de un jugador que no cambian la mano (charla, conexión, mesa, cartas que no se
/// muestran...): no cuentan como «no reconocidas». Ojo: no agregar líneas que mueven dinero y
/// el lector no lee (el `cashed out` de PokerStars, por ejemplo): esas tienen que contarse.
fn linea_sin_efecto(rest: &str) -> bool {
    const EMPIEZA: [&str; 34] = [
        "mucks",
        "doesn't show",
        "does not show",
        "did not show",
        "said, ",
        "says, ",
        "is sitting out",
        "sits out",
        "sitting out",
        "is sitting in",
        "sits in",
        "has timed out",
        "timed out",
        "is timed out",
        "is disconnected",
        "is connected",
        "has returned",
        "has reconnected",
        "joins the table",
        "leaves the table",
        "left the table",
        "will be allowed to play",
        "was removed from the table",
        "re-buys",
        "rebuys",
        "takes the add-on",
        "adds ",
        "has requested",
        "is allowed",
        "Chooses to EV Cashout",
        "chooses to",
        "is all-in",
        "stands up",
        // `P finished the tournament` (sin puesto): solo avisa que quedó eliminado; las
        // variantes con puesto o premio (`... in 3rd place`, `wins the tournament`) se leen arriba
        "finished the tournament",
    ];
    rest.is_empty() || EMPIEZA.iter().any(|e| rest.starts_with(e))
}

/// `^Table '([^']*)' (\d+)-max(?: \(Play Money\))? Seat #(\d+) is the button`
fn table_line(l1: &str, play_money: bool) -> Option<(&str, &str, &str)> {
    let r = l1.strip_prefix("Table '")?;
    let q = r.find('\'')?;
    let name = &r[..q];
    let r = r[q..].strip_prefix("' ")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let size = &r[..n];
    let r = r[n..].strip_prefix("-max")?;
    if play_money {
        if let Some(x) = r.strip_prefix(" (Play Money)") {
            if let Some(v) = seat_tail(x) {
                return Some((name, size, v));
            }
        }
    }
    seat_tail(r).map(|v| (name, size, v))
}

/// ` Seat #(\d+) is the button` -> digits
fn seat_tail(s: &str) -> Option<&str> {
    let r = s.strip_prefix(" Seat #")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    r[n..].strip_prefix(" is the button")?;
    Some(&r[..n])
}

/// Seat line: `^Seat (\d+): (.*) \([$€£¥₮]?(NUM)(?: in chips)?(?:, ([^)]*))?\)(.*)$`
fn seat_re(ln: &str) -> Option<(&str, &str, &str, &str, &str)> {
    let r = ln.strip_prefix("Seat ")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let seat = &r[..n];
    let body = r[n..].strip_prefix(": ")?;
    let bb = body.as_bytes();
    // greedy (.*): rightmost " (" first
    let mut p = body.len();
    while p > 0 {
        p -= 1;
        if bb[p] != b' ' || bb.get(p + 1) != Some(&b'(') {
            continue;
        }
        let name = &body[..p];
        let mut inner = &body[p + 2..];
        if let Some(c) = inner.chars().next() {
            if matches!(c, '$' | '€' | '£' | '¥' | '₮') {
                inner = &inner[c.len_utf8()..];
            }
        }
        for l in num_cands(inner) {
            let numstr = &inner[..l];
            let after = &inner[l..];
            let chips_opts: [Option<&str>; 2] = [after.strip_prefix(" in chips"), Some(after)];
            for a2 in chips_opts.into_iter().flatten() {
                // optional ", ([^)]*)"
                if let Some(x) = a2.strip_prefix(", ") {
                    if let Some(q) = x.find(')') {
                        return Some((seat, name, numstr, &x[..q], &x[q + 1..]));
                    }
                }
                if let Some(t) = a2.strip_prefix(')') {
                    return Some((seat, name, numstr, "", t));
                }
            }
        }
    }
    None
}

/// search `(NUM) bounty` in s
fn bounty_search(s: &str) -> Option<&str> {
    let b = s.as_bytes();
    for p in 0..b.len() {
        if !(b[p].is_ascii_digit() || b[p] == b',') {
            continue;
        }
        for l in num_cands(&s[p..]) {
            if s[p + l..].starts_with(" bounty") {
                return Some(&s[p..p + l]);
            }
        }
    }
    None
}

/// search `side[ -]pot[ -]?(\d+)` in s
fn side_pot_search(s: &str) -> Option<&str> {
    let mut from = 0;
    while let Some(p) = s[from..].find("side") {
        let a = from + p;
        let r = &s[a + 4..];
        let rb = r.as_bytes();
        if matches!(rb.first(), Some(b' ') | Some(b'-')) && r[1..].starts_with("pot") {
            let mut x = &r[4..];
            if matches!(x.as_bytes().first(), Some(b' ') | Some(b'-')) {
                let n = digits_len(&x[1..]);
                if n > 0 {
                    return Some(&x[1..1 + n]);
                }
            }
            x = &r[4..];
            let n = digits_len(x);
            if n > 0 {
                return Some(&x[..n]);
            }
        }
        from = a + 1;
    }
    None
}

/// Summary seat line -> (seat, name)
fn summary_seat_re(ln: &str) -> Option<(&str, &str)> {
    let r = ln.strip_prefix("Seat ")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let seat = &r[..n];
    let body = r[n..].strip_prefix(": ")?;
    const KW: [&str; 8] = ["showed", "folded", "mucked", "won", "collected", "did not show", "didn't show", "lost"];
    // El nombre no puede cruzar un salto de línea. Buscarlo una sola vez evita recorrer
    // de nuevo el prefijo en cada carácter (cuadrático con una línea de varios MB).
    let newline = body.find('\n').unwrap_or(body.len());
    for (e, c) in body.char_indices().skip(1).chain(std::iter::once((body.len(), ' '))) {
        let _ = c;
        if e > newline {
            return None;
        }
        let mut t = &body[e..];
        loop {
            if let Some(x) = t.strip_prefix(" (button)").or_else(|| t.strip_prefix(" (small blind)")).or_else(|| t.strip_prefix(" (big blind)")) {
                t = x;
            } else {
                break;
            }
        }
        if let Some(x) = t.strip_prefix(' ') {
            if KW.iter().any(|k| x.starts_with(k)) {
                return Some((seat, &body[..e]));
            }
        }
    }
    None
}

/// search ` (?:won|collected) \(?(NUM)\)?` in ln
fn won_search(ln: &str) -> Option<&str> {
    let b = ln.as_bytes();
    for p in memchr::memchr_iter(b' ', b) {
        let r = &ln[p + 1..];
        let r = if let Some(x) = r.strip_prefix("won ") {
            x
        } else if let Some(x) = r.strip_prefix("collected ") {
            x
        } else {
            continue;
        };
        let r = r.strip_prefix('(').unwrap_or(r);
        let l = num_greedy(r);
        if l > 0 {
            return Some(&r[..l]);
        }
        // `\(?` without the paren: NUM would have to start at '(' -> impossible
    }
    None
}

/// Multi-table tournament: any table but number 1, or a name that only multi-table events use.
pub(crate) fn multi_table(table_number: i64, name: &str) -> bool {
    if table_number != 1 {
        return true;
    }
    let l = name.to_lowercase();
    ["gtd", "bounty", "mystery", "rebuy", "turbo", "knockout", "hyper"].iter().any(|w| l.contains(w))
}

/// Average starting stack (plain double accumulation in seat order).
pub(crate) fn avg_stack(b: &HandBuilder) -> R<i64> {
    let mut ps: Vec<&Player> = b.live_slots().map(|(_, s)| &s.p).collect();
    if ps.is_empty() {
        return Ok(0);
    }
    ps.sort_by_key(|p| p.seat);
    let mut acc = 0.0f64;
    for p in &ps {
        acc += p.stack;
    }
    let v = acc / ps.len() as f64;
    if !v.is_finite() {
        return perr("cannot convert float to integer");
    }
    Ok(v.trunc() as i64)
}

pub(crate) fn new_tournament(site_id: u16, tid: i64) -> Tournament {
    Tournament { site_id, id: tid, speed: "regular".into(), ..Default::default() }
}

fn date_iso(s: &str) -> R<(usize, String)> {
    match match_ymd_hms(s) {
        Some((l, f)) => Ok((l, ymd_hms_iso(f)?)),
        None => perr("date"),
    }
}

/// US Eastern (America/New_York) local wall time -> UTC micros, zoneinfo fold=0 semantics.
pub(crate) fn eastern_to_utc(us_local: i64, y: i64) -> i64 {
    let dow = |days: i64| -> i64 { (days + 1).rem_euclid(7) }; // 0001-01-01 is Monday -> 0=Sunday
    let nth_sunday = |m: u32, n: i64| -> i64 {
        let d1 = days0001_from_civil(y, m, 1);
        let first = d1 + (7 - dow(d1)) % 7;
        first + 7 * (n - 1)
    };
    let last_sunday = |m: u32| -> i64 {
        let dl = days0001_from_civil(y, m + 1, 1) - 1;
        dl - dow(dl)
    };
    let (start, end) = if y >= 2007 {
        (nth_sunday(3, 2), nth_sunday(11, 1))
    } else {
        (nth_sunday(4, 1), last_sunday(10))
    };
    let h = 3_600_000_000i64;
    let s = start * MICROS_PER_DAY + 3 * h; // gap [2:00,3:00) -> standard time (fold=0)
    let e = end * MICROS_PER_DAY + 2 * h; // ambiguous [1:00,2:00) -> DST (fold=0)
    let off = if us_local >= s && us_local < e { 4 } else { 5 };
    us_local + off * h
}

// ------------------------------------------------------------------ parser
impl<'a> StarsParser<'a> {
    pub fn new(d: Dialect, text: &'a str) -> Self {
        let site = match d {
            Dialect::GG => "GGPoker",
            Dialect::PokerStars => "PokerStars",
            Dialect::Coin => "CoinPoker",
            Dialect::WPN => "WPN",
        };
        let mut lines: Vec<Cow<'a, str>> = Vec::with_capacity(64);
        // los historiales reales terminan algunas líneas con un espacio (PokerStars:
        // `P: folds `, `P: checks `): fuera los espacios y tabuladores del final de toda línea
        for ln in text.split('\n') {
            lines.push(Cow::Borrowed(ln.trim_end_matches(['\r', ' ', '\t'])));
        }
        while let Some(l) = lines.last() {
            if strip_ws(l).is_empty() {
                lines.pop();
            } else {
                break;
            }
        }
        let mut b = HandBuilder::new(site);
        // GG cash writes amounts with the currency sign ("$0.05"), like PokerStars: strip it
        // from every line after the header (GG tournaments use bare chip counts)
        // GG cash: "Poker Hand #RC123: Hold'em No Limit ($0.05/$0.1) ..." (no ": Tournament #")
        let gg_cash = d == Dialect::GG
            && lines.first().is_some_and(|l| {
                let r = l.strip_prefix("Poker Hand #").unwrap_or(l);
                let r = r.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
                !r.starts_with(": Tournament #")
            });
        if d == Dialect::PokerStars || gg_cash {
            if d == Dialect::PokerStars {
                b.site_id = 1;
            }
            for ln in lines.iter_mut().skip(2) {
                if let Some(s) = strip_money(ln) {
                    *ln = Cow::Owned(s);
                }
            }
        }
        StarsParser {
            d,
            lines,
            b,
            names: Vec::new(),
            explicit_uncalled: false,
            summary_won: Vec::new(),
            summary_shows: Vec::new(),
            flipout: false,
            header_ante: false,
            flipout_name: false,
            itemized: false,
            text_total: None,
            collected_lines: false,
            avisos: Default::default(),
        }
    }

    fn sep(&self) -> &'static str {
        if self.d == Dialect::WPN { " " } else { ": " }
    }

    fn show_after_fold(&self) -> bool {
        self.d == Dialect::WPN
    }

    /// Como `parse`, con los avisos de la mano (líneas de jugadores que no se entendieron).
    pub fn parse_con_avisos(mut self) -> R<(Hand, super::Avisos)> {
        let lines = std::mem::take(&mut self.lines);
        if lines.len() < 3 {
            return perr("truncated hand");
        }
        self.parse_header(&lines[0], &lines[1])?;
        self.b.bb_level = self.b.bb;
        let n = lines.len();
        let mut i = 2;
        while i < n {
            let ln: &str = &lines[i];
            if !ln.starts_with("Seat ") {
                break;
            }
            if let Some((seat, name, numstr, extra, tail)) = seat_re(ln) {
                let seat: i32 = seat.parse().map_err(|_| ParseError("seat".into()))?;
                let stack = num(numstr)?;
                self.seat_line(seat, name, stack, extra, tail)?;
            }
            i += 1;
        }
        // names sorted by length desc (stable)
        let mut names: Vec<usize> = self.b.live_slots().map(|(i, _)| i).collect();
        names.sort_by_key(|&i| std::cmp::Reverse(self.b.slots[i].p.name.chars().count()));
        self.names = names;
        let mut in_summary = false;
        for ln in &lines[i..] {
            let ln: &str = ln;
            if ln.is_empty() {
                continue;
            }
            if in_summary {
                self.summary_line(ln)?;
                continue;
            }
            if let Some(r) = ln.strip_prefix("*** ") {
                if r.starts_with("SUMMARY") {
                    in_summary = true;
                    continue;
                }
                // Run It Twice / Thrice (GG): "*** FIRST TURN ***" is the hand's street;
                // "*** SECOND ..." / "*** THIRD ..." only deal the other runs' boards
                let (run, r) = if let Some(x) = r.strip_prefix("FIRST ") {
                    (1, x)
                } else if let Some(x) = r.strip_prefix("SECOND ") {
                    (2, x)
                } else if let Some(x) = r.strip_prefix("THIRD ") {
                    (3, x)
                } else {
                    (0, r)
                };
                let st = if r.starts_with("FLOP ***") {
                    1
                } else if r.starts_with("TURN ***") {
                    2
                } else if r.starts_with("RIVER ***") {
                    3
                } else {
                    0
                };
                if st > 0 {
                    let mut board = Vec::new();
                    for inner in brackets(ln) {
                        board.extend(cards_of(inner));
                    }
                    if run >= 2 {
                        let k = run - 2;
                        while self.b.extra_boards.len() <= k {
                            self.b.extra_boards.push(Vec::new());
                        }
                        self.b.extra_boards[k] = board;
                    } else {
                        self.b.new_street(st);
                        self.b.board = board;
                    }
                }
                continue;
            }
            if let Some(rest) = ln.strip_prefix("Dealt to ") {
                if let Some((a, inner)) = bracket(rest) {
                    let name = strip_ws(&rest[..a]);
                    let cs = cards_of(inner);
                    self.b.hole_cards(name, cs);
                }
                continue;
            }
            if ln.starts_with("Uncalled bet") {
                if let Some((numstr, name)) = uncalled_re(ln) {
                    self.explicit_uncalled = true;
                    let v = num(numstr)?;
                    self.b.uncalled(name, v, false);
                }
                continue;
            }
            if ln.starts_with("Main pot")
                || ln.starts_with("Side pot")
                || ln.starts_with("Total pot")
                || ln.starts_with("Board ")
                || ln.starts_with("Game ended")
            {
                continue;
            }
            if let Some(x) = ln.strip_prefix("Cash Drop to Pot") {
                self.cash_drop(x)?;
                continue;
            }
            if let Some((who, rest)) = self.split_actor(ln) {
                self.action(who, rest)?;
            } else if ln.contains(" elimin") {
                self.bounty_line(ln)?;
            }
        }
        if !in_summary {
            return perr("missing hand summary");
        }
        if matches!(self.d, Dialect::GG | Dialect::PokerStars) && self.b.won.is_empty() {
            for (name, amount) in &self.summary_won {
                self.b.collect(name, *amount, None);
            }
        }
        self.finish()?;
        let collected = if self.d == Dialect::WPN { Some(fsum(self.b.won.iter().map(|e| e.1))) } else { None };
        let mut h = self.b.build()?;
        if self.d == Dialect::WPN {
            let winners: Vec<usize> = (0..h.players.len()).filter(|&i| h.players[i].won != 0.0).collect();
            if let (Some(tt), Some(c)) = (self.text_total, collected) {
                if winners.len() == 1 && self.collected_lines && (tt - c).abs() > 0.005 {
                    let inv_bb = if h.bb != 0.0 { 1.0 / h.bb } else { 0.0 };
                    let tp = h.total_pot;
                    let p = &mut h.players[winners[0]];
                    p.won = tp;
                    p.won_pots = None;
                    p.won_bb = p.won * inv_bb;
                    p.net = p.won - p.invested;
                    h.rake = 0.0;
                }
            }
        }
        Ok((h, self.avisos))
    }

    fn split_actor<'l>(&self, ln: &'l str) -> Option<(&'l str, &'l str)> {
        let sep = self.sep();
        for &i in &self.names {
            let nm = &self.b.slots[i].p.name;
            if ln.starts_with(nm.as_str()) {
                let r = &ln[nm.len()..];
                if let Some(x) = r.strip_prefix(sep) {
                    return Some((&ln[..nm.len()], x));
                }
                if let Some(x) = r.strip_prefix(' ') {
                    return Some((&ln[..nm.len()], x));
                }
            }
        }
        None
    }

    fn seat_line(&mut self, seat: i32, name: &str, stack: f64, extra: &str, tail: &str) -> R<()> {
        if tail.contains("out of hand") {
            return Ok(());
        }
        let bounty = match bounty_search(extra) {
            Some(s) => num(s)?,
            None => 0.0,
        };
        if self.b.slots.len() >= MAX_JUGADORES && !self.b.has(name) {
            return perr(format!("more than {MAX_JUGADORES} players in the hand"));
        }
        self.b.add_player(seat, name, stack, tail.contains("sitting out"), bounty);
        Ok(())
    }

    fn action(&mut self, who: &str, rest: &str) -> R<()> {
        // `P: folds [Ah Kd]` (o una sola carta, `folds [Ah]`): se retira enseñando sus cartas.
        // Es un fold en cualquier calle; las cartas se guardan como enseñadas, pero el jugador
        // no llega al showdown (las stats lo deciden por el fold, no por las cartas).
        if let Some(inner) = rest.strip_prefix("folds [").and_then(|x| x.strip_suffix(']')) {
            self.action(who, "folds")?;
            // `show` descarta las cartas que no son válidas
            self.b.show(who, &cards_of(inner), true);
            return Ok(());
        }
        if self.d == Dialect::GG && rest == "folds" {
            if let Some(i) = self.b.idx(who) {
                if self.b.slots[i].remaining <= 1e-9 {
                    self.b.slots[i].sitting_out = true;
                }
            }
        }
        let mut rest = rest;
        if let Some(x) = rest.strip_suffix(" and is all-in") {
            rest = x;
        } else if let Some(x) = rest.strip_suffix(" ALLIN") {
            rest = x;
        }
        let b = &mut self.b;
        if rest == "folds" {
            b.fold(who)?;
        } else if rest == "checks" {
            b.check(who)?;
        } else if let Some(x) = rest.strip_prefix("calls ") {
            let v = num(x)?;
            b.call(who, v)?;
        } else if let Some(x) = rest.strip_prefix("bets ") {
            let v = num(x)?;
            b.bet(who, v)?;
        } else if let Some(x) = rest.strip_prefix("raises ") {
            let mut parts = x.split(" to ");
            let p0 = parts.next().unwrap_or("");
            let p1 = parts.next();
            let p2 = parts.next();
            match (p1, p2) {
                (Some(t), None) => {
                    let v = num(t)?;
                    b.raise_to(who, v)?;
                }
                _ => {
                    let v = num(p0)?;
                    b.raise_added(who, v)?;
                }
            }
        } else if let Some(x) = rest.strip_prefix("posts ") {
            self.post(who, x)?;
        } else if let Some(x) = rest.strip_prefix("collected ") {
            // `collected (NUM) from (.*)$`
            for l in num_cands(x) {
                if let Some(src) = x[l..].strip_prefix(" from ") {
                    if src.contains('\n') {
                        break;
                    }
                    let v = num(&x[..l])?;
                    self.collected(who, v, src);
                    break;
                }
            }
        } else if rest.starts_with("shows [") {
            let (_, inner) = bracket(rest).ok_or_else(|| ParseError("'NoneType' object has no attribute 'group'".into()))?;
            let cs = cards_of(inner);
            if cs.iter().any(|c| c == "-") {
                return Ok(());
            }
            let saf = self.show_after_fold();
            self.b.show(who, &cs, saf);
        } else if let Some(x) = rest.strip_prefix("ALLIN ") {
            let v = num(x)?;
            b.allin_added(who, v)?;
        } else if let Some(x) = rest.strip_prefix("RETURN ") {
            self.explicit_uncalled = true;
            let v = num(x)?;
            self.b.uncalled(who, v, true);
        } else if let Some(x) = rest.strip_prefix("straddle ") {
            // GG: "P: straddle $0.04" (a re-straddle repeats the line with the new total)
            let l = num_greedy(x);
            if l > 0 {
                let v = num(&x[..l])?;
                self.b.post_straddle(who, v);
            }
        } else if let Some(x) = rest.strip_prefix("Receives Cashout") {
            // GG EV Cashout: the player is paid their equity whatever the river brings
            if let Some(v) = paren_amount(x)? {
                self.b.add_cashout(who, v);
            }
        } else if let Some(x) = rest.strip_prefix("Pays Cashout Risk") {
            // GG EV Cashout won: the "risk" goes back to the house; the pot stays collected
            if let Some(v) = paren_amount(x)? {
                self.b.add_cashout(who, -v);
            }
        } else if let Some(x) = rest.strip_prefix("finished the tournament in ") {
            // "P finished the tournament in 87th place [and received $1.94.]"
            let n = x.bytes().take_while(u8::is_ascii_digit).count();
            if n > 0 && self.b.tournament.is_some() {
                let place: i32 = x[..n].parse().unwrap_or(0);
                let prize = x.find("received ").and_then(|p| paren_amount(&format!("({})", &x[p + 9..])).ok().flatten());
                self.b.set_place(who, place, prize.unwrap_or(0.0));
            }
        } else if let Some(x) = rest.strip_prefix("wins the tournament") {
            // "P wins the tournament and receives $230.36 - congratulations!"
            if self.b.tournament.is_some() {
                let prize = x.find("receives ").and_then(|p| paren_amount(&format!("({})", &x[p + 9..])).ok().flatten());
                self.b.set_place(who, 1, prize.unwrap_or(0.0));
            }
        } else if rest.starts_with("wins ") || rest.starts_with("split ") {
            if rest.contains(" for eliminating ") || rest.contains(" for splitting the elimination ") {
                self.bounty_won(who, rest)?;
            }
        } else if rest.contains("nsurance") {
            self.insurance(who, rest)?;
        } else if !linea_sin_efecto(rest) {
            let site = self.b.site;
            self.avisos.anotar(site, self.b.game_number, &format!("{who}{}{rest}", self.sep()));
        }
        Ok(())
    }

    /// Bomb Pot (`posts bomb pot $0.5`): everybody posts an ante and the hand starts on the flop.
    #[cold]
    #[inline(never)]
    fn post_bomb(&mut self, who: &str, rest: &str) -> R<()> {
        if rest.contains("bomb") || rest.contains("Bomb") {
            if let Some(p) = rest.find(|c: char| c.is_ascii_digit()) {
                let l = num_greedy(&rest[p..]);
                if l > 0 {
                    let amt = num(&rest[p..p + l])?;
                    self.b.bomb_pot = true;
                    self.b.post_ante(who, amt);
                    return Ok(());
                }
            }
        }
        // `posts` de algo que no se entiende: la mano sigue, pero se avisa
        let site = self.b.site;
        self.avisos.anotar(site, self.b.game_number, &format!("{who}{}posts {rest}", self.sep()));
        Ok(())
    }

    /// GG: "Cash Drop to Pot : total $1" (house money in the pot).
    #[cold]
    #[inline(never)]
    fn cash_drop(&mut self, x: &str) -> R<()> {
        if let Some(p) = x.find("total ") {
            let y = &x[p + 6..];
            let y = y.strip_prefix('$').unwrap_or(y);
            let l = num_greedy(y);
            if l > 0 {
                self.b.cash_drop += num(&y[..l])?;
            }
        }
        Ok(())
    }

    /// GG All-in Insurance: `pay premium of all-in insurance ($a)` / `Pays All-in Insurance
    /// premium ($a)` (out to the house), `get main compensation of all-in insurance ($a)`
    /// (in from the house); `get an all-in insurance (premium (...) for (...))` only informs.
    #[cold]
    #[inline(never)]
    fn insurance(&mut self, who: &str, rest: &str) -> R<()> {
        let l = rest.to_ascii_lowercase();
        if !l.contains("insurance") || l.starts_with("get an ") || l.starts_with("buys ") && !l.contains("premium (") {
            return Ok(());
        }
        let Some(p) = rest.rfind('(') else { return Ok(()) };
        let Some(v) = paren_amount(&rest[p..])? else { return Ok(()) };
        if l.starts_with("pay") {
            self.b.add_cashout(who, -v);
        } else if l.contains("compensation") || l.starts_with("receive") || l.contains("payout") {
            self.b.add_cashout(who, v);
        }
        Ok(())
    }

    /// `P wins [the] $X [bounty] for eliminating Q [and their own bounty increases ...]`,
    /// `P wins $X for splitting the elimination of Q ...` (PKO): the hero's bounties.
    #[cold]
    #[inline(never)]
    fn bounty_won(&mut self, who: &str, rest: &str) -> R<()> {
        let Some(x) = rest.strip_prefix("wins ") else { return Ok(()) };
        let x = x.strip_prefix("the ").unwrap_or(x);
        let x = match x.chars().next() {
            Some(c) if money_code(c).is_some() => &x[c.len_utf8()..],
            _ => x,
        };
        let l = num_greedy(x);
        if l > 0 {
            let v = num(&x[..l])?;
            self.b.add_bounty_won(who, v);
        }
        Ok(())
    }

    /// `A, B split the $50 bounty for eliminating C` (lines without a single actor).
    #[cold]
    #[inline(never)]
    fn bounty_line(&mut self, ln: &str) -> R<()> {
        let Some(p) = ln.find(" split the ") else { return Ok(()) };
        let names: Vec<&str> = ln[..p].split(", ").collect();
        let x = &ln[p + 11..];
        let x = match x.chars().next() {
            Some(c) if money_code(c).is_some() => &x[c.len_utf8()..],
            _ => x,
        };
        let l = num_greedy(x);
        if l == 0 || names.is_empty() {
            return Ok(());
        }
        let v = num(&x[..l])? / names.len() as f64;
        for n in names {
            self.b.add_bounty_won(n, v);
        }
        Ok(())
    }

    fn post(&mut self, who: &str, rest: &str) -> R<()> {
        if self.d == Dialect::PokerStars {
            let r = rest.strip_prefix("the ").unwrap_or(rest);
            if let Some(x) = r.strip_prefix("ante ") {
                let l = num_greedy(x);
                if l > 0 {
                    let amt = num(&x[..l])?;
                    if amt > self.b.ante {
                        self.b.ante = amt;
                    }
                    self.b.post_ante(who, amt);
                    return Ok(());
                }
            }
            if let Some(x) = rest.strip_prefix("small & big blinds ") {
                let l = num_greedy(x);
                if l > 0 {
                    // a live big blind plus the small blind as dead money (it goes to the pot)
                    let tot = num(&x[..l])?;
                    let bb = self.b.bb;
                    let live = if bb > 0.0 && bb < tot { bb } else { tot };
                    self.b.post_blind(who, BLIND_BB, live);
                    if tot - live > EPS {
                        self.b.post_ante(who, round10(tot - live));
                    }
                    return Ok(());
                }
            }
        }
        let rest = rest.strip_prefix("the ").unwrap_or(rest);
        const KINDS: [&str; 11] = [
            "ante",
            "small blind",
            "big blind",
            "button blind",
            "straddle",
            "small & big blinds",
            "missed blind",
            "missed small blind",
            "missed big blind",
            "dead blind",
            "dead small blind",
        ];
        let mut found: Option<(&str, &str)> = None;
        for k in KINDS.iter() {
            if let Some(x) = rest.strip_prefix(k) {
                let ws = x.len() - x.trim_start_matches(is_ws).len();
                if ws == 0 {
                    continue;
                }
                let y = &x[ws..];
                let l = num_greedy(y);
                if l == 0 {
                    continue;
                }
                found = Some((k, &y[..l]));
                break;
            }
        }
        let Some((kind, amts)) = found else { return self.post_bomb(who, rest) };
        let amt = num(amts)?;
        match kind {
            "ante" => self.post_ante(who, amt),
            "small blind" => self.b.post_blind(who, BLIND_SB, amt),
            "big blind" => self.b.post_blind(who, BLIND_BB, amt),
            "button blind" => self.b.post_blind(who, BLIND_BUTTON, amt),
            "straddle" => self.b.post_straddle(who, amt),
            "small & big blinds" => {
                // a live big blind plus the small blind as dead money
                let bb = self.b.bb;
                let live = if bb > 0.0 && bb < amt { bb } else { amt };
                self.b.post_blind(who, BLIND_BB, live);
                if amt - live > EPS {
                    self.b.post_ante(who, round10(amt - live));
                }
            }
            _ => {
                // missed / dead blinds: a big-blind-sized post plays live, a smaller one is dead
                if self.b.bb > 0.0 && amt >= self.b.bb - EPS && !kind.contains("small") {
                    self.b.post_blind(who, BLIND_BB, amt);
                } else {
                    self.b.post_ante(who, amt);
                }
            }
        }
        Ok(())
    }

    fn post_ante(&mut self, who: &str, amt: f64) {
        match self.d {
            Dialect::GG => {
                if self.flipout {
                    self.b.post_blind(who, BLIND_LIVE_ANTE, amt);
                } else {
                    if !self.header_ante && amt > self.b.ante {
                        self.b.ante = amt;
                    }
                    self.b.post_ante(who, amt);
                }
            }
            Dialect::WPN => {
                if amt > self.b.ante {
                    self.b.ante = amt;
                }
                self.b.post_ante(who, amt);
            }
            _ => self.b.post_ante(who, amt),
        }
    }

    fn collected(&mut self, who: &str, amt: f64, src: &str) {
        match self.d {
            Dialect::Coin => {
                if let Some(x) = src.strip_prefix("side-pot ") {
                    let n = digits_len(x);
                    if n > 0 {
                        if let Ok(k) = x[..n].parse::<i64>() {
                            self.itemized = true;
                            self.b.collect(who, amt, Some(k));
                            return;
                        }
                    }
                }
                self.b.collect(who, amt, Some(0));
            }
            Dialect::WPN => {
                self.collected_lines = true;
                let pot = if src.starts_with("main pot") {
                    Some(0)
                } else {
                    side_pot_search(src).and_then(|s| s.parse::<i64>().ok())
                };
                self.b.collect(who, amt, pot);
            }
            _ => self.b.collect(who, amt, None),
        }
    }

    fn summary_line(&mut self, ln: &str) -> R<()> {
        match self.d {
            Dialect::Coin => {
                if let Some(x) = ln.strip_prefix("Game ended: ") {
                    if let Some((_, f)) = match_ymd_hms(x) {
                        self.b.end_time = Some(ymd_hms_iso(f)?);
                        return Ok(());
                    }
                }
            }
            Dialect::WPN => {
                if let Some(x) = ln.strip_prefix("Total pot ") {
                    let l = num_greedy(x);
                    if l > 0 {
                        self.text_total = Some(num(&x[..l])?);
                    }
                }
            }
            _ => {}
        }
        if ln.starts_with("Board ") {
            if let Some((_, inner)) = bracket(ln) {
                let bd = cards_of(inner);
                if bd.len() > self.b.board.len() {
                    self.b.board = bd;
                }
            }
            return Ok(());
        }
        let Some((seat, name0)) = summary_seat_re(ln) else {
            if ln.contains(" elimin") {
                match self.split_actor(ln) {
                    Some((who, rest)) => self.bounty_won(who, rest)?,
                    None => self.bounty_line(ln)?,
                }
            }
            return Ok(());
        };
        let name: String = if self.b.has(name0) {
            name0.to_string()
        } else {
            let seat: i64 = seat.parse().map_err(|_| ParseError("seat".into()))?;
            match self.b.live_slots().find(|(_, s)| s.p.seat as i64 == seat) {
                Some((_, s)) => s.p.name.clone(),
                None => name0.to_string(),
            }
        };
        if let Some(p) = ln.find("showed [") {
            let r = &ln[p + 8..];
            if let Some(e) = r.find(']') {
                self.summary_shows.push((name.clone(), cards_of(&r[..e])));
            }
        }
        if let Some(w) = won_search(ln) {
            let v = num(w)?;
            match self.summary_won.iter_mut().find(|e| e.0 == name) {
                Some(e) => e.1 += v,
                None => self.summary_won.push((name, 0.0 + v)),
            }
        }
        Ok(())
    }

    fn apply_summary_shows(&mut self) {
        let saf = self.show_after_fold();
        let shows = std::mem::take(&mut self.summary_shows);
        for (name, cs) in &shows {
            if cs.iter().any(|c| c == "-") {
                continue;
            }
            self.b.show(name, cs, saf);
        }
        self.summary_shows = shows;
    }

    fn remove_uncalled_from_winnings(&mut self) -> R<()> {
        let b = &mut self.b;
        // per: ordered {street: ordered {seat: amount}}
        let mut per: Vec<(usize, Vec<(i32, f64)>)> = Vec::new();
        fn setd(per: &mut Vec<(usize, Vec<(i32, f64)>)>, st: usize) -> usize {
            match per.iter().position(|e| e.0 == st) {
                Some(k) => k,
                None => {
                    per.push((st, Vec::new()));
                    per.len() - 1
                }
            }
        }
        for (_, s) in b.slots.iter().enumerate().filter(|(_, s)| !s.dropped) {
            let t = fsum(s.p.blinds.iter().map(|x| x.1));
            if t != 0.0 {
                let k = setd(&mut per, 0);
                let d = &mut per[k].1;
                match d.iter_mut().find(|e| e.0 == s.p.seat) {
                    Some(e) => e.1 = t,
                    None => d.push((s.p.seat, t)),
                }
            }
        }
        for st in 0..4 {
            let k = setd(&mut per, st);
            for &(seat, _kind, amt) in &b.streets[st] {
                let d = &mut per[k].1;
                match d.iter_mut().find(|e| e.0 == seat) {
                    Some(e) => e.1 += amt,
                    None => d.push((seat, 0.0 + amt)),
                }
            }
        }
        for (_, d) in &per {
            if d.is_empty() {
                continue;
            }
            let mut ti = 0;
            for (i, e) in d.iter().enumerate() {
                if e.1 > d[ti].1 {
                    ti = i;
                }
            }
            let (top, tv) = d[ti];
            let mut second: Option<f64> = None;
            for (i, e) in d.iter().enumerate() {
                if i == ti {
                    continue;
                }
                second = Some(match second {
                    None => e.1,
                    Some(m) => {
                        if e.1 > m {
                            e.1
                        } else {
                            m
                        }
                    }
                });
            }
            let ret = round10(tv - second.unwrap_or(0.0));
            // by_seat: last player with that seat
            let slot = b
                .slots
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.dropped && s.p.seat == top)
                .map(|(i, _)| i)
                .last()
                .ok_or_else(|| ParseError(format!("KeyError: {top}")))?;
            let name = b.slots[slot].p.name.clone();
            let si = b.idx(&name).unwrap_or(slot);
            if let Some(e) = b.won.iter_mut().find(|e| e.0 == si) {
                if ret > EPS && e.1 > 0.0 {
                    e.1 = round10(e.1 - ret);
                }
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> R<()> {
        match self.d {
            Dialect::GG => {
                let b = &mut self.b;
                if !self.flipout
                    && self.flipout_name
                    && b.n_players() > 0
                    && b.live_slots().all(|(_, s)| s.p.ante != 0.0 && s.remaining <= 1e-9 && s.p.blinds.is_empty())
                {
                    self.flipout = true;
                    b.flipout = true;
                    b.ante = 0.0;
                    for s in b.slots.iter_mut().filter(|s| !s.dropped) {
                        let a = s.p.ante;
                        s.p.blinds.push((BLIND_LIVE_ANTE, a));
                        s.p.ante = 0.0;
                    }
                }
                self.apply_summary_shows();
                let b = &mut self.b;
                b.drop_undealt();
                b.fix_button();
                if b.tournament.is_some() {
                    let tn = b.table_number;
                    let lvl = b.level;
                    let f12 = if lvl == 1 { avg_stack(b)? } else { 0 };
                    let t = b.tournament.as_mut().unwrap();
                    t.multi_table = multi_table(tn, &t.name);
                    t.starting_stack = f12;
                }
            }
            Dialect::Coin => {
                if !self.itemized {
                    self.b.won_pots.clear();
                }
                self.apply_summary_shows();
                let b = &mut self.b;
                b.drop_undealt();
                for s in b.slots.iter_mut() {
                    if !s.dropped && (s.actor || !s.p.blinds.is_empty()) {
                        s.sitting_out = false;
                    }
                }
                b.fix_button();
                if !self.explicit_uncalled {
                    self.remove_uncalled_from_winnings()?;
                }
                let b = &mut self.b;
                let tn = b.table_number;
                let f12 = avg_stack(b)?;
                let t = b.tournament.as_mut().unwrap();
                t.multi_table = multi_table(tn, &t.name);
                t.starting_stack = f12;
            }
            Dialect::WPN => {
                self.apply_summary_shows();
                let b = &mut self.b;
                b.drop_undealt();
                for s in b.slots.iter_mut() {
                    if s.voluntary {
                        s.sitting_out = false;
                    }
                }
                for s in b.slots.iter_mut().filter(|s| !s.dropped) {
                    if s.p.is_hero && !s.p.blinds.is_empty() && s.allin_post {
                        s.p.hole_cards = None;
                        s.p.is_hero = false;
                    }
                }
                b.fix_button();
                let tn = b.table_number;
                let f12 = if b.level == 1 { avg_stack(b)? } else { 0 };
                let t = b.tournament.as_mut().unwrap();
                t.multi_table = multi_table(tn, &t.name);
                t.starting_stack = f12;
                if self.b.won.is_empty() && !self.summary_won.is_empty() {
                    let sw = std::mem::take(&mut self.summary_won);
                    for (n, v) in &sw {
                        self.b.collect(n, *v, None);
                    }
                    self.summary_won = sw;
                    if !self.explicit_uncalled {
                        self.remove_uncalled_from_winnings()?;
                    }
                }
            }
            Dialect::PokerStars => {
                self.apply_summary_shows();
                self.b.drop_undealt();
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------- headers
    fn parse_header(&mut self, l0: &str, l1: &str) -> R<()> {
        match self.d {
            Dialect::GG => self.gg_header(l0, l1),
            Dialect::Coin => self.coin_header(l0, l1),
            Dialect::WPN => self.wpn_header(l0, l1),
            Dialect::PokerStars => self.ps_header(l0, l1),
        }
    }

    fn gg_header(&mut self, l0: &str, l1: &str) -> R<()> {
        let bad = || ParseError(format!("GG header: {}", l0.chars().take(80).collect::<String>()));
        let r = l0.strip_prefix("Poker Hand #").ok_or_else(bad)?;
        let up = r.bytes().take_while(|c| c.is_ascii_uppercase()).count();
        if up > 32 { return Err(bad()); }
        self.b.gg_prefix = r[..up].to_owned();
        let r = &r[up..];
        let n = digits_len(r);
        if n == 0 {
            return Err(bad());
        }
        let game_number = &r[..n];
        let r = r[n..].strip_prefix(": ").ok_or_else(bad)?;
        if r.contains('\n') {
            return Err(bad());
        }
        let Some(r) = r.strip_prefix("Tournament #") else {
            if l0.contains("Bomb Pot") || l0.contains("BombPot") {
                self.b.bomb_pot = true;
            }
            return self.gg_cash_header(game_number, r, l0, l1);
        };
        let n = digits_len(r);
        if n == 0 {
            return Err(bad());
        }
        let tid = &r[..n];
        let r = r[n..].strip_prefix(", ").ok_or_else(bad)?;
        // greedy (.*): rightmost " - Level" such that the rest matches
        let mut found: Option<(&str, &str, &str, usize)> = None; // desc, level, stakes, date pos
        let mut pos = r.len();
        while let Some(q) = r[..pos].rfind(" - Level") {
            pos = q;
            let x = &r[q + 8..];
            let n = digits_len(x);
            if n == 0 {
                continue;
            }
            let lvl = &x[..n];
            let Some(t) = x[n..].strip_prefix('(').or_else(|| x[n..].strip_prefix(" (")) else { continue };
            let Some(q1) = t.find(')') else { continue };
            let base = r.len() - t.len(); // offset of t in r
            let date_after = |rest_off: usize| -> Option<usize> {
                let rr = &r[rest_off..];
                let d = rr.strip_prefix(" - ")?;
                match_ymd_hms(d).map(|_| rest_off + 3)
            };
            if let Some(dp) = date_after(base + q1 + 1) {
                found = Some((&r[..q], lvl, &t[..q1], dp));
                break;
            }
            if t.as_bytes().get(q1 + 1) == Some(&b')') && t[..q1].contains('(') {
                if let Some(dp) = date_after(base + q1 + 2) {
                    found = Some((&r[..q], lvl, &t[..q1 + 1], dp));
                    break;
                }
            }
        }
        let (desc0, lvl, stakes, dp) = found.ok_or_else(bad)?;
        let b = &mut self.b;
        b.game_number = int_digits(game_number)?;
        // the usual games first (fast path), then every other spelling
        const GAMES: [(&str, &str, &str, u8); 4] = [
            (" Hold'em No Limit", "Holdem", "NL", 2),
            (" Omaha Pot Limit", "Omaha", "PL", 4),
            (" Omaha (NL postflop)", "Omaha", "NL", 4),
            (" ShortDeck No Limit", "ShortDeck", "NL", 2),
        ];
        let fast = GAMES.iter().find_map(|&(suf, game, limit, hole)| {
            desc0.strip_suffix(suf).map(|d| (d.len(), Juego { game, limit, hole, hi_lo: false }))
        });
        let (gs, g) = match fast {
            Some(x) => x,
            None => gg_game(desc0)?,
        };
        let desc = desc0[..gs].trim_end();
        b.game = g.game;
        b.limit = g.limit;
        b.hole_count = g.hole;
        b.hi_lo = g.hi_lo;
        b.level = int_digits(lvl)?;
        self.flipout = false;
        if let Some((sb, bb, ante)) = stakes3(stakes) {
            b.sb = num(sb)?;
            b.bb = num(bb)?;
            let mut a = match ante {
                Some(x) => num(x)?,
                None => 0.0,
            };
            if a >= 1_000_000_000.0 {
                self.flipout = true;
                b.flipout = true;
                a = 0.0;
            }
            b.ante = a;
            self.header_ante = ante.is_some();
        } else {
            self.header_ante = true;
            let (bt, an) = stakes_sd(stakes).ok_or_else(|| ParseError(format!("GG stakes: {stakes}")))?;
            b.button_blind = num(bt)?;
            b.ante = num(an)?;
        }
        let (_, iso) = date_iso(&r[dp..])?;
        b.start_time = Some(iso);
        let mut t = new_tournament(b.site_id, int_digits(tid)?);
        let info = gg_tournament_info(desc)?;
        t.name = info.name;
        t.buyin_total = info.buyin;
        t.currency = info.currency.to_string();
        t.speed = info.speed.to_string();
        t.is_bounty = info.is_bounty;
        t.multi_table = true;
        self.flipout_name = desc.contains("Flipout");
        let (tname, size, btn) =
            table_line(l1, false).ok_or_else(|| ParseError(format!("GG table line: {}", l1.chars().take(80).collect::<String>())))?;
        b.table_name = tname.to_string();
        b.table_number = if is_digits(tname) { int_digits(tname)? } else { 0 };
        b.max_seats = int_digits(size)? as i32;
        t.table_size = b.max_seats;
        b.button_seat = int_digits(btn)? as i32;
        b.tournament = Some(t);
        Ok(())
    }

    /// GG cash: `Omaha Pot Limit ($0.05/$0.1) - 2026/11/06 22:11:30`, `PLO ($2/$5) - ...`,
    /// `ShortDeck No Limit ($0.02) - ...` (one amount: the ante, which the button also posts).
    #[cold]
    #[inline(never)]
    fn gg_cash_header(&mut self, game_number: &str, r: &str, l0: &str, l1: &str) -> R<()> {
        let bad = || ParseError(format!("GG header: {}", l0.chars().take(80).collect::<String>()));
        // rightmost " - DATE"; the stakes are the last "(...)" before it (a tag such as
        // " - Bomb Pot" may sit between them)
        let mut found = None;
        let mut pos = r.len();
        while let Some(q) = r[..pos].rfind(" - ") {
            pos = q;
            if let Some((l, _)) = match_ymd_hms(&r[q + 3..]) {
                if q + 3 + l <= r.len() {
                    if let Some(c) = r[..q].rfind(')') {
                        if let Some(o) = r[..c].rfind(" (") {
                            found = Some((&r[..o], &r[o + 2..c], q + 3));
                            break;
                        }
                    }
                }
            }
        }
        let (game_s, stakes, dp) = found.ok_or_else(bad)?;
        let (gs, g) = gg_game(game_s)?;
        if gs != 0 && !game_s[..gs].trim().is_empty() {
            return Err(bad());
        }
        let b = &mut self.b;
        b.game_number = int_digits(game_number)?;
        b.game = g.game;
        b.limit = g.limit;
        b.hole_count = g.hole;
        b.hi_lo = g.hi_lo;
        let mut cur = "";
        let mut amounts: Vec<f64> = Vec::with_capacity(3);
        for part in stakes.split('/') {
            let part = part.trim();
            let mut x = part;
            if let Some(c) = x.chars().next() {
                if let Some(code) = money_code(c) {
                    cur = code;
                    x = &x[c.len_utf8()..];
                }
            }
            let l = num_greedy(x);
            if l == 0 {
                return Err(ParseError(format!("GG stakes: {stakes}")));
            }
            amounts.push(num(&x[..l])?);
        }
        match amounts.len() {
            1 => {
                // Short Deck cash: the ante; the button posts the same amount
                b.ante = amounts[0];
                b.button_blind = amounts[0];
                self.header_ante = false;
            }
            _ => {
                b.sb = amounts[0];
                b.bb = amounts[1];
            }
        }
        b.currency = cur.to_string();
        let (_, iso) = date_iso(&r[dp..])?;
        b.start_time = Some(iso);
        let (tname, size, btn) =
            table_line(l1, false).ok_or_else(|| ParseError(format!("GG table line: {}", l1.chars().take(80).collect::<String>())))?;
        b.table_name = tname.to_string();
        b.max_seats = int_digits(size)? as i32;
        b.button_seat = int_digits(btn)? as i32;
        Ok(())
    }

    fn coin_header(&mut self, l0: &str, l1: &str) -> R<()> {
        let b = &mut self.b;
        let title: String;
        let mut t;
        if let Some((gn, gcode, sb, bb, ante, dp)) = coin_new_re(l0) {
            b.game_number = int_digits(gn)?;
            let (g, l) = coin_game(gcode).unwrap_or(("Holdem", "NL"));
            b.game = g;
            b.limit = l;
            b.sb = num(sb)?;
            b.bb = num(bb)?;
            b.ante = match ante {
                Some(a) => num(a)?,
                None => 0.0,
            };
            b.start_time = Some(date_iso(&l0[dp..])?.1);
            let (ti, tid, size, btn) = coin_new_table(l1)
                .ok_or_else(|| ParseError(format!("CoinPoker table line: {}", l1.chars().take(80).collect::<String>())))?;
            title = ti.to_string();
            t = new_tournament(b.site_id, if is_digits(tid) { int_digits(tid)? } else { 0 });
            b.table_name = tid.to_string();
            b.max_seats = int_digits(size)? as i32;
            b.button_seat = int_digits(btn)? as i32;
        } else {
            let (gn, tid, ti, game, sb, bb, ante, dp) =
                coin_old_re(l0).ok_or_else(|| ParseError(format!("CoinPoker header: {}", l0.chars().take(80).collect::<String>())))?;
            b.game_number = int_digits(gn)?;
            t = new_tournament(b.site_id, int_digits(tid)?);
            title = ti.strip_suffix(" Turbo").unwrap_or(ti).to_string();
            let (g, l) = coin_game(game).unwrap();
            b.game = g;
            b.limit = l;
            b.sb = num(sb)?;
            b.bb = num(bb)?;
            b.ante = match ante {
                Some(a) => num(a)?,
                None => 0.0,
            };
            b.start_time = Some(date_iso(&l0[dp..])?.1);
            let (tn, size, btn) = table_line(l1, false)
                .ok_or_else(|| ParseError(format!("CoinPoker table line: {}", l1.chars().take(80).collect::<String>())))?;
            b.table_name = tid.to_string();
            b.table_number = if is_digits(tn) { int_digits(tn)? } else { 0 };
            b.max_seats = int_digits(size)? as i32;
            b.button_seat = int_digits(btn)? as i32;
        }
        let (buyin, speed) = coin_title_info(&title)?;
        t.buyin_total = buyin;
        t.speed = speed.to_string();
        t.currency = "USDT".into();
        t.multi_table = true;
        t.table_size = b.max_seats;
        b.tournament = Some(t);
        Ok(())
    }

    fn wpn_header(&mut self, l0: &str, l1: &str) -> R<()> {
        let bad = || ParseError(format!("WPN header: {}", l0.chars().take(80).collect::<String>()));
        let r = l0.strip_prefix("Game Hand #").ok_or_else(bad)?;
        let n = digits_len(r);
        if n == 0 {
            return Err(bad());
        }
        let gn = &r[..n];
        let r = r[n..].strip_prefix(" - Tournament #").ok_or_else(bad)?;
        let n = digits_len(r);
        if n == 0 {
            return Err(bad());
        }
        let tid = &r[..n];
        let r = r[n..].strip_prefix(" - ").ok_or_else(bad)?;
        let mut game = None;
        let mut rr = r;
        for g in ["Holdem", "Omaha", "Omaha Hi/Lo"] {
            if let Some(x) = r.strip_prefix(g) {
                if let Some(y) = x.strip_prefix(" (") {
                    game = Some(g);
                    rr = y;
                    break;
                }
            }
        }
        let game = game.ok_or_else(bad)?;
        let (limit, r) = if let Some(x) = rr.strip_prefix("No Limit") {
            ("No Limit", x)
        } else if let Some(x) = rr.strip_prefix("Pot Limit") {
            ("Pot Limit", x)
        } else {
            return Err(bad());
        };
        let r = r.strip_prefix(") - Level ").ok_or_else(bad)?;
        let n = digits_len(r);
        if n == 0 {
            return Err(bad());
        }
        let lvl = &r[..n];
        let r = r[n..].strip_prefix(" (").ok_or_else(bad)?;
        let mut hit = None;
        'o: for l1c in num_cands(r) {
            if let Some(x) = r[l1c..].strip_prefix('/') {
                for l2c in num_cands(x) {
                    if let Some(y) = x[l2c..].strip_prefix(") - ") {
                        if let Some((_, f)) = match_ymd_hms(y) {
                            hit = Some((&r[..l1c], &x[..l2c], f));
                            break 'o;
                        }
                    }
                }
            }
        }
        let (sb, bb, f) = hit.ok_or_else(bad)?;
        let b = &mut self.b;
        b.game_number = int_digits(gn)?;
        b.game = if game == "Holdem" { "Holdem" } else { "Omaha" };
        // Sin esta marca, un Omaha Hi/Lo de WPN se publicaba como PLO4 alto.
        b.hi_lo = game == "Omaha Hi/Lo";
        b.limit = if limit == "No Limit" { "NL" } else { "PL" };
        b.level = int_digits(lvl)?;
        b.sb = num(sb)?;
        b.bb = num(bb)?;
        b.start_time = Some(ymd_hms_iso(f)?);
        let mut t = new_tournament(b.site_id, int_digits(tid)?);
        t.multi_table = true;
        let (tn, size, btn) =
            table_line(l1, false).ok_or_else(|| ParseError(format!("WPN table line: {}", l1.chars().take(80).collect::<String>())))?;
        b.table_number = if is_digits(tn) { int_digits(tn)? } else { 0 };
        b.max_seats = int_digits(size)? as i32;
        b.button_seat = int_digits(btn)? as i32;
        t.table_size = b.max_seats;
        b.tournament = Some(t);
        Ok(())
    }

    fn ps_header(&mut self, l0: &str, l1: &str) -> R<()> {
        let bad = || ParseError(format!("PokerStars header: {}", l0.chars().take(80).collect::<String>()));
        let h = match ps_head_re(l0) {
            Some(h) => h,
            None => return Err(ps_unsupported(l0).unwrap_or_else(bad)),
        };
        let b = &mut self.b;
        b.game_number = int_digits(h.gn)?;
        b.game = if h.game == "Hold'em" { "Holdem" } else { "Omaha" };
        b.hi_lo = h.game.ends_with("Hi/Lo");
        b.hole_count = if h.game.starts_with("5 Card") {
            5
        } else if h.game.starts_with("6 Card") {
            6
        } else if b.game == "Omaha" {
            4
        } else {
            2
        };
        b.limit = match h.limit {
            "No Limit" => "NL",
            "Pot Limit" => "PL",
            _ => "FL",
        };
        let nums = num_findall(h.stakes);
        if nums.len() >= 2 {
            b.sb = num(nums[0])?;
            b.bb = num(nums[1])?;
        }
        let times = time_findall(h.rest);
        if times.is_empty() {
            return perr("PokerStars time");
        }
        let et: Vec<&[i64; 6]> = times.iter().filter(|x| x.1 == "ET").map(|x| &x.0).collect();
        let f0 = &times[0].0;
        let first_us = civil_micros(f0[0], f0[1], f0[2], f0[3], f0[4], f0[5])?;
        let utc = if let Some(f) = et.last() {
            let us = civil_micros(f[0], f[1], f[2], f[3], f[4], f[5])?;
            eastern_to_utc(us, f[0])
        } else if let Some(z) = super::hora::zona(times[0].1).filter(|_| !times[0].1.is_empty()) {
            z.local_to_utc(first_us).0 .0
        } else {
            // sin zona (o una que no se reconoce): la hora de la PC donde se jugó
            super::hora::utc_del_sistema(first_us)
        };
        b.start_time = Some(isoformat_utc(utc).ok_or_else(|| ParseError("date".into()))?);
        // the first time is in the player's chosen zone: its offset is the gap to UTC
        let off = (((first_us - utc) as f64 / 60e6 / 15.0).round() * 15.0) as i32;
        b.local_time = isoformat_offset(utc, off);
        let (tname, size, btn) = table_line(l1, true)
            .ok_or_else(|| ParseError(format!("PokerStars table line: {}", l1.chars().take(80).collect::<String>())))?;
        b.table_name = tname.to_string();
        b.max_seats = int_digits(size)? as i32;
        b.button_seat = int_digits(btn)? as i32;
        if let Some(tid) = h.tid {
            let mut t = new_tournament(b.site_id, int_digits(tid)?);
            let desc = h.desc.unwrap_or("");
            if let Some((sym, parts, cur)) = ps_buyin(desc) {
                let vals: Vec<f64> = parts.iter().map(|p| num(p)).collect::<R<Vec<f64>>>()?;
                t.buyin_total = fsum(vals.iter().copied());
                if vals.len() == 3 {
                    t.bounty = vals[1];
                    t.rake = vals[2];
                    t.is_bounty = true;
                } else if vals.len() == 2 {
                    t.rake = vals[1];
                }
                t.currency = match cur {
                    Some(c) => c.to_string(),
                    None => match sym {
                        "$" => "USD".into(),
                        "€" => "EUR".into(),
                        "£" => "GBP".into(),
                        _ => String::new(),
                    },
                };
            }
            t.speed = speed_of(desc).to_string();
            t.multi_table = true;
            t.table_size = b.max_seats;
            let parts: Vec<&str> = split_ws(&b.table_name).collect();
            b.table_number = if parts.len() > 1 && is_digits(parts[parts.len() - 1]) { int_digits(parts[parts.len() - 1])? } else { 0 };
            b.level = match h.level {
                Some(l) => roman(l)?,
                None => 0,
            };
            b.tournament = Some(t);
        } else {
            let st = h.stakes;
            let mut cur = None;
            for (i, _) in st.char_indices() {
                for c in ["USD", "EUR", "GBP", "CAD"] {
                    if st[i..].starts_with(c) {
                        let pre_ok = i == 0 || !is_word(st[..i].chars().last().unwrap());
                        let post_ok = st[i + 3..].chars().next().is_none_or(|x| !is_word(x));
                        if pre_ok && post_ok {
                            cur = Some(c);
                            break;
                        }
                    }
                }
                if cur.is_some() {
                    break;
                }
            }
            b.currency = match cur {
                Some(c) => c.to_string(),
                None => match st.chars().next() {
                    Some('$') => "USD".into(),
                    Some('€') => "EUR".into(),
                    Some('£') => "GBP".into(),
                    _ => String::new(),
                },
            };
        }
        Ok(())
    }
}

#[inline]
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `(?<=[ (])[$€£¥₹₮](?=\d)` removed
fn strip_money(ln: &str) -> Option<String> {
    // fast path: no '$' and no lead byte of a 2/3-byte sign (£ ¥ = C2 xx; € ₹ ₮ = E2 xx xx)
    memchr::memchr3(b'$', 0xC2, 0xE2, ln.as_bytes())?;
    let mut out: Option<String> = None;
    let mut last = 0;
    let mut prev: Option<char> = None;
    for (i, c) in ln.char_indices() {
        if matches!(c, '$' | '€' | '£' | '¥' | '₹' | '₮') && matches!(prev, Some(' ') | Some('(')) {
            let next = ln[i + c.len_utf8()..].as_bytes().first();
            if next.is_some_and(|x| x.is_ascii_digit()) {
                let o = out.get_or_insert_with(|| String::with_capacity(ln.len()));
                o.push_str(&ln[last..i]);
                last = i + c.len_utf8();
            }
        }
        prev = Some(c);
    }
    out.map(|mut o| {
        o.push_str(&ln[last..]);
        o
    })
}

/// `... (NUM)` or `... ($NUM)` -> the first amount in parentheses.
#[cold]
#[inline(never)]
fn paren_amount(s: &str) -> R<Option<f64>> {
    let Some(p) = s.find('(') else { return Ok(None) };
    let x = &s[p + 1..];
    let x = match x.chars().next() {
        Some(c) if money_code(c).is_some() => &x[c.len_utf8()..],
        _ => x,
    };
    let l = num_greedy(x);
    if l == 0 {
        return Ok(None);
    }
    Ok(Some(num(&x[..l])?))
}

/// Currency code of a money sign.
pub(crate) fn money_code(c: char) -> Option<&'static str> {
    Some(match c {
        '$' => "USD",
        '€' => "EUR",
        '£' => "GBP",
        '¥' => "CNY",
        '₹' => "INR",
        '₮' => "USDT",
        _ => return None,
    })
}

/// A game read from a header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Juego {
    pub game: &'static str,
    pub limit: &'static str,
    pub hole: u8,
    pub hi_lo: bool,
}

/// The game at the end of a GG description: `[...] <game>[ <n> Cards][ Hi/Lo][ <limit>]`,
/// e.g. `Hold'em No Limit`, `Omaha Pot Limit`, `Omaha5 Pot Limit`, `Omaha 6 Cards Pot Limit`,
/// `PLO`, `PLO-5`, `Omaha Hi/Lo Pot Limit`, `ShortDeck No Limit`, `Omaha (NL postflop)`.
/// Returns (byte offset where the game starts, game); any other game is an error
/// "juego no soportado: ...".
pub(crate) fn gg_game(s: &str) -> R<(usize, Juego)> {
    let mut t = s.trim_end();
    let mut limit: Option<&'static str> = None;
    for (suf, l) in [(" No Limit", "NL"), (" Pot Limit", "PL"), (" Fixed Limit", "FL"), (" Limit", "FL"), (" (NL postflop)", "NL")] {
        if let Some(x) = t.strip_suffix(suf) {
            limit = Some(l);
            t = x;
            break;
        }
        if t == &suf[1..] {
            limit = Some(l);
            t = "";
            break;
        }
    }
    let mut hi_lo = false;
    for suf in [" Hi/Lo", " Hi-Lo", " HiLo", " H/L"] {
        if let Some(x) = t.strip_suffix(suf) {
            hi_lo = true;
            t = x;
            break;
        }
    }
    let mut cards: Option<u8> = None;
    for (suf, n) in [(" 4 Cards", 4), (" 5 Cards", 5), (" 6 Cards", 6), (" 4 Card", 4), (" 5 Card", 5), (" 6 Card", 6)] {
        if let Some(x) = t.strip_suffix(suf) {
            cards = Some(n);
            t = x;
            break;
        }
    }
    let ws = t.rfind(' ').map(|p| p + 1).unwrap_or(0);
    let word = &t[ws..];
    let mut start = ws;
    let (game, hole, def_limit, h8) = match word {
        "Hold'em" | "Holdem" | "NLH" | "NLHE" => {
            let pre = t[..ws].trim_end();
            if pre.ends_with("6+") {
                start = pre.len() - 2;
                ("ShortDeck", 2, "NL", false)
            } else {
                ("Holdem", 2, "NL", false)
            }
        }
        "ShortDeck" | "Shortdeck" => ("ShortDeck", 2, "NL", false),
        "Deck" if t[..ws].trim_end().ends_with("Short") => {
            start = t[..ws].trim_end().len() - 5;
            ("ShortDeck", 2, "NL", false)
        }
        "Omaha" | "Omaha4" | "PLO" | "PLO4" | "PLO-4" | "OM" => ("Omaha", 4, "PL", false),
        "Omaha5" | "PLO5" | "PLO-5" => ("Omaha", 5, "PL", false),
        "Omaha6" | "PLO6" | "PLO-6" => ("Omaha", 6, "PL", false),
        "PLO8" | "PLO-8" | "Omaha8" | "O8" => ("Omaha", 4, "PL", true),
        "PLO5-8" | "PLO-5-8" => ("Omaha", 5, "PL", true),
        _ => {
            let what: String = s.trim().rsplit(' ').take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
            return perr(format!("juego no soportado: {what}"));
        }
    };
    let hole = cards.unwrap_or(hole);
    if game != "Omaha" && cards.is_some_and(|c| c != 2) {
        return perr(format!("juego no soportado: {}", s.trim()));
    }
    Ok((start, Juego { game, limit: limit.unwrap_or(def_limit), hole, hi_lo: hi_lo || h8 }))
}

/// `^Uncalled bet \((NUM)\) returned to (.+)$`
fn uncalled_re(ln: &str) -> Option<(&str, &str)> {
    let r = ln.strip_prefix("Uncalled bet (")?;
    for l in num_cands(r) {
        if let Some(name) = r[l..].strip_prefix(") returned to ") {
            if !name.is_empty() && !name.contains('\n') {
                return Some((&r[..l], name));
            }
        }
    }
    None
}

/// `^(NUM)/(NUM)(?:\((NUM)\))?$`
fn stakes3(s: &str) -> Option<(&str, &str, Option<&str>)> {
    for a in num_cands(s) {
        let Some(r) = s[a..].strip_prefix('/') else { continue };
        for c in num_cands(r) {
            let after = &r[c..];
            if let Some(x) = after.strip_prefix('(') {
                for d in num_cands(x) {
                    if &x[d..] == ")" {
                        return Some((&s[..a], &r[..c], Some(&x[..d])));
                    }
                }
            }
            if after.is_empty() {
                return Some((&s[..a], &r[..c], None));
            }
        }
    }
    None
}

/// `^(NUM)\((NUM)\)$`
fn stakes_sd(s: &str) -> Option<(&str, &str)> {
    for a in num_cands(s) {
        let Some(r) = s[a..].strip_prefix('(') else { continue };
        for c in num_cands(r) {
            if &r[c..] == ")" {
                return Some((&s[..a], &r[..c]));
            }
        }
    }
    None
}

fn coin_game(s: &str) -> Option<(&'static str, &'static str)> {
    Some(match s {
        "NLH" => ("Holdem", "NL"),
        "PLO" => ("Omaha", "PL"),
        "NLO" => ("Omaha", "NL"),
        "PLH" => ("Holdem", "PL"),
        "Hold'em No Limit" => ("Holdem", "NL"),
        "Omaha Pot Limit" => ("Omaha", "PL"),
        "Hold'em Pot Limit" => ("Holdem", "PL"),
        "Omaha No Limit" => ("Omaha", "NL"),
        _ => return None,
    })
}

/// New header format -> (game number, game code, sb, bb, ante, date offset in l0)
#[allow(clippy::type_complexity)]
fn coin_new_re(l0: &str) -> Option<(&str, &str, &str, &str, Option<&str>, usize)> {
    let r = l0.strip_prefix("CoinPoker Hand #")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let gn = &r[..n];
    let r = r[n..].strip_prefix(": ")?;
    let w = r.char_indices().find(|(_, c)| !is_word(*c)).map(|x| x.0).unwrap_or(r.len());
    if w == 0 {
        return None;
    }
    let code = &r[..w];
    let r = r[w..].strip_prefix(" (")?;
    for a in num_cands(r) {
        let Some(x) = r[a..].strip_prefix('/') else { continue };
        for c in num_cands(x) {
            let after = &x[c..];
            if let Some(y) = after.strip_prefix('/') {
                for d in num_cands(y) {
                    if let Some(z) = y[d..].strip_prefix(") ") {
                        if match_ymd_hms(z).is_some() {
                            return Some((gn, code, &r[..a], &x[..c], Some(&y[..d]), l0.len() - z.len()));
                        }
                    }
                }
            }
            if let Some(z) = after.strip_prefix(") ") {
                if match_ymd_hms(z).is_some() {
                    return Some((gn, code, &r[..a], &x[..c], None, l0.len() - z.len()));
                }
            }
        }
    }
    None
}

/// New table line: `^Tournament '(.*)' '([^']*)' (\d+)-max Seat #(\d+) is the button`
fn coin_new_table(l1: &str) -> Option<(&str, &str, &str, &str)> {
    let r = l1.strip_prefix("Tournament '")?;
    if r.contains('\n') {
        return None;
    }
    let mut pos = r.len();
    while let Some(p) = r[..pos].rfind("' '") {
        pos = p;
        let x = &r[p + 3..];
        let Some(q) = x.find('\'') else { continue };
        let tid = &x[..q];
        let Some(y) = x[q..].strip_prefix("' ") else { continue };
        let n = digits_len(y);
        if n == 0 {
            continue;
        }
        let Some(z) = y[n..].strip_prefix("-max") else { continue };
        if let Some(btn) = seat_tail(z) {
            return Some((&r[..p], tid, &y[..n], btn));
        }
    }
    None
}

/// Old header format -> (gn, tid, title, game, sb, bb, ante, date offset)
#[allow(clippy::type_complexity)]
fn coin_old_re(l0: &str) -> Option<(&str, &str, &str, &str, &str, &str, Option<&str>, usize)> {
    let r = l0.strip_prefix("CoinPoker Hand #")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let gn = &r[..n];
    let r = r[n..].strip_prefix(": Tournament #")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let tid = &r[..n];
    let r = r[n..].strip_prefix(", ")?;
    const G: [&str; 4] = ["Hold'em No Limit", "Omaha Pot Limit", "Hold'em Pot Limit", "Omaha No Limit"];
    for (l, c) in r.char_indices() {
        if c == '\n' {
            return None;
        }
        if c != ' ' {
            continue;
        }
        let x = &r[l + 1..];
        for g in G {
            let Some(y) = x.strip_prefix(g) else { continue };
            let Some(y) = y.strip_prefix(" (") else { continue };
            for a in num_cands(y) {
                let Some(z) = y[a..].strip_prefix('/') else { continue };
                for bl in num_cands(z) {
                    let after = &z[bl..];
                    let mut opts: Vec<(Option<&str>, &str)> = Vec::with_capacity(2);
                    if let Some(w) = after.strip_prefix(" ante ") {
                        let al = num_greedy(w);
                        if al > 0 {
                            opts.push((Some(&w[..al]), &w[al..]));
                        }
                    }
                    opts.push((None, after));
                    for (ante, rest) in opts {
                        if let Some(q) = rest.find(')') {
                            if let Some(d) = rest[q + 1..].strip_prefix(' ') {
                                if match_ymd_hms(d).is_some() {
                                    return Some((gn, tid, &r[..l], g, &y[..a], &z[..bl], ante, l0.len() - d.len()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// `coin_title_info(title)` -> (buy-in, speed)
fn coin_title_info(title: &str) -> R<(f64, &'static str)> {
    let mut buyin = 0.0;
    let mut from = 0;
    while let Some(p) = title[from..].find('₮') {
        let a = from + p + '₮'.len_utf8();
        let r = &title[a..];
        let b = r.as_bytes();
        if !b.is_empty() && b[0].is_ascii_digit() {
            let mut k = 1;
            while k < b.len() && (b[k].is_ascii_digit() || b[k] == b',') {
                k += 1;
            }
            if k < b.len() && b[k] == b'.' {
                let d = digits_len(&r[k + 1..]);
                if d > 0 {
                    k += 1 + d;
                }
            }
            let g = &r[..k];
            buyin = num(g)?;
            if !g.contains('.') {
                let rest = &r[k..];
                if let Some(x) = rest.strip_prefix(' ') {
                    let n = digits_len(x);
                    if n > 0 && n < x.len() {
                        let s = format!("{}.{}", g.replace(',', ""), &x[..n]);
                        buyin = parse_float(&s)?;
                    }
                }
            }
            break;
        }
        from = a;
    }
    Ok((buyin, speed_of(title)))
}

struct PsHead<'a> {
    gn: &'a str,
    tid: Option<&'a str>,
    desc: Option<&'a str>,
    game: &'a str,
    limit: &'a str,
    level: Option<&'a str>,
    stakes: &'a str,
    rest: &'a str,
}

/// game-rest of the PokerStars header starting at `s`
fn ps_game_rest(s: &str) -> Option<(&str, &str, Option<&str>, &str, &str)> {
    for g in ["Hold'em", "Omaha", "Omaha Hi/Lo", "5 Card Omaha", "5 Card Omaha Hi/Lo", "6 Card Omaha", "6 Card Omaha Hi/Lo"] {
        let Some(x) = s.strip_prefix(g).and_then(|x| x.strip_prefix(' ')) else { continue };
        for l in ["No Limit", "Pot Limit", "Limit"] {
            let Some(y) = x.strip_prefix(l) else { continue };
            // optional level group (greedy): " - " (?:Match Round \w+, )? "Level " \w+
            let mut cands: Vec<(Option<&str>, &str)> = Vec::new();
            if let Some(z) = y.strip_prefix(" - ") {
                let mut zs: Vec<&str> = Vec::new();
                if let Some(m) = z.strip_prefix("Match Round ") {
                    let w = m.char_indices().find(|(_, c)| !is_word(*c)).map(|x| x.0).unwrap_or(m.len());
                    if w > 0 {
                        if let Some(mm) = m[w..].strip_prefix(", ") {
                            zs.push(mm);
                        }
                    }
                }
                zs.push(z);
                for z2 in zs {
                    if let Some(lv) = z2.strip_prefix("Level ") {
                        let w = lv.char_indices().find(|(_, c)| !is_word(*c)).map(|x| x.0).unwrap_or(lv.len());
                        if w > 0 {
                            cands.push((Some(&lv[..w]), &lv[w..]));
                        }
                    }
                }
            }
            cands.push((None, y));
            for (lvl, r) in cands {
                let Some(r) = r.strip_prefix(" (") else { continue };
                let Some(q) = r.find(')') else { continue };
                let Some(rest) = r[q..].strip_prefix(") - ") else { continue };
                if rest.contains('\n') {
                    continue;
                }
                return Some((g, l, lvl, &r[..q], rest));
            }
        }
    }
    None
}

/// A PokerStars header of a game the engine does not read -> "juego no soportado: ...".
#[cold]
#[inline(never)]
fn ps_unsupported(l0: &str) -> Option<ParseError> {
    const OTROS: [&str; 16] = [
        "6+ Hold'em", "Courchevel", "Razz", "7 Card Stud", "Stud", "Triple Draw", "Single Draw", "5 Card Draw", "Badugi",
        "Draw", "HORSE", "8-Game", "Mixed", "HOSE", "Omaha Hi/Lo Limit", "Lowball",
    ];
    let head = l0.split(" - ").next().unwrap_or(l0);
    OTROS.iter().find(|g| head.contains(*g)).map(|g| ParseError(format!("juego no soportado: {g}")))
}

fn ps_head_re(l0: &str) -> Option<PsHead<'_>> {
    let r = l0.strip_prefix("PokerStars ")?;
    let r = r.strip_prefix("Zoom ").or_else(|| r.strip_prefix("Home Game ")).unwrap_or(r);
    let r = r.strip_prefix("Hand #")?;
    let n = digits_len(r);
    if n == 0 {
        return None;
    }
    let gn = &r[..n];
    let r = r[n..].strip_prefix(':')?;
    let ws = r.len() - r.trim_start_matches(is_ws).len();
    if ws == 0 {
        return None;
    }
    let p = &r[ws..];
    // optional tournament group (greedy: tried first)
    if let Some(t) = p.strip_prefix("Tournament #") {
        let n = digits_len(t);
        if n > 0 {
            if let Some(q) = t[n..].strip_prefix(", ") {
                // lazy desc
                for (l, c) in q.char_indices() {
                    if c == '\n' {
                        break;
                    }
                    if c != ' ' {
                        continue;
                    }
                    if let Some((g, lim, lvl, st, rest)) = ps_game_rest(&q[l + 1..]) {
                        return Some(PsHead { gn, tid: Some(&t[..n]), desc: Some(&q[..l]), game: g, limit: lim, level: lvl, stakes: st, rest });
                    }
                }
            }
        }
    }
    let (g, lim, lvl, st, rest) = ps_game_rest(p)?;
    Some(PsHead { gn, tid: None, desc: None, game: g, limit: lim, level: lvl, stakes: st, rest })
}

/// every NUM in s, left to right
fn num_findall(s: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() || b[i] == b',' {
            let l = num_greedy(&s[i..]);
            v.push(&s[i..i + l]);
            i += l;
        } else {
            i += 1;
        }
    }
    v
}

/// Every date-time with its zone -> [(fields, zone)]
pub(crate) fn time_findall(s: &str) -> Vec<([i64; 6], &str)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let dig = |i: usize, max: usize| -> (usize, i64) {
        let mut n = 0;
        let mut v = 0i64;
        while n < max && i + n < b.len() && b[i + n].is_ascii_digit() {
            v = v * 10 + (b[i + n] - b'0') as i64;
            n += 1;
        }
        (n, v)
    };
    while i < b.len() {
        let try_at = |i: usize| -> Option<(usize, [i64; 6])> {
            let (n, y) = dig(i, 4);
            if n != 4 || b.get(i + 4) != Some(&b'/') {
                return None;
            }
            let mut j = i + 5;
            let (n, mo) = dig(j, 2);
            if n == 0 || b.get(j + n) != Some(&b'/') {
                return None;
            }
            j += n + 1;
            let (n, d) = dig(j, 2);
            if n == 0 || b.get(j + n) != Some(&b' ') {
                return None;
            }
            j += n + 1;
            let (n, h) = dig(j, 2);
            if n == 0 || b.get(j + n) != Some(&b':') {
                return None;
            }
            j += n + 1;
            let (n, mi) = dig(j, 2);
            if n != 2 || b.get(j + 2) != Some(&b':') {
                return None;
            }
            j += 3;
            let (n, se) = dig(j, 2);
            if n != 2 {
                return None;
            }
            Some((j + 2, [y, mo, d, h, mi, se]))
        };
        if let Some((e, f)) = try_at(i) {
            let mut j = e;
            if b.get(j) == Some(&b' ') {
                j += 1;
            }
            let zs = j;
            while j < b.len() && b[j].is_ascii_uppercase() {
                j += 1;
            }
            let (z, end) = if j > zs { (&s[zs..j], j) } else { ("", if e < b.len() && b[e] == b' ' { e + 1 } else { e }) };
            out.push((f, z));
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// PokerStars buy-in in the description -> (symbol, [amounts], currency code)
fn ps_buyin(desc: &str) -> Option<(&str, Vec<&str>, Option<&str>)> {
    let amount = |s: &str| -> usize {
        let b = s.as_bytes();
        if b.is_empty() || !b[0].is_ascii_digit() {
            return 0;
        }
        let mut k = 1;
        while k < b.len() && (b[k].is_ascii_digit() || b[k] == b',') {
            k += 1;
        }
        if k < b.len() && b[k] == b'.' {
            let d = digits_len(&s[k + 1..]);
            if d > 0 {
                k += 1 + d;
            }
        }
        k
    };
    let (sym, r) = match desc.chars().next() {
        Some(c @ ('$' | '€' | '£')) => (&desc[..c.len_utf8()], &desc[c.len_utf8()..]),
        _ => ("", desc),
    };
    let l = amount(r);
    if l == 0 {
        return None;
    }
    let mut parts = vec![&r[..l]];
    let mut r = &r[l..];
    for _ in 0..2 {
        if let Some(x) = r.strip_prefix('+') {
            let x2 = match x.chars().next() {
                Some(c @ ('$' | '€' | '£')) => &x[c.len_utf8()..],
                _ => x,
            };
            let l = amount(x2);
            if l > 0 {
                parts.push(&x2[..l]);
                r = &x2[l..];
                continue;
            }
            // symbol taken but no amount: try without symbol
            let l = amount(x);
            if l > 0 {
                parts.push(&x[..l]);
                r = &x[l..];
                continue;
            }
        }
        break;
    }
    let mut cur = None;
    if let Some(x) = r.strip_prefix(' ') {
        for c in ["USD", "EUR", "GBP", "CAD"] {
            if x.starts_with(c) {
                cur = Some(&x[..3]);
                break;
            }
        }
    }
    Some((sym, parts, cur))
}

fn roman(s: &str) -> R<i64> {
    if is_digits(s) {
        return int_digits(s);
    }
    let v = |c: char| -> i64 {
        match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => 0,
        }
    };
    let cs: Vec<char> = s.chars().collect();
    let mut total = 0;
    for i in 0..cs.len() {
        let x = v(cs[i]);
        if i + 1 < cs.len() && v(cs[i + 1]) > x {
            total -= x;
        } else {
            total += x;
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::summary_seat_re;

    #[test]
    fn summary_seat_names_stop_at_the_line_and_long_lines_end_quickly() {
        assert_eq!(summary_seat_re("Seat 3: fox trot (button) folded before Flop"), Some(("3", "fox trot")));
        assert_eq!(summary_seat_re("Seat 3: fox\ntrot folded before Flop"), None);
        assert_eq!(summary_seat_re("Seat 1: a folded\nSeat 2: b"), Some(("1", "a")));
        // Una línea fabricada de 4 MB sin palabra clave tardaba minutos.
        let long = format!("Seat 1: {}", "x".repeat(4 << 20));
        let began = std::time::Instant::now();
        assert_eq!(summary_seat_re(&long), None);
        assert!(began.elapsed() < std::time::Duration::from_secs(20));
    }
}
