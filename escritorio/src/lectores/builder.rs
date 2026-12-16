//! `HandBuilder`: los lectores le pasan los eventos de la sala (asientos, ciegas, acciones,
//! cartas, cobros) y el constructor aplica las reglas de contabilidad del motor (apuestas no
//! pagadas, ciega grande corta all-in, jugadores sentados afuera, botes detallados...).
//! `build()` termina con la derivación común (`modelo::derivar::derive`).
//!
//! El estado por jugador vive en "slots" (un jugador nunca se vuelve a insertar después de
//! quitarlo); los mapas que se recorren (`won`, `won_pots`) conservan el orden de inserción.

use super::util::{perr, R};
use crate::modelo::derivar::{derive, StreetRaw};
use crate::util::round10;
use crate::modelo::*;

pub const EPS: f64 = 1e-9;

const RANKS: &[u8; 13] = b"23456789TJQKA";
const SUITS: &[u8; 4] = b"hdcs";

#[inline]
pub fn valid_card(c: &str) -> bool {
    let b = c.as_bytes();
    b.len() == 2 && RANKS.contains(&b[0]) && SUITS.contains(&b[1])
}

#[inline]
fn card_key(c: &str) -> (usize, usize) {
    let b = c.as_bytes();
    (RANKS.iter().position(|&x| x == b[0]).unwrap_or(0), SUITS.iter().position(|&x| x == b[1]).unwrap_or(0))
}

/// Orden de las cartas propias: rango descendente; empates por palo descendente (2 cartas) o
/// ascendente (Omaha).
pub fn sort_hole_cards(cards: &mut [String], game: &str) {
    if game == "Omaha" {
        cards.sort_by_key(|c| {
            let (r, s) = card_key(c);
            (-(r as i64), s as i64)
        });
    } else {
        // stable: equal keys keep their order
        cards.sort_by(|a, b| card_key(b).cmp(&card_key(a)));
    }
}

#[derive(Default, Clone, Debug)]
pub struct Slot {
    pub p: Player,
    pub dropped: bool,
    pub remaining: f64,
    pub contrib: Option<f64>,
    pub folded: bool,
    pub blind_poster: bool,
    pub acted: bool,
    pub sitting_out: bool,
    pub voluntary: bool,
    pub actor: bool,
    pub allin_post: bool,
    /// (street, index into streets[street])
    pub last_action: Option<(usize, usize)>,
}

#[derive(Default, Debug)]
pub struct HandBuilder {
    pub site: &'static str,
    pub site_id: u16,
    pub currency: String,
    pub game_number: i64,
    /// Prefijo del identificador de GG (por ejemplo RC o TM).
    pub gg_prefix: String,
    pub game: &'static str,
    pub limit: &'static str,
    pub flipout: bool,
    pub table_name: String,
    pub table_number: i64,
    pub max_seats: i32,
    pub ante: f64,
    pub sb: f64,
    pub bb: f64,
    pub button_blind: f64,
    pub level: i64,
    pub tournament: Option<Tournament>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub local_time: Option<String>,
    pub button_seat: i32,
    pub board: Vec<String>,
    pub slots: Vec<Slot>,
    pub streets: [Vec<(i32, u8, f64)>; 4],
    pub street: usize,
    pub bb_level: f64,
    /// insertion-ordered map name(slot) -> total collected
    pub won: Vec<(usize, f64)>,
    /// insertion-ordered map name(slot) -> insertion-ordered {pot: amount}
    pub won_pots: Vec<(usize, Vec<(i64, f64)>)>,
    /// cartas propias por jugador (0 = según el juego / las cartas del héroe)
    pub hole_count: u8,
    pub hi_lo: bool,
    pub cash_drop: f64,
    pub extra_boards: Vec<Vec<String>>,
    pub bomb_pot: bool,
}

pub fn site_id_of(site: &str) -> u16 {
    match site {
        "PokerStars" => SITE_POKERSTARS,
        "iPoker" => SITE_IPOKER,
        "WPN" => SITE_WPN,
        "GGPoker" => SITE_GG,
        "CoinPoker" => SITE_COIN,
        _ => 0,
    }
}

impl HandBuilder {
    pub fn new(site: &'static str) -> Self {
        HandBuilder {
            site,
            site_id: site_id_of(site),
            game: "Holdem",
            limit: "NL",
            ..Default::default()
        }
    }

    /// Slot index of a (non-dropped) player by name.
    #[inline]
    pub fn idx(&self, name: &str) -> Option<usize> {
        self.slots.iter().position(|s| !s.dropped && s.p.name == name)
    }

    #[inline]
    pub fn has(&self, name: &str) -> bool {
        self.idx(name).is_some()
    }

    /// Non-dropped slots in insertion order.
    pub fn live_slots(&self) -> impl Iterator<Item = (usize, &Slot)> {
        self.slots.iter().enumerate().filter(|(_, s)| !s.dropped)
    }

    pub fn n_players(&self) -> usize {
        self.slots.iter().filter(|s| !s.dropped).count()
    }

    // ------------------------------------------------------------------ seats
    pub fn add_player(&mut self, seat: i32, name: &str, stack: f64, sitting_out: bool, bounty: f64) -> usize {
        let p = Player { seat, name: name.to_owned(), stack, bounty, ..Default::default() };
        let i = match self.idx(name) {
            Some(i) => {
                // same name again: new player data, same slot; the rest of the slot state
                // (flags, contrib) is kept, remaining overwritten
                self.slots[i].p = p;
                i
            }
            None => {
                self.slots.push(Slot { p, ..Default::default() });
                self.slots.len() - 1
            }
        };
        self.slots[i].remaining = stack;
        if sitting_out {
            self.slots[i].sitting_out = true;
        }
        i
    }

    // ------------------------------------------------------------------ posts
    pub fn post_ante(&mut self, name: &str, amount: f64) {
        let Some(i) = self.idx(name) else { return };
        let s = &mut self.slots[i];
        let amt = if s.remaining < amount { s.remaining } else { amount };
        if amt <= EPS {
            return;
        }
        s.remaining -= amt;
        s.p.ante = round10(s.p.ante + amt);
        s.acted = true;
        if s.remaining <= EPS {
            s.allin_post = true;
        }
    }

    pub fn post_blind(&mut self, name: &str, kind: i64, amount: f64) {
        let Some(i) = self.idx(name) else { return };
        if kind & (BLIND_SB | BLIND_BB) != 0 {
            self.slots[i].blind_poster = true;
            if kind & BLIND_BB != 0 && amount > self.bb_level {
                self.bb_level = amount;
            }
        }
        let s = &mut self.slots[i];
        let amt = if s.remaining < amount { s.remaining } else { amount };
        if amt <= EPS {
            return;
        }
        s.remaining -= amt;
        s.contrib = Some(s.contrib.unwrap_or(0.0) + amt);
        s.p.blinds.push((kind, amt));
        s.acted = true;
        if s.remaining <= EPS {
            s.allin_post = true;
        }
    }

    /// A straddle: the line states the player's total put up so far, blinds included (GG:
    /// `posts button blind $0.02` + `straddle $0.04` = $0.04 in; a re-straddle repeats the line
    /// with the new total), so each line only adds the difference to what the player posted.
    #[cold]
    #[inline(never)]
    pub fn post_straddle(&mut self, name: &str, total: f64) {
        let Some(i) = self.idx(name) else { return };
        if total > self.bb_level {
            self.bb_level = total;
        }
        let have: f64 = self.slots[i].p.blinds.iter().map(|b| b.1).sum();
        let add = round10(total - have);
        if add <= EPS {
            return;
        }
        let prev = self.slots[i].p.blinds.iter().position(|b| b.0 == BLIND_STRADDLE);
        match prev {
            None => self.post_blind(name, BLIND_STRADDLE, add),
            Some(k) => {
                let s = &mut self.slots[i];
                let add = if add > s.remaining { s.remaining } else { add };
                if add <= EPS {
                    return;
                }
                s.remaining -= add;
                s.contrib = Some(s.contrib.unwrap_or(0.0) + add);
                s.p.blinds[k].1 = round10(s.p.blinds[k].1 + add);
                if s.remaining <= EPS {
                    s.allin_post = true;
                }
            }
        }
    }

    /// Money with the house outside the pot (GG EV Cashout / All-in Insurance), signed.
    #[cold]
    #[inline(never)]
    pub fn add_cashout(&mut self, name: &str, amount: f64) {
        if let Some(i) = self.idx(name) {
            let p = &mut self.slots[i].p;
            p.cashout = round10(p.cashout + amount);
        }
    }

    /// Bounty won in this hand (PKO / knockout lines).
    #[cold]
    #[inline(never)]
    pub fn add_bounty_won(&mut self, name: &str, amount: f64) {
        if let Some(i) = self.idx(name) {
            let r = self.slots[i].p.result.get_or_insert_with(TournamentResult::default);
            r.bounty_won = round10(r.bounty_won + amount);
        }
    }

    /// The player's final place (and prize) in the tournament, as the hand states it.
    #[cold]
    #[inline(never)]
    pub fn set_place(&mut self, name: &str, place: i32, prize: f64) {
        if let Some(i) = self.idx(name) {
            let r = self.slots[i].p.result.get_or_insert_with(TournamentResult::default);
            r.place = place;
            r.prize = prize;
            r.eliminated = place > 1;
        }
    }

    // ---------------------------------------------------------------- streets
    pub fn new_street(&mut self, street: usize) {
        if street > self.street {
            self.street = street;
            for s in &mut self.slots {
                s.contrib = None;
            }
        }
    }

    pub fn max_contrib(&self) -> f64 {
        let mut m: Option<f64> = None;
        for s in &self.slots {
            if let Some(c) = s.contrib {
                m = Some(match m {
                    None => c,
                    Some(x) => {
                        if c > x {
                            c
                        } else {
                            x
                        }
                    }
                });
            }
        }
        m.unwrap_or(0.0)
    }

    fn append(&mut self, i: usize, kind: u8, added: f64) -> R<()> {
        let st = self.street;
        if st > 3 {
            return perr("list index out of range (street)");
        }
        let seat = self.slots[i].p.seat;
        self.streets[st].push((seat, kind, added));
        let ai = self.streets[st].len() - 1;
        let s = &mut self.slots[i];
        s.last_action = Some((st, ai));
        s.acted = true;
        s.actor = true;
        if kind != FOLD {
            s.voluntary = true;
        }
        if added != 0.0 {
            s.contrib = Some(s.contrib.unwrap_or(0.0) + added);
            s.remaining -= added;
        }
        Ok(())
    }

    pub fn fold(&mut self, name: &str) -> R<()> {
        if let Some(i) = self.idx(name) {
            self.append(i, FOLD, 0.0)?;
            self.slots[i].folded = true;
        }
        Ok(())
    }

    #[inline]
    fn so_dropped(s: &Slot) -> bool {
        s.sitting_out && !s.acted
    }

    pub fn check(&mut self, name: &str) -> R<()> {
        let Some(i) = self.idx(name) else { return Ok(()) };
        let mut any = false;
        let mut all_allin = true;
        for (j, s) in self.slots.iter().enumerate() {
            if s.dropped || j == i || s.p.name == name || s.folded || Self::so_dropped(s) {
                continue;
            }
            any = true;
            if s.remaining > EPS {
                all_allin = false;
            }
        }
        if any && all_allin {
            return Ok(());
        }
        self.append(i, CHECK, 0.0)
    }

    pub fn call(&mut self, name: &str, amount: f64) -> R<()> {
        let Some(i) = self.idx(name) else { return Ok(()) };
        let r = self.slots[i].remaining;
        let amt = if r < amount { r } else { amount };
        if amt <= EPS {
            return Ok(());
        }
        self.append(i, CALL, amt)
    }

    pub fn bet(&mut self, name: &str, amount: f64) -> R<()> {
        match self.idx(name) {
            Some(i) => self.append(i, BET, amount),
            None => Ok(()),
        }
    }

    pub fn raise_added(&mut self, name: &str, added: f64) -> R<()> {
        match self.idx(name) {
            Some(i) => self.append(i, RAISE, added),
            None => Ok(()),
        }
    }

    pub fn raise_to(&mut self, name: &str, to: f64) -> R<()> {
        match self.idx(name) {
            Some(i) => {
                let c = self.slots[i].contrib.unwrap_or(0.0);
                self.append(i, RAISE, to - c)
            }
            None => Ok(()),
        }
    }

    pub fn allin_added(&mut self, name: &str, added: f64) -> R<()> {
        let Some(i) = self.idx(name) else { return Ok(()) };
        let cur = self.slots[i].contrib.unwrap_or(0.0);
        let mx = self.max_contrib();
        if cur + added <= mx + EPS {
            self.append(i, CALL, added)
        } else if mx <= EPS {
            self.append(i, BET, added)
        } else {
            self.append(i, RAISE, added)
        }
    }

    /// 'Uncalled bet (X) returned to P': only an effective call is rewritten (see docs/lectores.md).
    pub fn uncalled(&mut self, name: &str, amount: f64, allin_reclassify: bool) {
        let Some(i) = self.idx(name) else { return };
        let Some((st, ai)) = self.slots[i].last_action else { return };
        if st != self.street {
            return;
        }
        let (_seat, kind, amt) = self.streets[st][ai];
        let before = self.slots[i].contrib.unwrap_or(0.0) - amt;
        let mut a2 = amt - amount;
        if kind != CALL {
            if !allin_reclassify {
                return;
            }
            let ok = st == 0
                && kind == RAISE
                && self.bb_level != 0.0
                && self.slots[i].remaining <= EPS
                && before + a2 < self.bb_level - EPS;
            if !ok {
                return;
            }
            self.streets[st][ai].1 = CALL;
        }
        if st == 0 && !self.slots[i].blind_poster && self.bb_level != 0.0 {
            let y = self.bb_level - before;
            let mx = if y > a2 { y } else { a2 };
            a2 = if mx < amt { mx } else { amt };
        }
        a2 = round10(a2);
        let delta = amt - a2;
        let s = &mut self.slots[i];
        s.contrib = Some(s.contrib.unwrap_or(0.0) - delta);
        s.remaining += delta;
        if a2 <= EPS {
            // remove the first action equal to it (value equality)
            let a = self.streets[st][ai];
            let j = self.streets[st].iter().position(|x| x.0 == a.0 && x.1 == a.1 && x.2 == a.2).unwrap_or(ai);
            self.streets[st].remove(j);
            for s in &mut self.slots {
                if let Some((s2, k)) = s.last_action {
                    if s2 == st && k > j {
                        s.last_action = Some((s2, k - 1));
                    } else if s2 == st && k == j && j != ai {
                        // the removed element was another player's action (identical value)
                        s.last_action = None;
                    }
                }
            }
            self.slots[i].last_action = None;
        } else {
            self.streets[st][ai].2 = a2;
        }
    }

    // ------------------------------------------------------------ showdown
    pub fn hole_cards(&mut self, name: &str, cards: Vec<String>) {
        let Some(i) = self.idx(name) else { return };
        if cards.is_empty() || !cards.iter().all(|c| valid_card(c)) {
            return;
        }
        self.slots[i].p.hole_cards = Some(cards);
        self.slots[i].p.is_hero = true;
    }

    pub fn show(&mut self, name: &str, cards: &[String], allow_after_fold: bool) {
        let Some(i) = self.idx(name) else { return };
        if cards.is_empty() || !cards.iter().all(|c| valid_card(c)) {
            return;
        }
        if self.slots[i].folded && !allow_after_fold {
            return;
        }
        if self.slots[i].p.shown_cards.is_none() {
            self.slots[i].p.shown_cards = Some(cards.to_vec());
        }
    }

    pub fn collect(&mut self, name: &str, amount: f64, pot: Option<i64>) {
        let Some(i) = self.idx(name) else { return };
        match self.won.iter_mut().find(|e| e.0 == i) {
            Some(e) => e.1 += amount,
            None => self.won.push((i, 0.0 + amount)),
        }
        if let Some(pot) = pot {
            let d = match self.won_pots.iter().position(|e| e.0 == i) {
                Some(k) => &mut self.won_pots[k].1,
                None => {
                    self.won_pots.push((i, Vec::new()));
                    &mut self.won_pots.last_mut().unwrap().1
                }
            };
            match d.iter_mut().find(|e| e.0 == pot) {
                Some(e) => e.1 += amount,
                None => d.push((pot, 0.0 + amount)),
            }
        }
    }

    // --------------------------------------------------------------- build
    /// Seated players that were sitting out and never posted/acted are not dealt in.
    pub fn drop_undealt(&mut self) {
        for s in &mut self.slots {
            if !s.dropped && Self::so_dropped(s) {
                s.dropped = true;
            }
        }
    }

    /// A button on an empty seat moves to the nearest occupied seat before it.
    pub fn fix_button(&mut self) {
        let mut seats: Vec<i32> = self.live_slots().map(|(_, s)| s.p.seat).collect();
        seats.sort_unstable();
        if seats.is_empty() || seats.contains(&self.button_seat) {
            return;
        }
        let before = seats.iter().copied().filter(|&s| s < self.button_seat).last();
        self.button_seat = before.unwrap_or(*seats.last().unwrap());
    }

    pub fn build(self) -> R<Hand> {
        let HandBuilder {
            site, site_id, currency, game_number, game, limit, flipout, table_name,
            table_number, max_seats, ante, sb, bb, button_blind, level, tournament, start_time, end_time, local_time,
            button_seat, board, slots, streets, won, won_pots, hole_count, hi_lo, cash_drop,
            extra_boards, bomb_pot, ..
        } = self;
        let mut order: Vec<usize> = (0..slots.len()).filter(|&i| !slots[i].dropped).collect();
        if order.len() > MAX_JUGADORES {
            return perr(format!("more than {MAX_JUGADORES} players in the hand"));
        }
        order.sort_by_key(|&i| slots[i].p.seat); // stable
        let mut players: Vec<Player> = Vec::with_capacity(order.len());
        let mut slots = slots;
        for &i in &order {
            let so = slots[i].sitting_out;
            let mut p = std::mem::take(&mut slots[i].p);
            if let Some(h) = p.hole_cards.as_mut() {
                if !h.is_empty() {
                    sort_hole_cards(h, game);
                }
            }
            if so {
                p.sitting_out = true;
            }
            let w = won.iter().find(|e| e.0 == i).map(|e| e.1).unwrap_or(0.0);
            let wp = won_pots.iter().find(|e| e.0 == i);
            p.won = w;
            if let Some((_, details)) = wp.filter(|_| !p.sitting_out) {
                let mut pots = vec![0.0; 10];
                for &(pot, amount) in details {
                    if let Some(slot) = usize::try_from(pot).ok().and_then(|i| pots.get_mut(i)) {
                        *slot = amount;
                    }
                }
                if let Some(last) = pots.iter().rposition(|&amount| amount != 0.0) {
                    pots.truncate(last + 1);
                    p.won_pots = Some(pots);
                }
            }
            players.push(p);
        }
        for p in &players {
            if p.seat < 1 {
                return perr("seat number below 1");
            }
        }
        let sraw: Vec<StreetRaw> =
            streets.iter().enumerate().filter(|(_, a)| !a.is_empty()).map(|(i, a)| (i as i64, a.clone())).collect();
        let hole_count = if hole_count != 0 {
            hole_count
        } else {
            players
                .iter()
                .find_map(|p| p.hole_cards.as_ref().map(|c| c.len() as u8))
                .filter(|&n| n >= 2)
                .unwrap_or_else(|| default_hole_count(game))
        };
        let is_t = tournament.is_some();
        let cur = match &tournament {
            Some(t) => t.currency.clone(),
            None => currency,
        };
        let mut h = Hand {
            record_id: 0,
            gg_prefix: self.gg_prefix,
            game_number,
            site_id,
            site: site.to_string(),
            game: game.to_string(),
            hole_count,
            hi_lo,
            limit: limit.to_string(),
            is_tournament: is_t,
            table_name,
            table_number,
            max_seats,
            ante,
            sb,
            bb,
            button_blind,
            level,
            currency: cur,
            tournament,
            start_time,
            end_time,
            local_time,
            button_seat,
            players,
            board,
            extra_boards,
            actions: Vec::new(),
            pots: Vec::new(),
            total_pot: 0.0,
            rake: 0.0,
            uncalled: Default::default(),
            flipout,
            cash_drop,
            bomb_pot,
        };
        derive(&mut h, &sraw);
        if is_t {
            for p in &mut h.players {
                if p.stack - p.invested + p.won <= 1e-6 {
                    p.result.get_or_insert_with(TournamentResult::default).eliminated = true;
                }
            }
        }
        Ok(h)
    }
}
