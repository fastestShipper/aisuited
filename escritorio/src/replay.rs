use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::lectores::builder::valid_card;
use crate::modelo::{
    Action, BET, CALL, CHECK, FOLD, Hand, POST_ANTE, POST_BB, POST_BUTTON_BLIND, POST_LIVE_ANTE,
    POST_SB, POST_STRADDLE, RAISE, RIVER,
};
use crate::util::{fsum, parse_isoformat, round10};

const EPS: f64 = 1e-6;
const STREETS: [&str; 4] = ["preflop", "flop", "turn", "river"];
const BOARD_LENGTHS: [usize; 4] = [0, 3, 4, 5];

// Pasos que no son una apuesta del jugador. Son la clave de traducción de la interfaz y
// `mesa` los reconoce por este texto.
const DEAL: &str = "Se reparten cartas comunitarias";
const CASH_DROP: &str = "La sala añade fichas al bote";
const REFUND: &str = "Recupera la apuesta no igualada";
const COLLECT: &str = "Cobra del bote";
const ANTE: &str = "Pone el ante";
const ALL_IN: &str = " (all-in)";

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replay {
    pub id: String,
    pub game: String,
    pub hero: String,
    pub hero_cards: Vec<String>,
    pub seats: Vec<Seat>,
    pub steps: Vec<Step>,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Seat {
    pub name: String,
    pub seat: i32,
    pub stack: f64,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Step {
    pub street: String,
    pub actor: String,
    pub action: String,
    pub amount: f64,
    pub board: Vec<String>,
    pub pot: f64,
}

pub(crate) struct FinishedHand {
    pub allin: crate::library::analisis::equidad::Assessment,
    /// Lo que la repetición no guarda: permite recalcular la mano sin el archivo original.
    pub extras: crate::reconstruir::Extras,
    pub study: crate::library::analisis::Facts,
    pub tournament: Option<crate::library::biblioteca::TournamentEntry>,
    pub replay: Replay,
    pub played_at: i64,
    pub result: f64,
    pub river_call_lost: bool,
}

impl FinishedHand {
    pub fn from_history(hand: Hand) -> Result<Self, &'static str> {
        let game = crate::sources::supported_game(&hand).ok_or("Esta modalidad aún no tiene soporte para esa sala y formato.")?;
        let played_at = hand.start_time.as_deref().and_then(parse_isoformat).ok_or("Falta una fecha de juego válida en el historial.")?;
        let mut heroes = hand.players.iter().filter(|player| player.is_hero);
        let hero = heroes.next().ok_or("Falta el jugador propio. Exporta el historial personal desde la sala.")?;
        let hero_cards = hero.hole_cards.as_ref().ok_or("Faltan las cartas del jugador. Exporta el historial personal desde la sala.")?;
        if heroes.next().is_some() || hero_cards.len() != usize::from(hand.hole_count) {
            return Err("El jugador propio o su número de cartas es ambiguo.");
        }

        let mut cards = HashSet::new();
        let valid_cards = hero_cards
            .iter()
            .chain(&hand.board)
            .all(|card| valid_card(card) && cards.insert(card));
        let valid_board = matches!(hand.board.len(), 0 | 3..=5)
            && hand.actions.iter().all(|action| {
                BOARD_LENGTHS.get(usize::from(action.street)).is_some_and(|&length| length <= hand.board.len())
            });
        let collected = fsum(hand.players.iter().map(|player| player.won));
        if !valid_cards || !valid_board || hand.game_number <= 0 || hand.site_id == 0
            || hand.players.len() < 2 || hand.actions.is_empty()
            || !collected.is_finite() || collected <= 0.0 || !hero.net.is_finite()
            || !hand.total_pot.is_finite() || collected > hand.total_pot + EPS
            || !hand.players.iter().all(|p| valid_amount(p.stack) && valid_amount(p.won))
            || !hand.actions.iter().all(|a| valid_amount(a.amount))
        {
            return Err("Faltan acciones, cartas válidas o un reparto verificable. Exporta la mano terminada.");
        }

        let result = round10(hero.net);
        let river_call_lost = result < 0.0
            && hero.won == 0.0
            && hand.actions.iter().any(|action| {
                action.street == RIVER && action.kind == CALL && action.seat == hero.seat && action.amount > 0.0
            });
        Ok(Self {
            extras: crate::reconstruir::Extras::from_hand(&hand),
            study: crate::library::analisis::Facts::from_hand(&hand, hero),
            tournament: crate::library::biblioteca::TournamentEntry::from_hand(&hand),
            replay: Replay {
                id: if hand.gg_prefix.is_empty() {
                    format!("h{:x}-{:x}", hand.site_id, hand.game_number)
                } else {
                    format!("h{:x}-{:x}-{}", hand.site_id, hand.game_number, hand.gg_prefix)
                },
                game: game.to_owned(),
                hero: hero.name.clone(),
                hero_cards: hero_cards.clone(),
                seats: hand.players.iter().map(|player| Seat {
                    name: player.name.clone(),
                    seat: player.seat,
                    stack: player.stack,
                }).collect(),
                steps: steps(&hand),
            },
            played_at,
            result,
            river_call_lost,
            allin: crate::library::analisis::equidad::Assessment::from_finished(hand),
        })
    }
}

fn valid_amount(amount: f64) -> bool {
    amount.is_finite() && amount >= 0.0
}

fn step(street: usize, actor: &str, action: &str, amount: f64, board: &[String], pot: f64) -> Step {
    Step {
        street: STREETS[street].to_owned(),
        actor: actor.to_owned(),
        action: action.to_owned(),
        amount: round10(amount),
        board: board.to_vec(),
        pot: round10(pot),
    }
}

fn action_label(action: &Action) -> String {
    let label = match action.kind {
        FOLD => "Se retira",
        CALL => "Iguala",
        RAISE => "Sube",
        CHECK => "Pasa",
        BET => "Apuesta",
        POST_ANTE => ANTE,
        POST_SB => "Pone la ciega pequeña",
        POST_BB => "Pone la ciega grande",
        POST_BUTTON_BLIND => "Pone la ciega del botón",
        POST_LIVE_ANTE => "Pone el ante vivo",
        POST_STRADDLE => "Pone el straddle",
        _ => "Pone fichas",
    };
    if action.all_in {
        format!("{label}{ALL_IN}")
    } else {
        label.to_owned()
    }
}

pub(crate) fn steps(hand: &Hand) -> Vec<Step> {
    let mut steps = Vec::with_capacity(hand.actions.len() + 4);
    let mut pot = hand.cash_drop;
    if pot > 0.0 {
        steps.push(step(0, "", CASH_DROP, pot, &[], pot));
    }
    let last_street = BOARD_LENGTHS.iter().rposition(|&length| length <= hand.board.len()).unwrap_or(0);
    let mut actions = hand.actions.iter().peekable();
    for (street, &board_length) in BOARD_LENGTHS.iter().enumerate().take(last_street + 1) {
        let board = &hand.board[..board_length];
        if street > 0 {
            steps.push(step(street, "", DEAL, 0.0, board, pot));
        }

        let mut contributions = HashMap::new();
        while actions.peek().is_some_and(|action| usize::from(action.street) == street) {
            let action = actions.next().unwrap();
            pot += action.amount;
            if action.kind != POST_ANTE {
                *contributions.entry(action.seat).or_insert(0.0) += action.amount;
            }
            steps.push(step(street, &action.name, &action_label(action), action.amount, board, pot));
        }

        // El motor ya descontó la apuesta que quedó sin igualar al cierre de la calle.
        let settled_pot = hand.pots.get(street).copied().unwrap_or(pot);
        if pot - settled_pot > EPS {
            let refunded = contributions.into_iter().max_by(|left, right| left.1.total_cmp(&right.1))
                .and_then(|(seat, _)| hand.player_by_seat(seat))
                .map_or("", |player| player.name.as_str());
            steps.push(step(street, refunded, REFUND, pot - settled_pot, board, settled_pot));
        }
        pot = settled_pot;
    }
    for player in hand.players.iter().filter(|player| player.won > 0.0) {
        pot = (pot - player.won).max(0.0);
        steps.push(step(last_street, &player.name, COLLECT, player.won, &hand.board, pot));
    }
    steps
}

/// La mesa después de un paso del replayer: el stack de cada asiento (en el orden de
/// `Replay::seats`) y lo que tiene puesto en la calle, delante de él. Las antes van directo al
/// bote; al repartir una calle nueva y al cobrar, lo puesto pasa al bote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mesa {
    pub stacks: Vec<f64>,
    pub bets: Vec<f64>,
}

/// La mesa en cada paso de la repetición (paralela a `steps`), con los mismos montos que guarda
/// la mano: no se recalcula nada, solo se acumulan los pasos.
pub fn mesa(replay: &Replay) -> Vec<Mesa> {
    let mut stacks: Vec<f64> = replay.seats.iter().map(|seat| seat.stack).collect();
    let mut bets = vec![0.0; stacks.len()];
    replay
        .steps
        .iter()
        .map(|step| {
            let who = replay.seats.iter().position(|seat| !step.actor.is_empty() && seat.name == step.actor);
            let action = step.action.strip_suffix(ALL_IN).unwrap_or(&step.action);
            match (action, who) {
                (DEAL, _) => bets.fill(0.0),
                (COLLECT, who) => {
                    bets.fill(0.0);
                    if let Some(i) = who {
                        stacks[i] += step.amount;
                    }
                }
                (REFUND, Some(i)) => {
                    stacks[i] += step.amount;
                    bets[i] = (bets[i] - step.amount).max(0.0);
                }
                (ANTE, Some(i)) => stacks[i] -= step.amount,
                (CASH_DROP | REFUND | ANTE, _) | (_, None) => {}
                (_, Some(i)) => {
                    stacks[i] -= step.amount;
                    bets[i] += step.amount;
                }
            }
            Mesa {
                stacks: stacks.iter().map(|&stack| round10(stack.max(0.0))).collect(),
                bets: bets.iter().map(|&bet| round10(bet.max(0.0))).collect(),
            }
        })
        .collect()
}
