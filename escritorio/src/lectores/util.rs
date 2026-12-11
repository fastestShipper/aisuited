//! Ayudas chicas y sin asignaciones para los lectores: números (`NUM` = `[\d,]+(?:\.\d+)?`),
//! enteros, separación por espacios, fechas y entidades HTML.

use super::entities::{HTML5, INVALID_CHARREFS, INVALID_CODEPOINTS};

use crate::util::{days0001_from_civil, isoformat_utc, MICROS_PER_DAY};
use std::borrow::Cow;

pub use super::ParseError;
pub type R<T> = Result<T, ParseError>;

#[inline]
pub fn perr<T>(s: impl Into<String>) -> R<T> {
    Err(ParseError(s.into()))
}

/// Whitespace test for one char (Unicode White_Space + the ASCII separators 0x1c..0x1f).
#[inline]
pub fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1f' | '\u{85}' | '\u{a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// Strip whitespace (as `is_ws`) at both ends.
#[inline]
pub fn strip_ws(s: &str) -> &str {
    s.trim_matches(is_ws)
}

/// Whitespace split, iterator of non-empty tokens.
#[inline]
pub fn split_ws(s: &str) -> impl Iterator<Item = &str> {
    s.split(is_ws).filter(|t| !t.is_empty())
}

/// Non-empty and only ASCII digits.
#[inline]
pub fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Parse a float (whitespace stripped, digit-separating underscores allowed).
pub fn parse_float(s: &str) -> R<f64> {
    let t = strip_ws(s);
    let parsed = if !t.contains('_') {
        t.parse::<f64>()
    } else {
        let b = t.as_bytes();
        let mut o = String::with_capacity(t.len());
        for (i, &c) in b.iter().enumerate() {
            if c == b'_' {
                let ok = i > 0 && b[i - 1].is_ascii_digit() && i + 1 < b.len() && b[i + 1].is_ascii_digit();
                if !ok {
                    return perr(format!("could not convert string to float: {s:?}"));
                }
                continue;
            }
            o.push(c as char);
        }
        if !t.is_ascii() {
            return perr(format!("could not convert string to float: {s:?}"));
        }
        o.parse::<f64>()
    };
    parsed.map_err(|_| ParseError(format!("could not convert string to float: {s:?}")))
}

/// A number with thousands separators: commas are dropped, then `parse_float`.
#[inline]
pub fn num(s: &str) -> R<f64> {
    if !s.contains(',') {
        // fast path: plain ASCII number
        if let Ok(v) = s.parse::<f64>() {
            if s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                return Ok(v);
            }
        }
        return parse_float(s);
    }
    let mut buf = [0u8; 64];
    let mut n = 0;
    let mut small = true;
    for &b in s.as_bytes() {
        if b == b',' {
            continue;
        }
        if n == 64 {
            small = false;
            break;
        }
        buf[n] = b;
        n += 1;
    }
    if small {
        if let Ok(t) = std::str::from_utf8(&buf[..n]) {
            return parse_float(t);
        }
    }
    parse_float(&s.replace(',', ""))
}

/// Integer from a string of ASCII digits (the matcher already guarantees digits).
#[inline]
pub fn int_digits(s: &str) -> R<i64> {
    let mut v: i64 = 0;
    for b in s.bytes() {
        if !b.is_ascii_digit() {
            return perr(format!("invalid literal for int(): {s:?}"));
        }
        v = v.checked_mul(10).and_then(|v| v.checked_add((b - b'0') as i64)).ok_or_else(|| ParseError("int overflow".into()))?;
    }
    if s.is_empty() {
        return perr("invalid literal for int(): ''");
    }
    Ok(v)
}

/// Integer from arbitrary text (strip, sign, underscores).
pub fn parse_int(s: &str) -> R<i64> {
    let t = strip_ws(s);
    let (neg, d) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let d2: Cow<str> = if d.contains('_') { Cow::Owned(d.replace('_', "")) } else { Cow::Borrowed(d) };
    if d.starts_with('_') || d.ends_with('_') || d.contains("__") {
        return perr(format!("invalid literal for int(): {s:?}"));
    }
    let v = int_digits(&d2).map_err(|_| ParseError(format!("invalid literal for int(): {s:?}")))?;
    Ok(if neg { -v } else { v })
}

/// NUM = `[\d,]+(?:\.\d+)?` — candidate match lengths at the start of `s`, in the order a
/// backtracking matcher tries them.
#[inline]
pub fn num_cands(s: &str) -> NumCands<'_> {
    let b = s.as_bytes();
    let mut l = 0;
    while l < b.len() && (b[l].is_ascii_digit() || b[l] == b',') {
        l += 1;
    }
    NumCands { b, k: l, frac: None }
}

pub struct NumCands<'a> {
    b: &'a [u8],
    k: usize,              // current [\d,]+ length
    frac: Option<usize>,   // remaining fraction digit count to try (None = not started)
}

impl Iterator for NumCands<'_> {
    type Item = usize;
    #[inline]
    fn next(&mut self) -> Option<usize> {
        loop {
            if self.k == 0 {
                return None;
            }
            let k = self.k;
            match self.frac {
                None => {
                    // start this k: fraction attempts first
                    let b = self.b;
                    if k < b.len() && b[k] == b'.' {
                        let mut d = 0;
                        while k + 1 + d < b.len() && b[k + 1 + d].is_ascii_digit() {
                            d += 1;
                        }
                        if d > 0 {
                            self.frac = Some(d - 1);
                            return Some(k + 1 + d);
                        }
                    }
                    self.frac = Some(usize::MAX); // marker: fractions done, emit bare
                }
                Some(usize::MAX) => {
                    self.frac = None;
                    self.k -= 1;
                    return Some(k);
                }
                Some(0) => {
                    self.frac = Some(usize::MAX);
                }
                Some(d) => {
                    self.frac = Some(d - 1);
                    return Some(k + 1 + d);
                }
            }
        }
    }
}

/// Greedy NUM match length at start of `s` (first candidate), 0 when none.
#[inline]
pub fn num_greedy(s: &str) -> usize {
    num_cands(s).next().unwrap_or(0)
}

/// `\d+` greedy length.
#[inline]
pub fn digits_len(s: &str) -> usize {
    s.bytes().take_while(|b| b.is_ascii_digit()).count()
}

/// `cards(s)`: `[c for c in s.replace(",", " ").split() if c]`.
#[inline]
pub fn cards_of(s: &str) -> Vec<String> {
    s.split(|c: char| c == ',' || is_ws(c)).filter(|t| !t.is_empty()).map(str::to_owned).collect()
}

/// First `\[([^\]]*)\]` in `s`: (start of '[', inner).
#[inline]
pub fn bracket(s: &str) -> Option<(usize, &str)> {
    let a = memchr::memchr(b'[', s.as_bytes())?;
    let e = memchr::memchr(b']', &s.as_bytes()[a + 1..])?;
    Some((a, &s[a + 1..a + 1 + e]))
}

/// All `\[([^\]]*)\]` inners (findall).
pub fn brackets(s: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut p = 0;
    while let Some((a, inner)) = bracket(&s[p..]) {
        v.push(inner);
        p += a + inner.len() + 2;
    }
    v
}

/// Validated civil date-time -> micros since 0001-01-01.
pub fn civil_micros(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> R<i64> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&mo) {
        return perr("time data does not match format");
    }
    let dim = match mo {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
    };
    if !(1..=dim).contains(&d) || !(0..=23).contains(&h) || !(0..=59).contains(&mi) || !(0..=59).contains(&s) {
        return perr("time data does not match format / out of range");
    }
    Ok(days0001_from_civil(y, mo as u32, d as u32) * MICROS_PER_DAY + ((h * 60 + mi) * 60 + s) * 1_000_000)
}

/// Matches `\d{4}/\d{2}/\d{2} \d{1,2}:\d{2}:\d{2}` at the start of `s`; returns (len, fields).
pub fn match_ymd_hms(s: &str) -> Option<(usize, [i64; 6])> {
    let b = s.as_bytes();
    let dig = |i: usize, n: usize| -> Option<i64> {
        if i + n > b.len() {
            return None;
        }
        let mut v = 0;
        for &c in &b[i..i + n] {
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (c - b'0') as i64;
        }
        Some(v)
    };
    let y = dig(0, 4)?;
    if b.get(4) != Some(&b'/') {
        return None;
    }
    let mo = dig(5, 2)?;
    if b.get(7) != Some(&b'/') {
        return None;
    }
    let d = dig(8, 2)?;
    if b.get(10) != Some(&b' ') {
        return None;
    }
    let hl = if b.get(12).is_some_and(|c| c.is_ascii_digit()) { 2 } else { 1 };
    let h = dig(11, hl)?;
    let i = 11 + hl;
    if b.get(i) != Some(&b':') {
        return None;
    }
    let mi = dig(i + 1, 2)?;
    if b.get(i + 3) != Some(&b':') {
        return None;
    }
    let se = dig(i + 4, 2)?;
    Some((i + 6, [y, mo, d, h, mi, se]))
}

/// `YYYY/MM/DD HH:MM:SS` matched by `match_ymd_hms` -> ISO UTC.
pub fn ymd_hms_iso(f: [i64; 6]) -> R<String> {
    let us = civil_micros(f[0], f[1], f[2], f[3], f[4], f[5])?;
    isoformat_utc(us).ok_or_else(|| ParseError("date out of range".into()))
}

/// HTML entity decoding (named HTML5 entities and numeric references).
pub fn html_unescape(s: &str) -> Cow<'_, str> {
    if !s.contains('&') {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let after = &rest[p + 1..];
        match charref(after) {
            Some((consumed, rep)) => {
                out.push_str(&rep);
                rest = &after[consumed..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn html5_get(k: &str) -> Option<&'static str> {
    HTML5.binary_search_by(|e| e.0.cmp(k)).ok().map(|i| HTML5[i].1)
}

/// Match `#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\f <&#;]{1,32};?` at the start; returns
/// (bytes consumed, replacement).
fn charref(s: &str) -> Option<(usize, String)> {
    let b = s.as_bytes();
    if b.first() == Some(&b'#') {
        let (hex, st) = if matches!(b.get(1), Some(b'x') | Some(b'X')) { (true, 2) } else { (false, 1) };
        let mut e = st;
        while e < b.len() && (if hex { b[e].is_ascii_hexdigit() } else { b[e].is_ascii_digit() }) {
            e += 1;
        }
        if e == st {
            return None;
        }
        let digits = &s[st..e];
        let consumed = if b.get(e) == Some(&b';') { e + 1 } else { e };
        let num: u64 = {
            let t = digits.trim_start_matches('0');
            if t.len() > 12 { u64::MAX } else if t.is_empty() { 0 } else { u64::from_str_radix(t, if hex { 16 } else { 10 }).unwrap_or(u64::MAX) }
        };
        let rep = if let Ok(i) = INVALID_CHARREFS.binary_search_by(|e| (e.0 as u64).cmp(&num)) {
            INVALID_CHARREFS[i].1.to_string()
        } else if (0xD800..=0xDFFF).contains(&num) || num > 0x10FFFF {
            "\u{FFFD}".to_string()
        } else if INVALID_CODEPOINTS.binary_search(&(num as u32)).is_ok() {
            String::new()
        } else {
            char::from_u32(num as u32).map(|c| c.to_string()).unwrap_or_else(|| "\u{FFFD}".into())
        };
        return Some((consumed, rep));
    }
    // named: up to 32 chars not in \t\n\f <&#;
    let mut end = 0;
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n == 32 || matches!(c, '\t' | '\n' | '\x0c' | ' ' | '<' | '&' | '#' | ';') {
            break;
        }
        end = i + c.len_utf8();
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let consumed = if b.get(end) == Some(&b';') { end + 1 } else { end };
    let name = &s[..consumed];
    if let Some(v) = html5_get(name) {
        return Some((consumed, v.to_string()));
    }
    // longest prefix of at least 2 chars (x from len-1 down to 2, in chars)
    let idx: Vec<usize> = name.char_indices().map(|(i, _)| i).chain(std::iter::once(name.len())).collect();
    let nchars = idx.len() - 1;
    let mut x = nchars.saturating_sub(1);
    while x >= 2 {
        if let Some(v) = html5_get(&name[..idx[x]]) {
            let mut r = v.to_string();
            r.push_str(&name[idx[x]..]);
            return Some((consumed, r));
        }
        x -= 1;
    }
    let mut r = String::from("&");
    r.push_str(name);
    // '&' was already emitted by the caller path? No: we return the full text incl. '&'
    Some((consumed, r))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nums() {
        let v: Vec<usize> = num_cands("1,500.25)").collect();
        assert_eq!(v, vec![8, 7, 5, 4, 3, 2, 1]);
        assert_eq!(num("1,500").unwrap(), 1500.0);
        assert_eq!(html_unescape("a&amp;b&notx&#65;&zz;"), "a&b\u{ac}xA&zz;");
    }
}
