//! Horas locales -> UTC: zonas con reglas de cambio de hora (EE. UU., Europa, fijas y la de
//! este equipo) y la hora de GGPoker, que se deduce del nombre del archivo.
//!
//! Convención de aiSuited: la biblioteca guarda instantes UTC y todo lo que ve el jugador (fechas,
//! días, meses) sale en la hora de este equipo. Las salas que escriben la hora sin zona (iPoker,
//! GG sin el nombre de la sesión, PokerStars sin zona) escriben la hora de la PC donde se jugó:
//! se leen con `Zona::Sistema`.
//!
//! GGPoker nombra cada archivo con el inicio de la sesión en UTC
//! (`GG20261106-2036 - RushAndCash3506303 - 0.05 - 0.1 - 6max.txt`) y escribe cada mano con
//! la hora local del jugador. El desfase sale de comparar ese nombre con la primera mano de la
//! sesión (la de número más bajo), redondeado a 15 minutos. Ver `docs/lectores.md`.

use super::ParseOptions;
use crate::modelo::{Hand, SITE_GG};
use crate::util::{days0001_from_civil, isoformat_offset, isoformat_utc, parse_isoformat, MICROS_PER_DAY, UNIX_EPOCH_MICROS};

const MIN_US: i64 = 60_000_000;
const HORA_US: i64 = 60 * MIN_US;

/// Una zona horaria con sus reglas de cambio de hora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zona {
    /// desfase fijo en minutos (`-300` = UTC-5, Lima)
    Fija(i32),
    /// reglas de EE. UU. y Canadá: hora estándar en minutos, +60 desde el 2.º domingo de marzo
    /// a las 2:00 hasta el 1.er domingo de noviembre a las 2:00 (antes de 2007: 1.er domingo de
    /// abril y último de octubre)
    EEUU(i32),
    /// reglas de la Unión Europea: hora estándar en minutos, +60 desde el último domingo de
    /// marzo a la 1:00 UTC hasta el último domingo de octubre a la 1:00 UTC
    Europa(i32),
    /// la zona de este equipo con sus cambios de hora: `TZ` o `/etc/localtime` (con la base
    /// de zonas del sistema) en Linux y macOS, la zona de Windows en Windows. UTC si no hay
    /// ninguna.
    Sistema,
}

/// Día (desde 0001-01-01) del n-ésimo domingo de un mes (n = 1..5; 5 = el último).
fn domingo(y: i64, m: u32, n: i64) -> i64 {
    let dow = |days: i64| -> i64 { (days + 1).rem_euclid(7) }; // 0 = domingo
    if n >= 5 {
        let ultimo = days0001_from_civil(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1) - 1;
        return ultimo - dow(ultimo);
    }
    let d1 = days0001_from_civil(y, m, 1);
    d1 + (7 - dow(d1)) % 7 + 7 * (n - 1)
}

fn year_of(us: i64) -> i64 {
    crate::util::civil_from_days0001(us.div_euclid(MICROS_PER_DAY)).0
}

impl Zona {
    /// Desfase (minutos) de la zona en un instante UTC.
    pub fn offset_at_utc(&self, utc_us: i64) -> i32 {
        match *self {
            Zona::Fija(m) => m,
            Zona::EEUU(std) => {
                let y = year_of(utc_us + std as i64 * MIN_US);
                let (a, b) = if y >= 2007 { (domingo(y, 3, 2), domingo(y, 11, 1)) } else { (domingo(y, 4, 1), domingo(y, 10, 5)) };
                // 2:00 hora estándar -> UTC; 2:00 hora de verano -> UTC
                let ini = a * MICROS_PER_DAY + 2 * HORA_US - std as i64 * MIN_US;
                let fin = b * MICROS_PER_DAY + 2 * HORA_US - (std as i64 + 60) * MIN_US;
                if utc_us >= ini && utc_us < fin { std + 60 } else { std }
            }
            Zona::Europa(std) => {
                let y = year_of(utc_us);
                let ini = domingo(y, 3, 5) * MICROS_PER_DAY + HORA_US;
                let fin = domingo(y, 10, 5) * MICROS_PER_DAY + HORA_US;
                if utc_us >= ini && utc_us < fin { std + 60 } else { std }
            }
            Zona::Sistema => sistema_offset_utc(utc_us),
        }
    }

    /// Una hora local -> (UTC, desfase) posibles: uno, o dos cuando la hora se repite (al
    /// atrasar el reloj; primero el más temprano). En el salto (la hora no existe) se usa el
    /// desfase de antes del cambio.
    pub fn local_to_utc(&self, local_us: i64) -> ((i64, i32), Option<(i64, i32)>) {
        if let Zona::Sistema = self {
            return sistema_local(local_us);
        }
        if let Zona::Fija(m) = self {
            return ((local_us - *m as i64 * MIN_US, *m), None);
        }
        let std = match *self {
            Zona::EEUU(s) | Zona::Europa(s) => s,
            _ => 0,
        };
        let verano = (local_us - (std as i64 + 60) * MIN_US, std + 60);
        let invierno = (local_us - std as i64 * MIN_US, std);
        let ok_v = self.offset_at_utc(verano.0) == verano.1;
        let ok_i = self.offset_at_utc(invierno.0) == invierno.1;
        match (ok_v, ok_i) {
            (true, true) => (verano, Some(invierno)),
            (true, false) => (verano, None),
            (false, true) => (invierno, None),
            // salto de primavera: la hora no existe; se lee con la hora de antes del cambio
            (false, false) => (invierno, None),
        }
    }
}

/// Micros desde 0001-01-01 -> fecha y hora sin zona (al segundo).
fn naive(us: i64) -> Option<chrono::NaiveDateTime> {
    let segundos = us.checked_sub(UNIX_EPOCH_MICROS)?.div_euclid(1_000_000);
    chrono::DateTime::from_timestamp(segundos, 0).map(|d| d.naive_utc())
}

fn minutos(o: chrono::FixedOffset) -> i32 {
    o.local_minus_utc().div_euclid(60)
}

/// Último desfase leído: (cuarto de hora UTC, desfase, cuándo). Los cambios de hora caen en
/// cuartos de hora exactos, así que dentro de uno el desfase no cambia; en Windows cada lectura
/// es una llamada al sistema y la curva o los meses de un reporte la piden por cada mano. Se
/// vuelve a leer al segundo, por si el jugador cambia la zona con la app abierta.
type Memo = Option<(i64, i32, std::time::Instant)>;
thread_local! {
    static ULTIMO_DESFASE: std::cell::Cell<Memo> = const { std::cell::Cell::new(None) };
}

fn sistema_offset_utc(utc_us: i64) -> i32 {
    use chrono::TimeZone;
    let cuarto = utc_us.div_euclid(15 * MIN_US);
    let ahora = std::time::Instant::now();
    if let Some((c, o, t)) = ULTIMO_DESFASE.get() {
        if c == cuarto && ahora.duration_since(t).as_secs() < 1 {
            return o;
        }
    }
    let o = naive(utc_us).map_or(0, |n| minutos(chrono::Local.offset_from_utc_datetime(&n)));
    ULTIMO_DESFASE.set(Some((cuarto, o, ahora)));
    o
}

/// Una hora de la pared de este equipo -> (UTC, desfase), como `Zona::local_to_utc`.
fn sistema_local(local_us: i64) -> ((i64, i32), Option<(i64, i32)>) {
    use chrono::{MappedLocalTime, TimeZone};
    let par = |o: i32| (local_us - o as i64 * MIN_US, o);
    let Some(n) = naive(local_us) else { return (par(0), None) };
    match chrono::Local.offset_from_local_datetime(&n) {
        MappedLocalTime::Single(o) => (par(minutos(o)), None),
        MappedLocalTime::Ambiguous(a, b) => {
            let (x, y) = (par(minutos(a)), par(minutos(b)));
            if x.0 <= y.0 { (x, Some(y)) } else { (y, Some(x)) }
        }
        // salto de primavera: la hora no existe; se lee con el desfase de antes del cambio
        MappedLocalTime::None => (par(sistema_offset_utc(local_us - 24 * HORA_US)), None),
    }
}

/// La hora de la pared de este equipo en un instante UTC (micros desde 0001-01-01).
pub fn local_del_sistema(utc_us: i64) -> i64 {
    utc_us + sistema_offset_utc(utc_us) as i64 * MIN_US
}

/// El instante UTC de una hora de la pared de este equipo; si la hora se repite (al atrasar el
/// reloj), el más temprano.
pub fn utc_del_sistema(local_us: i64) -> i64 {
    sistema_local(local_us).0 .0
}

/// El desfase (minutos) de este equipo en un instante UTC.
pub fn desfase_del_sistema(utc_us: i64) -> i32 {
    sistema_offset_utc(utc_us)
}

/// Desfase fijo escrito como `UTC-5`, `UTC-05:00`, `GMT+1`, `-05:00`, `+0530` o `-5`.
fn fijo(s: &str) -> Option<i32> {
    let t = s.trim();
    let t = t.strip_prefix("UTC").or_else(|| t.strip_prefix("GMT")).unwrap_or(t);
    if t.is_empty() {
        return Some(0);
    }
    let (signo, r) = match t.as_bytes()[0] {
        b'+' => (1, &t[1..]),
        b'-' => (-1, &t[1..]),
        _ => return None,
    };
    let (h, m) = if let Some((a, b)) = r.split_once(':') {
        (a.parse::<i32>().ok()?, b.parse::<i32>().ok()?)
    } else if r.len() == 4 && r.bytes().all(|c| c.is_ascii_digit()) {
        (r[..2].parse::<i32>().ok()?, r[2..].parse::<i32>().ok()?)
    } else {
        let x: f64 = r.parse().ok()?;
        let tot = (x * 60.0).round() as i32;
        (tot / 60, tot % 60)
    };
    if h > 14 || m >= 60 {
        return None;
    }
    Some(signo * (h * 60 + m))
}

/// Zona desde un nombre IANA común (`America/Lima`, `Europe/Madrid`...), una abreviatura de
/// las salas (`ET`, `CET`, `WET`, `UTC`...) o un desfase fijo (`UTC-5`, `-05:00`).
/// `"local"` o `"sistema"` = la zona de esta máquina.
pub fn zona(s: &str) -> Option<Zona> {
    let t = s.trim();
    if let Some(m) = fijo(t) {
        return Some(Zona::Fija(m));
    }
    let z = match t {
        "local" | "sistema" | "system" => Zona::Sistema,
        // abreviaturas que escriben las salas
        "ET" | "EST" | "EDT" => Zona::EEUU(-300),
        "CT" | "CST" | "CDT" => Zona::EEUU(-360),
        "MT" | "MST" | "MDT" => Zona::EEUU(-420),
        "PT" | "PST" | "PDT" => Zona::EEUU(-480),
        "AT" | "AST" | "ADT" => Zona::EEUU(-240),
        "WET" | "WEST" | "BST" => Zona::Europa(0),
        "CET" | "CEST" => Zona::Europa(60),
        "EET" | "EEST" => Zona::Europa(120),
        "MSK" => Zona::Fija(180),
        "IST" => Zona::Fija(330),
        "BRT" | "ART" => Zona::Fija(-180),
        "UYT" => Zona::Fija(-180),
        "PET" | "COT" | "ECT" => Zona::Fija(-300),
        "AEST" => Zona::Fija(600),
        "JST" | "KST" => Zona::Fija(540),
        "CCT" | "HKT" | "SGT" => Zona::Fija(480),
        _ => {
            let (region, ciudad) = t.split_once('/')?;
            let ciudad = ciudad.rsplit('/').next().unwrap_or(ciudad);
            match (region, ciudad) {
                ("America", "New_York" | "Toronto" | "Detroit" | "Montreal" | "Nassau" | "Indianapolis" | "Louisville") => Zona::EEUU(-300),
                ("America", "Chicago" | "Winnipeg") => Zona::EEUU(-360),
                ("America", "Denver" | "Edmonton" | "Boise") => Zona::EEUU(-420),
                ("America", "Los_Angeles" | "Vancouver" | "Tijuana") => Zona::EEUU(-480),
                ("America", "Halifax") => Zona::EEUU(-240),
                ("America", "Anchorage") => Zona::EEUU(-540),
                ("America", "Phoenix") => Zona::Fija(-420),
                ("America", "Lima" | "Bogota" | "Guayaquil" | "Panama" | "Cancun" | "Jamaica" | "Cayman") => Zona::Fija(-300),
                ("America", "Mexico_City" | "Monterrey" | "Merida" | "Guatemala" | "Costa_Rica" | "El_Salvador" | "Tegucigalpa" | "Managua" | "Belize" | "Regina") => Zona::Fija(-360),
                ("America", "Caracas" | "La_Paz" | "Manaus" | "Santo_Domingo" | "Puerto_Rico" | "Port_of_Spain" | "Barbados") => Zona::Fija(-240),
                ("America", "Buenos_Aires" | "Cordoba" | "Mendoza" | "Montevideo" | "Sao_Paulo" | "Fortaleza" | "Recife" | "Bahia" | "Belem" | "Cayenne" | "Paramaribo" | "Asuncion") => Zona::Fija(-180),
                ("Europe", "London" | "Dublin" | "Lisbon" | "Guernsey" | "Jersey" | "Isle_of_Man") => Zona::Europa(0),
                ("Atlantic", "Canary" | "Madeira" | "Faroe") => Zona::Europa(0),
                ("Europe", "Madrid" | "Paris" | "Berlin" | "Rome" | "Amsterdam" | "Brussels" | "Vienna" | "Zurich" | "Stockholm" | "Oslo" | "Copenhagen" | "Warsaw" | "Prague" | "Budapest" | "Belgrade" | "Malta" | "Luxembourg" | "Monaco" | "Ljubljana" | "Zagreb" | "Sarajevo" | "Skopje" | "Bratislava" | "Andorra" | "Gibraltar" | "Tirane" | "Podgorica" | "San_Marino" | "Vatican" | "Vaduz") => Zona::Europa(60),
                ("Africa", "Ceuta") => Zona::Europa(60),
                ("Europe", "Athens" | "Helsinki" | "Kiev" | "Kyiv" | "Bucharest" | "Sofia" | "Riga" | "Tallinn" | "Vilnius" | "Chisinau" | "Nicosia") => Zona::Europa(120),
                ("Asia", "Nicosia") => Zona::Europa(120),
                ("Europe", "Moscow" | "Minsk" | "Istanbul") => Zona::Fija(180),
                ("Asia", "Kolkata" | "Calcutta") => Zona::Fija(330),
                ("Asia", "Kathmandu") => Zona::Fija(345),
                ("Asia", "Dubai") => Zona::Fija(240),
                ("Asia", "Bangkok" | "Jakarta" | "Ho_Chi_Minh") => Zona::Fija(420),
                ("Asia", "Shanghai" | "Hong_Kong" | "Taipei" | "Manila" | "Singapore" | "Kuala_Lumpur" | "Macau") => Zona::Fija(480),
                ("Asia", "Tokyo" | "Seoul") => Zona::Fija(540),
                ("Africa", "Lagos") => Zona::Fija(60),
                ("Africa", "Johannesburg" | "Cairo") => Zona::Fija(120),
                ("Etc", "UTC" | "GMT" | "Universal") => Zona::Fija(0),
                _ => return None,
            }
        }
    };
    Some(z)
}

/// Inicio de la sesión en UTC según el nombre de un archivo de GG (`GG20261106-2036 - ...`):
/// micros desde 0001-01-01. Acepta rutas y etiquetas de .zip (`x.zip!carpeta/GG...`).
pub fn gg_session_utc(file_name: &str) -> Option<i64> {
    let base = file_name.rsplit(['/', '\\', '!']).next().unwrap_or(file_name);
    let r = base.strip_prefix("GG")?;
    let b = r.as_bytes();
    if b.len() < 13 || b[8] != b'-' || !b[..8].iter().all(u8::is_ascii_digit) || !b[9..13].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = |a: usize, l: usize| -> i64 { r[a..a + l].parse::<i64>().unwrap_or(-1) };
    let (y, mo, d, h, mi) = (n(0, 4), n(4, 2), n(6, 2), n(9, 2), n(11, 2));
    super::util::civil_micros(y, mo, d, h, mi, 0).ok()
}

/// Redondeo a 15 minutos (en minutos).
fn redondeo15(us: i64) -> i32 {
    let min = us as f64 / MIN_US as f64;
    ((min / 15.0).round() * 15.0) as i32
}

/// Cómo se pasan a UTC las horas locales de un archivo de GG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FuenteHora {
    /// desfase deducido del nombre del archivo (minutos en la primera mano)
    Archivo(i32),
    /// la zona del jugador (`ParseOptions::player_tz`)
    ZonaJugador(Zona),
    /// el desfase fijo de `ParseOptions::utc_offset_hours`
    Fijo(i32),
    /// la zona de este equipo
    Sistema,
}

fn zona_de_opciones(opts: &ParseOptions) -> FuenteHora {
    if let Some(z) = opts.player_tz.as_deref().and_then(zona) {
        return FuenteHora::ZonaJugador(z);
    }
    if let Some(h) = opts.utc_offset_hours {
        return FuenteHora::Fijo((h * 60.0).round() as i32);
    }
    FuenteHora::Sistema
}

/// La zona con que se leen las horas sin zona (iPoker y GG sin el nombre de la sesión): la del
/// jugador (`player_tz`), un desfase fijo (`utc_offset_hours`) o la de este equipo.
pub fn zona_de_lectura(opts: &ParseOptions) -> Zona {
    match zona_de_opciones(opts) {
        FuenteHora::ZonaJugador(z) => z,
        FuenteHora::Fijo(o) | FuenteHora::Archivo(o) => Zona::Fija(o),
        FuenteHora::Sistema => Zona::Sistema,
    }
}

/// Hora local -> (UTC, desfase) con una zona, decidiendo la hora repetida por el orden:
/// el candidato más temprano que no quede antes de la mano anterior.
pub(crate) fn con_zona(z: Zona, local: i64, prev: Option<i64>) -> (i64, i32) {
    let (a, b) = z.local_to_utc(local);
    match (b, prev) {
        (Some(b), Some(p)) if a.0 < p - 5 * MIN_US => b,
        _ => a,
    }
}

/// Las horas de GG de un archivo: `locales` = (número de mano, hora local en micros) en
/// cualquier orden -> (número, UTC, desfase en minutos) ordenado por número, y de dónde salió el
/// desfase. Reglas en `docs/lectores.md`:
/// * con el nombre del archivo (`GG20261106-2036 - ...`, la sesión empieza a esa hora UTC), el
///   desfase es la diferencia con la primera mano (la de número más bajo), redondeada a 15 min;
///   si la hora local retrocede (fin del horario de verano), las manos siguientes bajan una hora;
///   si además hay zona del jugador y concuerda, la zona sigue los cambios de hora;
/// * sin nombre: la zona del jugador (`player_tz`), el desfase fijo (`utc_offset_hours`) o la
///   zona de este equipo; con una hora local repetida decide el orden de las manos.
pub fn calcular_horas_gg(locales: &mut [(i64, i64)], file_name: Option<&str>, opts: &ParseOptions) -> (Vec<(i64, i64, i32)>, Option<FuenteHora>) {
    if locales.is_empty() {
        return (Vec::new(), None);
    }
    locales.sort_unstable_by_key(|x| x.0);
    let mut fuente = zona_de_opciones(opts);
    if let Some(sess) = file_name.and_then(gg_session_utc) {
        let off = redondeo15(locales[0].1 - sess);
        if off.abs() <= 14 * 60 {
            fuente = FuenteHora::Archivo(off);
        }
    }
    // con nombre de archivo y la zona del jugador de acuerdo en la primera mano, la zona sigue
    // los cambios de hora de la sesión en las dos direcciones
    let zona_ok = match (fuente, opts.player_tz.as_deref().and_then(zona)) {
        (FuenteHora::Archivo(off), Some(z)) => {
            let ((_, o1), alt) = z.local_to_utc(locales[0].1);
            if o1 == off || alt.is_some_and(|x| x.1 == off) { Some(z) } else { None }
        }
        _ => None,
    };
    let mut prev: Option<i64> = None;
    let mut cur_off = match fuente {
        FuenteHora::Archivo(o) | FuenteHora::Fijo(o) => o,
        _ => 0,
    };
    let mut out = Vec::with_capacity(locales.len());
    for &(gn, local) in locales.iter() {
        let (utc, off) = match (fuente, zona_ok) {
            (FuenteHora::Archivo(_), Some(z)) => con_zona(z, local, prev),
            (FuenteHora::Archivo(_), None) => {
                // sin zona: si la hora local retrocede (el reloj se atrasó), el desfase baja una hora
                let mut u = local - cur_off as i64 * MIN_US;
                if let Some(p) = prev {
                    if u < p - 30 * MIN_US && local - (cur_off as i64 - 60) * MIN_US >= p - 30 * MIN_US {
                        cur_off -= 60;
                        u = local - cur_off as i64 * MIN_US;
                    }
                }
                (u, cur_off)
            }
            (FuenteHora::ZonaJugador(z), _) => con_zona(z, local, prev),
            (FuenteHora::Fijo(o), _) => (local - o as i64 * MIN_US, o),
            (FuenteHora::Sistema, _) => con_zona(Zona::Sistema, local, prev),
        };
        prev = Some(prev.map_or(utc, |p| p.max(utc)));
        out.push((gn, utc, off));
    }
    (out, Some(fuente))
}

/// Pone en una mano de GG su hora UTC y su hora local con desfase. La mano llega con la hora
/// de la pared en `start_time` (`...+00:00`); esa misma cadena pasa a ser `local_time`.
fn poner_hora(h: &mut Hand, utc: i64, off: i32) {
    let Some(mut wall) = h.start_time.take() else { return };
    let Some(u) = isoformat_utc(utc) else {
        h.start_time = Some(wall);
        return;
    };
    if wall.len() >= 19 {
        wall.truncate(19);
        let a = off.abs();
        use std::fmt::Write;
        let _ = write!(wall, "{}{:02}:{:02}", if off < 0 { '-' } else { '+' }, a / 60, a % 60);
        h.local_time = Some(wall);
    } else {
        h.local_time = isoformat_offset(utc, off);
    }
    h.start_time = Some(u);
}

/// Pone en una mano su hora UTC y su hora local con desfase.
pub(crate) fn poner_utc(h: &mut Hand, utc: i64, off: i32) {
    if let Some(u) = isoformat_utc(utc) {
        h.start_time = Some(u);
        h.local_time = isoformat_offset(utc, off);
    }
}

/// Corrige las horas de manos de GG ya leídas (en la hora local del jugador, sin
/// `local_time`): ver `calcular_horas_gg`.
pub fn ajustar_horas_gg(hands: &mut [Hand], file_name: Option<&str>, opts: &ParseOptions) -> Option<FuenteHora> {
    let mut locales: Vec<(i64, i64)> = Vec::with_capacity(hands.len());
    let mut pos: Vec<(i64, usize)> = Vec::with_capacity(hands.len());
    for (i, h) in hands.iter().enumerate() {
        if h.site_id != SITE_GG || h.local_time.is_some() {
            continue;
        }
        if let Some(us) = h.start_time.as_deref().and_then(parse_isoformat) {
            locales.push((h.game_number, us));
            pos.push((h.game_number, i));
        }
    }
    let (plan, fuente) = calcular_horas_gg(&mut locales, file_name, opts);
    pos.sort_unstable_by_key(|x| x.0);
    for ((_, i), &(_, utc, off)) in pos.iter().zip(&plan) {
        poner_hora(&mut hands[*i], utc, off);
    }
    fuente
}

/// (número de mano, hora local en micros) de una cabecera de GG
/// (`Poker Hand #XX123: ... - 2026/11/06 15:37:02`).
pub fn cabecera_gg(ln: &str) -> Option<(i64, i64)> {
    let ln = ln.trim_start_matches('\u{feff}').strip_prefix("Poker Hand #")?;
    let ln = &ln[..memchr::memchr(b'\n', ln.as_bytes()).unwrap_or(ln.len())];
    let ln = ln.trim_end();
    let r = ln.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let n = r.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return None;
    }
    let gn = r[..n].parse::<i64>().ok()?;
    // the date closes the line: "... - YYYY/MM/DD H:MM:SS"
    let q = ln.rfind(" - ")?;
    let (_, f) = super::util::match_ymd_hms(&ln[q + 3..])?;
    let us = super::util::civil_micros(f[0], f[1], f[2], f[3], f[4], f[5]).ok()?;
    Some((gn, us))
}

/// Pone la hora del plan en una mano de GG recién leída; false si el plan no la tiene.
pub fn aplicar_plan(h: &mut Hand, plan: &[(i64, i64, i32)]) -> bool {
    if h.site_id != SITE_GG || h.local_time.is_some() {
        return true;
    }
    match plan.binary_search_by_key(&h.game_number, |x| x.0) {
        Ok(k) => {
            poner_hora(h, plan[k].1, plan[k].2);
            true
        }
        Err(_) => false,
    }
}

/// Una hora local suelta (resumen de GG) -> (UTC, desfase) con las opciones (sin nombre).
pub fn local_a_utc_opciones(local_us: i64, opts: &ParseOptions) -> (i64, i32) {
    match zona_de_opciones(opts) {
        FuenteHora::ZonaJugador(z) => z.local_to_utc(local_us).0,
        FuenteHora::Fijo(o) | FuenteHora::Archivo(o) => (local_us - o as i64 * MIN_US, o),
        FuenteHora::Sistema => Zona::Sistema.local_to_utc(local_us).0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lectores::util::civil_micros;

    fn us(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> i64 {
        civil_micros(y, mo, d, h, mi, s).unwrap()
    }

    #[test]
    fn reglas() {
        let ny = Zona::EEUU(-300);
        assert_eq!(ny.offset_at_utc(us(2026, 7, 1, 12, 0, 0)), -240);
        assert_eq!(ny.offset_at_utc(us(2026, 12, 1, 12, 0, 0)), -300);
        // 1.er domingo de noviembre de 2026 = día 1: 1:30 local se repite
        let (a, b) = ny.local_to_utc(us(2026, 11, 1, 1, 30, 0));
        assert_eq!(a, (us(2026, 11, 1, 5, 30, 0), -240));
        assert_eq!(b, Some((us(2026, 11, 1, 6, 30, 0), -300)));
        let paris = Zona::Europa(60);
        assert_eq!(paris.offset_at_utc(us(2026, 10, 25, 0, 59, 0)), 120);
        assert_eq!(paris.offset_at_utc(us(2026, 10, 25, 1, 0, 0)), 60);
        assert_eq!(zona("America/Lima"), Some(Zona::Fija(-300)));
        assert_eq!(zona("UTC+05:30"), Some(Zona::Fija(330)));
        assert_eq!(zona("-5"), Some(Zona::Fija(-300)));
        assert_eq!(zona("Europe/Madrid"), Some(Zona::Europa(60)));
        assert_eq!(gg_session_utc("x.zip!c/GG20261106-2036 - RushAndCash1 - 0.05 - 0.1 - 6max.txt"), Some(us(2026, 11, 6, 20, 36, 0)));
        assert_eq!(gg_session_utc("hands.txt"), None);
        assert_eq!(redondeo15(us(2026, 1, 1, 15, 36, 40) - us(2026, 1, 1, 20, 36, 0)), -300);
    }
}
