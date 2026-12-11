//! Ajuste personal de manos importadas y finalizadas. Tasas y valores en unidades del historial.
//! Enumeración y muestreo adaptados del motor aiSuited (escritorio/LICENSE-MOTOR).
use super::cartas::{self, Card};
use crate::library::LibraryResult;
use crate::modelo::{CHECK, FOLD, Hand, Player};
use rusqlite::{Connection, params};

const EPS: f64 = 1e-6;
const LIMITE_EXACTO: u64 = 20_000;
const ITERACIONES: u32 = 10_000;
const SEMILLA: u64 = 0x6169_5375_6974_6564;

pub(crate) fn init(db: &Connection) -> LibraryResult<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS hero_allin_ev (
        hand_id TEXT PRIMARY KEY REFERENCES hands(id) ON DELETE CASCADE,
        status INTEGER NOT NULL CHECK(status BETWEEN 0 AND 3), net REAL, equity REAL,
        CHECK((status IN (1,2) AND net IS NOT NULL AND equity BETWEEN 0 AND 1 AND equity IS NOT NULL)
           OR (status IN (0,3) AND net IS NULL AND equity IS NULL))
    ) WITHOUT ROWID;")?;
    Ok(())
}

pub(crate) struct Assessment(Option<Hand>);

impl Assessment {
    pub(crate) fn from_finished(hand: Hand) -> Self {
        let relevant = hand
            .actions
            .iter()
            .any(|a| a.all_in && a.amount > 0.0 && a.street < 3);
        Self(relevant.then_some(hand))
    }

    /// Estado, neto y equidad que se guardarían (sin calcular nada si no hubo all-in).
    #[cfg(test)]
    pub(crate) fn resultado(&self) -> (u8, Option<f64>, Option<f64>) {
        self.0.as_ref().map_or(ORDINARY, settle)
    }

    pub(crate) fn store(&self, db: &Connection, id: &str) -> LibraryResult<()> {
        let added = db
            .prepare_cached("INSERT OR IGNORE INTO hero_allin_ev(hand_id,status) VALUES (?,0)")?
            .execute([id])?;
        if added == 0 {
            return Ok(());
        }
        if let Some(hand) = &self.0 {
            let (status, net, equity) = settle(hand);
            if status != 0 {
                db.prepare_cached(
                    "UPDATE hero_allin_ev SET status=?,net=?,equity=? WHERE hand_id=?",
                )?
                .execute(params![status, net, equity, id])?;
            }
        }
        Ok(())
    }
}

type ResultRow = (u8, Option<f64>, Option<f64>);
const ORDINARY: ResultRow = (0, None, None);
const UNKNOWN: ResultRow = (3, None, None);

fn settle(h: &Hand) -> ResultRow {
    let Some(hero) = h.players.iter().position(|p| p.is_hero) else {
        return UNKNOWN;
    };
    let fold_street = |p: &Player| {
        h.actions
            .iter()
            .find(|a| a.seat == p.seat && a.kind == FOLD)
            .map(|a| a.street)
    };
    // Un shove devuelto no deja fichas comprometidas por encima del stack efectivo.
    let Some(street) = h
        .actions
        .iter()
        .filter(|a| a.street < 3 && a.all_in && a.amount > 0.0)
        .find(|a| {
            h.players
                .iter()
                .any(|p| p.seat == a.seat && (p.invested - p.stack).abs() <= EPS)
        })
        .map(|a| a.street)
    else {
        return ORDINARY;
    };
    let live: Vec<_> = h
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| p.invested > 0.0 && fold_street(p).is_none_or(|s| s > street))
        .map(|(i, _)| i)
        .collect();
    if live.len() < 2 || !live.contains(&hero) {
        return ORDINARY;
    }
    // Una apuesta o un abandono posterior cambia los botes en otra calle.
    if h.actions
        .iter()
        .any(|a| a.street > street && a.kind != CHECK)
        || live
            .iter()
            .filter(|&&i| h.players[i].stack - h.players[i].invested > EPS)
            .count()
            > 1
        || h.board.len() != 5
        || !h.extra_boards.is_empty()
        || h.flipout
        || h.bomb_pot
        || h.hi_lo
        || h.cash_drop != 0.0
        || h.players.iter().any(|p| p.cashout != 0.0)
        || (!h.is_tournament && h.currency.trim().is_empty())
    {
        return UNKNOWN;
    }
    let omaha = match (h.game.as_str(), h.limit.as_str(), h.hole_count) {
        ("Holdem", "NL", 2) => false,
        ("Omaha", "PL", 4) => true,
        _ => return UNKNOWN,
    };
    let invested: f64 = h.players.iter().map(|p| p.invested).sum();
    let paid: f64 = h.players.iter().map(|p| p.won).sum();
    if h.players
        .iter()
        .any(|p| !p.invested.is_finite() || p.invested < 0.0 || p.invested > p.stack + EPS)
        || !h.rake.is_finite()
        || h.rake < 0.0
        || paid <= 0.0
        || (invested - h.total_pot).abs() > EPS
        || (invested - paid - h.rake).abs() > EPS
    {
        return UNKNOWN;
    }
    let Some(board) = cartas::parse_cards(&h.board) else {
        return UNKNOWN;
    };
    let mut known = board.clone();
    let mut holes = Vec::new();
    for &i in &live {
        let p = &h.players[i];
        let source = if i == hero {
            p.hole_cards.as_ref()
        } else {
            p.shown_cards.as_ref()
        };
        let Some(cards) = source.and_then(|s| cartas::parse_cards(s)) else {
            return UNKNOWN;
        };
        if cards.len() != usize::from(h.hole_count) {
            return UNKNOWN;
        }
        known.extend_from_slice(&cards);
        holes.push(cards);
    }
    let mut seen = 0u64;
    for card in known {
        let bit = 1u64 << cartas::index(card);
        if seen & bit != 0 {
            return UNKNOWN;
        }
        seen |= bit;
    }
    let mut levels: Vec<_> = h
        .players
        .iter()
        .map(|p| p.invested)
        .filter(|&x| x > 0.0)
        .collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() <= EPS);
    // Aportes ya descontada la devolución. Agrupar niveles de jugadores retirados en el mismo bote.
    let mut pots: Vec<(Vec<usize>, f64)> = Vec::new();
    let mut lower = 0.0;
    for level in levels {
        let contributors = h
            .players
            .iter()
            .filter(|p| p.invested + EPS >= level)
            .count();
        let amount = (level - lower) * contributors as f64;
        let eligible: Vec<_> = live
            .iter()
            .enumerate()
            .filter(|(_, i)| h.players[**i].invested + EPS >= level)
            .map(|(j, _)| j)
            .collect();
        if eligible.is_empty() || contributors < 2 {
            return UNKNOWN;
        }
        if let Some((_, pot)) = pots.last_mut().filter(|(seats, _)| seats == &eligible) {
            *pot += amount;
        } else {
            pots.push((eligible, amount));
        }
        lower = level;
    }
    // Las salas normalmente sólo indican la comisión total, sin asignarla a cada bote lateral.
    if pots.len() > 1 && h.rake > EPS {
        return UNKNOWN;
    }
    if pots.len() == 1 {
        pots[0].1 = paid;
    }
    let hero_live = live.iter().position(|&i| i == hero).unwrap();
    let seed = SEMILLA ^ (h.game_number as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut exact = true;
    let mut gross = 0.0;
    let mut eligible_total = 0.0;
    for (eligible, amount) in pots {
        let Some(k) = eligible.iter().position(|&j| j == hero_live) else {
            continue;
        };
        let share = if eligible.len() == 1 {
            1.0
        } else {
            let players: Vec<_> = eligible.iter().map(|&j| holes[j].clone()).collect();
            let dead: Vec<_> = holes
                .iter()
                .enumerate()
                .filter(|(j, _)| !eligible.contains(j))
                .flat_map(|(_, cards)| cards.iter().copied())
                .collect();
            let (shares, exact_pot) = equidad(
                &players,
                &board[..[0, 3, 4][usize::from(street)]],
                &dead,
                omaha,
                seed,
            );
            exact &= exact_pot;
            shares[k]
        };
        gross += amount * share;
        eligible_total += amount;
    }
    if eligible_total <= 0.0 {
        return UNKNOWN;
    }
    (
        if exact { 1 } else { 2 },
        Some(gross - h.players[hero].invested),
        Some((gross / eligible_total).clamp(0.0, 1.0)),
    )
}

struct Rng(u64);

impl Rng {
    #[inline]
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// entero uniforme en 0..n
    #[inline]
    fn below(&mut self, n: usize) -> usize {
        (((self.next() >> 32) * n as u64) >> 32) as usize
    }
}

fn combinaciones(n: usize, k: usize) -> u64 {
    if k > n {
        return 0;
    }
    let mut r = 1u64;
    for i in 0..k {
        r = r * (n - i) as u64 / (i + 1) as u64;
    }
    r
}

/// Equidad de cada mano (suma 1; los empates se reparten) con la mesa dada y las cartas
/// muertas fuera del mazo. Devuelve también si fue exacta.
fn equidad(
    manos: &[Vec<Card>],
    mesa: &[Card],
    muertas: &[Card],
    omaha: bool,
    semilla: u64,
) -> (Vec<f64>, bool) {
    let np = manos.len();
    let mut usadas = 0u64;
    for c in manos.iter().flatten().chain(mesa).chain(muertas) {
        usadas |= 1u64 << cartas::index(*c);
    }
    let mut mazo: Vec<Card> = (0u8..52)
        .filter(|&i| usadas & (1u64 << i) == 0)
        .map(cartas::from_index)
        .collect();
    let faltan = 5usize.saturating_sub(mesa.len());
    let mut ganado = vec![0.0f64; np];
    let mut board = [(0u8, 0u8); 5];
    board[..mesa.len()].copy_from_slice(mesa);
    let mut vals = vec![0u32; np];
    let repartir = |board: &[Card; 5], ganado: &mut [f64], vals: &mut [u32]| {
        let mut best = 0u32;
        for (k, h) in manos.iter().enumerate() {
            let v = if omaha {
                cartas::valor_omaha(h, board)
            } else {
                cartas::valor(&[h[0], h[1], board[0], board[1], board[2], board[3], board[4]])
            };
            vals[k] = v;
            best = best.max(v);
        }
        let ganadores = vals.iter().filter(|&&v| v == best).count() as f64;
        for k in 0..np {
            if vals[k] == best {
                ganado[k] += 1.0 / ganadores;
            }
        }
    };
    let total = combinaciones(mazo.len(), faltan);
    let exacta = total <= LIMITE_EXACTO;
    let rondas: f64;
    if faltan == 0 {
        repartir(&board, &mut ganado, &mut vals);
        rondas = 1.0;
    } else if exacta {
        let m = mazo.len();
        let mut ix: Vec<usize> = (0..faltan).collect();
        let mut count = 0u64;
        loop {
            for (j, &x) in ix.iter().enumerate() {
                board[mesa.len() + j] = mazo[x];
            }
            repartir(&board, &mut ganado, &mut vals);
            count += 1;
            // siguiente combinación
            let mut avanzo = false;
            let mut j = faltan;
            while j > 0 {
                j -= 1;
                if ix[j] < m - faltan + j {
                    ix[j] += 1;
                    for t in j + 1..faltan {
                        ix[t] = ix[t - 1] + 1;
                    }
                    avanzo = true;
                    break;
                }
            }
            if !avanzo {
                break;
            }
        }
        rondas = count as f64;
    } else {
        let iters = if omaha { ITERACIONES / 3 } else { ITERACIONES };
        let mut rng = Rng(semilla);
        let m = mazo.len();
        for _ in 0..iters {
            for j in 0..faltan {
                let r = j + rng.below(m - j);
                mazo.swap(j, r);
                board[mesa.len() + j] = mazo[j];
            }
            repartir(&board, &mut ganado, &mut vals);
        }
        rondas = iters as f64;
    }
    (
        ganado.iter().map(|g| g / rondas).collect(),
        exacta || faltan == 0,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::modelo::{Action, BET, CALL};

    fn cards(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    fn participant(seat: i32, invested: f64, hand: &str) -> Player {
        let hero = seat == 1;
        Player {
            seat,
            stack: invested,
            invested,
            is_hero: hero,
            hole_cards: hero.then(|| cards(hand)),
            shown_cards: (!hero).then(|| cards(hand)),
            ..Default::default()
        }
    }

    fn turn() -> Hand {
        let mut players = vec![participant(1, 10., "Ah As"), participant(2, 10., "Kh Ks")];
        players[1].won = 20.;
        Hand {
            game: "Holdem".into(),
            limit: "NL".into(),
            hole_count: 2,
            game_number: 7,
            currency: "USD".into(),
            board: cards("2c 7d 9h 3s Kc"),
            total_pot: 20.,
            players,
            actions: vec![
                Action {
                    street: 2,
                    seat: 1,
                    kind: BET,
                    amount: 10.,
                    all_in: true,
                    ..Default::default()
                },
                Action {
                    street: 2,
                    seat: 2,
                    kind: CALL,
                    amount: 10.,
                    all_in: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    fn near(actual: Option<f64>, expected: f64) {
        assert!((actual.unwrap() - expected).abs() < 1e-8);
    }

    #[test]
    fn turn_and_rake_ignore_the_actual_river() {
        let mut h = turn();
        h.rake = 1.;
        h.players[1].won = 19.;
        let (status, net, equity) = settle(&h);
        assert_eq!(status, 1);
        near(equity, 42. / 44.);
        near(net, 19. * 42. / 44. - 10.);
    }

    #[test]
    fn side_pot_uses_eligible_players_and_removes_known_dead_cards() {
        let mut h = turn();
        h.players[0].stack = 20.;
        h.players[0].invested = 20.;
        h.players[1].stack = 20.;
        h.players[1].invested = 20.;
        h.players[1].won = 50.;
        for a in &mut h.actions {
            a.amount = 20.;
        }
        h.players.push(participant(3, 10., "Qh Qs"));
        h.actions.push(Action {
            street: 2,
            seat: 3,
            kind: CALL,
            amount: 10.,
            all_in: true,
            ..Default::default()
        });
        h.total_pot = 50.;
        let (status, net, equity) = settle(&h);
        let gross = (30. * 38. + 20. * 40.) / 42.;
        assert_eq!(status, 1);
        near(net, gross - 20.);
        near(equity, gross / 50.);
        h.rake = 1.;
        h.players[1].won = 49.;
        assert_eq!(settle(&h), UNKNOWN);
    }

    #[test]
    fn omaha_royal_and_split_pot() {
        let mut h = turn();
        h.game = "Omaha".into();
        h.limit = "PL".into();
        h.hole_count = 4;
        h.players[0].hole_cards = Some(cards("Ah Kh 7d 6c"));
        h.players[1].shown_cards = Some(cards("As Kd 3h 4h"));
        h.board = cards("Qh Jh Th 2c 9s");
        h.players[0].won = 20.;
        h.players[1].won = 0.;
        assert_eq!(settle(&h), (1, Some(10.), Some(1.)));
        let mut tie = turn();
        tie.board = cards("2h 7d 9c Js 3s");
        tie.players[0].won = 10.;
        tie.players[1].won = 10.;
        tie.players[0].hole_cards = Some(cards("Ah Ks"));
        tie.players[1].shown_cards = Some(cards("As Kh"));
        assert_eq!(settle(&tie), (1, Some(0.), Some(0.5)));
    }

    #[test]
    fn preflop_sampling_is_repeatable_and_marked_estimated() {
        let mut h = turn();
        for a in &mut h.actions {
            a.street = 0;
        }
        let result = settle(&h);
        assert_eq!(result.0, 2);
        assert!((0.8..0.84).contains(&result.2.unwrap()));
        assert_eq!(result, settle(&h));
    }

    #[test]
    fn missing_details_return_null_and_river_has_no_adjustment() {
        let mut h = turn();
        h.players[1].shown_cards = None;
        assert_eq!(settle(&h), UNKNOWN);
        h.players[1].shown_cards = Some(cards("Ah Qs"));
        assert_eq!(settle(&h), UNKNOWN);
        h.players[1].shown_cards = Some(cards("Kc Qs"));
        assert_eq!(settle(&h), UNKNOWN);
        let mut h = turn();
        h.extra_boards.push(h.board.clone());
        assert_eq!(settle(&h), UNKNOWN);
        let mut h = turn();
        h.hi_lo = true;
        assert_eq!(settle(&h), UNKNOWN);
        h.hi_lo = false;
        for a in &mut h.actions {
            a.street = 3;
        }
        assert!(Assessment::from_finished(h).0.is_none());
    }

    #[test]
    fn import_backfills_finished_hand_without_changing_actual_result() {
        use crate::library::Library;
        let dir = tempfile::tempdir().unwrap();
        let mut library = Library::open_profile(&dir.path().join("profile")).unwrap();
        let path = dir.path().join("session.txt");
        let sample = include_str!("../../../qa/fixtures/sesion-sintetica.txt")
            .split("\n\n")
            .next()
            .unwrap();
        let text = sample.replace("$100 in chips","$3 in chips").replace(
            "Sample: checks\nHero: checks\n*** RIVER *** [2c 3d 5s Th] [Kc]\nSample: bets $2\nHero: calls $2",
            "Sample: bets $2 and is all-in\nHero: calls $2 and is all-in\n*** RIVER *** [2c 3d 5s Th] [Kc]");
        std::fs::write(&path, text).unwrap();
        let paths = [path];
        assert_eq!(library.import_paths(&paths).unwrap().added, 1);
        let read = |library: &Library| {
            library.connection.query_row(
            "SELECT h.result,e.status,e.net,e.equity FROM hands h JOIN hero_allin_ev e ON e.hand_id=h.id",
            [],|r| Ok((r.get::<_,f64>(0)?,r.get::<_,u8>(1)?,r.get::<_,Option<f64>>(2)?,r.get::<_,Option<f64>>(3)?))).unwrap()
        };
        let row = read(&library);
        assert_eq!((row.0, row.1), (-3., 1));
        near(row.2, 6. * 42. / 44. - 3.);
        near(row.3, 42. / 44.);
        library
            .connection
            .execute("DELETE FROM hero_allin_ev", [])
            .unwrap();
        assert_eq!(library.import_paths(&paths).unwrap().duplicates, 1);
        assert_eq!(row, read(&library));
    }

    #[test]
    fn storage_distinguishes_unknown_legacy_and_duplicate() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE hands (id TEXT PRIMARY KEY); INSERT INTO hands VALUES ('a'),('b')",
        )
        .unwrap();
        init(&db).unwrap();
        let mut missing = turn();
        missing.players[1].shown_cards = None;
        Assessment::from_finished(missing).store(&db, "a").unwrap();
        Assessment::from_finished(turn()).store(&db, "a").unwrap();
        let row: ResultRow = db
            .query_row(
                "SELECT status,net,equity FROM hero_allin_ev WHERE hand_id='a'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, UNKNOWN);
        let missing: i64 = db
            .query_row(
                "SELECT count(*) FROM hero_allin_ev WHERE hand_id='b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(missing, 0);
    }
}
