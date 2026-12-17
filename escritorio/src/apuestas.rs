//! Compara solo las decisiones del dueño de la mano. Se lee la repetición
//! bajo demanda para incluir bibliotecas anteriores sin reimportarlas.
use crate::replay::Replay;

pub(crate) struct Wager<'a> {
    play: &'a str,
    street: &'a str,
    size: Option<(u32, bool)>,
}

impl<'a> Wager<'a> {
    pub(crate) fn parse(text: &'a str) -> Option<Self> {
        let mut fields = text.split(':');
        let play = fields.next()?;
        let street = fields.next()?;
        if !matches!(street, "any" | "preflop" | "flop" | "turn" | "river") {
            return None;
        }
        let size = match play {
            "allin" | "shove" | "callShove" | "overbet" => None,
            "bet" | "call" if street != "any" => {
                let raw = fields.next()?;
                let pct = play == "bet" && raw.ends_with('%');
                let digits = raw.strip_suffix(if pct { "%" } else { "bb" })?;
                if digits.starts_with('0')
                    || digits.len() > 5
                    || !digits.bytes().all(|b| b.is_ascii_digit())
                {
                    return None;
                }
                Some((digits.parse().ok()?, pct))
            }
            _ => return None,
        };
        fields
            .next()
            .is_none()
            .then_some(Self { play, street, size })
    }

    pub(crate) fn matches(&self, replay: &Replay, bb: Option<f64>) -> bool {
        let mut facing = None;
        for step in &replay.steps {
            if self.street != "any" && step.street != self.street {
                continue;
            }
            let allin = step.action.ends_with(" (all-in)");
            let action = step.action.trim_end_matches(" (all-in)");
            let aggressive = matches!(action, "Apuesta" | "Sube");
            if step.actor == replay.hero && step.amount > 0.0 {
                // En la repetición el bote ya incluye el importe del paso.
                let before = step.pot - step.amount;
                let hit = match self.play {
                    "allin" => allin && (aggressive || action == "Iguala"),
                    "shove" => allin && aggressive,
                    "callShove" => action == "Iguala" && facing == Some(step.street.as_str()),
                    "overbet" => action == "Apuesta" && before > 0.0 && step.amount > before + 1e-8,
                    "bet" | "call"
                        if action
                            == if self.play == "bet" {
                                "Apuesta"
                            } else {
                                "Iguala"
                            } =>
                    {
                        self.size.is_some_and(|(n, pct)| {
                            let unit = if pct {
                                before / 100.0
                            } else {
                                bb.unwrap_or_default()
                            };
                            unit > 0.0 && (step.amount - f64::from(n) * unit).abs() < 1e-8
                        })
                    }
                    _ => false,
                };
                if hit {
                    return true;
                }
            }
            if aggressive {
                facing = (allin && step.actor != replay.hero).then_some(step.street.as_str());
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::Step;
    fn step(actor: &str, action: &str, amount: f64, pot: f64) -> Step {
        Step {
            actor: actor.into(),
            street: "river".into(),
            action: action.into(),
            amount,
            pot,
            board: vec![],
        }
    }
    #[test]
    fn apuestas_propias_y_call_frente_a_un_shove() {
        let mut hand = Replay {
            id: "sintetica".into(),
            game: "NLHE".into(),
            hero: "H".into(),
            hero_cards: vec![],
            seats: vec![],
            steps: vec![
                step("H", "Apuesta", 6., 18.),
                step("V", "Sube (all-in)", 16., 34.),
                step("H", "Iguala", 10., 44.),
            ],
        };
        let hit = |h: &Replay, q: &str| Wager::parse(q).unwrap().matches(h, Some(2.));
        for q in [
            "bet:river:50%",
            "bet:river:3bb",
            "call:river:5bb",
            "callShove:any",
        ] {
            assert!(hit(&hand, q), "{q}");
        }
        for q in [
            "overbet:any",
            "shove:any",
            "allin:any",
            "callShove:turn",
            "bet:river:6bb",
        ] {
            assert!(!hit(&hand, q), "{q}");
        }
        hand.steps.insert(2, step("W", "Sube", 25., 59.));
        assert!(!hit(&hand, "callShove:any"));
        hand.steps = vec![step("H", "Apuesta (all-in)", 13., 25.)];
        for q in ["shove:river", "overbet:river", "allin:any"] {
            assert!(hit(&hand, q));
        }
        hand.steps = vec![step("H", "Iguala (all-in)", 6., 18.)];
        assert!(hit(&hand, "allin:any"));
        assert!(!hit(&hand, "shove:any"));
    }
}
