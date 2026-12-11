//! Utilidades numéricas y de fechas que el motor usa para que los resultados sean
//! deterministas bit a bit: suma compensada, redondeo a 10 decimales y fechas ISO 8601 en
//! microsegundos desde 0001-01-01 UTC.

/// Suma compensada (Neumaier) de una secuencia de `f64`; 0.0 si está vacía.
///
/// Los botes, lo ganado y lo invertido se suman siempre con esta función, en el mismo orden,
/// para que dos lecturas de la misma mano den exactamente los mismos bits.
#[inline]
pub fn fsum<I: IntoIterator<Item = f64>>(it: I) -> f64 {
    let mut it = it.into_iter();
    let first = match it.next() {
        None => return 0.0,
        Some(x) => 0.0 + x,
    };
    let mut f = first;
    let mut c = 0.0f64;
    for x in it {
        let t = f + x;
        if f.abs() >= x.abs() {
            c += (f - t) + x;
        } else {
            c += (x - t) + f;
        }
        f = t;
    }
    if c != 0.0 && c.is_finite() {
        f += c;
    }
    f
}

/// Redondeo correcto a 10 decimales (a través de la representación decimal).
#[inline]
pub fn round10(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    // camino rápido: el valor ya tiene 10 decimales o menos
    let s = x * 1e10;
    if x.abs() < 1.0e5 && s == s.trunc() && s / 1e10 == x {
        return x;
    }
    let t = format!("{:.10}", x);
    t.parse::<f64>().unwrap_or(x)
}

/// Días desde 0001-01-01 (gregoriano proléptico) -> (año, mes, día).
#[inline]
pub fn civil_from_days0001(days: i64) -> (i64, u32, u32) {
    // a días desde 1970-01-01: 0001-01-01 es el día -719162
    let z = days - 719_162 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (año, mes, día) -> días desde 0001-01-01.
#[inline]
pub fn days0001_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + 719_162
}

/// Microsegundos desde 0001-01-01T00:00:00 UTC.
pub type Micros = i64;

pub const MICROS_PER_DAY: i64 = 86_400_000_000;
/// micros(0001-01-01) -> época Unix
pub const UNIX_EPOCH_MICROS: i64 = 719_162 * MICROS_PER_DAY;

/// `2026-03-12T20:46:41+00:00` (con `.ffffff` si hay microsegundos). None fuera de los años 1..9999.
pub fn isoformat_utc(us: Micros) -> Option<String> {
    isoformat_offset(us, 0)
}

/// Como `isoformat_utc` pero en la hora local de un desfase en minutos (`-300` = UTC-5),
/// con el sufijo del desfase (`-05:00`).
pub fn isoformat_offset(us: Micros, offset_min: i32) -> Option<String> {
    let us = us.checked_add(offset_min as i64 * 60_000_000)?;
    if us < 0 {
        return None;
    }
    let days = us / MICROS_PER_DAY;
    let rem = us % MICROS_PER_DAY;
    let (y, m, d) = civil_from_days0001(days);
    if !(1..=9999).contains(&y) {
        return None;
    }
    let secs = rem / 1_000_000;
    let frac = rem % 1_000_000;
    let (hh, mm, ss) = (secs / 3600, (secs / 60) % 60, secs % 60);
    let mut s = String::with_capacity(32);
    use std::fmt::Write;
    let _ = write!(s, "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", y, m, d, hh, mm, ss);
    if frac != 0 {
        let _ = write!(s, ".{:06}", frac);
    }
    let sign = if offset_min < 0 { '-' } else { '+' };
    let a = offset_min.unsigned_abs();
    let _ = write!(s, "{sign}{:02}:{:02}", a / 60, a % 60);
    Some(s)
}

/// Lee una fecha ISO 8601 (`YYYY-MM-DDTHH:MM:SS[.f][±HH:MM]`) a microsegundos UTC.
pub fn parse_isoformat(s: &str) -> Option<Micros> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |a: usize, l: usize| -> Option<i64> {
        let mut v = 0i64;
        for &c in &b[a..a + l] {
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (c - b'0') as i64;
        }
        Some(v)
    };
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(5, 2)?, n(8, 2)?, n(11, 2)?, n(14, 2)?, n(17, 2)?);
    let mut us = 0i64;
    let mut i = 19;
    if i < b.len() && b[i] == b'.' {
        let st = i + 1;
        let mut e = st;
        while e < b.len() && b[e].is_ascii_digit() {
            e += 1;
        }
        let mut v = n(st, (e - st).min(6))?;
        for _ in (e - st).min(6)..6 {
            v *= 10;
        }
        us = v;
        i = e;
    }
    let mut off = 0i64;
    if i + 6 <= b.len() && (b[i] == b'+' || b[i] == b'-') {
        let oh = n(i + 1, 2)?;
        let om = n(i + 4, 2)?;
        off = (oh * 60 + om) * 60_000_000 * if b[i] == b'-' { -1 } else { 1 };
    }
    let days = days0001_from_civil(y, mo as u32, d as u32);
    Some(days * MICROS_PER_DAY + ((h * 60 + mi) * 60 + se) * 1_000_000 + us - off)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fechas() {
        let us = (days0001_from_civil(2026, 3, 12) * 86400 + 20 * 3600 + 46 * 60 + 41) * 1_000_000;
        assert_eq!(isoformat_utc(us).unwrap(), "2026-03-12T20:46:41+00:00");
        assert_eq!(isoformat_offset(us, -300).unwrap(), "2026-03-12T15:46:41-05:00");
        assert_eq!(parse_isoformat("2026-03-12T20:46:41+00:00"), Some(us));
        assert_eq!(parse_isoformat("2026-03-12T15:46:41-05:00"), Some(us));
        assert_eq!(isoformat_utc(us + 5).unwrap(), "2026-03-12T20:46:41.000005+00:00");
        assert_eq!(days0001_from_civil(1, 1, 1), 0);
        assert_eq!(civil_from_days0001(0), (1, 1, 1));
    }
    #[test]
    fn sumas() {
        assert_eq!(fsum([0.1, 0.2, 0.3]), 0.6);
        assert_eq!(round10(0.1 + 0.2), 0.3);
    }
}
