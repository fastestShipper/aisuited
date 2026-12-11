//! Funciones del motor: stats que se evalúan con código en vez de un patrón (las que dependen
//! de niveles de subida, de quién fue el último agresor o del resultado de la mano).
//!
//! Cada función devuelve `(oportunidad, acción)` para un jugador de una mano. El catálogo las
//! nombra con `"funcion": "<nombre>"` (ver `funcion()` y `docs/catalogo.md`).
//!
//! Las definiciones cuentan igual que Hand2Note (documento de definiciones P4):
//! * una **decisión** es una acción voluntaria (fold, check, call, bet o raise); el «check»
//!   que escribe la sala cuando ningún rival vivo tiene fichas no lo es (`HandCtx::decision`);
//! * una **línea** de acciones (abrió → le resubieron → se retiró) solo admite folds entre un
//!   paso y el siguiente: un call (o una subida) de otro jugador en medio la rompe;
//! * la oportunidad pide que, en esa decisión, la acción de la stat estuviera disponible
//!   (subir: `Ev::can_raise`; pagar o retirarse: había una apuesta pendiente).

use super::context::{Ev, HandCtx, EPS};

/// Versión de las definiciones de las funciones y de las posiciones (las de Hand2Note). La
/// biblioteca guarda con cuál calculó sus estadísticas; al abrirla con una versión mayor, las
/// recalcula solas a partir de lo guardado (`analisis::recalculo`).
///
/// Para corregir una definición: cambia la regla, sube este número y añade una fila a
/// `CAMBIOS_DEFINICIONES` con los ids de `catalogo.json` que cambian. Una estadística nueva
/// (al final del catálogo) también se nombra ahí.
pub const VERSION_DEFINICIONES: u32 = 1;

/// Estadísticas cuya definición cambió en cada versión. La 1 es la primera que se guarda en la
/// biblioteca: cuenta igual que las versiones 0.2 y 0.3.0, así que no cambia ninguna.
pub const CAMBIOS_DEFINICIONES: &[(u32, &[&str])] = &[(1, &[])];
use crate::modelo::{BET, CALL, CHECK, FOLD, RAISE};

/// bits de posición (ver `context::POS_LABELS`)
const P_BB: i8 = 0;
const P_SB: i8 = 1;
const P_BTN: i8 = 2;

const C: u8 = 1 << CALL;
const R: u8 = 1 << RAISE;
const B: u8 = 1 << BET;
const F: u8 = 1 << FOLD;
const X: u8 = 1 << CHECK;

/// Qué decisiones de una calle dan oportunidad en `StreetAction`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Base {
    /// cualquier decisión
    Decision,
    /// una decisión en la que podía apostar o subir
    PuedeApostar,
    /// una decisión frente a una apuesta (podía pagar o retirarse)
    FrenteApuesta,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BuiltinFn {
    /// decidió preflop / pagó o subió
    Vpip,
    /// en su primera decisión preflop podía subir (o subió después) / subió
    Pfr,
    /// primero en entrar (todos los anteriores se retiraron) y podía subir / abrió subiendo
    Rfi,
    /// primera decisión sin subidas, fuera de las ciegas / pagó (limp)
    Limp,
    /// primera decisión sin subidas, justo después de un limp de verdad / subió
    IsoRaise,
    /// primera decisión frente al nivel `level` (2 = una subida, 3 = un 3-bet...) en la que
    /// podía hacer `kind`; `callers` exige 1..4 llamadores después de la última subida
    FacingLevel { level: i32, kind: u8, callers: bool },
    /// primera decisión frente a una sola subida, sin limpers antes / pagó
    ColdCall,
    /// abrió, la siguiente acción que no es fold es un 3-bet, solo folds hasta él / `kind`
    VsTresbet { kind: u8 },
    /// un rival abrió, el jugador hizo el 3-bet, un rival el 4-bet, solo folds hasta él / `kind`
    VsCuatrobet { kind: u8 },
    /// en la posición `pos` frente a un robo (apertura primero en entrar desde BTN, o SB si P
    /// es la BB), solo folds hasta él / hizo una de `acts` (máscara de tipos de acción)
    VsSteal { pos: i8, acts: u8 },
    /// en la BB frente a una apertura, solo folds hasta la BB / pagó o resubió
    BbDefense,
    /// último agresor de la calle anterior y nadie apostó antes que él / apostó
    Cbet { street: u8 },
    /// tercer barril: apostó o subió el flop, apostó el turn y nadie apostó antes en el river /
    /// apostó
    CbetRiver,
    /// el agresor de la calle anterior hizo la primera apuesta y solo hubo folds hasta el
    /// jugador / `kind`
    VsCbet { street: u8, kind: u8 },
    /// su última acción preflop fue un call de 2 bb o más y habla primero en el flop / apostó
    DonkFlop,
    /// habla antes que el último agresor de la calle anterior, sin apuestas antes / apostó
    Donk { street: u8 },
    /// el flop se pasó entero (sin c-bet) y no fue el agresor; en el turn nadie apostó antes /
    /// apostó
    ProbeTurn,
    /// cada mano / decidió en el flop
    SawFlop,
    /// decidió en el flop / llegó al showdown
    Wtsd,
    /// decidió preflop algo que no fue fold y llegó al showdown / ganó la mano
    Wsd,
    /// decidió en el flop / ganó la mano
    Wwsf,
    /// cada mano / llegó al showdown
    Showdown,
    /// tuvo una decisión de la `base` en la calle / hizo una de `kinds`
    StreetAction { street: u8, kinds: u8, base: Base },
}

/// Funciones disponibles para el catálogo, por nombre.
pub fn funcion(nombre: &str) -> Option<BuiltinFn> {
    use Base::*;
    use BuiltinFn::*;
    Some(match nombre {
        "vpip" => Vpip,
        "pfr" => Pfr,
        "rfi" => Rfi,
        "limp" => Limp,
        "iso_raise" => IsoRaise,
        "tresbet" => FacingLevel { level: 2, kind: RAISE, callers: false },
        "squeeze" => FacingLevel { level: 2, kind: RAISE, callers: true },
        "fold_a_4bet_frio" => FacingLevel { level: 3, kind: FOLD, callers: false },
        "cold_call" => ColdCall,
        "fold_a_3bet" => VsTresbet { kind: FOLD },
        "call_a_3bet" => VsTresbet { kind: CALL },
        // el «4Bet» del HUD de Hand2Note: el 4-bet después de haber abierto
        "cuatrobet" | "cuatrobet_tras_abrir" => VsTresbet { kind: RAISE },
        "fold_a_4bet" => VsCuatrobet { kind: FOLD },
        "call_a_4bet" => VsCuatrobet { kind: CALL },
        "fold_bb_vs_robo" => VsSteal { pos: P_BB, acts: F },
        "fold_sb_vs_robo" => VsSteal { pos: P_SB, acts: F },
        "tresbet_bb_vs_robo" => VsSteal { pos: P_BB, acts: R },
        "defensa_bb_vs_robo" => VsSteal { pos: P_BB, acts: C | R },
        "defensa_bb" => BbDefense,
        "cbet_flop" => Cbet { street: 1 },
        "cbet_turn" => Cbet { street: 2 },
        "cbet_river" => CbetRiver,
        "fold_a_cbet_flop" => VsCbet { street: 1, kind: FOLD },
        "call_a_cbet_flop" => VsCbet { street: 1, kind: CALL },
        "raise_a_cbet_flop" => VsCbet { street: 1, kind: RAISE },
        "fold_a_cbet_turn" => VsCbet { street: 2, kind: FOLD },
        "call_a_cbet_turn" => VsCbet { street: 2, kind: CALL },
        "raise_a_cbet_turn" => VsCbet { street: 2, kind: RAISE },
        "donk_flop" => DonkFlop,
        "donk_turn" => Donk { street: 2 },
        "probe_turn" => ProbeTurn,
        "vio_flop" => SawFlop,
        "wtsd" => Wtsd,
        "wsd" => Wsd,
        "wwsf" => Wwsf,
        "showdown" => Showdown,
        "apuesta_o_sube_flop" => StreetAction { street: 1, kinds: B | R, base: PuedeApostar },
        "apuesta_o_sube_turn" => StreetAction { street: 2, kinds: B | R, base: PuedeApostar },
        "apuesta_o_sube_river" => StreetAction { street: 3, kinds: B | R, base: PuedeApostar },
        "paga_flop" => StreetAction { street: 1, kinds: C, base: FrenteApuesta },
        "paga_turn" => StreetAction { street: 2, kinds: C, base: FrenteApuesta },
        "paga_river" => StreetAction { street: 3, kinds: C, base: FrenteApuesta },
        "fold_flop" => StreetAction { street: 1, kinds: F, base: FrenteApuesta },
        "fold_turn" => StreetAction { street: 2, kinds: F, base: FrenteApuesta },
        "fold_river" => StreetAction { street: 3, kinds: F, base: FrenteApuesta },
        "check_flop" => StreetAction { street: 1, kinds: X, base: Decision },
        // contadores para AF y AFq (manos con apuesta, con subida, con alguna decisión)
        "apuesta_flop" => StreetAction { street: 1, kinds: B, base: Decision },
        "apuesta_turn" => StreetAction { street: 2, kinds: B, base: Decision },
        "apuesta_river" => StreetAction { street: 3, kinds: B, base: Decision },
        "sube_flop" => StreetAction { street: 1, kinds: R, base: Decision },
        "sube_turn" => StreetAction { street: 2, kinds: R, base: Decision },
        "sube_river" => StreetAction { street: 3, kinds: R, base: Decision },
        "decide_flop" => StreetAction { street: 1, kinds: F | C | R | X | B, base: Decision },
        "decide_turn" => StreetAction { street: 2, kinds: F | C | R | X | B, base: Decision },
        "decide_river" => StreetAction { street: 3, kinds: F | C | R | X | B, base: Decision },
        _ => return None,
    })
}

/// Nombres de todas las funciones (para mensajes de error y la documentación).
pub const NOMBRES: [&str; 56] = [
    "vpip",
    "pfr",
    "rfi",
    "limp",
    "iso_raise",
    "tresbet",
    "squeeze",
    "cuatrobet",
    "fold_a_4bet_frio",
    "cold_call",
    "fold_a_3bet",
    "call_a_3bet",
    "cuatrobet_tras_abrir",
    "fold_a_4bet",
    "call_a_4bet",
    "fold_bb_vs_robo",
    "fold_sb_vs_robo",
    "tresbet_bb_vs_robo",
    "defensa_bb_vs_robo",
    "defensa_bb",
    "cbet_flop",
    "cbet_turn",
    "cbet_river",
    "fold_a_cbet_flop",
    "call_a_cbet_flop",
    "raise_a_cbet_flop",
    "fold_a_cbet_turn",
    "call_a_cbet_turn",
    "raise_a_cbet_turn",
    "donk_flop",
    "donk_turn",
    "probe_turn",
    "vio_flop",
    "wtsd",
    "wsd",
    "wwsf",
    "showdown",
    "apuesta_o_sube_flop",
    "apuesta_o_sube_turn",
    "apuesta_o_sube_river",
    "paga_flop",
    "paga_turn",
    "paga_river",
    "fold_flop",
    "fold_turn",
    "fold_river",
    "check_flop",
    "apuesta_flop",
    "apuesta_turn",
    "apuesta_river",
    "sube_flop",
    "sube_turn",
    "sube_river",
    "decide_flop",
    "decide_turn",
    "decide_river",
];

/// Último jugador que apostó o subió en la calle `s`.
#[inline]
fn last_aggressor(ctx: &HandCtx, s: u8) -> Option<u8> {
    ctx.street_events(s).iter().rev().find(|e| e.kind == RAISE || e.kind == BET).map(|e| e.p)
}

#[inline]
fn first_of(evs: &[Ev], p: u8) -> Option<&Ev> {
    evs.iter().find(|e| e.p == p)
}

#[inline]
fn last_of(evs: &[Ev], p: u8) -> Option<&Ev> {
    evs.iter().rev().find(|e| e.p == p)
}

/// ¿Estaba disponible la acción `kind` en esta decisión? Subir (o apostar) pide `can_raise`;
/// pagar y retirarse, una apuesta pendiente; pasar, que no la haya.
#[inline]
fn disponible(e: &Ev, kind: u8) -> bool {
    match kind {
        RAISE | BET => e.can_raise,
        CALL | FOLD => e.to_call > EPS,
        _ => e.to_call <= EPS,
    }
}

/// Sigue una línea de Hand2Note desde el evento `desde` (exclusive): solo folds hasta la
/// decisión de `p`. Devuelve esa decisión, o None si antes actuó otro (un call, una subida…).
fn solo_folds_hasta(evs: &[Ev], desde: usize, p: u8) -> Option<&Ev> {
    for e in &evs[desde + 1..] {
        if e.p == p {
            return Some(e);
        }
        if e.kind != FOLD {
            return None;
        }
    }
    None
}

/// Índice de la siguiente acción que no es fold después de `desde`.
fn siguiente_no_fold(evs: &[Ev], desde: usize) -> Option<usize> {
    (desde + 1..evs.len()).find(|&i| evs[i].kind != FOLD)
}

impl BuiltinFn {
    /// Condiciones necesarias sobre la firma del jugador-mano (tipos de acción de P / de los
    /// rivales por calle, bit de posición de P, calles vistas). Si da false, la función da
    /// (false, false) seguro.
    pub fn prefilter(&self, pk: &[u8; 4], ok: &[u8; 4], pos_bit: i8, saw: u8) -> bool {
        let acted = pk[0] != 0;
        let any = pk[0] | ok[0];
        let saw_s = |s: u8| saw >> s & 1 != 0;
        match *self {
            BuiltinFn::Vpip | BuiltinFn::Pfr | BuiltinFn::Rfi => acted,
            BuiltinFn::Limp => acted && pos_bit != P_BB && pos_bit != P_SB,
            BuiltinFn::IsoRaise => acted && ok[0] & C != 0,
            BuiltinFn::FacingLevel { callers, .. } => acted && any & (R | B) != 0 && (!callers || any & C != 0),
            BuiltinFn::ColdCall => acted && ok[0] & (R | B) != 0,
            BuiltinFn::VsTresbet { .. } | BuiltinFn::VsCuatrobet { .. } => pk[0] & R != 0 && ok[0] & R != 0,
            BuiltinFn::VsSteal { pos, .. } => acted && pos_bit == pos && ok[0] & R != 0,
            BuiltinFn::BbDefense => acted && pos_bit == P_BB && ok[0] & R != 0,
            BuiltinFn::Cbet { street } => {
                let s = street as usize;
                saw_s(street) && pk[s - 1] & (R | B) != 0 && pk[s] != 0
            }
            BuiltinFn::CbetRiver => saw_s(3) && pk[1] & (R | B) != 0 && pk[2] & B != 0 && pk[3] != 0,
            BuiltinFn::VsCbet { street, .. } => {
                let s = street as usize;
                saw_s(street) && ok[s - 1] & (R | B) != 0 && ok[s] & B != 0 && pk[s] != 0
            }
            BuiltinFn::DonkFlop => saw_s(1) && pk[0] & C != 0 && pk[1] != 0,
            BuiltinFn::Donk { street } => {
                let s = street as usize;
                saw_s(street) && ok[s - 1] & (R | B) != 0 && pk[s] != 0
            }
            BuiltinFn::ProbeTurn => saw_s(2) && ok[0] & R != 0 && pk[2] != 0 && (pk[1] | ok[1]) & (R | B) == 0,
            BuiltinFn::SawFlop | BuiltinFn::Showdown => true,
            BuiltinFn::Wtsd | BuiltinFn::Wwsf => saw_s(1) && pk[1] != 0,
            BuiltinFn::Wsd => pk[0] & (C | R | X) != 0,
            BuiltinFn::StreetAction { street, .. } => pk[street as usize] != 0,
        }
    }

    pub fn eval(&self, ctx: &HandCtx, p: usize) -> (bool, bool) {
        let pre = ctx.street_events(0);
        let pu = p as u8;
        let pl = &ctx.players[p];
        match *self {
            BuiltinFn::Vpip => match first_of(pre, pu) {
                None => (false, false),
                Some(_) => (true, pre.iter().any(|e| e.p == pu && (e.kind == CALL || e.kind == RAISE))),
            },
            BuiltinFn::Pfr => match first_of(pre, pu) {
                None => (false, false),
                Some(e) => {
                    // oportunidad: en su primera decisión podía subir (frente a un all-in que
                    // cubre su stack, o con todos los rivales all-in, no); también si subió más
                    // tarde
                    let subio = pre.iter().any(|x| x.p == pu && x.kind == RAISE);
                    (e.can_raise || subio, subio)
                }
            },
            BuiltinFn::Rfi => match first_of(pre, pu) {
                Some(e) if e.level == 1 && e.calls == 0 && e.can_raise => (true, e.kind == RAISE),
                _ => (false, false),
            },
            BuiltinFn::Limp => {
                if pl.pos_bit == P_BB || pl.pos_bit == P_SB {
                    return (false, false);
                }
                match first_of(pre, pu) {
                    Some(e) if e.level == 1 && e.to_call > EPS && e.stack > e.to_call + EPS => (true, e.kind == CALL),
                    _ => (false, false),
                }
            }
            BuiltinFn::IsoRaise => {
                // «Raise Limpers» de Hand2Note: primera decisión sin subidas, con más fichas que
                // lo que debe pagar, y la última acción que no fue fold justo antes es un limp
                // de verdad: el call de alguien que no es ciega, de 0,9 bb o más, sin quedar
                // all-in. Sin tope de limpers.
                let Some(e) = first_of(pre, pu) else { return (false, false) };
                if e.level != 1 || e.stack <= e.to_call + EPS {
                    return (false, false);
                }
                let Some(antes) = pre[..e.si as usize].iter().rev().find(|x| x.kind != FOLD) else { return (false, false) };
                let ciega = matches!(ctx.players[antes.p as usize].pos_bit, P_SB | P_BB);
                if antes.kind != CALL || ciega || antes.allin || antes.amount < 0.9 * ctx.bb - EPS {
                    return (false, false);
                }
                (true, e.kind == RAISE)
            }
            BuiltinFn::FacingLevel { level, kind, callers } => {
                // la primera decisión frente a ese nivel (no hace falta que sea su primera
                // acción: también después de un limp o de completar la SB)
                match pre.iter().find(|e| e.p == pu && e.level == level) {
                    Some(e) if (!callers || (1..=4).contains(&e.calls)) && disponible(e, kind) => (true, e.kind == kind),
                    _ => (false, false),
                }
            }
            BuiltinFn::ColdCall => {
                let mut limped = false;
                for e in pre {
                    if e.p == pu {
                        if e.level == 2 && !limped {
                            return (true, e.kind == CALL);
                        }
                        return (false, false);
                    }
                    if e.kind == CALL && e.level == 1 {
                        limped = true;
                    }
                }
                (false, false)
            }
            BuiltinFn::VsTresbet { kind } => {
                // abrió (la primera subida; puede haber limpers antes) → la siguiente acción
                // que no es fold es una resubida de un rival → solo folds hasta el jugador
                let Some(abre) = pre.iter().position(|e| e.kind == RAISE) else { return (false, false) };
                if pre[abre].p != pu {
                    return (false, false);
                }
                let Some(tres) = siguiente_no_fold(pre, abre) else { return (false, false) };
                if pre[tres].kind != RAISE {
                    return (false, false);
                }
                match solo_folds_hasta(pre, tres, pu) {
                    Some(e) if disponible(e, kind) => (true, e.kind == kind),
                    _ => (false, false),
                }
            }
            BuiltinFn::VsCuatrobet { kind } => {
                // un rival abre → el jugador resube (3-bet) → un rival hace 4-bet → solo folds
                let Some(abre) = pre.iter().position(|e| e.kind == RAISE) else { return (false, false) };
                if pre[abre].p == pu {
                    return (false, false);
                }
                let Some(tres) = siguiente_no_fold(pre, abre) else { return (false, false) };
                if pre[tres].p != pu || pre[tres].kind != RAISE {
                    return (false, false);
                }
                let Some(cuatro) = siguiente_no_fold(pre, tres) else { return (false, false) };
                if pre[cuatro].kind != RAISE {
                    return (false, false);
                }
                match solo_folds_hasta(pre, cuatro, pu) {
                    Some(e) if disponible(e, kind) => (true, e.kind == kind),
                    _ => (false, false),
                }
            }
            BuiltinFn::VsSteal { pos, acts } => {
                // robo como Hand2Note: apertura primero en entrar desde el BTN (o la SB, si el
                // jugador es la BB); en mesas de 2 el botón es la SB. Después, solo folds.
                if pl.pos_bit != pos {
                    return (false, false);
                }
                let Some(abre) = pre.iter().position(|e| e.kind == RAISE) else { return (false, false) };
                let open = &pre[abre];
                let ob = ctx.players[open.p as usize].pos_bit;
                let robo = ob == P_BTN || (pos == P_BB && ob == P_SB);
                if open.p == pu || !robo || open.level != 1 || open.calls != 0 {
                    return (false, false);
                }
                match solo_folds_hasta(pre, abre, pu) {
                    Some(e) => {
                        let ok = if acts == R { e.can_raise } else { e.to_call > EPS };
                        if ok { (true, acts >> e.kind & 1 != 0) } else { (false, false) }
                    }
                    None => (false, false),
                }
            }
            BuiltinFn::BbDefense => {
                if pl.pos_bit != P_BB {
                    return (false, false);
                }
                // un rival abrió (puede haber limpers antes) y solo hubo folds hasta la BB
                match first_of(pre, pu) {
                    Some(e) if e.level == 2 && e.calls == 0 => (true, e.kind == CALL || e.kind == RAISE),
                    _ => (false, false),
                }
            }
            BuiltinFn::Cbet { street } => {
                if last_aggressor(ctx, street - 1) != Some(pu) {
                    return (false, false);
                }
                for e in ctx.street_events(street) {
                    if e.p == pu {
                        return if e.prev_to <= EPS && e.can_raise { (true, e.kind == BET) } else { (false, false) };
                    }
                    if e.kind == BET || e.kind == RAISE {
                        return (false, false);
                    }
                }
                (false, false)
            }
            BuiltinFn::CbetRiver => {
                // «River CBet, 3rd barrel»: su última acción del flop fue apuesta o subida y la
                // del turn una apuesta (no una subida)
                let flop_ok = last_of(ctx.street_events(1), pu).is_some_and(|e| e.kind == BET || e.kind == RAISE);
                let turn_ok = last_of(ctx.street_events(2), pu).is_some_and(|e| e.kind == BET);
                if !flop_ok || !turn_ok {
                    return (false, false);
                }
                for e in ctx.street_events(3) {
                    if e.p == pu {
                        return if e.prev_to <= EPS && e.can_raise { (true, e.kind == BET) } else { (false, false) };
                    }
                    if e.kind == BET || e.kind == RAISE {
                        return (false, false);
                    }
                }
                (false, false)
            }
            BuiltinFn::VsCbet { street, kind } => {
                // el agresor de la calle anterior hace la primera apuesta de la calle (antes
                // solo checks) y después solo hay folds hasta el jugador
                let Some(agg) = last_aggressor(ctx, street - 1) else { return (false, false) };
                if agg == pu {
                    return (false, false);
                }
                let evs = ctx.street_events(street);
                let Some(i) = evs.iter().position(|e| e.kind == BET || e.kind == RAISE) else { return (false, false) };
                if evs[i].kind != BET || evs[i].p != agg {
                    return (false, false);
                }
                match solo_folds_hasta(evs, i, pu) {
                    Some(e) if disponible(e, kind) => (true, e.kind == kind),
                    _ => (false, false),
                }
            }
            BuiltinFn::DonkFlop => {
                // «Donk Flop» de Hand2Note: su última acción preflop fue un call en el que puso
                // 2 bb o más de fichas nuevas, y en el flop habla primero entre los que tienen
                // fichas, con algún rival con fichas
                let Some(ult) = last_of(pre, pu) else { return (false, false) };
                if ult.kind != CALL || ult.amount < 2.0 * ctx.bb - EPS {
                    return (false, false);
                }
                match ctx.street_events(1).first() {
                    Some(e) if e.p == pu && e.prev_to <= EPS && e.can_raise => (true, e.kind == BET),
                    _ => (false, false),
                }
            }
            BuiltinFn::Donk { street } => {
                let Some(agg) = last_aggressor(ctx, street - 1) else { return (false, false) };
                let a = &ctx.players[agg as usize];
                let agg_allin = a.allin_street >= 0 && (a.allin_street as u8) < street;
                if agg == pu || agg_allin || ctx.street_players[street as usize] >> agg & 1 == 0 {
                    return (false, false);
                }
                for e in ctx.street_events(street) {
                    if e.p == agg || e.kind == BET || e.kind == RAISE {
                        if e.p == pu && e.prev_to <= EPS && e.can_raise {
                            return (true, e.kind == BET);
                        }
                        return (false, false);
                    }
                    if e.p == pu {
                        return if e.prev_to <= EPS && e.can_raise { (true, false) } else { (false, false) };
                    }
                }
                (false, false)
            }
            BuiltinFn::ProbeTurn => {
                let Some(agg) = last_aggressor(ctx, 0) else { return (false, false) };
                if agg == pu {
                    return (false, false);
                }
                let flop = ctx.street_events(1);
                // el agresor tuvo su turno en el flop y nadie apostó
                if !flop.iter().any(|e| e.p == agg) || flop.iter().any(|e| e.kind == BET || e.kind == RAISE) {
                    return (false, false);
                }
                for e in ctx.street_events(2) {
                    if e.p == pu {
                        return if e.prev_to <= EPS && e.can_raise { (true, e.kind == BET) } else { (false, false) };
                    }
                    if e.kind == BET || e.kind == RAISE {
                        return (false, false);
                    }
                }
                (false, false)
            }
            // «Saw Flop» de Hand2Note: al menos una decisión en el flop (un all-in preflop no
            // cuenta); aiSuited lo muestra sobre todas las manos
            BuiltinFn::SawFlop => (true, ctx.decidio_en(pu, 1)),
            BuiltinFn::Wtsd => {
                if !ctx.decidio_en(pu, 1) {
                    return (false, false);
                }
                (true, pl.went_sd)
            }
            BuiltinFn::Wsd => {
                // base: decidió preflop algo que no fue fold (también el all-in preflop) y llegó
                // al showdown
                let decidio = pre.iter().any(|e| e.p == pu && e.kind != FOLD && ctx.decision(e));
                if !decidio || !pl.went_sd {
                    return (false, false);
                }
                (true, pl.won_share > 0.0)
            }
            BuiltinFn::Wwsf => {
                if !ctx.decidio_en(pu, 1) {
                    return (false, false);
                }
                (true, pl.won_share > 0.0)
            }
            BuiltinFn::Showdown => (true, pl.went_sd),
            BuiltinFn::StreetAction { street, kinds, base } => {
                let (mut o, mut a) = (false, false);
                for e in ctx.street_events(street) {
                    if e.p != pu || !ctx.decision(e) {
                        continue;
                    }
                    o |= match base {
                        Base::Decision => true,
                        Base::PuedeApostar => e.can_raise,
                        Base::FrenteApuesta => e.to_call > EPS,
                    };
                    a |= kinds >> e.kind & 1 != 0;
                }
                (o, o && a)
            }
        }
    }
}
