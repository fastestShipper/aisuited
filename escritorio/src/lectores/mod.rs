//! Lectores de historiales de las salas (GGPoker, PokerStars, CoinPoker, WPN/ACR y el XML de
//! iPoker) que producen `modelo::Hand`. Las pruebas de `escritorio/tests` fijan las reglas de cada sala.
//!
//! ```ignore
//! let opts = ParseOptions { utc_offset_hours: Some(-5.0), ..Default::default() };
//! parse_named(nombre, texto, &opts, &mut stats, &mut |h, avisos| ...);  // un archivo entero
//! ```
//! Los caminos calientes son lectores de bytes con memchr, sin expresiones regulares ni una
//! asignación por línea.

pub mod builder;
mod entities;
pub mod hora;
pub mod ipoker;
pub(crate) mod resumenes;
pub mod stars;
pub mod tnames;
pub mod util;
pub mod walk;
pub mod xml;

use crate::modelo::Hand;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    GGPoker,
    PokerStars,
    CoinPoker,
    WPN,
    IPoker,
}

#[derive(Clone, Default, Debug)]
pub struct ParseOptions {
    /// Desfase fijo de la hora local respecto de UTC, en horas, para las salas que escriben la
    /// hora sin zona (iPoker, GGPoker cuando el nombre del archivo no trae la hora de la sesión).
    /// None: la zona de este equipo, con sus cambios de hora (`hora::Zona::Sistema`).
    pub utc_offset_hours: Option<f64>,
    /// (nombre de sala o "*", nick del héroe): GG escribe la cuenta propia como 'Hero'; con
    /// esto se renombra (solo afecta a los textos de GGPoker).
    pub hero_names: Vec<(String, String)>,
    /// Zona del jugador para GGPoker (`America/Lima`, `Europe/Madrid`, `UTC-5`...; ver
    /// `hora::zona`). Con el nombre del archivo de GG sirve para seguir los cambios de hora de
    /// la sesión; sin nombre, para pasar la hora local a UTC. Tiene prioridad sobre
    /// `utc_offset_hours` en GG.
    pub player_tz: Option<String>,
}

#[derive(Default, Debug, Clone)]
pub struct ParseStats {
    pub parsed: usize,
    pub errors: usize,
    pub error_samples: Vec<String>,
    /// archivos sin manos ni resúmenes reconocibles
    pub unknown_files: usize,
    /// líneas de jugadores conocidos que el lector no entendió (la mano se lee igual)
    pub unrecognized_lines: usize,
    /// hasta 20 de esas líneas (`Sala #mano: línea`)
    pub unrecognized_samples: Vec<String>,
    /// manos con «ciega supuesta»: la mano no dice la ciega grande del nivel (iPoker con las
    /// ciegas cortas o sin ciegas, leída sin el resto de su sesión) y se tomó lo pagado
    pub assumed_blind_hands: usize,
    /// hasta 20 de esas manos (`Sala #mano: ...`)
    pub assumed_blind_samples: Vec<String>,
}

impl ParseStats {
    /// Suma los avisos de una mano leída.
    pub fn sumar_avisos(&mut self, a: &Avisos) {
        self.unrecognized_lines += a.lineas_no_reconocidas;
        for m in &a.muestras {
            if self.unrecognized_samples.len() < 20 {
                self.unrecognized_samples.push(m.clone());
            }
        }
        if let Some(m) = &a.ciega_supuesta {
            self.assumed_blind_hands += 1;
            if self.assumed_blind_samples.len() < 20 {
                self.assumed_blind_samples.push(m.clone());
            }
        }
    }
}

/// Avisos de una mano leída: líneas de jugadores conocidos que el lector no entendió y la
/// «ciega supuesta». No descartan la mano; sirven para que un cambio de formato de la sala o
/// una mano leída sin su sesión no pasen en silencio.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Avisos {
    pub lineas_no_reconocidas: usize,
    /// hasta 3 de esas líneas (`Sala #mano: línea`, cortadas a 120 caracteres)
    pub muestras: Vec<String>,
    /// `Some("Sala #mano: ...")` si la ciega grande del nivel es supuesta (iPoker: la mano no la
    /// dice y no hay otra mano de la sesión de dónde sacarla; se tomó lo pagado)
    pub ciega_supuesta: Option<String>,
}

impl Avisos {
    pub fn anotar(&mut self, sala: &str, mano: i64, linea: &str) {
        self.lineas_no_reconocidas += 1;
        if self.muestras.len() < 3 {
            let l: String = linea.chars().take(120).collect();
            self.muestras.push(format!("{sala} #{mano}: {l}"));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "parse error: {}", self.0)
    }
}
impl std::error::Error for ParseError {}

const STARTS: [(&str, Format); 6] = [
    ("Poker Hand #", Format::GGPoker),
    ("CoinPoker Hand #", Format::CoinPoker),
    ("Game Hand #", Format::WPN),
    ("PokerStars Hand #", Format::PokerStars),
    ("PokerStars Zoom Hand #", Format::PokerStars),
    ("PokerStars Home Game Hand #", Format::PokerStars),
];

/// A hand header at the start of `s` (after an optional BOM): (bom len, prefix len).
#[inline]
fn head_at(s: &str) -> Option<(usize, usize)> {
    let (bom, r) = match s.strip_prefix('\u{feff}') {
        Some(r) => (3, r),
        None => (0, s),
    };
    for p in ["Poker Hand #", "CoinPoker Hand #", "Game Hand #", "PokerStars Hand #", "PokerStars Zoom Hand #", "PokerStars Home Game Hand #"] {
        if r.starts_with(p) {
            return Some((bom, p.len()));
        }
    }
    None
}

/// Byte index of the n-th char (or len).
#[inline]
fn char_prefix(s: &str, n: usize) -> &str {
    if s.len() <= n {
        return s;
    }
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

pub fn detect_format(text: &str) -> Option<Format> {
    let s = text.trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t', '\0']);
    if s.starts_with('<') {
        let ok = char_prefix(s, 20000).contains("<game") || char_prefix(s, 2000).contains("<session");
        return if ok { Some(Format::IPoker) } else { None };
    }
    for (p, f) in STARTS {
        if s.starts_with(p) {
            return Some(f);
        }
    }
    // a header at the start of any line in the first 5000 chars
    let w = char_prefix(s, 5000);
    let mut ls = 0usize;
    loop {
        if head_at(&w[ls..]).is_some() {
            return detect_format(&s[ls..]);
        }
        match memchr::memchr(b'\n', &w.as_bytes()[ls..]) {
            Some(p) => ls += p + 1,
            None => return None,
        }
    }
}

/// Normalize line endings like `split_hands` (NUL, CRLF, CR -> LF).
fn normalize(text: &str) -> Cow<'_, str> {
    if !text.as_bytes().iter().any(|&b| b == 0 || b == b'\r') {
        return Cow::Borrowed(text);
    }
    let mut s = String::with_capacity(text.len());
    let b = text.as_bytes();
    let mut last = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            0 => {
                s.push_str(&text[last..i]);
                s.push('\n');
                i += 1;
                last = i;
            }
            b'\r' => {
                s.push_str(&text[last..i]);
                s.push('\n');
                i += if b.get(i + 1) == Some(&b'\n') { 2 } else { 1 };
                last = i;
            }
            _ => i += 1,
        }
    }
    s.push_str(&text[last..]);
    Cow::Owned(s)
}

/// Hand chunk ranges (byte ranges of group-1 starts) in normalized text.
fn split_ranges(text: &str, out: &mut Vec<(usize, usize)>) {
    let b = text.as_bytes();
    let mut starts: Vec<usize> = Vec::new();
    // every header ends with "Hand #": find those, check the line prefix
    let finder = memchr::memmem::Finder::new(b"Hand #");
    let mut last_ls = usize::MAX;
    // inicio de la línea de `q`: el salto se busca solo desde el «Hand #» anterior (buscarlo
    // desde el principio era cuadrático en un texto sin saltos de línea)
    let (mut visto, mut ls) = (0usize, 0usize);
    for q in finder.find_iter(b) {
        if let Some(p) = memchr::memrchr(b'\n', &b[visto..q]) {
            ls = visto + p + 1;
        }
        visto = q;
        if ls == last_ls {
            continue;
        }
        if let Some((bom, plen)) = head_at(&text[ls..]) {
            if ls + bom + plen == q + 6 {
                starts.push(ls + bom);
                last_ls = ls;
            }
        }
    }
    for (i, &a) in starts.iter().enumerate() {
        let e = if i + 1 < starts.len() { starts[i + 1] } else { b.len() };
        // .strip("\n ")
        let mut x = a;
        let mut y = e;
        while x < y && (b[x] == b'\n' || b[x] == b' ') {
            x += 1;
        }
        while y > x && (b[y - 1] == b'\n' || b[y - 1] == b' ') {
            y -= 1;
        }
        if y > x {
            out.push((x, y));
        }
    }
}

fn parse_stars(fmt: Format, text: &str) -> Result<(Hand, Avisos), ParseError> {
    let d = match fmt {
        Format::GGPoker => stars::Dialect::GG,
        Format::PokerStars => stars::Dialect::PokerStars,
        Format::CoinPoker => stars::Dialect::Coin,
        Format::WPN => stars::Dialect::WPN,
        Format::IPoker => unreachable!(),
    };
    stars::StarsParser::new(d, text).parse_con_avisos()
}

fn fail(st: &mut ParseStats, e: &ParseError, chunk: &str) {
    st.errors += 1;
    if st.error_samples.len() < 20 {
        let head: String = chunk.chars().take(80).collect();
        let msg: String = e.0.chars().take(160).collect();
        st.error_samples.push(format!("ParseError: {msg} :: {head:?}"));
    }
}

/// GG hero renaming: `Hero` at the start of a line, or after `Dealt to `, `Seat N: ` or
/// `returned to `, followed by ` `, `:`, `(` or the end of the line -> the given name.
pub fn rename_hero<'t>(text: &'t str, fmt: Option<Format>, opts: &ParseOptions) -> Cow<'t, str> {
    if opts.hero_names.is_empty() || fmt != Some(Format::GGPoker) {
        return Cow::Borrowed(text);
    }
    let name = opts
        .hero_names
        .iter()
        .find(|e| e.0 == "GGPoker")
        .or_else(|| opts.hero_names.iter().find(|e| e.0 == "*"))
        .map(|e| e.1.as_str());
    let Some(name) = name.filter(|n| !n.is_empty()) else { return Cow::Borrowed(text) };
    let b = text.as_bytes();
    let mut out: Option<String> = None;
    let mut last = 0;
    for p in memchr::memmem::find_iter(b, b"Hero") {
        let e = p + 4;
        let la = match b.get(e) {
            None => true,
            Some(&c) => c == b' ' || c == b':' || c == b'(' || c == b'\n',
        };
        if !la || p < last {
            continue;
        }
        let pre = &text[..p];
        let ok = p == 0
            || b[p - 1] == b'\n'
            || pre.ends_with("Dealt to ")
            || pre.ends_with("returned to ")
            || {
                // "Seat \d+: "
                pre.ends_with(": ") && {
                    let q = &pre[..pre.len() - 2];
                    let d = q.len() - q.trim_end_matches(|c: char| c.is_ascii_digit()).len();
                    d > 0 && q[..q.len() - d].ends_with("Seat ")
                }
            };
        if ok {
            let o = out.get_or_insert_with(|| String::with_capacity(text.len() + 64));
            o.push_str(&text[last..p]);
            o.push_str(name);
            last = e;
        }
    }
    match out {
        None => Cow::Borrowed(text),
        Some(mut o) => {
            o.push_str(&text[last..]);
            Cow::Owned(o)
        }
    }
}

/// Lee manos, usando el nombre del archivo de GGPoker para interpretar su hora. Cada mano llega
/// con sus avisos (líneas no entendidas, ciega supuesta), que también se suman en `stats`.
pub fn parse_named(name: &str, text: &str, opts: &ParseOptions, stats: &mut ParseStats, sink: &mut dyn FnMut(Hand, &Avisos)) {
    let fmt = detect_format(text);
    if fmt == Some(Format::GGPoker) {
        // the time zone comes from the file name and the first hand: plan it from the hand
        // headers, then every hand gets its time as it leaves the reader (no buffering)
        let text = rename_hero(text, fmt, opts);
        let t = normalize(&text);
        let mut rs = Vec::new();
        split_ranges(&t, &mut rs);
        let mut locales: Vec<(i64, i64)> = rs.iter().filter_map(|&(a, e)| hora::cabecera_gg(&t[a..e])).collect();
        let plan = hora::calcular_horas_gg(&mut locales, Some(name), opts).0;
        for (a, e) in rs {
            let chunk = &t[a..e];
            let f = match detect_format(chunk) {
                Some(f) if f != Format::IPoker => f,
                _ => continue,
            };
            match parse_stars(f, chunk) {
                Ok((mut h, av)) => {
                    stats.parsed += 1;
                    stats.sumar_avisos(&av);
                    if !hora::aplicar_plan(&mut h, &plan) {
                        hora::ajustar_horas_gg(std::slice::from_mut(&mut h), Some(name), opts);
                    }
                    sink(h, &av)
                }
                Err(e) => fail(stats, &e, chunk),
            }
        }
        return;
    }
    parse_hands(text, fmt, opts, stats, sink);
}

fn parse_hands(text: &str, fmt: Option<Format>, opts: &ParseOptions, stats: &mut ParseStats, sink: &mut dyn FnMut(Hand, &Avisos)) {
    let text = rename_hero(text, fmt, opts);
    let text: &str = &text;
    match fmt {
        None => stats.unknown_files += 1,
        Some(Format::IPoker) => {
            let p = ipoker::IPokerParser { zona: hora::zona_de_lectura(opts) };
            let mut local = std::mem::take(stats);
            let r = p.parse_document(text, &mut |r| match r {
                Ok((h, av)) => {
                    local.parsed += 1;
                    local.sumar_avisos(&av);
                    sink(h, &av)
                }
                Err(e) => fail(&mut local, &e, text),
            });
            if let Err(e) = r {
                fail(&mut local, &e, text);
            }
            *stats = local;
        }
        Some(_) => {
            let t = normalize(text);
            let mut rs = Vec::new();
            split_ranges(&t, &mut rs);
            for (a, e) in rs {
                let chunk = &t[a..e];
                let f = match detect_format(chunk) {
                    Some(f) if f != Format::IPoker => f,
                    _ => continue,
                };
                match parse_stars(f, chunk) {
                    Ok((h, av)) => {
                        stats.parsed += 1;
                        stats.sumar_avisos(&av);
                        sink(h, &av)
                    }
                    Err(e) => fail(stats, &e, chunk),
                }
            }
        }
    }
}

/// Decodifica los bytes de un archivo: UTF-16 con BOM, UTF-16 sin BOM solo si lo delatan
/// los bytes nulos (un historial de texto no los tiene), UTF-8 (con o sin BOM) y, si no,
/// Windows-1252, que es lo que escriben los clientes antiguos en Windows. Antes cualquier
/// archivo de longitud par que no fuera UTF-8 se leía como UTF-16 y salía ilegible.
pub fn decode_bytes(raw: &[u8]) -> Cow<'_, str> {
    if let Some(body) = raw.strip_prefix(b"\xFF\xFE") {
        return Cow::Owned(decode_utf16(body, true));
    }
    if let Some(body) = raw.strip_prefix(b"\xFE\xFF") {
        return Cow::Owned(decode_utf16(body, false));
    }
    let r = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    if let Some(le) = utf16_without_bom(r) {
        return Cow::Owned(decode_utf16(r, le));
    }
    match std::str::from_utf8(r) {
        Ok(s) => Cow::Borrowed(s),
        // Un corte al final (los primeros 4 KiB de un archivo) no invalida el resto.
        Err(e) if e.error_len().is_none() && e.valid_up_to() > 0 => {
            Cow::Borrowed(std::str::from_utf8(&r[..e.valid_up_to()]).unwrap_or_default())
        }
        Err(_) => Cow::Owned(r.iter().map(|&b| windows_1252(b)).collect()),
    }
}

fn decode_utf16(body: &[u8], le: bool) -> String {
    let units = body.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) });
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// UTF-16 sin BOM: el texto de un historial es casi todo ASCII, así que la mitad de sus
/// bytes son nulos y siempre en la misma posición del par. `Some(true)` = little-endian.
fn utf16_without_bom(raw: &[u8]) -> Option<bool> {
    let sample = &raw[..raw.len().min(4096) & !1];
    let pairs = sample.len() / 2;
    if pairs < 2 {
        return None;
    }
    let (mut even, mut odd) = (0, 0);
    for pair in sample.chunks_exact(2) {
        even += usize::from(pair[0] == 0);
        odd += usize::from(pair[1] == 0);
    }
    if odd * 3 >= pairs && even * 10 < pairs {
        Some(true)
    } else if even * 3 >= pairs && odd * 10 < pairs {
        Some(false)
    } else {
        None
    }
}

/// Windows-1252: igual que Latin-1 salvo 0x80–0x9F (€, comillas tipográficas, guiones…).
fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        _ => b as char,
    }
}

#[cfg(test)]
mod tests {
    use super::decode_bytes;

    #[test]
    fn decodes_windows_1252_files_of_any_length() {
        // «José» y el euro en Windows-1252, con longitud par e impar.
        let odd = b"Seat 1: Jos\xe9 (\x8010 in chips)";
        let even = b"Seat 1: Jos\xe9 (\x8010 in chips) ";
        assert_eq!((even.len() % 2, odd.len() % 2), (0, 1));
        assert_eq!(decode_bytes(even), "Seat 1: José (€10 in chips) ");
        assert_eq!(decode_bytes(odd), "Seat 1: José (€10 in chips)");
    }

    #[test]
    fn decodes_utf16_with_and_without_bom() {
        let text = "PokerStars Hand #1: José";
        let le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let be: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        assert_eq!(decode_bytes(&le), text);
        assert_eq!(decode_bytes(&be), text);
        assert_eq!(decode_bytes(&[b"\xFF\xFE".as_slice(), &le].concat()), text);
        assert_eq!(decode_bytes(&[b"\xFE\xFF".as_slice(), &be].concat()), text);
    }

    #[test]
    fn keeps_utf8_and_a_prefix_cut_inside_a_character() {
        let text = "Seat 2: Ñandú ($5)".as_bytes();
        assert_eq!(decode_bytes(text), "Seat 2: Ñandú ($5)");
        assert_eq!(decode_bytes(&[b"\xEF\xBB\xBF".as_slice(), text].concat()), "Seat 2: Ñandú ($5)");
        // Los primeros 4 KiB pueden cortar «ú» por la mitad.
        let cut = &text[..text.len() - 6];
        assert_eq!(decode_bytes(cut), "Seat 2: Ñand");
    }
}
