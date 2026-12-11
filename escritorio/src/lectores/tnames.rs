//! Lectura de la descripción del torneo (nombre, buy-in, moneda, velocidad, bounty).
//! Cada patrón es un comparador escrito a mano, sin expresiones regulares.

use super::util::{num, is_ws, R};

pub struct TInfo {
    pub name: String,
    pub buyin: f64,
    pub currency: &'static str,
    pub speed: &'static str,
    pub is_bounty: bool,
}

pub fn speed_of(name: &str) -> &'static str {
    if name.contains("Hyper") || name.contains("Speed") {
        "hyper"
    } else if name.contains("Turbo") {
        "turbo"
    } else {
        "regular"
    }
}

fn info(name: &str, buyin: f64, cur: &'static str, bounty_ok: bool) -> TInfo {
    let bounty = bounty_ok && name.contains("Bounty");
    TInfo {
        name: name.to_string(),
        buyin,
        currency: cur,
        speed: speed_of(name),
        is_bounty: bounty,
    }
}

#[inline]
fn cur_of(c: char) -> Option<&'static str> {
    match c {
        '$' => Some("USD"),
        '¥' => Some("CNY"),
        '€' => Some("EUR"),
        '₮' => Some("USDT"),
        _ => None,
    }
}

/// `\d[\d,]*(?:\.\d+)?` greedy length at start of s (0 = no match).
fn amount_len(s: &str) -> usize {
    let b = s.as_bytes();
    if b.is_empty() || !b[0].is_ascii_digit() {
        return 0;
    }
    let mut k = 1;
    while k < b.len() && (b[k].is_ascii_digit() || b[k] == b',') {
        k += 1;
    }
    if k < b.len() && b[k] == b'.' {
        let mut d = 0;
        while k + 1 + d < b.len() && b[k + 1 + d].is_ascii_digit() {
            d += 1;
        }
        if d > 0 {
            k += 1 + d;
        }
    }
    k
}

/// TOKEN at start of s: (currency, amount str, total len).
fn token(s: &str) -> Option<(&'static str, &str, usize)> {
    let c = s.chars().next()?;
    let cur = cur_of(c)?;
    let rest = &s[c.len_utf8()..];
    let l = amount_len(rest);
    if l == 0 {
        return None;
    }
    Some((cur, &rest[..l], c.len_utf8() + l))
}

/// `^(\S[^$¥€₮]*?:) TOKEN(?:$| )` -> (group1, cur, amount)
fn prefix_match(s: &str) -> Option<(&str, &'static str, &str)> {
    let mut it = s.char_indices();
    let (_, c0) = it.next()?;
    if is_ws(c0) {
        return None;
    }
    for (i, c) in it {
        if c == ':' {
            let g1 = &s[..i + 1];
            let rest = &s[i + 1..];
            if let Some(r) = rest.strip_prefix(' ') {
                if let Some((cur, amt, l)) = token(r) {
                    let after = &r[l..];
                    if after.is_empty() || after.starts_with(' ') {
                        return Some((g1, cur, amt));
                    }
                }
            }
            // lazy group continues: ':' is allowed inside [^$¥€₮]
        } else if cur_of(c).is_some() {
            return None;
        }
    }
    None
}

/// `, [$¥€₮][\d.,]+[KMB]? GTD` search -> start
fn gtd_search(s: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(p) = s[from..].find(", ") {
        let a = from + p;
        let r = &s[a + 2..];
        if let Some(c) = r.chars().next() {
            if cur_of(c).is_some() {
                let r2 = &r[c.len_utf8()..];
                let b = r2.as_bytes();
                let mut k = 0;
                while k < b.len() && (b[k].is_ascii_digit() || b[k] == b'.' || b[k] == b',') {
                    k += 1;
                }
                if k > 0 {
                    let mut r3 = &r2[k..];
                    if r3.starts_with(' ') && r3.starts_with(" GTD") {
                        return Some(a);
                    }
                    if matches!(r3.as_bytes().first(), Some(b'K') | Some(b'M') | Some(b'B')) {
                        r3 = &r3[1..];
                        if r3.starts_with(" GTD") {
                            return Some(a);
                        }
                    }
                }
            }
        }
        from = a + 1;
    }
    None
}

/// positions of " " followed by a currency symbol, ascending
fn space_cur_positions(s: &str) -> Vec<usize> {
    let mut v = Vec::new();
    for (i, c) in s.char_indices() {
        if c == ' ' {
            if let Some(n) = s[i + 1..].chars().next() {
                if cur_of(n).is_some() {
                    v.push(i);
                }
            }
        }
    }
    v
}

/// `^(.*?) TOKEN(?: (\[[^\]]*\]))?$`
fn end_match(s: &str) -> Option<(&str, &'static str, &str)> {
    for p in space_cur_positions(s) {
        if let Some((cur, amt, l)) = token(&s[p + 1..]) {
            let after = &s[p + 1 + l..];
            if after.is_empty() {
                return Some((&s[..p], cur, amt));
            }
            if let Some(r) = after.strip_prefix(" [") {
                if let Some(e) = r.find(']') {
                    if e + 1 == r.len() {
                        return Some((&s[..p], cur, amt));
                    }
                }
            }
        }
    }
    None
}

/// `^(.*) TOKEN$`
fn end_bare(s: &str) -> Option<(&str, &'static str, &str)> {
    for p in space_cur_positions(s).into_iter().rev() {
        if let Some((cur, amt, l)) = token(&s[p + 1..]) {
            if p + 1 + l == s.len() {
                return Some((&s[..p], cur, amt));
            }
        }
    }
    None
}

/// `^(.*) TOKEN (\[[^\]]*\])$`
fn end_bracket_greedy(s: &str) -> Option<(&'static str, &str)> {
    for p in space_cur_positions(s).into_iter().rev() {
        if let Some((cur, amt, l)) = token(&s[p + 1..]) {
            let after = &s[p + 1 + l..];
            if let Some(r) = after.strip_prefix(" [") {
                if let Some(e) = r.find(']') {
                    if e + 1 == r.len() {
                        return Some((cur, amt));
                    }
                }
            }
        }
    }
    None
}

/// `^(.*?) ?([$¥€₮])(\d+(?:\.\d+)?)(?![\d,.])`
fn middle_match(s: &str) -> Option<(&str, &'static str, &str)> {
    let try_at = |q: usize| -> Option<(&'static str, &str)> {
        let c = s[q..].chars().next()?;
        let cur = cur_of(c)?;
        let r = &s[q + c.len_utf8()..];
        let b = r.as_bytes();
        let mut k = 0;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if k == 0 {
            return None;
        }
        if k < b.len() && b[k] == b'.' {
            let mut d = 0;
            while k + 1 + d < b.len() && b[k + 1 + d].is_ascii_digit() {
                d += 1;
            }
            if d > 0 {
                k += 1 + d;
            }
        }
        if k < b.len() && (b[k].is_ascii_digit() || b[k] == b',' || b[k] == b'.') {
            return None;
        }
        Some((cur, &r[..k]))
    };
    let mut idx: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
    idx.push(s.len());
    for &l in &idx {
        if s[l..].starts_with(' ') {
            if let Some((cur, amt)) = try_at(l + 1) {
                return Some((&s[..l], cur, amt));
            }
        }
        if let Some((cur, amt)) = try_at(l) {
            return Some((&s[..l], cur, amt));
        }
    }
    None
}

/// `gg_tournament_info(desc)`.
pub fn gg_tournament_info(desc: &str) -> R<TInfo> {
    let desc = desc.strip_prefix("T$ ").unwrap_or(desc);
    // _START
    if let Some(r) = desc.strip_prefix('$') {
        let l = amount_len(r);
        if l > 0 {
            let name = r[l..].trim_start_matches(is_ws);
            return Ok(info(name, num(&r[..l])?, "USD", false));
        }
    }
    let m = prefix_match(desc);
    let g = gtd_search(desc);
    if let (Some((g1, cur, amt)), None) = (m, g) {
        return Ok(info(g1, num(amt)?, cur, false));
    }
    if let Some(gs) = g {
        let pre = &desc[..gs];
        if let Some((g1, cur, amt)) = prefix_match(pre) {
            let name = if g1.contains(' ') { g1 } else { pre };
            return Ok(info(name, num(amt)?, cur, false));
        }
        if let Some((_, cur, amt)) = end_bare(pre) {
            let name = format!("{pre} ");
            return Ok(info(&name, num(amt)?, cur, true));
        }
        if let Some((cur, amt)) = end_bracket_greedy(pre) {
            return Ok(info(pre, num(amt)?, cur, true));
        }
        let name = format!("{pre},");
        return Ok(info(&name, 0.0, "", true));
    }
    if let Some((g1, cur, amt)) = end_match(desc) {
        return Ok(info(g1, num(amt)?, cur, true));
    }
    if let Some((g1, cur, amt)) = middle_match(desc) {
        return Ok(info(g1, num(amt)?, cur, false));
    }
    if let Some(c) = desc.chars().find(|&c| cur_of(c).is_some()) {
        return Ok(info(desc, 0.0, cur_of(c).unwrap(), false));
    }
    Ok(info("", 0.0, "", false))
}
