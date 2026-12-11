//! Historiales XML de iPoker (sesiones del cliente y la forma de un solo juego `<root>`).

use super::builder::*;
use super::stars::{avg_stack, multi_table, new_tournament};
use super::tnames::speed_of;
use super::util::*;
use super::xml::Doc;
use crate::util::isoformat_utc;
use crate::modelo::*;

const LAYOUTS: [(i32, &[i64]); 3] =
    [(6, &[10, 1, 3, 5, 6, 8]), (7, &[10, 1, 3, 4, 6, 8, 9]), (8, &[10, 1, 2, 4, 5, 6, 7, 9])];

/// `amount(s)`: keep digits . , then float(s.replace(",", "")).
pub fn amount(s: Option<&str>) -> R<f64> {
    let Some(s) = s else { return Ok(0.0) };
    if s.is_empty() {
        return Ok(0.0);
    }
    let mut t = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            t.push(c);
        }
        // ',' dropped by the later replace; other non-numeric chars removed
    }
    let kept_any = s.chars().any(|c| c.is_ascii_digit() || c == '.' || c == ',');
    if !kept_any {
        return Ok(0.0);
    }
    parse_float(&t)
}

fn card(tok: &str) -> Option<String> {
    let mut it = tok.chars();
    let s = match it.next()? {
        'H' => 'h',
        'D' => 'd',
        'C' => 'c',
        'S' => 's',
        _ => return None,
    };
    let r = it.as_str();
    let mut out = String::with_capacity(3);
    out.push_str(if r == "10" { "T" } else { r });
    out.push(s);
    Some(out)
}

fn seat_map(tablesize: i64, seats: &[i64]) -> Vec<(i64, i32)> {
    if let Some((_, lay)) = LAYOUTS.iter().find(|(n, _)| *n as i64 == tablesize) {
        if seats.iter().all(|s| lay.contains(s)) {
            return seats.iter().map(|&s| (s, lay.iter().position(|&x| x == s).unwrap() as i32 + 1)).collect();
        }
    }
    let mut sorted = seats.to_vec();
    sorted.sort();
    // later duplicates overwrite earlier ones
    let mut m: Vec<(i64, i32)> = Vec::new();
    for (i, s) in sorted.iter().enumerate() {
        match m.iter_mut().find(|e| e.0 == *s) {
            Some(e) => e.1 = i as i32 + 1,
            None => m.push((*s, i as i32 + 1)),
        }
    }
    m
}

pub struct Session {
    nickname: String,
    tablesize: i64,
    game: String,
    limit: String,
    table_name: String,
    tid: i64,
    tname: String,
    bounty: f64,
    rake: f64,
    total: f64,
    currency: &'static str,
    place: i64,
    win: f64,
    rebuy_cost: f64,
    /// ciegas de la cabecera de la sesión (cash: `<smallblind>`/`<bigblind>` o el `<gametype>`
    /// `Holdem NL €0.02/€0.04`); 0 si no las dice
    sb_cab: f64,
    bb_cab: f64,
}

/// Ciegas de la cabecera: `<smallblind>`/`<bigblind>`, o los montos del `<gametype>` en NL y PL
/// (en FL son las apuestas, no las ciegas).
fn ciegas_cabecera(sb: Option<&str>, bb: Option<&str>, gt: &[&str]) -> (f64, f64) {
    let a = |x: Option<&str>| amount(x).ok().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0);
    let (s, b) = (a(sb), a(bb));
    if b > 0.0 {
        return (if s > 0.0 { s } else { b / 2.0 }, b);
    }
    if matches!(gt.get(1).copied(), Some("NL") | Some("PL")) {
        if let Some((x, y)) = gt.get(2).and_then(|m| m.split_once('/')) {
            let (s, b) = (a(Some(x)), a(Some(y)));
            if b > 0.0 && s > 0.0 && s <= b {
                return (s, b);
            }
        }
    }
    (0.0, 0.0)
}

/// Lo que una mano dice de su nivel: la ciega grande es segura si alguien la puso entera (o la
/// chica entera, o lo dice la cabecera); si solo hay ciegas all-in más cortas no lo es, y `bb`
/// es lo más que se puso (la grande o el doble de la chica). `ante`: el ante más alto puesto
/// (0 si no hay), que ayuda a saber de qué nivel es una mano no segura.
#[derive(Clone, Copy, Debug)]
struct Nivel {
    seguro: bool,
    bb: f64,
    ante: f64,
    /// la hora de la pared de `<startdate>` (micros), para decidir la hora repetida
    pared: Option<i64>,
}

fn session(doc: &Doc, gen_el: usize) -> R<Session> {
    // g = {c.tag: c.text or ""}: later duplicates overwrite
    let mut g: Vec<(&str, &str)> = Vec::new();
    for &c in &doc.nodes[gen_el].children {
        let t = doc.nodes[c].tag;
        let v = doc.text(c);
        match g.iter_mut().find(|e| e.0 == t) {
            Some(e) => e.1 = v,
            None => g.push((t, v)),
        }
    }
    let get = |k: &str| g.iter().find(|e| e.0 == k).map(|e| e.1);
    let nickname = html_unescape(get("nickname").unwrap_or("")).into_owned();
    let ts = get("tablesize").unwrap_or("");
    let tablesize = if ts.is_empty() { 0 } else { parse_int(ts)? };
    let gt: Vec<&str> = split_ws(get("gametype").unwrap_or("Holdem NL")).collect();
    let game = gt.first().map(|s| s.to_string()).unwrap_or_else(|| "Holdem".into());
    let limit = gt.get(1).map(|s| s.to_string()).unwrap_or_else(|| "NL".into());
    let tn = get("tablename").unwrap_or("");
    let table_name = match tn.rfind(", ") {
        Some(p) => tn[p + 2..].to_string(),
        None => tn.to_string(),
    };
    let tc = get("tournamentcode").unwrap_or("");
    let tid = if tc.is_empty() { 0 } else { parse_int(tc)? };
    let tname = get("tournamentname").unwrap_or("").to_string();
    let parts: Vec<f64> = get("buyin").unwrap_or("").split('+').map(|x| amount(Some(x))).collect::<R<_>>()?;
    let bounty = if parts.len() >= 3 { parts[1] } else { 0.0 };
    let rake = if parts.len() >= 2 { parts[parts.len() - 1] } else { 0.0 };
    let total = amount(get("totalbuyin"))?;
    let cur_key = match get("tournamentcurrency") {
        Some(x) if !x.is_empty() => x,
        _ => get("currency").unwrap_or(""),
    };
    let currency = match cur_key {
        "EUR" => "EUR",
        "USD" => "USD",
        "GBP" => "GBP",
        _ => "",
    };
    let pl = get("place").unwrap_or("");
    let place = if is_digits(pl) { int_digits(pl)? } else { 0 };
    let win = amount(get("win"))?;
    let rebuys = match get("rebuys") {
        Some(x) if !x.is_empty() => x,
        _ => "0",
    };
    let nreb = if is_digits(rebuys) { int_digits(rebuys)? } else { 0 };
    let rebuy_cost = nreb as f64 * amount(get("totalrebuycost"))?;
    // las ciegas de la cabecera sirven en cash (en torneo cambian de nivel)
    let (sb_cab, bb_cab) = if tid == 0 { ciegas_cabecera(get("smallblind"), get("bigblind"), &gt) } else { (0.0, 0.0) };
    Ok(Session { nickname, tablesize, game, limit, table_name, tid, tname, bounty, rake, total, currency, place, win, rebuy_cost, sb_cab, bb_cab })
}

/// iPoker dates (5 accepted formats).
fn parse_date(s: &str) -> R<i64> {
    let s = strip_ws(s);
    // fields: Y m d H M S; format = sequence of (field or literal)
    #[derive(Clone, Copy)]
    enum T {
        Y,
        Mo,
        D,
        H,
        Mi,
        S,
        Lit(u8),
        Ws,
    }
    use T::*;
    let fmts: [&[T]; 5] = [
        &[Mo, Lit(b'-'), D, Lit(b'-'), Y, Ws, H, Lit(b':'), Mi, Lit(b':'), S],
        &[Y, Lit(b'-'), Mo, Lit(b'-'), D, Ws, H, Lit(b':'), Mi, Lit(b':'), S],
        &[D, Lit(b'-'), Mo, Lit(b'-'), Y, Ws, H, Lit(b':'), Mi, Lit(b':'), S],
        &[D, Lit(b'.'), Mo, Lit(b'.'), Y, Ws, H, Lit(b':'), Mi, Lit(b':'), S],
        &[Y, Lit(b'/'), Mo, Lit(b'/'), D, Ws, H, Lit(b':'), Mi, Lit(b':'), S],
    ];
    let b = s.as_bytes();
    fn d(b: &[u8], i: usize) -> Option<u8> {
        b.get(i).filter(|c| c.is_ascii_digit()).map(|c| c - b'0')
    }
    // candidate (len, value) list for a field at i, in regex alternation order
    fn cands(t: T, b: &[u8], i: usize) -> Vec<(usize, i64)> {
        let mut v = Vec::new();
        let two = |i: usize| -> Option<i64> { Some((d(b, i)? as i64) * 10 + d(b, i + 1)? as i64) };
        match t {
            Y => {
                if let (Some(a), Some(b2), Some(c), Some(e)) = (d(b, i), d(b, i + 1), d(b, i + 2), d(b, i + 3)) {
                    v.push((4, a as i64 * 1000 + b2 as i64 * 100 + c as i64 * 10 + e as i64));
                }
            }
            Mo => {
                // 1[0-2]|0[1-9]|[1-9]
                if let Some(x) = two(i) {
                    if (10..=12).contains(&x) || (1..=9).contains(&x) && d(b, i) == Some(0) {
                        v.push((2, x));
                    }
                }
                if let Some(x) = d(b, i) {
                    if x >= 1 {
                        v.push((1, x as i64));
                    }
                }
            }
            D => {
                // 3[01]|[12]\d|0[1-9]|[1-9]| [1-9]
                if let Some(x) = two(i) {
                    if (10..=31).contains(&x) || (1..=9).contains(&x) {
                        v.push((2, x));
                    }
                }
                if let Some(x) = d(b, i) {
                    if x >= 1 {
                        v.push((1, x as i64));
                    }
                }
                if b.get(i) == Some(&b' ') {
                    if let Some(x) = d(b, i + 1) {
                        if x >= 1 {
                            v.push((2, x as i64));
                        }
                    }
                }
            }
            H => {
                // 2[0-3]|[0-1]\d|\d
                if let Some(x) = two(i) {
                    if x <= 23 {
                        v.push((2, x));
                    }
                }
                if let Some(x) = d(b, i) {
                    v.push((1, x as i64));
                }
            }
            Mi => {
                if let Some(x) = two(i) {
                    if x <= 59 {
                        v.push((2, x));
                    }
                }
                if let Some(x) = d(b, i) {
                    v.push((1, x as i64));
                }
            }
            S => {
                if let Some(x) = two(i) {
                    if x <= 61 {
                        v.push((2, x));
                    }
                }
                if let Some(x) = d(b, i) {
                    v.push((1, x as i64));
                }
            }
            _ => {}
        }
        v
    }
    fn go(f: &[T], b: &[u8], i: usize, vals: &mut [i64; 6]) -> Option<usize> {
        let Some((&t, rest)) = f.split_first() else { return Some(i) };
        match t {
            Lit(c) => {
                if b.get(i) == Some(&c) {
                    go(rest, b, i + 1, vals)
                } else {
                    None
                }
            }
            Ws => {
                let mut j = i;
                while j < b.len() && matches!(b[j], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
                    j += 1;
                }
                if j == i {
                    return None;
                }
                // \s+ greedy with backtracking
                let mut k = j;
                while k > i {
                    if let Some(e) = go(rest, b, k, vals) {
                        return Some(e);
                    }
                    k -= 1;
                }
                None
            }
            _ => {
                let idx = match t {
                    Y => 0,
                    Mo => 1,
                    D => 2,
                    H => 3,
                    Mi => 4,
                    _ => 5,
                };
                for (l, v) in cands(t, b, i) {
                    vals[idx] = v;
                    if let Some(e) = go(rest, b, i + l, vals) {
                        return Some(e);
                    }
                }
                None
            }
        }
    }
    for f in fmts {
        let mut vals = [0i64; 6];
        if let Some(e) = go(f, b, 0, &mut vals) {
            if e != b.len() {
                continue; // unconverted data remains -> ValueError -> next format
            }
            if let Ok(us) = civil_micros(vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]) {
                return Ok(us);
            }
        }
    }
    perr(format!("iPoker date: {s}"))
}

pub struct IPokerParser {
    /// la zona de las horas del XML, que no la dicen: la de este equipo salvo que las opciones
    /// pidan otra (`hora::zona_de_lectura`)
    pub zona: super::hora::Zona,
}

impl IPokerParser {
    /// Games of a document: (session, doc, game node) via callback, like `iter_games`.
    pub fn parse_document(&self, text: &str, sink: &mut dyn FnMut(R<(Hand, super::Avisos)>)) -> R<()> {
        let t0 = if text.contains('\0') { std::borrow::Cow::Owned(text.replace('\0', "\n")) } else { std::borrow::Cow::Borrowed(text) };
        let mut t: &str = t0.trim_start_matches('\u{feff}');
        t = strip_ws(t);
        if t.starts_with("<?xml") {
            let p = t.find("?>").ok_or_else(|| ParseError("substring not found".into()))?;
            t = t[p + 2..].trim_start_matches(is_ws);
        }
        let doc = Doc::parse(t)?;
        let gen_el = doc.find(doc.root, "general").ok_or_else(|| ParseError("iPoker XML without <general>".into()))?;
        let sess = session(&doc, gen_el)?;
        let mut games = Vec::new();
        doc.iter_tag(doc.root, "game", &mut games);
        let mut leidas: Vec<R<(Hand, super::Avisos, Nivel)>> = games.iter().map(|&g| self.parse_game(&sess, &doc, g, None)).collect();
        // una mano con solo ciegas all-in más cortas que la grande no dice su nivel: se toma
        // el de la mano segura más cercana de la sesión (la anterior; si la grande de esa es
        // menor que lo que se pagó, el nivel subió y vale la siguiente; si el ante de la mano es
        // el de la siguiente y no el de la anterior, el nivel subió justo en esta mano)
        let seguras: Vec<(usize, Nivel)> =
            leidas.iter().enumerate().filter_map(|(i, r)| r.as_ref().ok().filter(|x| x.2.seguro).map(|x| (i, x.2))).collect();
        let igual = |a: f64, b: f64| (a - b).abs() < 1e-9;
        for i in 0..leidas.len() {
            let Ok((_, _, nv)) = &leidas[i] else { continue };
            if nv.seguro {
                continue;
            }
            let (pagado, ante) = (nv.bb, nv.ante);
            // solo sirven los niveles más altos que lo que se pagó
            let mayor = |n: &&(usize, Nivel)| n.1.bb > pagado + 1e-9;
            let antes = seguras.iter().rev().filter(|e| e.0 < i).take(1).find(mayor).map(|e| e.1);
            let despues = seguras.iter().filter(|e| e.0 > i).take(1).find(mayor).map(|e| e.1);
            let pista = match (antes, despues) {
                (Some(a), Some(d)) if ante > 0.0 && igual(ante, d.ante) && !igual(ante, a.ante) => Some(d.bb),
                (Some(a), _) => Some(a.bb),
                (_, Some(d)) => Some(d.bb),
                _ => None,
            };
            if pista.is_some() {
                leidas[i] = self.parse_game(&sess, &doc, games[i], pista);
            } else {
                // la ciega all-in por justo la del nivel (una mano vecina segura tiene la misma
                // ciega grande): lo pagado es el nivel, así que no es «ciega supuesta»
                let vecina_igual = seguras.iter().rev().filter(|e| e.0 < i).take(1).chain(seguras.iter().filter(|e| e.0 > i).take(1)).any(|e| igual(e.1.bb, pagado));
                if vecina_igual {
                    if let Ok((_, avisos, _)) = &mut leidas[i] {
                        avisos.ciega_supuesta = None;
                    }
                }
            }
        }
        // la hora que se repite al atrasar el reloj se decide por el orden de las manos
        let mut prev: Option<i64> = None;
        for (h, _, nv) in leidas.iter_mut().filter_map(|r| r.as_mut().ok()) {
            if let Some(pared) = nv.pared {
                let (utc, off) = super::hora::con_zona(self.zona, pared, prev);
                super::hora::poner_utc(h, utc, off);
                prev = Some(prev.map_or(utc, |p| p.max(utc)));
            }
        }
        for r in leidas {
            sink(r.map(|x| (x.0, x.1)));
        }
        Ok(())
    }

    /// Una mano. `pista`: la ciega grande del nivel cuando la mano no la dice (ver `parse_document`).
    fn parse_game(&self, sess: &Session, doc: &Doc, game: usize, pista: Option<f64>) -> R<(Hand, super::Avisos, Nivel)> {
        let mut avisos = super::Avisos::default();
        let mut b = HandBuilder::new("iPoker");
        let gc = doc.attr(game, "gamecode").ok_or_else(|| ParseError("int() argument must be a string, not 'NoneType'".into()))?;
        b.game_number = parse_int(gc)?;
        b.game = match sess.game.as_str() {
            "Holdem" => "Holdem",
            "Omaha" => "Omaha",
            "ShortDeck" => "ShortDeck",
            _ => return perr("unsupported iPoker game or limit"),
        };
        b.limit = match sess.limit.as_str() {
            "NL" => "NL",
            "PL" => "PL",
            "FL" => "FL",
            _ => return perr("unsupported iPoker game or limit"),
        };
        b.max_seats = sess.tablesize as i32;
        b.table_name = sess.table_name.clone();
        let gg = doc.find(game, "general");
        let mut pared = None;
        if let Some(gg) = gg {
            if let Some(sdn) = doc.find(gg, "startdate") {
                let sd = doc.text(sdn);
                if !sd.is_empty() {
                    let us = parse_date(sd)?;
                    let (utc, off) = self.zona.local_to_utc(us).0;
                    b.start_time = Some(isoformat_utc(utc).ok_or_else(|| ParseError("date value out of range".into()))?);
                    b.local_time = crate::util::isoformat_offset(utc, off);
                    pared = Some(us);
                }
            }
        }
        let mut prs: Vec<usize> = Vec::new();
        if let Some(gg) = gg {
            if let Some(pl) = doc.find(gg, "players") {
                for &c in &doc.nodes[pl].children {
                    doc.iter_tag(c, "player", &mut prs);
                }
            }
        }
        if prs.len() > MAX_JUGADORES {
            return perr(format!("more than {MAX_JUGADORES} players in the hand"));
        }
        let mut rooms = Vec::with_capacity(prs.len());
        for &p in &prs {
            let s = doc.attr(p, "seat").ok_or_else(|| ParseError("int() argument must be a string, not 'NoneType'".into()))?;
            rooms.push(parse_int(s)?);
        }
        let smap = seat_map(sess.tablesize, &rooms);
        let mut t = new_tournament(3, sess.tid);
        t.name = sess.tname.clone();
        t.buyin_total = sess.total;
        t.rake = sess.rake;
        t.bounty = sess.bounty;
        t.currency = sess.currency.to_string();
        t.speed = speed_of(&sess.tname).to_string();
        t.table_size = sess.tablesize as i32;
        if sess.bounty > 0.0 {
            t.is_bounty = true;
        }
        t.multi_table = multi_table(1, &t.name);
        let mut wins: Vec<(String, f64)> = Vec::new();
        let mut knockouts: Vec<(String, f64)> = Vec::new();
        for (k, &p) in prs.iter().enumerate() {
            let name = html_unescape(doc.attr(p, "name").unwrap_or("")).into_owned();
            let seat = smap.iter().find(|e| e.0 == rooms[k]).map(|e| e.1).unwrap();
            let chips = amount(doc.attr(p, "chips"))?;
            b.add_player(seat, &name, chips, false, 0.0);
            if doc.attr(p, "dealer") == Some("1") {
                b.button_seat = seat;
            }
            let w = amount(doc.attr(p, "win"))?;
            if w != 0.0 {
                match wins.iter_mut().find(|e| e.0 == name) {
                    Some(e) => e.1 = w,
                    None => wins.push((name.clone(), w)),
                }
            }
            if let Some(ko) = doc.find(p, "knockout") {
                let v = amount(doc.attr(ko, "tobounty"))?;
                if v != 0.0 {
                    match knockouts.iter_mut().find(|e| e.0 == name) {
                        Some(e) => e.1 = v,
                        None => knockouts.push((name.clone(), v)),
                    }
                }
            }
        }
        let hero_slot = b.idx(&sess.nickname);
        let (mut sb, mut bb, mut ante) = (0.0f64, 0.0f64, 0.0f64);
        let mut sb_name: Option<String> = None;
        let mut bb_name: Option<String> = None;
        let (mut sb_allin, mut bb_allin) = (false, false);
        let mut rounds = Vec::new();
        doc.iter_tag(game, "round", &mut rounds);
        for rnd in rounds {
            let rno = parse_int(doc.attr(rnd, "no").unwrap_or("0"))?;
            let st = (rno - 1).max(0) as usize;
            if rno >= 2 {
                b.new_street(st);
            }
            for &el in &doc.nodes[rnd].children {
                let tag = doc.nodes[el].tag;
                if tag == "cards" {
                    let typ = doc.attr(el, "type");
                    let cs: Vec<Option<String>> = split_ws(doc.text(el)).map(card).collect();
                    if typ == Some("Pocket") {
                        if cs.is_empty() || cs.iter().any(|c| c.is_none()) {
                            continue;
                        }
                        let cs: Vec<String> = cs.into_iter().map(|c| c.unwrap()).collect();
                        let who = html_unescape(doc.attr(el, "player").unwrap_or(""));
                        if *who == sess.nickname {
                            b.hole_cards(&who, cs);
                        } else {
                            b.show(&who, &cs, true);
                        }
                    } else {
                        b.board.extend(cs.into_iter().flatten().filter(|c| !c.is_empty()));
                    }
                } else if tag == "action" {
                    let who = html_unescape(doc.attr(el, "player").unwrap_or("")).into_owned();
                    let typ = parse_int(doc.attr(el, "type").unwrap_or("-1"))?;
                    let amt = amount(doc.attr(el, "sum"))?;
                    match typ {
                        15 => {
                            if amt > ante {
                                ante = amt;
                            }
                            b.post_ante(&who, amt);
                        }
                        1 => {
                            if amt > sb {
                                sb = amt;
                            }
                            b.post_blind(&who, BLIND_SB, amt);
                            sb_allin = b.idx(&who).map(|i| b.slots[i].remaining <= 1e-9).unwrap_or(false);
                            sb_name = Some(who);
                        }
                        2 => {
                            if amt > bb {
                                bb = amt;
                            }
                            b.post_blind(&who, BLIND_BB, amt);
                            bb_allin = b.idx(&who).map(|i| b.slots[i].remaining <= 1e-9).unwrap_or(false);
                            bb_name = Some(who);
                        }
                        0 => b.fold(&who)?,
                        4 => b.check(&who)?,
                        3 => b.call(&who, amt)?,
                        5 => b.bet(&who, amt)?,
                        23 => b.raise_to(&who, amt)?,
                        7 => {
                            if let Some(i) = b.idx(&who) {
                                let r = b.slots[i].remaining;
                                b.allin_added(&who, r)?;
                            }
                        }
                        // 8 y 9: se sienta afuera / vuelve (no cambian la mano)
                        8 | 9 => {}
                        _ => avisos.anotar("iPoker", b.game_number, &format!("{who}: action type {typ} sum {amt}")),
                    }
                }
            }
        }
        // una ciega que falta o all-in más corta no dice el nivel: sale de una ciega entera, de
        // la cabecera de la sesión (cash) o de la pista (una mano cercana de la sesión)
        let bb_entera = bb != 0.0 && !bb_allin;
        let sb_entera = sb != 0.0 && !sb_allin;
        let seguro;
        if bb_entera {
            seguro = true;
            if !sb_entera {
                sb = if sess.bb_cab > 0.0 && (sess.bb_cab - bb).abs() < 1e-9 { sess.sb_cab } else { bb / 2.0 };
            }
        } else if sess.bb_cab > 0.0 {
            seguro = true;
            bb = sess.bb_cab;
            if !sb_entera {
                sb = sess.sb_cab;
            }
        } else if sb_entera {
            seguro = true;
            bb = 2.0 * sb;
        } else {
            seguro = false;
            // lo más que se puso de ciega (la grande, o el doble de la chica)
            let pagado = bb.max(2.0 * sb);
            match pista {
                Some(p) if p > pagado + 1e-9 => {
                    bb = p;
                    sb = p / 2.0;
                }
                _ => {
                    // no hay de dónde sacar el nivel (la mano llegó sin el resto de su sesión,
                    // o ninguna mano cercana lo dice): queda lo pagado y se avisa como «ciega
                    // supuesta», porque el resultado en bb puede salir inflado
                    bb = pagado;
                    sb = pagado / 2.0;
                    avisos.ciega_supuesta = Some(if pagado > 0.0 {
                        format!("iPoker #{}: ciega grande supuesta {pagado} (lo pagado; nadie puso la ciega entera)", b.game_number)
                    } else {
                        format!("iPoker #{}: sin ciegas (no se sabe la ciega grande)", b.game_number)
                    });
                }
            }
        }
        // sin pista, en una mano no segura `bb` es lo que se pagó
        let nivel = Nivel { seguro, bb, ante, pared };
        b.sb = sb;
        b.bb = bb;
        b.ante = ante;
        for (n, w) in &wins {
            b.collect(n, *w, None);
        }
        for (n, v) in &knockouts {
            if let Some(i) = b.idx(n) {
                b.slots[i].p.result = Some(TournamentResult { bounty_won: *v, ..Default::default() });
            }
        }
        // Puesto, premio y recompras solo existen en torneo (`<tournamentcode>`).
        if let Some(hi) = hero_slot.filter(|_| sess.tid != 0) {
            if !b.slots[hi].dropped && b.idx(&b.slots[hi].p.name) == Some(hi) {
                let r = b.slots[hi].p.result.get_or_insert_with(TournamentResult::default);
                r.place = sess.place as i32;
                r.prize = sess.win;
                r.rebuy_cost = sess.rebuy_cost;
            }
        }
        if b.button_seat == 0 {
            let mut seats: Vec<i32> = b.live_slots().map(|(_, s)| s.p.seat).collect();
            seats.sort();
            let r = sb_name.as_deref().and_then(|n| b.idx(n)).or_else(|| bb_name.as_deref().and_then(|n| b.idx(n)));
            if let Some(ri) = r {
                let rs = b.slots[ri].p.seat;
                let k = seats.iter().position(|&s| s == rs).unwrap() as i64;
                let n = seats.len() as i64;
                b.button_seat = seats[(k - 1).rem_euclid(n) as usize];
            }
        }
        b.drop_undealt();
        let np = b.n_players() as i32;
        if np > b.max_seats {
            b.max_seats = np;
        }
        // Sin <tournamentcode> la sesión es de cash: sus importes son dinero de la
        // moneda de la sesión, no fichas de un torneo.
        if sess.tid != 0 {
            t.starting_stack = avg_stack(&b)?;
            b.tournament = Some(t);
        } else {
            b.currency = sess.currency.to_string();
        }
        let mut hand=b.build()?;
        descontar_devolucion_incluida(&mut hand);
        Ok((hand, avisos, nivel))
    }
}

// Algunos XML suman a «win» las fichas no igualadas. La derivación común ya
// descontó esa devolución de lo invertido. Separarla si explica exactamente
// el exceso sobre el bote evita cobrarla dos veces en el replay y el neto.
fn descontar_devolucion_incluida(hand: &mut Hand) {
    let cobrado: f64 = hand.players.iter().map(|p| p.won).sum();
    let exceso = cobrado - hand.total_pot;
    if exceso <= 1e-6 { return; }
    let reembolso = |p: &Player| hand.uncalled.get(&p.seat.to_string()).copied().unwrap_or(0.0);
    let candidatos: Vec<_> = hand.players.iter().enumerate().filter(|(_,p)|p.won>0.0)
        .filter_map(|(i,p)| { let cantidad=reembolso(p); (cantidad>0.0).then_some((i,cantidad)) }).collect();
    let total: f64 = candidatos.iter().map(|(_,v)|v).sum();
    if (exceso-total).abs()>1e-6 || candidatos.iter().any(|(i,v)|hand.players[*i].won+1e-6<*v){return;}
    for (i,cantidad) in candidatos {
        let p=&mut hand.players[i];
        p.won=(p.won-cantidad).max(0.0);
        p.won_bb=if hand.bb>0.0 {p.won/hand.bb} else {0.0};
        p.net=p.won+p.cashout-p.invested;
    }
}
