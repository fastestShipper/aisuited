//! Resúmenes de torneo -> `TournamentRecord` (datos del torneo y resultado del héroe).
//!
//! * **GGPoker** escribe un resumen por torneo al lado de los historiales, solo con el
//!   resultado del héroe (`Hero`):
//!   ```text
//!   Tournament #249773363, Spin&Gold #7, Hold'em No Limit
//!   Buy-in: $0.25
//!   3 Players
//!   Total Prize Pool: $0.5
//!   Tournament started 2025/12/14 14:40:55
//!   2nd : Hero, $0
//!   You finished in 2nd place.
//!   ```
//!   `Buy-in:` trae 1 monto (la entrada entera, Spin&Gold), 2 (premio + rake) o 3 (premio +
//!   rake + bounty en cualquier orden: el rake es el menor de los dos últimos). Las horas son
//!   la hora local del jugador. `You received a total of $X` es todo lo cobrado (con bounties).
//! * **PokerStars** escribe el «Tournament Summary» (`PokerStars Tournament #…`) con la tabla
//!   de puestos, horas en la zona del jugador y en ET, `You finished in Nth place`, las
//!   reentradas (`You made N re-entries for a total of $X`) y los bounties
//!   (`You collected N bounties for a total of USD X`).
//!
//! WPN/ACR no escribe un resumen de texto (su historial de torneos es una página HTML de la
//! web) e iPoker lleva el resultado del héroe dentro del XML de la sesión (lo toma
//! `modelo::torneos` de las manos). Ver `docs/lectores.md`.

use super::hora::{self, local_a_utc_opciones};
use super::stars::{eastern_to_utc, gg_game, money_code, time_findall};
use super::tnames::speed_of;
use super::util::{civil_micros, int_digits, is_digits, match_ymd_hms, num, num_greedy, ParseError, R};
use super::{Format, ParseOptions};
use crate::modelo::*;
use crate::util::{isoformat_offset, isoformat_utc};

// El lector del motor usa ceros por defecto. Solo devuelve un importe calculable
// cuando la exportación documenta el coste y el cobro del jugador.
#[derive(Default)]
pub(crate) struct TournamentRecord {
    pub tournament: Tournament,
    pub result: TournamentResult,
    pub hero: String,
    game: String,
    limit: String,
    hole_count: u8,
    hi_lo: bool,
    start_local: Option<String>,
    pub cost_known: bool,
    pub payout_known: bool,
    pub received_total: Option<f64>,
}
/// El formato de un archivo de resumen de torneo, o None si no es uno.
pub fn detect_summary(text: &str) -> Option<Format> {
    let s = text.trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t', '\0']);
    if let Some(r) = s.strip_prefix("Tournament #") {
        let head = super::char_prefix(r, 600);
        if head.contains("\nBuy-in:") || head.contains("\n Buy-in:") || head.contains("\r\nBuy-in:") {
            return Some(Format::GGPoker);
        }
        return None;
    }
    if s.starts_with("PokerStars Tournament #") {
        return Some(Format::PokerStars);
    }
    // correo de la sala ("Tournament History for your last N tournaments ...")
    for ln in s.lines().take(40) {
        if ln.trim_start_matches('\u{feff}').starts_with("PokerStars Tournament #") {
            return Some(Format::PokerStars);
        }
        if ln.starts_with("PokerStars Hand #") || ln.starts_with("Poker Hand #") {
            return None;
        }
    }
    None
}

/// Todos los resúmenes de un archivo (uno por torneo; un archivo puede traer varios).
/// `file_name` se usa para la hora de GG cuando trae la hora de la sesión.
pub fn parse_summaries(text: &str, file_name: Option<&str>, opts: &ParseOptions) -> Vec<R<TournamentRecord>> {
    let Some(fmt) = detect_summary(text) else { return vec![Err(ParseError("no es un resumen de torneo".into()))] };
    let t = text.replace("\r\n", "\n").replace('\r', "\n");
    let (marca, f): (&str, fn(&str, Option<&str>, &ParseOptions) -> R<TournamentRecord>) = match fmt {
        Format::GGPoker => ("Tournament #", gg_summary),
        _ => ("PokerStars Tournament #", ps_summary),
    };
    // bloques: desde cada línea que empieza con la marca hasta la siguiente
    let mut starts = Vec::new();
    let mut pos = 0usize;
    for ln in t.split_inclusive('\n') {
        if ln.trim_start_matches('\u{feff}').starts_with(marca) {
            starts.push(pos);
        }
        pos += ln.len();
    }
    let mut out = Vec::with_capacity(starts.len());
    for (i, &a) in starts.iter().enumerate() {
        let e = starts.get(i + 1).copied().unwrap_or(t.len());
        let block = &t[a..e];
        out.push(f(block, file_name, opts).map(|mut record| {
            check_units(&mut record,block);
            record
        }));
    }
    out
}

// No se convierte una reentrada o un premio en otra divisa al calcular ROI.
fn check_units(record: &mut TournamentRecord, block:&str) {
    let currency=&record.tournament.currency;
    if currency.is_empty(){return;}
    for line in block.lines().map(str::trim) {
        let upper=line.to_ascii_uppercase();
        let mismatch=upper.split(|c:char| !c.is_ascii_alphabetic()).any(|token|
            matches!(token,"USD"|"CAD"|"EUR"|"GBP"|"AUD"|"BRL"|"USDT"|"CNY"|"RUB") && token!=currency)
            || (line.contains('€') && currency!="EUR") || (line.contains('£') && currency!="GBP");
        if !mismatch {continue;}
        if line.starts_with("Buy-In:") || line.starts_with("Buy-in:") || line.starts_with("You made "){
            record.cost_known=false;
        } else if line.starts_with("You received") || line.starts_with("You collected") || line.starts_with("You finished")
          || (!record.hero.is_empty() && line.contains(&record.hero) && line.chars().next().is_some_and(|c|c.is_ascii_digit())) {
            record.payout_known=false;
        }
    }
}

/// `[$€...]NUM` or `USD NUM` at the start (after spaces) -> (currency code or "", amount, rest).
fn money(s: &str) -> Option<(&'static str, f64, &str)> {
    let s = s.trim_start();
    let s = match s.split_once(' ') {
        Some((c, r)) if c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()) => r.trim_start(),
        _ => s,
    };
    let (cur, r) = match s.chars().next() {
        Some(c) if money_code(c).is_some() => (money_code(c).unwrap(), &s[c.len_utf8()..]),
        _ => ("", s),
    };
    let l = num_greedy(r);
    if l == 0 {
        return None;
    }
    let v = num(&r[..l]).ok()?;
    Some((cur, v, &r[l..]))
}

/// Ordinal `112th` at the start -> (number, rest).
fn ordinal(s: &str) -> Option<(i32, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return None;
    }
    let r = &s[n..];
    let r = ["st", "nd", "rd", "th"].iter().find_map(|x| r.strip_prefix(x))?;
    Some((s[..n].parse().ok()?, r))
}

/// The buy-in split from its parts: 1 = the whole entry; 2 = prize + rake; 3 = prize + two
/// more in any order, the rake being the smaller (a bounty is a big share of the entry).
fn split_buyin(t: &mut Tournament, parts: &[f64]) {
    t.buyin_total = crate::util::fsum(parts.iter().copied());
    match parts.len() {
        0 => {}
        1 => t.buyin_prize = parts[0],
        2 => {
            t.buyin_prize = parts[0];
            t.rake = parts[1];
        }
        _ => {
            t.buyin_prize = parts[0];
            t.rake = parts[1].min(parts[2]);
            t.bounty = parts[1].max(parts[2]);
            t.is_bounty = t.bounty > 0.0;
        }
    }
}

/// First integer found in `s`.
fn first_int(s: &str) -> Option<i64> {
    let p = s.find(|c: char| c.is_ascii_digit())?;
    let r = &s[p..];
    let n = r.bytes().take_while(|b| b.is_ascii_digit() || *b == b',').count();
    r[..n].replace(',', "").parse().ok()
}

fn is_spin(name: &str) -> bool {
    let l = name.to_ascii_lowercase().replace(' ', "");
    l.contains("spin&gold") || l.contains("spin&go") || l.contains("spinandgold") || l.contains("spingold")
}

fn is_satellite_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("satellite") || l.contains("satélite") || l.contains("qualifier") || l.contains(" step ")
}

fn hero_alias(opts: &ParseOptions, site: &str) -> Option<String> {
    opts.hero_names
        .iter()
        .find(|e| e.0 == site)
        .or_else(|| opts.hero_names.iter().find(|e| e.0 == "*"))
        .map(|e| e.1.clone())
        .filter(|n| !n.is_empty())
}

/// Common tail of a record: Spin & satellite flags, multiplier.
fn finish_tournament(rec: &mut TournamentRecord) {
    let t = &mut rec.tournament;
    if t.speed.is_empty() {
        t.speed = speed_of(&t.name).to_string();
    }
    if is_spin(&t.name) {
        t.table_size = 3;
        if t.buyin_total > 0.0 && t.prize_pool > 0.0 {
            t.multiplier = (t.prize_pool / t.buyin_total).round().max(1.0);
        }
    }
    if is_satellite_name(&t.name) || !rec.result.prize_ticket.is_empty() {
        t.is_satellite = true;
    }
    if !t.is_bounty {
        let l = t.name.to_ascii_lowercase();
        t.is_bounty = t.bounty > 0.0 || l.contains("bounty") || l.contains("knockout") || l.contains("pko") || l.contains("mystery");
    }
    t.multi_table = t.entrants > 10 && t.multiplier == 0.0;
    if rec.result.entries == 0 {
        rec.result.entries = 1;
    }
}

// ------------------------------------------------------------------ GGPoker
fn gg_summary(block: &str, file_name: Option<&str>, opts: &ParseOptions) -> R<TournamentRecord> {
    let mut lines = block.lines().map(|l| l.trim_start_matches('\u{feff}').trim_end());
    let l0 = lines.next().unwrap_or("");
    let r = l0.strip_prefix("Tournament #").ok_or_else(|| ParseError("GG summary header".into()))?;
    let n = r.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return Err(ParseError(format!("GG summary header: {l0}")));
    }
    let mut rec = TournamentRecord::default();
    let t = &mut rec.tournament;
    t.site_id = SITE_GG;
    t.id = int_digits(&r[..n])?;
    t.speed = String::new();
    let rest = r[n..].strip_prefix(", ").unwrap_or(&r[n..]).trim();
    // "<name>, <game>": the game is the last ", " part when it reads as one
    match rest.rfind(", ").map(|p| (p, gg_game(&rest[p + 2..]))) {
        Some((p, Ok((0, g)))) => {
            t.name = rest[..p].to_string();
            rec.game = g.game.to_string();
            rec.limit = g.limit.to_string();
            rec.hole_count = g.hole;
            rec.hi_lo = g.hi_lo;
        }
        _ => t.name = rest.to_string(),
    }
    let mut received: Option<f64> = None;
    let mut row_prize: Option<(f64, String)> = None;
    let mut start_local: Option<i64> = None;
    let mut end_local: Option<i64> = None;
    for ln in lines {
        let l = ln.trim();
        if l.is_empty() {
            continue;
        }
        if let Some(x) = l.strip_prefix("Buy-in:") {
            let x = x.trim();
            if x.eq_ignore_ascii_case("freeroll") {
                rec.tournament.currency = "USD".into();
                rec.cost_known = true;
                continue;
            }
            let mut parts = Vec::new();
            for p in x.split('+') {
                if let Some((cur, v, _)) = money(p) {
                    if !cur.is_empty() {
                        rec.tournament.currency = cur.to_string();
                    }
                    parts.push(v);
                }
            }
            rec.cost_known = !parts.is_empty() && parts.len() == x.split('+').count();
            split_buyin(&mut rec.tournament, &parts);
        } else if let Some(x) = l.strip_suffix(" Players").or_else(|| l.strip_suffix(" Player")) {
            if let Some(v) = first_int(x) {
                rec.tournament.entrants = v;
            }
        } else if let Some(x) = l.strip_prefix("Total Prize Pool:") {
            if let Some((cur, v, _)) = money(x) {
                rec.tournament.prize_pool = v;
                if !cur.is_empty() && rec.tournament.currency.is_empty() {
                    rec.tournament.currency = cur.to_string();
                }
            }
        } else if let Some(x) = l.strip_prefix("Tournament started ") {
            start_local = local_us(x);
        } else if let Some(x) = l.strip_prefix("Tournament finished ") {
            end_local = local_us(x);
        } else if let Some(x) = l.strip_prefix("You finished") {
            // "You finished in 2nd place." / "You finished the tournament in 112th place."
            if let Some(p) = x.find(" in ") {
                if let Some((v, _)) = ordinal(&x[p + 4..]) {
                    rec.result.place = v;
                }
            }
        } else if let Some(x) = l.strip_prefix("You received a total of") {
            if let Some((_, v, _)) = money(x) {
                received = Some(v);
            }
        } else if l.contains("re-entr") || l.contains("reentr") || l.contains("Re-entr") || l.contains("re-enter") {
            if let Some(v) = first_int(l) {
                rec.result.entries = i32::try_from(v).ok().and_then(|v| v.checked_add(1)).ok_or_else(|| ParseError("cantidad de reentradas inválida".into()))?;
            }
        } else if let Some((_, r)) = ordinal(l) {
            // "2nd : Hero, $0"
            if let Some(x) = r.strip_prefix(" : ") {
                if let Some(p) = x.rfind(", ") {
                    rec.hero = x[..p].to_string();
                    let amt = x[p + 2..].trim();
                    match money(amt) {
                        Some((_, v, tail)) => row_prize = Some((v, if tail.trim().is_empty() { String::new() } else { amt.to_string() })),
                        None => row_prize = Some((0.0, amt.to_string())),
                    }
                    if rec.result.place == 0 {
                        rec.result.place = ordinal(l).map(|x| x.0).unwrap_or(0);
                    }
                } else {
                    rec.hero = x.trim().to_string();
                }
            }
        } else if let Some(x) = l.strip_prefix("You collected ") {
            if let Some(p) = x.find("total of") {
                let y = x[p + 8..].trim_start();
                let y = y.split_once(' ').filter(|(c, _)| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase())).map(|(_, r)| r).unwrap_or(y);
                if let Some((_, v, _)) = money(y) {
                    rec.result.bounty_won = v;
                }
            }
        }
    }
    if let Some((v, ticket)) = row_prize {
        rec.payout_known = ticket.is_empty();
        rec.result.prize = v;
        rec.result.prize_ticket = ticket;
    }
    if let Some(v) = received {
        rec.payout_known = true;
        rec.received_total = Some(v);
        rec.result.prize = v;
    }
    if rec.hero == "Hero" || rec.hero.is_empty() {
        if let Some(a) = hero_alias(opts, "GGPoker") {
            rec.hero = a;
        } else if rec.hero.is_empty() {
            rec.hero = "Hero".into();
        }
    }
    // hours: the player's local time; the file name (with the session time) or the options
    let sess = file_name.and_then(hora::gg_session_utc);
    let conv = |local: i64| -> (i64, i32) {
        match sess {
            Some(s) if (local - s).abs() <= 14 * 3_600_000_000 => {
                let off = (((local - s) as f64 / 60e6 / 15.0).round() * 15.0) as i32;
                (local - off as i64 * 60_000_000, off)
            }
            _ => local_a_utc_opciones(local, opts),
        }
    };
    if let Some(l) = start_local {
        let (u, off) = conv(l);
        rec.tournament.start_time = isoformat_utc(u);
        rec.start_local = isoformat_offset(u, off);
    }
    if let Some(l) = end_local {
        let (u, _) = conv(l);
        rec.tournament.end_time = isoformat_utc(u);
    }
    rec.result.eliminated = rec.result.place > 1;
    finish_tournament(&mut rec);
    Ok(rec)
}

/// `YYYY/MM/DD H:MM:SS` at the start -> local micros.
fn local_us(s: &str) -> Option<i64> {
    let (_, f) = match_ymd_hms(s.trim())?;
    civil_micros(f[0], f[1], f[2], f[3], f[4], f[5]).ok()
}

// ------------------------------------------------------------------ PokerStars
/// "No Limit Hold'em", "Pot Limit 5 Card Omaha", "No Limit Omaha Hi/Lo", "No Limit 6+ Hold'em"...
fn ps_game(desc: &str, rec: &mut TournamentRecord) {
    let mut g = desc.trim();
    let mut limit = "";
    for (p, l) in [("No Limit ", "NL"), ("Pot Limit ", "PL"), ("Fixed Limit ", "FL"), ("Limit ", "FL")] {
        if let Some(x) = g.strip_prefix(p) {
            limit = l;
            g = x;
            break;
        }
    }
    let hi_lo = g.ends_with("Hi/Lo");
    let base = g.trim_end_matches(" Hi/Lo");
    let (game, hole) = match base {
        "Hold'em" => ("Holdem", 2),
        "Omaha" => ("Omaha", 4),
        "5 Card Omaha" => ("Omaha", 5),
        "6 Card Omaha" => ("Omaha", 6),
        "6+ Hold'em" => ("ShortDeck", 2),
        _ => {
            rec.game = g.to_string();
            rec.limit = limit.to_string();
            return;
        }
    };
    rec.game = game.to_string();
    rec.limit = limit.to_string();
    rec.hole_count = hole;
    rec.hi_lo = hi_lo;
}

/// A PokerStars time line -> (UTC, offset of the first time) using the ET time when present.
fn ps_time(s: &str) -> Option<(i64, Option<i32>)> {
    let times = time_findall(s);
    let first = times.first()?;
    let f = first.0;
    let first_us = civil_micros(f[0], f[1], f[2], f[3], f[4], f[5]).ok()?;
    let utc = if let Some(et) = times.iter().rev().find(|x| x.1 == "ET") {
        let g = et.0;
        eastern_to_utc(civil_micros(g[0], g[1], g[2], g[3], g[4], g[5]).ok()?, g[0])
    } else if let Some(z) = hora::zona(first.1).filter(|_| !first.1.is_empty()) {
        z.local_to_utc(first_us).0 .0
    } else {
        // sin zona (o una que no se reconoce): la hora de la PC donde se jugó
        hora::utc_del_sistema(first_us)
    };
    Some((utc, Some((((first_us - utc) as f64 / 60e6 / 15.0).round() * 15.0) as i32)))
}

/// A row of the places table: `  2: name [3] (Country), $1,234.50 (12.3%)` ->
/// (place, name, entries, prize text).
fn ps_row(ln: &str) -> Option<(i32, &str, i32, &str)> {
    let s = ln.trim_start();
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return None;
    }
    let r = s[n..].strip_prefix(": ")?;
    let place: i32 = s[..n].parse().ok()?;
    // "name (Country), tail" -- the country paren is the last " (" whose ")" is followed by ","
    let (mut name, tail) = {
        let mut cut = None;
        let mut from = r.len();
        while let Some(p) = r[..from].rfind(" (") {
            if let Some(q) = r[p..].find("),") {
                cut = Some((&r[..p], &r[p + q + 2..]));
                break;
            }
            from = p;
        }
        match cut {
            Some(c) => c,
            None if r.trim_end().ends_with(')') && r.contains(" (") => (&r[..r.rfind(" (").unwrap()], ""),
            None => match r.find(", ") {
                Some(p) => (&r[..p], &r[p + 2..]),
                None => (r.trim_end_matches(','), ""),
            },
        }
    };
    let mut entries = 1;
    if let Some(p) = name.rfind(" [") {
        if let Some(x) = name[p + 2..].strip_suffix(']') {
            if is_digits(x) {
                entries = x.parse().unwrap_or(1);
                name = &name[..p];
            }
        }
    }
    Some((place, name, entries, tail.trim()))
}

fn ps_summary(block: &str, _file_name: Option<&str>, opts: &ParseOptions) -> R<TournamentRecord> {
    let mut rec = TournamentRecord::default();
    let mut lines = block.lines().map(|l| l.trim_start_matches('\u{feff}').trim_end()).peekable();
    let l0 = lines.next().unwrap_or("");
    let r = l0.strip_prefix("PokerStars Tournament #").ok_or_else(|| ParseError("PokerStars summary header".into()))?;
    let n = r.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return Err(ParseError(format!("PokerStars summary header: {l0}")));
    }
    rec.tournament.site_id = SITE_POKERSTARS;
    rec.tournament.id = int_digits(&r[..n])?;
    rec.tournament.speed = String::new();
    let desc = r[n..].strip_prefix(", ").unwrap_or("");
    ps_game(desc, &mut rec);
    let mut name_parts: Vec<&str> = Vec::new();
    let mut rows: Vec<&str> = Vec::new();
    let mut received: Option<f64> = None;
    let mut seen_buyin = false;
    let mut eliminated = false;
    let mut buyin_txt = String::new();
    for ln in lines {
        let l = ln.trim();
        if l.is_empty() {
            continue;
        }
        if let Some(x) = l.strip_prefix("Buy-In:") {
            seen_buyin = true;
            let x = x.trim();
            let (body, code) = match x.rsplit_once(' ') {
                Some((b, c)) if c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()) => (b, c),
                _ => (x, ""),
            };
            let mut parts = Vec::new();
            let mut cur = code.to_string();
            for p in body.split('/') {
                if let Some((c, v, _)) = money(p) {
                    if cur.is_empty() && !c.is_empty() {
                        cur = c.to_string();
                    }
                    parts.push(v);
                }
            }
            rec.tournament.currency = cur;
            rec.cost_known = !parts.is_empty() && parts.len() == body.split('/').count();
            split_buyin(&mut rec.tournament, &parts);
            buyin_txt = body.replace('/', "+");
            continue;
        }
        if !seen_buyin {
            if !l.starts_with("Tournament History") && !l.contains('@') {
                name_parts.push(l);
            }
            continue;
        }
        if let Some(x) = l.strip_suffix(" players").or_else(|| l.strip_suffix(" player")) {
            if let Some(v) = first_int(x) {
                rec.tournament.entrants = v;
            }
        } else if let Some(x) = l.strip_prefix("Total Prize Pool:") {
            match money(x) {
                Some((_, v, tail)) => {
                    rec.tournament.prize_pool = v;
                    let t = tail.trim();
                    if !t.is_empty() && !(t.len() == 3 && t.bytes().all(|b| b.is_ascii_uppercase())) {
                        rec.tournament.is_satellite = true;
                    }
                }
                None => rec.tournament.is_satellite = true,
            }
        } else if l.starts_with("Target Tournament #") || l.contains("tickets to the target tournament") {
            rec.tournament.is_satellite = true;
        } else if let Some(x) = l.strip_prefix("Tournament started ") {
            if let Some((u, off)) = ps_time(x) {
                rec.tournament.start_time = isoformat_utc(u);
                if let Some(o) = off {
                    rec.start_local = isoformat_offset(u, o);
                }
            }
        } else if let Some(x) = l.strip_prefix("Tournament finished ") {
            if let Some((u, _)) = ps_time(x) {
                rec.tournament.end_time = isoformat_utc(u);
            }
        } else if let Some(x) = l.strip_prefix("You finished in ") {
            if let Some((v, tail)) = ordinal(x) {
                rec.result.place = v;
                eliminated = true;
                if let Some(p) = tail.find("received") {
                    if let Some((_, amt, _)) = money(&tail[p + 8..]) {
                        received = Some(amt);
                    }
                }
            }
        } else if let Some(x) = l.strip_prefix("You made ") {
            // "You made 1 re-entries for a total of $530.00."
            // "You made 5 rebuys and 1 addons for a total of USD 3,180.00."
            if l.contains("re-entr") {
                if let Some(v) = first_int(x) {
                    rec.result.entries = i32::try_from(v).ok().and_then(|v| v.checked_add(1)).ok_or_else(|| ParseError("cantidad de reentradas inválida".into()))?;
                }
            }
            if let Some(p) = x.find("total of") {
                if let Some((_, amt, _)) = money(&x[p + 8..]) {
                    rec.result.rebuy_cost = crate::util::round10(rec.result.rebuy_cost + amt);
                }
            }
        } else if let Some(x) = l.strip_prefix("You collected ") {
            // "You collected 5 bounties for a total of USD 875.00."
            if let Some(p) = x.find("total of") {
                let y = x[p + 8..].trim_start();
                let y = y.split_once(' ').filter(|(c, _)| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase())).map(|(_, r)| r).unwrap_or(y);
                if let Some((_, amt, _)) = money(y) {
                    rec.result.bounty_won = amt;
                }
            }
        } else if l.starts_with("You received ") {
            if let Some(p) = l.find(|c: char| c.is_ascii_digit() || money_code(c).is_some()) {
                if let Some((_, amt, _)) = money(&l[p..]) {
                    received = Some(amt);
                }
            }
        } else if l.as_bytes()[0].is_ascii_digit() {
            rows.push(ln);
        }
    }
    // PokerStars' summary has no name (only a "Super Satellite"-like line, sometimes): the
    // game and the buy-in, as the client shows it
    rec.tournament.name = if name_parts.is_empty() {
        format!("{desc} {buyin_txt}").trim().to_string()
    } else {
        name_parts.join(" ")
    };
    // the hero's row: by place, else by the configured nick, else "Hero"
    let alias = hero_alias(opts, "PokerStars");
    let mut hero_row = None;
    if rec.result.place > 0 {
        hero_row = rows.iter().filter_map(|r| ps_row(r)).find(|x| x.0 == rec.result.place);
    }
    if hero_row.is_none() {
        let want = alias.clone().unwrap_or_else(|| "Hero".into());
        hero_row = rows.iter().filter_map(|r| ps_row(r)).find(|x| x.1 == want);
    }
    if let Some((place, name, entries, tail)) = hero_row {
        rec.hero = name.to_string();
        if rec.result.place == 0 {
            rec.result.place = place;
            eliminated = true;
        }
        if rec.result.entries == 0 && entries > 1 {
            rec.result.entries = entries;
        }
        let t = tail.trim();
        if !t.is_empty() && t != "still playing" {
            match money(t) {
                Some((_, v, rest)) => {
                    rec.payout_known = true;
                    rec.result.prize = v;
                    let rest = rest.trim();
                    if !rest.is_empty() && !rest.starts_with('(') {
                        rec.result.prize_ticket = t.to_string();
                    }
                }
                None => {
                    if !t.starts_with('(') {
                        rec.result.prize_ticket = t.to_string();
                    } else if t.contains("qualified") {
                        rec.result.prize_ticket = t.trim_matches(|c| c == '(' || c == ')').to_string();
                    }
                }
            }
        }
    } else if let Some(a) = alias {
        rec.hero = a;
    }
    if let Some(v) = received {
        rec.payout_known = true;
        rec.result.prize = v;
    }
    rec.result.eliminated = eliminated && rec.result.place > 1;
    finish_tournament(&mut rec);
    Ok(rec)
}
