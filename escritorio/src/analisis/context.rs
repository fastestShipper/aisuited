//! Contexto por mano: todo lo que necesitan los predicados de las stats, calculado una vez por
//! mano.
//!
//! Cada acción voluntaria (`Ev`) lleva el estado justo antes de ella (nivel de subida, lo que
//! hay que pagar, bote, stack) y valores derivados que no dependen del jugador de la stat
//! (quién se retiró antes, quién está en el bote, cuánto se puede apostar que un rival pueda
//! igualar, stacks efectivos, posición en la calle, tamaños). Cada calle tiene máscaras de
//! acciones por tipo y por actor (el bosque salta directo a las acciones candidatas).
//! `build()` reutiliza sus buffers: no hay asignaciones por mano en régimen estable.

use super::cartas;
use crate::modelo::{posiciones, Hand, BET, CALL, CHECK, FOLD, RAISE};

pub const EPS: f64 = 1e-9;
/// most players per hand (bit masks are u32)
pub const MAX_PLAYERS: usize = crate::modelo::MAX_JUGADORES;

/// Etiquetas de posición (las de las stats de Hand2Note) en el orden de bits de las máscaras
/// de posición. EP son todos los asientos 4 o más antes del botón.
pub const POS_LABELS: [&str; 7] = ["BB", "SB", "BTN", "CO", "MP2", "MP1", "EP"];

/// Bit de posición de una etiqueta de `modelo::posiciones` (-1 si no tiene).
pub fn pos_bit_of(label: &str) -> i8 {
    POS_LABELS.iter().position(|&x| x == label).map_or(-1, |i| i as i8)
}

#[derive(Debug, Clone, Default)]
pub struct PInfo {
    /// index into `hand.players`
    pub orig: usize,
    pub seat: i32,
    pub is_hero: bool,
    pub sitting_out: bool,
    pub is_reg: bool,
    pub stack0: f64,
    pub stack_posted: f64,
    /// bit de posición (0 BB .. 6 EP), -1 = sin posición
    pub pos_bit: i8,
    pub pos_mask: u32,
    pub pf_order: i32,
    pub post_order: u8,
    /// -1 = never
    pub fold_street: i8,
    pub allin_street: i8,
    /// bit s = saw street s
    pub saw: u8,
    pub went_sd: bool,
    pub won: f64,
    /// ganó la mano como Hand2Note (1 o 0): cobró algo y, si hubo showdown de Hold'em con 5
    /// cartas de mesa, tiene la mejor mano entre las que se conocen (ver `results`)
    pub won_share: f64,
    pub net_bb: f64,
    /// neto en bb ajustado por equidad all-in (= net_bb si no se calculó o no hubo all-in)
    pub ev_bb: f64,
    pub won_sd: f64,
    /// per street: bitmask of action kinds (1 << kind) the player made
    pub kinds: [u8; 4],
    /// per street: bitmask of kinds made by the other players
    pub opp_kinds: [u8; 4],
    /// per street: events of this player (bit = index within the street; streets with more
    /// than 64 events: all bits set)
    pub ev_mask: [u64; 4],
    /// per street: (position bit, kind) pairs of this player's events: bit pos * 5 + kind
    pub kp: [u64; 4],
    /// per street: (position bit, kind) pairs of the other players' events
    pub opp_kp: [u64; 4],
}

impl PInfo {
    pub fn pos(&self) -> &'static str {
        if self.pos_bit >= 0 { POS_LABELS[self.pos_bit as usize] } else { "" }
    }
    #[inline]
    pub fn saw(&self, s: u8) -> bool {
        self.saw >> s & 1 != 0
    }
}

/// One voluntary action (posts excluded) with the state right before it.
#[derive(Debug, Clone, Default)]
pub struct Ev {
    /// índice global de procesamiento (las fotos `rem` / `con` se indexan con él)
    pub gi: u16,
    /// index within its street
    pub si: u16,
    pub street: u8,
    pub p: u8,
    pub kind: u8,
    pub level: i32,
    pub n_in: i32,
    pub calls: i32,
    pub amount: f64,
    pub to: f64,
    pub to_call: f64,
    pub pot: f64,
    pub stack: f64,
    pub prev_to: f64,
    pub allin: bool,
    pub can_raise: bool,
    pub first_on_street: bool,
    pub last_on_street: bool,
    pub last_nonfold: bool,
    pub pfirst: bool,
    pub plast: bool,
    pub first_raise: bool,
    // ---- derived, P-independent
    /// players whose first fold came before this event
    pub folded_before: u32,
    /// players with a non-fold action earlier on this street, != actor, not folded before
    pub inpot: u32,
    /// heroes not folded before this event
    pub hero_live: u32,
    /// players with chips behind (rem > EPS) at this event
    pub has_chips: u32,
    /// most chips the actor can put in that some live opponent can match
    pub max_amount: f64,
    /// stack efectivo contra el rival vivo más profundo, en bb
    pub eff_deep_bb: f64,
    /// dynamic street position: bit 0 IP ok, bit 1 OOP ok
    pub sp_ok: u8,
    /// relative position of a P card: bit 0 IP ok, bit 1 OOP ok
    pub rp_self: u8,
    /// sizing metrics for the event's own kind
    pub sz_amount_bb: f64,
    pub sz_pot_fraction: f64,
    pub sz_raise_multiple: f64,
    pub sz_stack_fraction: f64,
}

#[derive(Debug, Default)]
pub struct HandCtx {
    pub record_id: i64,
    pub site_id: u16,
    pub bb: f64,
    pub n: usize,
    pub skipped: bool,
    pub players: Vec<PInfo>,
    /// events of all streets in street order
    pub events: Vec<Ev>,
    /// [start, end) of each street in `events`
    pub street_range: [(usize, usize); 4],
    /// per street and kind: events of that kind (bit = index within the street)
    pub kind_mask: [[u64; 5]; 4],
    /// flattened snapshots before each event: rem[k * n + j], con[k * n + j]
    pub rem: Vec<f64>,
    pub con: Vec<f64>,
    pub street_start_pot: [f64; 4],
    /// players live at the start of each street (bit mask); preflop = everyone
    pub street_players: [u32; 4],
    pub street_reached: [bool; 4],
    /// players still able to act at the start of each street (not all-in before it)
    pub street_active: [u8; 4],
    pub final_pot: f64,
    pub showdown: bool,
    pub folded: u32,
    // scratch buffers
    per_street: [Vec<Ev>; 4],
    order: Vec<usize>,
}

#[inline]
fn bit(i: usize) -> u32 {
    1u32 << i
}

#[inline]
fn street_bit(si: usize) -> u64 {
    if si < 64 { 1u64 << si } else { 0 }
}

impl HandCtx {
    /// `is_reg(i)`: is `h.players[i]` a Reg (player types, see playertypes.rs).
    pub fn new(h: &Hand, is_reg: &dyn Fn(usize) -> bool) -> HandCtx {
        let mut c = HandCtx::default();
        c.build(h, is_reg);
        c
    }

    #[inline]
    pub fn street_events(&self, s: u8) -> &[Ev] {
        let (a, b) = self.street_range[s as usize];
        &self.events[a..b]
    }

    #[inline]
    pub fn rem(&self, e: &Ev, j: usize) -> f64 {
        self.rem[e.gi as usize * self.n + j]
    }
    #[inline]
    pub fn con(&self, e: &Ev, j: usize) -> f64 {
        self.con[e.gi as usize * self.n + j]
    }
    /// chips behind plus chips already in on this street
    #[inline]
    pub fn stack_now(&self, e: &Ev, j: usize) -> f64 {
        let k = e.gi as usize * self.n + j;
        self.rem[k] + self.con[k]
    }

    /// Rebuild in place (reuses allocations).
    pub fn build(&mut self, h: &Hand, is_reg: &dyn Fn(usize) -> bool) {
        self.record_id = h.record_id;
        self.site_id = h.site_id;
        let bb = if h.bb != 0.0 {
            h.bb
        } else if h.button_blind != 0.0 {
            h.button_blind
        } else {
            1.0
        };
        self.bb = bb;
        if !apta_para_stats(h) {
            // datos que ningún lector produce (más de 32 jugadores, calle o acción desconocida):
            // la mano queda fuera de las stats, como las de preflop inválido
            self.vaciar();
            return;
        }
        // players sorted by seat (stable)
        self.order.clear();
        self.order.extend(0..h.players.len());
        self.order.sort_by_key(|&i| h.players[i].seat);
        let n = self.order.len();
        self.n = n;
        self.players.clear();
        for k in 0..n {
            let oi = self.order[k];
            let p = &h.players[oi];
            self.players.push(PInfo {
                orig: oi,
                seat: p.seat,
                is_hero: p.is_hero,
                sitting_out: p.sitting_out,
                is_reg: is_reg(oi),
                stack0: p.stack,
                stack_posted: 0.0,
                pos_bit: -1,
                pos_mask: 0,
                pf_order: p.preflop_order,
                post_order: 0,
                fold_street: -1,
                allin_street: -1,
                saw: 1,
                went_sd: false,
                won: p.won,
                won_share: 0.0,
                net_bb: p.net / bb,
                ev_bb: p.net / bb,
                won_sd: 0.0,
                kinds: [0; 4],
                opp_kinds: [0; 4],
                ev_mask: [0; 4],
                kp: [0; 4],
                opp_kp: [0; 4],
            });
        }
        self.skipped = invalid_preflop(h);
        self.positions(h);
        self.events_(h);
        self.results(h);
    }

    /// Contexto vacío de una mano que queda fuera de las stats (`skipped`).
    fn vaciar(&mut self) {
        self.skipped = true;
        self.n = 0;
        self.players.clear();
        self.events.clear();
        self.rem.clear();
        self.con.clear();
        self.street_range = [(0, 0); 4];
        self.kind_mask = [[0; 5]; 4];
        self.street_start_pot = [0.0; 4];
        self.street_players = [0; 4];
        self.street_reached = [true, false, false, false];
        self.street_active = [0; 4];
        self.final_pot = 0.0;
        self.showdown = false;
        self.folded = 0;
    }

    // ------------------------------------------------------------------ positions
    fn positions(&mut self, h: &Hand) {
        let ps = &mut self.players;
        let n = ps.len();
        let btn = h.button_seat;
        // orden postflop: habla primero el primer asiento después del botón
        let mut after = [0usize; MAX_PLAYERS];
        let mut na = 0;
        for i in 0..n {
            if ps[i].seat > btn {
                after[na] = i;
                na += 1;
            }
        }
        for i in 0..n {
            if ps[i].seat <= btn {
                after[na] = i;
                na += 1;
            }
        }
        for (k, &i) in after[..na].iter().enumerate() {
            ps[i].post_order = k as u8;
        }
        let labels = posiciones(h);
        for p in ps.iter_mut() {
            let b = pos_bit_of(labels[p.orig]);
            p.pos_bit = b;
            p.pos_mask = if b < 0 { 0 } else { 1u32 << b };
        }
    }

    // ------------------------------------------------------------------ actions
    fn start_street(&mut self, s: usize, pot: f64, folded: u32) {
        self.street_reached[s] = true;
        self.street_start_pot[s] = pot;
        let mut live = 0u32;
        for (i, p) in self.players.iter_mut().enumerate() {
            if folded & bit(i) == 0 {
                live |= bit(i);
                p.saw |= 1 << s;
            }
        }
        self.street_players[s] = live;
    }

    fn seat_idx(&self, seat: i32) -> Option<usize> {
        self.players.iter().position(|p| p.seat == seat)
    }

    fn events_(&mut self, h: &Hand) {
        let bb = self.bb;
        let n = self.n;
        let mut remaining = [0.0f64; MAX_PLAYERS];
        for (i, p) in self.players.iter().enumerate() {
            remaining[i] = p.stack0;
        }
        let mut contrib = [0.0f64; MAX_PLAYERS];
        let mut pot = 0.0f64;
        let mut folded = 0u32;
        let mut allin = 0u32;
        self.street_start_pot = [0.0; 4];
        self.street_players = [0; 4];
        self.street_reached = [true, false, false, false];
        self.events.clear();
        self.rem.clear();
        self.con.clear();
        let mut cur_street: u8 = 0;
        let mut max_bet = 0.0f64;
        let mut last_raise_size = bb;
        let mut level: i32 = 1;
        let mut calls_since: i32 = 0;
        let mut closed = 0u32;
        // posts first (all of them, then the voluntary actions)
        for a in h.actions.iter().filter(|a| a.is_post()) {
            let Some(i) = self.seat_idx(a.seat) else { continue };
            remaining[i] -= a.amount;
            pot += a.amount;
            if a.kind != 10 {
                contrib[i] += a.amount;
                if contrib[i] > max_bet {
                    max_bet = contrib[i];
                }
            }
            if remaining[i] <= EPS {
                remaining[i] = 0.0;
                allin |= bit(i);
                self.players[i].allin_street = 0;
            }
        }
        for (i, p) in self.players.iter_mut().enumerate() {
            p.stack_posted = remaining[i];
        }
        self.street_start_pot[0] = pot;
        self.street_players[0] = if n == 32 { u32::MAX } else { (1u32 << n) - 1 };
        let mut k: usize = 0;
        for v in self.per_street.iter_mut() {
            v.clear();
        }
        for a in h.actions.iter().filter(|a| !a.is_post()) {
            let Some(i) = self.seat_idx(a.seat) else { continue };
            if a.street != cur_street {
                for s in (cur_street + 1)..=a.street {
                    self.start_street(s as usize, pot, folded);
                }
                cur_street = a.street;
                contrib[..n].iter_mut().for_each(|x| *x = 0.0);
                max_bet = 0.0;
                last_raise_size = bb;
                level = 0;
                calls_since = 0;
                closed = 0;
            }
            let street = a.street;
            let mut e = Ev { gi: k as u16, street, p: i as u8, kind: a.kind, amount: a.amount, ..Default::default() };
            e.to_call = if max_bet - contrib[i] > 0.0 { max_bet - contrib[i] } else { 0.0 };
            e.pot = pot;
            e.stack = remaining[i];
            e.prev_to = max_bet;
            e.level = level;
            let mut n_in = 0;
            for j in 0..n {
                if folded & bit(j) == 0 && !(allin & bit(j) != 0 && (self.players[j].allin_street as i32) < street as i32) {
                    n_in += 1;
                }
            }
            e.n_in = n_in;
            // snapshots by processing index (== e.gi)
            self.rem.extend_from_slice(&remaining[..n]);
            self.con.extend_from_slice(&contrib[..n]);
            e.calls = calls_since;
            e.can_raise = remaining[i] > e.to_call + EPS
                && closed & bit(i) == 0
                && (0..n).any(|j| {
                    j != i && folded & bit(j) == 0 && allin & bit(j) == 0 && remaining[j] + contrib[j] > max_bet + EPS
                });
            if a.kind == RAISE && !e.can_raise {
                e.kind = CALL; // nadie puede responder con más fichas: cuenta como call
            }
            contrib[i] += a.amount;
            remaining[i] -= a.amount;
            pot += a.amount;
            e.to = contrib[i];
            if e.kind == BET || e.kind == RAISE {
                if contrib[i] - max_bet >= last_raise_size - EPS {
                    closed = 0; // a full raise reopens the betting
                }
                if contrib[i] - max_bet > last_raise_size {
                    last_raise_size = contrib[i] - max_bet;
                }
                if contrib[i] > max_bet + EPS {
                    level += 1;
                }
                max_bet = if max_bet >= contrib[i] { max_bet } else { contrib[i] };
            } else if e.kind == CALL && contrib[i] > max_bet + EPS {
                max_bet = contrib[i];
            }
            if e.kind == BET || e.kind == RAISE {
                calls_since = 0;
            } else if e.kind == CALL {
                calls_since += 1;
            }
            closed |= bit(i);
            if a.kind == FOLD {
                folded |= bit(i);
                self.players[i].fold_street = street as i8;
            }
            e.allin = remaining[i] <= EPS && (e.kind == BET || e.kind == RAISE || e.kind == CALL);
            if e.allin {
                allin |= bit(i);
                remaining[i] = 0.0;
                if self.players[i].allin_street < 0 {
                    self.players[i].allin_street = street as i8;
                }
            }
            if (street as usize) < 4 {
                self.per_street[street as usize].push(e);
            }
            k += 1;
        }
        // streets reached without actions (all-in runouts)
        let last: u8 = match h.board.len() {
            3 => 1,
            4 => 2,
            5 => 3,
            _ => 0,
        };
        for s in (cur_street + 1)..=last {
            self.start_street(s as usize, pot, folded);
        }
        self.final_pot = pot;
        self.folded = folded;
        // flatten in street order; e.gi keeps the processing index (snapshots are indexed by it)
        let mut off = 0usize;
        for s in 0..4 {
            let start = off;
            off += self.per_street[s].len();
            self.events.extend(self.per_street[s].drain(..));
            self.street_range[s] = (start, off);
        }
        // primer fold de cada jugador (índice de procesamiento)
        let mut fold_at = [-1i64; MAX_PLAYERS];
        for e in &self.events {
            if e.kind == FOLD && fold_at[e.p as usize] < 0 {
                fold_at[e.p as usize] = e.gi as i64;
            }
        }
        // street-wide flags, kind / actor masks
        self.kind_mask = [[0; 5]; 4];
        for s in 0..4 {
            let (a, b) = self.street_range[s];
            let many = b - a > 64;
            let mut seen = 0u32;
            let mut first_nf = true;
            let mut raised = false;
            for idx in a..b {
                let e = &mut self.events[idx];
                let si = idx - a;
                e.si = si as u16;
                e.first_on_street = first_nf;
                if e.kind == CALL || e.kind == RAISE || e.kind == BET {
                    first_nf = false;
                }
                e.pfirst = seen & bit(e.p as usize) == 0;
                seen |= bit(e.p as usize);
                e.first_raise = (e.kind == RAISE || e.kind == BET) && !raised;
                if e.kind == RAISE || e.kind == BET {
                    raised = true;
                }
                if (e.kind as usize) < 5 {
                    self.kind_mask[s][e.kind as usize] |= if many { u64::MAX } else { street_bit(si) };
                }
                let p = &mut self.players[e.p as usize];
                p.kinds[s] |= 1 << e.kind;
                if p.pos_bit >= 0 && e.kind < 5 {
                    p.kp[s] |= 1u64 << (p.pos_bit as u32 * 5 + e.kind as u32);
                }
                p.ev_mask[s] |= if many { u64::MAX } else { street_bit(si) };
            }
            if many {
                for p in self.players.iter_mut() {
                    if p.ev_mask[s] != 0 {
                        p.ev_mask[s] = u64::MAX;
                    }
                }
                for m in self.kind_mask[s].iter_mut() {
                    if *m != 0 {
                        *m = u64::MAX;
                    }
                }
            }
            let mut seen = 0u32;
            let mut last_nf = true;
            for idx in (a..b).rev() {
                let e = &mut self.events[idx];
                e.plast = seen & bit(e.p as usize) == 0;
                seen |= bit(e.p as usize);
                e.last_nonfold = last_nf && e.kind != FOLD;
                if e.kind != FOLD {
                    last_nf = false;
                }
                e.last_on_street = idx == b - 1;
            }
        }
        // opponents' kinds / (position, kind) pairs per player and street
        for s in 0..4 {
            for j in 0..n {
                let mut m = 0u8;
                let mut kp = 0u64;
                for i in 0..n {
                    if i != j {
                        m |= self.players[i].kinds[s];
                        kp |= self.players[i].kp[s];
                    }
                }
                self.players[j].opp_kinds[s] = m;
                self.players[j].opp_kp[s] = kp;
            }
        }
        // P-independent derived values
        let mut heroes = 0u32;
        let mut post = [0u8; MAX_PLAYERS];
        let mut saw = [0u8; MAX_PLAYERS];
        for (j, p) in self.players.iter().enumerate() {
            if p.is_hero {
                heroes |= bit(j);
            }
            post[j] = p.post_order;
            saw[j] = p.saw;
        }
        for s in 0..4 {
            let (sa, sb) = self.street_range[s];
            let mut acted = 0u32; // non-fold actors so far on this street
            let mut acted_seq: [(u8, bool); 64] = [(0, false); 64];
            let mut n_seq = 0usize;
            for idx in sa..sb {
                let (p, gi, to_call) = {
                    let e = &self.events[idx];
                    (e.p as usize, e.gi as usize, e.to_call)
                };
                let mut fb = 0u32;
                for j in 0..n {
                    if fold_at[j] >= 0 && fold_at[j] < gi as i64 {
                        fb |= bit(j);
                    }
                }
                let base = gi * n;
                let rem = &self.rem[base..base + n];
                let con = &self.con[base..base + n];
                // players in the pot: non-fold action earlier on this street, not folded before
                let inpot = if n_seq <= 64 && sb - sa <= 64 {
                    let mut m = 0u32;
                    for &(x, nf) in &acted_seq[..n_seq] {
                        if nf && x as usize != p && fb & bit(x as usize) == 0 {
                            m |= bit(x as usize);
                        }
                    }
                    m
                } else {
                    let mut m = 0u32;
                    for x in &self.events[sa..idx] {
                        if x.kind != FOLD && x.p as usize != p && fb & bit(x.p as usize) == 0 {
                            m |= bit(x.p as usize);
                        }
                    }
                    m
                };
                let mut has_chips = 0u32;
                for j in 0..n {
                    if rem[j] > EPS {
                        has_chips |= bit(j);
                    }
                }
                // max matchable amount
                let mine = rem[p] + con[p];
                let mut best = 0.0f64;
                for j in 0..n {
                    if j != p && fb & bit(j) == 0 {
                        let v = rem[j] + con[j];
                        if v > best {
                            best = v;
                        }
                    }
                }
                let con_p = con[p];
                let mm = if mine < best { mine } else { best };
                let max_amount = if mm - con_p > 0.0 { mm - con_p } else { 0.0 };
                let eff_deep_bb = mm / bb;
                // dynamic street position: vs the live players with chips (who saw the street)
                let mut sp_ok = 0u8;
                let mut others = 0u32;
                for j in 0..n {
                    if j != p && fb & bit(j) == 0 && rem[j] > EPS && (s == 0 || saw[j] >> s & 1 != 0) {
                        others |= bit(j);
                    }
                }
                if others != 0 && rem[p] > to_call + EPS {
                    let (mut all_gt, mut all_lt) = (true, true);
                    let mut m = others;
                    while m != 0 {
                        let j = m.trailing_zeros() as usize;
                        m &= m - 1;
                        all_gt &= post[p] > post[j];
                        all_lt &= post[p] < post[j];
                    }
                    sp_ok = (all_gt as u8) | (all_lt as u8) << 1;
                }
                // relative position of a P card: vs the opponents already in the pot with chips
                let mut rp_self = 0u8;
                let mut others = 0u32;
                for j in 0..n {
                    if acted & bit(j) != 0 && j != p && fb & bit(j) == 0 && rem[j] > EPS {
                        others |= bit(j);
                    }
                }
                if others != 0 {
                    let (mut all_gt, mut all_le) = (true, true);
                    let mut m = others;
                    while m != 0 {
                        let j = m.trailing_zeros() as usize;
                        m &= m - 1;
                        all_gt &= post[p] > post[j];
                        all_le &= post[p] <= post[j];
                    }
                    rp_self = (all_gt as u8) | (all_le as u8) << 1;
                }
                let e = &mut self.events[idx];
                if e.kind != FOLD {
                    acted |= bit(p);
                }
                if n_seq < 64 {
                    acted_seq[n_seq] = (e.p, e.kind != FOLD);
                }
                n_seq += 1;
                e.folded_before = fb;
                e.inpot = inpot;
                e.hero_live = heroes & !fb;
                e.has_chips = has_chips;
                e.max_amount = max_amount;
                e.eff_deep_bb = eff_deep_bb;
                e.sp_ok = sp_ok;
                e.rp_self = rp_self;
                // sizes
                e.sz_amount_bb = if e.kind == CALL {
                    e.amount / bb
                } else if e.kind == RAISE || e.kind == BET {
                    let cap = con_p + max_amount;
                    (if e.to <= cap { e.to } else { cap }) / bb
                } else {
                    e.to / bb
                };
                e.sz_pot_fraction = if e.kind == BET && e.pot > EPS {
                    (if e.amount <= max_amount { e.amount } else { max_amount }) / e.pot
                } else if e.kind == BET {
                    0.0
                } else if e.kind == RAISE {
                    let base = e.pot + e.to_call;
                    if base > EPS { (e.amount - e.to_call) / base } else { 0.0 }
                } else {
                    0.0
                };
                e.sz_raise_multiple = if e.prev_to > EPS { e.to / e.prev_to } else { 0.0 };
                e.sz_stack_fraction = if max_amount > EPS {
                    (if e.amount <= max_amount { e.amount } else { max_amount }) / max_amount
                } else {
                    0.0
                };
            }
        }
        // active players at the start of each street (all-in players excluded)
        for s in 0..4 {
            let live = self.street_players[s];
            let mut c = 0u8;
            for (j, p) in self.players.iter().enumerate() {
                if live & bit(j) != 0 && (p.allin_street < 0 || p.allin_street as usize >= s) {
                    c += 1;
                }
            }
            self.street_active[s] = c;
        }
    }

    // ------------------------------------------------------------------ results
    fn results(&mut self, h: &Hand) {
        let folded = self.folded;
        let n = self.n;
        let live_n = (0..n).filter(|&i| folded & bit(i) == 0).count();
        let showdown = live_n >= 2;
        self.showdown = showdown;
        // Ganar la mano, como Hand2Note: cobró fichas del bote y, si hubo showdown de Hold'em
        // con las 5 cartas de mesa, entre los que llegaron al final con cartas conocidas tiene
        // la mejor mano (el empate cuenta). Así, cobrar solo un bote lateral con peor mano que
        // un all-in más corto no es ganar. Cada mano cuenta 1 entero (un bote partido también).
        let mut valores = [None::<u32>; MAX_PLAYERS];
        let holdem = h.game == "Holdem" && !h.hi_lo && h.board.len() == 5;
        let mesa = if showdown && holdem { cartas::parse_cards(&h.board) } else { None };
        if let Some(mesa) = &mesa {
            for (i, p) in self.players.iter().enumerate() {
                if folded & bit(i) != 0 {
                    continue;
                }
                let pl = &h.players[p.orig];
                let propias = pl.shown_cards.as_ref().filter(|c| c.len() == 2).or(pl.hole_cards.as_ref().filter(|c| c.len() == 2));
                if let Some(c) = propias.and_then(|c| cartas::parse_cards(c)) {
                    let mut siete = c;
                    siete.extend_from_slice(mesa);
                    valores[i] = Some(cartas::valor(&siete));
                }
            }
        }
        let mejor = valores[..n].iter().flatten().copied().max();
        for (i, p) in self.players.iter_mut().enumerate() {
            p.went_sd = showdown && folded & bit(i) == 0;
            let mejor_mano = match (valores[i], mejor) {
                (Some(v), Some(m)) => v >= m,
                _ => true, // sus cartas no se conocen: vale solo haber cobrado
            };
            p.won_share = if p.won > EPS && mejor_mano { 1.0 } else { 0.0 };
        }
        for p in self.players.iter_mut() {
            p.won_sd = if p.went_sd { p.won_share } else { 0.0 };
        }
    }

    /// ¿Es una decisión del jugador (regla de Hand2Note)? Toda acción voluntaria lo es, salvo
    /// el «check» que escribe la sala cuando ningún rival vivo tiene fichas (todos los demás
    /// están all-in): en ese caso no hay nada que decidir.
    #[inline]
    pub fn decision(&self, e: &Ev) -> bool {
        e.kind != CHECK || e.can_raise
    }

    /// ¿El jugador `p` tuvo al menos una decisión en la calle `s`?
    pub fn decidio_en(&self, p: u8, s: u8) -> bool {
        self.street_events(s).iter().any(|e| e.p == p && self.decision(e))
    }

    #[inline]
    pub fn in_position(&self, i: usize, j: usize) -> bool {
        self.players[i].post_order > self.players[j].post_order
    }
}

/// Lo que el contexto necesita de una mano: a lo sumo `MAX_PLAYERS` jugadores, calles 0..=3 y
/// acciones conocidas (0..=4 voluntarias, 10..=19 ciegas y antes). Los lectores no producen
/// otra cosa; una mano así solo llega desde datos guardados rotos o manipulados.
pub fn apta_para_stats(h: &Hand) -> bool {
    h.players.len() <= MAX_PLAYERS
        && h.actions.iter().all(|a| a.street <= crate::modelo::RIVER && (a.kind <= BET || (crate::modelo::POST_ANTE..=crate::modelo::POST_OTHER).contains(&a.kind)))
}

/// Manos con una secuencia de subidas preflop inválida (una subida a la BB o menos, o una
/// subida menor que la anterior sin ser all-in): se guardan pero quedan fuera de las stats.
pub fn invalid_preflop(h: &Hand) -> bool {
    // contribution by seat (small linear map, no allocation)
    let mut seats = [0i32; MAX_PLAYERS + 8];
    let mut vals = [0.0f64; MAX_PLAYERS + 8];
    let mut ns = 0usize;
    let slot = |seat: i32, seats: &mut [i32], ns: &mut usize| -> Option<usize> {
        if let Some(k) = seats[..*ns].iter().position(|&x| x == seat) {
            return Some(k);
        }
        if *ns < seats.len() {
            seats[*ns] = seat;
            *ns += 1;
            Some(*ns - 1)
        } else {
            None
        }
    };
    for p in &h.players {
        for &(_, a) in &p.blinds {
            if let Some(k) = slot(p.seat, &mut seats, &mut ns) {
                vals[k] += a;
            }
        }
    }
    let mut cur = vals[..ns].iter().copied().fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| if v > m { v } else { m }))).unwrap_or(0.0);
    let mut last_inc = cur;
    for a in &h.actions {
        if a.street != 0 {
            break;
        }
        if a.is_post() {
            continue;
        }
        let Some(k) = slot(a.seat, &mut seats, &mut ns) else { continue };
        let c = vals[k] + a.amount;
        vals[k] = c;
        if a.kind == RAISE {
            if c <= h.bb + 1e-6 {
                return true;
            }
            let inc = c - cur;
            if !a.all_in && inc < last_inc - 1e-6 {
                return true;
            }
            if inc >= last_inc - 1e-6 {
                last_inc = inc;
            }
            if c > cur {
                cur = c;
            }
        }
    }
    false
}

#[allow(dead_code)]
pub fn kind_name(k: u8) -> &'static str {
    match k {
        FOLD => "fold",
        CALL => "call",
        RAISE => "raise",
        CHECK => "check",
        BET => "bet",
        _ => "?",
    }
}
