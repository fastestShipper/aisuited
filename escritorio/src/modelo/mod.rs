//! Modelo de mano normalizado: el contrato que comparten los lectores, el almacén y el motor
//! de stats.
//!
//! Convenciones del motor (ver `docs/modelo-de-mano.md`):
//! * montos en unidades nativas (fichas en torneo, moneda en cash), con espejos `*_bb`
//!   calculados como `x * (1 / bb)`;
//! * cartas de 2 caracteres: rango `23456789TJQKA` + palo `h d c s` ("Ah", "Td");
//! * calles 0 preflop, 1 flop, 2 turn, 3 river;
//! * horas en ISO 8601 UTC (`2026-03-12T20:46:41+00:00`).

pub mod derivar;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// Numeración de las calles: el código compara con números, pero la tabla queda aquí.
#[allow(dead_code)]
pub const PREFLOP: u8 = 0;
#[allow(dead_code)]
pub const FLOP: u8 = 1;
#[allow(dead_code)]
pub const TURN: u8 = 2;
pub const RIVER: u8 = 3;

// Códigos de acción. 0..4 son las acciones voluntarias; las ciegas y antes (>= 10) se
// sintetizan a partir de los datos de cada jugador.
pub const FOLD: u8 = 0;
pub const CALL: u8 = 1;
pub const RAISE: u8 = 2;
pub const CHECK: u8 = 3;
pub const BET: u8 = 4;
pub const POST_ANTE: u8 = 10;
pub const POST_SB: u8 = 11;
pub const POST_BB: u8 = 12;
pub const POST_BUTTON_BLIND: u8 = 13;
pub const POST_LIVE_ANTE: u8 = 14;
/// straddle (ciega voluntaria extra antes de repartir; en cash de GG)
pub const POST_STRADDLE: u8 = 15;
pub const POST_OTHER: u8 = 19;

/// Más jugadores por mano que acepta el motor (las máscaras de las stats son `u32`). Las salas
/// reales no pasan de 10; una mano con más asientos se rechaza al leerla (error de la mano) y,
/// si llega igual (datos guardados manipulados), queda fuera de las stats.
pub const MAX_JUGADORES: usize = 32;

// Bits de `Player::blinds` (tipo de ciega puesta).
pub const BLIND_SB: i64 = 1;
pub const BLIND_BB: i64 = 2;
pub const BLIND_BUTTON: i64 = 4;
pub const BLIND_STRADDLE: i64 = 8;
pub const BLIND_LIVE_ANTE: i64 = 2048;

// Ids de sala del motor.
pub const SITE_POKERSTARS: u16 = 1;
pub const SITE_IPOKER: u16 = 3;
pub const SITE_WPN: u16 = 5;
pub const SITE_GG: u16 = 22;
pub const SITE_COIN: u16 = 62;

/// Nombre corto de una sala para la app (`"gg"`, `"pokerstars"`, `"wpn"`, `"ipoker"`, `"coinpoker"`).
pub fn site_slug(site_id: u16) -> &'static str {
    match site_id {
        SITE_POKERSTARS => "pokerstars",
        SITE_IPOKER => "ipoker",
        SITE_WPN => "wpn",
        SITE_GG => "gg",
        SITE_COIN => "coinpoker",
        _ => "otra",
    }
}

/// Id de sala desde un nombre o número (`"gg"`, `"ggpoker"`, `"22"`, `"stars"`, `"acr"`...).
pub fn site_from_str(s: &str) -> Option<u16> {
    let l = s.trim().to_ascii_lowercase();
    if let Ok(n) = l.parse::<u16>() {
        return Some(n);
    }
    Some(match l.as_str() {
        "gg" | "ggpoker" | "ggnetwork" => SITE_GG,
        "ps" | "stars" | "pokerstars" => SITE_POKERSTARS,
        "coin" | "coinpoker" => SITE_COIN,
        "wpn" | "acr" | "americascardroom" => SITE_WPN,
        "ipoker" | "ip" => SITE_IPOKER,
        _ => return None,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tournament {
    pub site_id: u16,
    pub id: i64,
    pub currency: String,
    pub buyin_total: f64,
    pub rake: f64,
    pub bounty: f64,
    pub name: String,
    /// "regular", "turbo", "hyper"...
    pub speed: String,
    pub is_bounty: bool,
    pub table_size: i32,
    /// torneo de varias mesas (no un sit & go de una mesa)
    pub multi_table: bool,
    /// stack inicial promedio (solo cuando la mano es del primer nivel), 0 si no se sabe
    pub starting_stack: i64,
    // ---- datos que trae el resumen del torneo (en las manos quedan en 0 / vacíos) ----
    /// parte del buy-in que va al premio (`buyin_total` = premio + rake + bounty)
    pub buyin_prize: f64,
    /// premio total repartido (0 si no se sabe o si es un ticket)
    pub prize_pool: f64,
    /// jugadores inscriptos (el field), 0 si no se sabe
    pub entrants: i64,
    /// inicio y fin del torneo en ISO 8601 UTC
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    /// satélite: el premio es un ticket o una plaza para otro torneo
    pub is_satellite: bool,
    /// Spin&Gold / Spin & Go: multiplicador del premio (premio total / buy-in), 0 si no es uno
    pub multiplier: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TournamentResult {
    pub place: i32,
    pub prize: f64,
    pub bounty_won: f64,
    /// costo de recompras / reentradas (iPoker, resumen de PokerStars)
    pub rebuy_cost: f64,
    pub eliminated: bool,
    /// entradas al torneo (1 + reentradas); 0 si no se sabe
    pub entries: i32,
    /// premio que no es plata (ticket o plaza), tal como lo escribe la sala
    pub prize_ticket: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    pub seat: i32,
    pub name: String,
    pub stack: f64,
    pub stack_bb: f64,
    pub ante: f64,
    /// [(tipo, monto)]: tipo = BLIND_SB | BLIND_BB | BLIND_BUTTON | BLIND_LIVE_ANTE (bits)
    pub blinds: Vec<(i64, f64)>,
    pub hole_cards: Option<Vec<String>>,
    pub shown_cards: Option<Vec<String>>,
    pub is_hero: bool,
    pub sitting_out: bool,
    pub won: f64,
    pub won_bb: f64,
    /// monto ganado en cada bote cuando la sala lo detalla
    pub won_pots: Option<Vec<f64>>,
    pub bounty: f64,
    pub result: Option<TournamentResult>,
    /// "SB", "BB", "BTN", "CO", "MP", "EP" (etiqueta del lector; el motor de stats usa la suya)
    pub position: String,
    pub preflop_order: i32,
    pub invested: f64,
    /// lo que ganó o perdió en la mano: `won + cashout - invested`
    pub net: f64,
    /// plata con la casa fuera del bote (GG): EV Cashout (+lo que cobra si pierde, -el
    /// "Cashout Risk" que devuelve si gana) y All-in Insurance (-la prima, +la compensación).
    /// `won` queda solo con lo que cobró del bote.
    pub cashout: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    pub street: u8,
    pub seat: i32,
    pub name: String,
    pub kind: u8,
    /// fichas que agrega esta acción
    pub amount: f64,
    pub amount_bb: f64,
    /// aporte total del jugador en la calle después de la acción (ciegas, call, bet, raise)
    pub raise_to: f64,
    pub all_in: bool,
}

impl Action {
    #[inline]
    pub fn is_post(&self) -> bool {
        self.kind >= POST_ANTE
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hand {
    /// id en el almacén (1..N) o 0 si la mano viene directo de un lector
    pub record_id: i64,
    pub game_number: i64,
    /// Prefijo del identificador de GG (por ejemplo RC o TM).
    pub gg_prefix: String,
    pub site_id: u16,
    pub site: String,
    /// "Holdem", "Omaha", "ShortDeck"
    pub game: String,
    /// cartas propias por jugador: 2 (Hold'em, Short Deck), 4, 5 o 6 (Omaha)
    pub hole_count: u8,
    /// Hi/Lo (el bote se reparte entre la mano alta y la baja)
    pub hi_lo: bool,
    /// "NL", "PL"
    pub limit: String,
    pub is_tournament: bool,
    pub table_name: String,
    pub table_number: i64,
    pub max_seats: i32,
    pub ante: f64,
    pub sb: f64,
    pub bb: f64,
    pub button_blind: f64,
    pub level: i64,
    pub currency: String,
    pub tournament: Option<Tournament>,
    /// ISO 8601 UTC
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    /// hora local del jugador con su desfase (`2026-11-06T21:36:36+01:00`), cuando se sabe
    pub local_time: Option<String>,
    pub button_seat: i32,
    pub players: Vec<Player>,
    pub board: Vec<String>,
    /// Run It Twice / Thrice: el board completo de la 2.ª (y 3.ª) corrida; `board` es la 1.ª
    pub extra_boards: Vec<Vec<String>>,
    pub actions: Vec<Action>,
    /// bote acumulado al final de cada calle jugada (incluye `cash_drop`)
    pub pots: Vec<f64>,
    pub total_pot: f64,
    pub rake: f64,
    /// asiento -> apuesta no pagada que volvió (claves de texto en JSON)
    pub uncalled: BTreeMap<String, f64>,
    /// mesa Flip & Go de GG (todos all-in de entrada con ante viva)
    pub flipout: bool,
    /// Cash Drop de GG: plata de la casa que entra al bote (está en `total_pot` y en `pots`)
    pub cash_drop: f64,
    /// Bomb Pot: todos ponen un ante y la mano empieza en el flop
    pub bomb_pot: bool,
}

/// Cartas propias por defecto de un juego: 4 en Omaha, 2 en el resto.
pub fn default_hole_count(game: &str) -> u8 {
    if game == "Omaha" { 4 } else { 2 }
}

/// Etiqueta (como Hand2Note) de un jugador que no es ciega ni botón, según cuántos asientos
/// está antes del botón: 1 = CO, 2 = MP2, 3 = MP1 y 4 o más = EP (en mesas de 7 a 10 hay
/// varios EP).
pub fn etiqueta_antes_del_boton(k: usize) -> &'static str {
    match k {
        1 => "CO",
        2 => "MP2",
        3 => "MP1",
        _ => "EP",
    }
}

/// Posición de cada jugador (paralelo a `h.players`) con las etiquetas del motor, que son las
/// de las stats de Hand2Note: `EP MP1 MP2 CO BTN SB BB`. En mesas de 6 se ve MP1, MP2, CO,
/// BTN, SB, BB; en mesas de 9, EP, EP, EP, MP1, MP2, CO, BTN, SB, BB; en mesas de 2 el botón
/// es la SB. Los jugadores sentados afuera que no pusieron nada quedan con `""`. Los que no
/// son ciegas se ordenan por asiento desde el siguiente al botón, con el botón al final (si
/// el asiento del botón no está entre ellos, por orden preflop y el último es el botón); se
/// nombran hacia atrás desde el botón con `etiqueta_antes_del_boton`.
pub fn posiciones(h: &Hand) -> Vec<&'static str> {
    let mut out = vec![""; h.players.len()];
    let incl = |p: &Player| !p.sitting_out || !p.blinds.is_empty() || p.ante != 0.0;
    let mut rest: Vec<usize> = Vec::with_capacity(h.players.len());
    for (i, p) in h.players.iter().enumerate() {
        if !incl(p) || p.position.is_empty() {
            continue;
        }
        match p.position.as_str() {
            "SB" => out[i] = "SB",
            "BB" => out[i] = "BB",
            _ => rest.push(i),
        }
    }
    let bs = h.button_seat;
    if rest.iter().any(|&i| h.players[i].seat == bs) {
        // en sentido horario desde el asiento siguiente al botón; el botón último
        rest.sort_by_key(|&i| {
            let (s, bs) = (h.players[i].seat as i64, bs as i64);
            if s > bs { s - bs } else { s - bs + 10_000 }
        });
    } else {
        rest.sort_by_key(|&i| h.players[i].preflop_order);
    }
    if let Some(&btn) = rest.last() {
        out[btn] = "BTN";
        let others = &rest[..rest.len() - 1];
        for (k, &i) in others.iter().enumerate() {
            out[i] = etiqueta_antes_del_boton(others.len() - k);
        }
    }
    out
}

impl Hand {

    pub fn player_by_seat(&self, seat: i32) -> Option<&Player> {
        self.players.iter().find(|p| p.seat == seat)
    }

}
