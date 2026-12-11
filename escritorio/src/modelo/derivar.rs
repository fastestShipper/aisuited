//! Campos derivados de una mano: posiciones, acciones de ciegas y antes, raise-to, all-in,
//! botes por calle (con el Cash Drop de GG), apuestas no pagadas, invertido / neto (con el
//! EV Cashout y el seguro all-in de GG) y los espejos `*_bb`. Todos los
//! lectores terminan aquí, y el almacén vuelve a derivar al leer (así guarda solo lo crudo).
//!
//! Los mapas por asiento son vectores chicos que conservan el orden de inserción: el orden
//! importa para desempatar el máximo y para la suma compensada.

use crate::util::fsum;
use crate::modelo::*;

const EPS: f64 = 1e-6;

/// Una calle de acciones crudas: (índice de calle, [(asiento, código, fichas agregadas)]).
pub type StreetRaw = (i64, Vec<(i32, u8, f64)>);

/// Mapa asiento -> f64 que conserva el orden de inserción.
#[derive(Default, Clone)]
pub(crate) struct SeatMap {
    pub v: Vec<(i32, f64)>,
}

impl SeatMap {
    #[inline]
    pub fn get(&self, s: i32) -> Option<f64> {
        self.v.iter().find(|e| e.0 == s).map(|e| e.1)
    }
    #[inline]
    pub fn get_or(&self, s: i32, d: f64) -> f64 {
        self.get(s).unwrap_or(d)
    }
    #[inline]
    pub fn set(&mut self, s: i32, x: f64) {
        if let Some(e) = self.v.iter_mut().find(|e| e.0 == s) {
            e.1 = x;
        } else {
            self.v.push((s, x));
        }
    }
    #[inline]
    pub fn clear(&mut self) {
        self.v.clear();
    }
    #[inline]
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        self.v.iter().map(|e| e.1)
    }
}

/// Players by seat: (seat, index of the LAST player with that seat),
/// in first-occurrence order.
fn by_seat(h: &Hand) -> Vec<(i32, usize)> {
    let mut v: Vec<(i32, usize)> = Vec::with_capacity(h.players.len());
    for (i, p) in h.players.iter().enumerate() {
        if let Some(e) = v.iter_mut().find(|e| e.0 == p.seat) {
            e.1 = i;
        } else {
            v.push((p.seat, i));
        }
    }
    v
}

#[inline]
fn idx_of(bs: &[(i32, usize)], seat: i32) -> Option<usize> {
    bs.iter().find(|e| e.0 == seat).map(|e| e.1)
}

/// Returns the seats in preflop order.
fn positions(h: &mut Hand, bs: &[(i32, usize)]) -> Vec<i32> {
    let mut seats: Vec<i32> = bs.iter().map(|e| e.0).collect();
    seats.sort_unstable();
    if seats.is_empty() {
        return seats;
    }
    let btn = h.button_seat;
    let mut after: Vec<i32> = seats.iter().copied().filter(|&s| s > btn).collect();
    after.extend(seats.iter().copied().filter(|&s| s <= btn));
    let mut sb_seat: Option<i32> = None;
    let mut bb_seat: Option<i32> = None;
    for &s in &after {
        let p = &h.players[idx_of(bs, s).unwrap()];
        for &(kind, _) in &p.blinds {
            if kind & 1 != 0 && sb_seat.is_none() {
                sb_seat = Some(s);
            }
            if kind & 2 != 0 && bb_seat.is_none() {
                bb_seat = Some(s);
            }
        }
    }
    // A small blind that could not be posted (the player went all-in with the ante: Stars
    // writes no line, GG writes "posts small blind 0") still sits in the small blind: the
    // seat just before the big blind, when it is not the button.
    if sb_seat.is_none() {
        if let Some(bb) = bb_seat {
            let k = after.iter().position(|&s| s == bb).unwrap();
            if k >= 1 && after[k - 1] != btn {
                let c = after[k - 1];
                let p = &h.players[idx_of(bs, c).unwrap()];
                if p.blinds.is_empty() && p.stack - p.ante <= EPS {
                    sb_seat = Some(c);
                }
            }
        }
    }
    // Bomb Pot: nobody posts blinds, but the blind seats are still the two after the button
    if h.bomb_pot && sb_seat.is_none() && bb_seat.is_none() && after.len() >= 3 {
        sb_seat = Some(after[0]);
        bb_seat = Some(after[1]);
    }
    let order: Vec<i32> = if let Some(bb) = bb_seat {
        let k = after.iter().position(|&s| s == bb).unwrap();
        let mut o: Vec<i32> = after[k + 1..].to_vec();
        o.extend_from_slice(&after[..k + 1]);
        o
    } else {
        after.clone()
    };
    for (i, &s) in order.iter().enumerate() {
        let pi = idx_of(bs, s).unwrap();
        h.players[pi].preflop_order = i as i32;
    }
    let rest: Vec<i32> = order.iter().copied().filter(|&s| Some(s) != sb_seat && Some(s) != bb_seat).collect();
    // labels (each seat gets one label)
    let mut labels: Vec<(i32, &'static str)> = Vec::with_capacity(order.len());
    if let Some(s) = sb_seat {
        labels.push((s, "SB"));
    }
    if let Some(s) = bb_seat {
        match labels.iter_mut().find(|e| e.0 == s) {
            Some(e) => e.1 = "BB",
            None => labels.push((s, "BB")),
        }
    }
    if !rest.is_empty() {
        let last = *rest.last().unwrap();
        if !labels.iter().any(|e| e.0 == last) {
            labels.push((last, "BTN"));
        }
        let others: Vec<i32> = rest.iter().copied().filter(|s| !labels.iter().any(|e| e.0 == *s)).collect();
        if let Some(&co) = others.last() {
            labels.push((co, "CO"));
            let early = &others[..others.len() - 1];
            let n_ep = early.len() / 2;
            for (i, &s) in early.iter().enumerate() {
                labels.push((s, if i < n_ep { "EP" } else { "MP" }));
            }
        }
    } else if idx_of(bs, btn).is_some() && !labels.iter().any(|e| e.0 == btn) {
        labels.push((btn, "BTN"));
    }
    for (s, lab) in labels {
        let pi = idx_of(bs, s).unwrap();
        let p = &mut h.players[pi];
        p.position.clear();
        p.position.push_str(lab);
    }
    order
}

#[inline]
fn blind_action(kind: i64) -> u8 {
    match kind {
        1 => POST_SB,
        2 => POST_BB,
        4 => POST_BUTTON_BLIND,
        2048 => POST_LIVE_ANTE,
        8 => POST_STRADDLE,
        _ => POST_OTHER,
    }
}

/// `derive(h, streets_raw)`: positions, post actions, raise-to, all-in flags,
/// pots, uncalled, invested/net, *_bb. `h.actions` must be empty on entry.
pub fn derive(h: &mut Hand, streets_raw: &[StreetRaw]) {
    let bs = by_seat(h);
    let bb = if h.bb != 0.0 { h.bb } else if h.button_blind != 0.0 { h.button_blind } else { 0.0 };
    let inv_bb = if bb != 0.0 { 1.0 / bb } else { 0.0 };
    let order = positions(h, &bs);

    for &(_, i) in &bs {
        let p = &mut h.players[i];
        p.stack_bb = p.stack * inv_bb;
        p.won_bb = p.won * inv_bb;
    }
    let mut remaining = SeatMap::default();
    let mut contrib = SeatMap::default();
    let mut invested = SeatMap::default();
    let n_act: usize = streets_raw.iter().map(|s| s.1.len()).sum::<usize>() + 2 * order.len();
    let mut acts: Vec<Action> = Vec::with_capacity(n_act);

    for &s in &order {
        let p = &h.players[idx_of(&bs, s).unwrap()];
        remaining.set(s, p.stack);
        invested.set(s, 0.0);
        if p.ante != 0.0 {
            let r = remaining.get_or(s, 0.0) - p.ante;
            remaining.set(s, r);
            invested.set(s, invested.get_or(s, 0.0) + p.ante);
            acts.push(Action {
                street: 0,
                seat: s,
                name: p.name.clone(),
                kind: POST_ANTE,
                amount: p.ante,
                amount_bb: p.ante * inv_bb,
                raise_to: 0.0,
                all_in: r <= EPS,
            });
        }
    }
    // blinds: SB first, then BB, then others (stable)
    let mut blind_posts: Vec<(u8, i32, usize, i64, f64)> = Vec::new();
    for &s in &order {
        let pi = idx_of(&bs, s).unwrap();
        for &(kind, amt) in &h.players[pi].blinds {
            let cat = if kind & 1 != 0 { 0 } else if kind & 2 != 0 { 1 } else { 2 };
            blind_posts.push((cat, s, pi, kind, amt));
        }
    }
    blind_posts.sort_by_key(|x| x.0);
    for &(_, s, pi, kind, amt) in &blind_posts {
        let r = remaining.get_or(s, 0.0) - amt;
        remaining.set(s, r);
        invested.set(s, invested.get_or(s, 0.0) + amt);
        let c = contrib.get_or(s, 0.0) + amt;
        contrib.set(s, c);
        acts.push(Action {
            street: 0,
            seat: s,
            name: h.players[pi].name.clone(),
            kind: blind_action(kind),
            amount: amt,
            amount_bb: amt * inv_bb,
            raise_to: c,
            all_in: r <= EPS,
        });
    }

    // if a street appears twice, the last occurrence wins
    let mut n_streets: i64 = 1;
    if !h.board.is_empty() {
        n_streets = match h.board.len() {
            3 => 2,
            4 => 3,
            5 => 4,
            _ => 1,
        };
    }
    for (s, _) in streets_raw {
        n_streets = n_streets.max(s + 1);
    }
    let street_acts = |st: i64| -> Option<&Vec<(i32, u8, f64)>> {
        streets_raw.iter().rev().find(|x| x.0 == st).map(|x| &x.1)
    };
    let mut pots: Vec<f64> = Vec::with_capacity(4);
    let mut uncalled = SeatMap::default();
    for street in 0..n_streets.max(0) {
        if street > 0 {
            contrib.clear();
        }
        if let Some(sa) = street_acts(street) {
            for &(seat, kind, amt) in sa {
                let name = match idx_of(&bs, seat) {
                    Some(pi) => h.players[pi].name.clone(),
                    None => String::new(),
                };
                let c = contrib.get_or(seat, 0.0) + amt;
                contrib.set(seat, c);
                let rem = remaining.get_or(seat, 0.0) - amt;
                remaining.set(seat, rem);
                invested.set(seat, invested.get_or(seat, 0.0) + amt);
                let vol = kind == BET || kind == RAISE || kind == CALL;
                acts.push(Action {
                    street: street as u8,
                    seat,
                    name,
                    kind,
                    amount: amt,
                    amount_bb: amt * inv_bb,
                    raise_to: if vol { c } else { 0.0 },
                    all_in: vol && rem <= EPS,
                });
            }
        }
        if !contrib.v.is_empty() {
            // biggest contribution: first maximal seat in insertion order
            let mut top_i = 0;
            for (i, e) in contrib.v.iter().enumerate() {
                if e.1 > contrib.v[top_i].1 {
                    top_i = i;
                }
            }
            let (top_seat, top) = contrib.v[top_i];
            let mut second: Option<f64> = None;
            for (i, e) in contrib.v.iter().enumerate() {
                if i == top_i || e.0 == top_seat {
                    continue;
                }
                second = Some(match second {
                    None => e.1,
                    Some(m) => {
                        if e.1 > m {
                            e.1
                        } else {
                            m
                        }
                    }
                });
            }
            let second = second.unwrap_or(0.0);
            if top - second > EPS {
                let ret = top - second;
                uncalled.set(top_seat, uncalled.get_or(top_seat, 0.0) + ret);
                invested.set(top_seat, invested.get_or(top_seat, 0.0) - ret);
                remaining.set(top_seat, remaining.get_or(top_seat, 0.0) + ret);
            }
        }
        let pot = fsum(invested.values());
        pots.push(if h.cash_drop != 0.0 { pot + h.cash_drop } else { pot });
    }
    h.total_pot = pots.last().copied().unwrap_or(0.0);
    h.pots = pots;
    h.uncalled = uncalled.v.iter().map(|&(s, x)| (s.to_string(), x)).collect();
    let mut won = 0.0f64;
    for &(s, i) in &bs {
        let p = &mut h.players[i];
        p.invested = invested.get_or(s, 0.0);
        p.net = if p.cashout != 0.0 { p.won + p.cashout - p.invested } else { p.won - p.invested };
        won += p.won;
    }
    let r = h.total_pot - won;
    h.rake = if r > 1e-6 { r } else { 0.0 };
    h.actions = acts;
}
