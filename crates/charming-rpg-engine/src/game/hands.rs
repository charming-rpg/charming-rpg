//! Dice thrown by hand: a player answering an ask with their own dice, or
//! whose seat rolls its own dice, so each throw of its rolls stops the tick
//! for the faces they rolled (see Real dice and Own dice in docs/engine/randomness.md). The faces are kept as the stopped tick's
//! answers, so running it again reads them, and draws nothing from the
//! generator for them.

use std::collections::BTreeSet;

use super::tick::{Halt, TickRun};
use crate::eval::EvalError;
use crate::rng;
use crate::throw::{Thrower, Throwing};
use crate::timeline::{Answerer, Segment};
use crate::world::{
    ACCEPT_THROW, Answer, EntityId, Prompt, PromptKey, THROW, WantedDie, check_faces, dice_text,
};

/// Where a roll's dice come from: the world's generator, or the hands of
/// whoever is answering an ask with their own dice, or plays a seat which
/// rolls its own.
pub(super) struct Hands<'a> {
    rng: &'a mut u64,
    hand: Option<Hand<'a>>,
}

/// A roll thrown by hand.
struct Hand<'a> {
    /// Whose roll it is.
    actor: EntityId,
    /// The roll's name, which the Prompt's key says.
    roll: String,
    /// What the question calls the roll, its label if it has one.
    label: Option<String>,
    answers: &'a [Answer],
    prompts: &'a mut usize,
    /// Who had a throw rolled by the generator instead, in this tick, so the
    /// rest of their throws in it are too.
    generator: &'a mut BTreeSet<EntityId>,
    /// Whether the GM accepts each throw a player enters.
    accept: bool,
}

impl Hand<'_> {
    /// What the question calls the roll: its label, or else its name.
    fn said(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.roll)
    }

    fn throwing(&self) -> bool {
        !self.generator.contains(&self.actor)
    }
}

impl<'g> TickRun<'g> {
    /// Where the dice of `roller`'s roll `roll` come from: their hands, if
    /// they are answering an ask with their own dice, or a seat which rolls
    /// its own plays them, or else the generator. A roll of what the GM runs
    /// secretly has no roller here, as nobody is asked.
    pub(super) fn hands(&mut self, roller: Option<EntityId>, roll: &str) -> Hands<'_> {
        let own = |actor: EntityId| {
            self.own_dice == Some(actor)
                || self
                    .world
                    .seat_playing(actor)
                    .is_some_and(|seat| self.world.own_dice.contains(&seat))
        };
        let accept = self.world.accept_dice;
        let hand = match roller {
            Some(actor) if own(actor) => Some(Hand {
                actor,
                roll: roll.to_string(),
                label: self
                    .roll_label
                    .as_ref()
                    .filter(|(name, _)| name == roll)
                    .map(|(_, label)| label.clone()),
                answers: &self.replay.answers,
                prompts: &mut self.replay.prompts,
                generator: &mut self.by_generator,
                accept,
            }),
            _ => None,
        };
        Hands {
            rng: &mut self.world.rng,
            hand,
        }
    }
}

impl Thrower for Hands<'_> {
    type Error = Halt;

    fn by_hand(&self) -> bool {
        self.hand.as_ref().is_some_and(Hand::throwing)
    }

    fn throw(
        &mut self,
        dice: &[WantedDie],
        why: Throwing,
    ) -> Result<(Vec<u32>, Option<Answerer>), Halt> {
        let rng = &mut *self.rng;
        let generated = |rng: &mut u64| dice.iter().map(|d| rng::roll_die(rng, d.sides)).collect();
        let Some(hand) = self.hand.as_mut().filter(|h| h.throwing()) else {
            return Ok((generated(rng), None));
        };
        let what = dice_text(dice);
        let because = match why {
            Throwing::Roll => "",
            Throwing::Explosion => ", as a die exploded",
            Throwing::Again => ", again",
        };
        let roll = format!("{}: {what}{because}", hand.roll);
        // Thrown, and if the GM accepts throws, accepted, or thrown again.
        let mut asked_again = false;
        loop {
            let key = hand.key(THROW, &roll);
            let answer = match hand.answered(&key)? {
                Some(a) => a,
                None => {
                    let again = if asked_again { ", as the GM asked" } else { "" };
                    let question = vec![Segment::Text(format!(
                        "Roll {what} for {}{because}{again}",
                        hand.said()
                    ))];
                    return Err(Halt::Prompt(Box::new(Prompt {
                        key,
                        question,
                        inputs: Vec::new(),
                        dice: dice.to_vec(),
                        gm: false,
                        required: false,
                        errors: Vec::new(),
                    })));
                }
            };
            if answer.generator {
                hand.generator.insert(hand.actor);
                return Ok((generated(rng), None));
            }
            check_faces(dice, &answer.faces).map_err(|reason| {
                Halt::Error(EvalError {
                    message: format!("the tick was run again with its answers, but the faces entered no longer fit: {reason}"),
                    span: None,
                })
            })?;
            let (faces, by) = (answer.faces.clone(), answer.by);
            if !hand.accept || by == Answerer::Gm {
                return Ok((faces, Some(by)));
            }
            let key = hand.key(ACCEPT_THROW, &roll);
            match hand.answered(&key)? {
                Some(a) if a.yes => return Ok((faces, Some(by))),
                Some(_) => asked_again = true,
                None => {
                    let shown: Vec<String> = faces.iter().map(u32::to_string).collect();
                    let question = vec![
                        Segment::Text("Accept ".into()),
                        Segment::Entity(hand.actor),
                        Segment::Text(format!(
                            "'s {what} for {}{because}: {}?",
                            hand.said(),
                            shown.join(", ")
                        )),
                    ];
                    return Err(Halt::Prompt(Box::new(Prompt {
                        key,
                        question,
                        inputs: Vec::new(),
                        dice: Vec::new(),
                        gm: true,
                        required: false,
                        errors: Vec::new(),
                    })));
                }
            }
        }
    }
}

impl Hand<'_> {
    /// The key of the tick's next Prompt, for this roll.
    fn key(&mut self, reaction: &str, roll: &str) -> PromptKey {
        let key = PromptKey {
            index: *self.prompts,
            reaction: reaction.into(),
            actor: self.actor,
            roll: roll.to_string(),
        };
        *self.prompts += 1;
        key
    }

    /// The answer an earlier run of the tick gave the Prompt `key`, if it
    /// got that far; a run which reaches a different question is abandoned.
    fn answered(&self, key: &PromptKey) -> Result<Option<&Answer>, Halt> {
        match self.answers.get(key.index) {
            Some(a) if a.key == *key => Ok(Some(a)),
            Some(a) => Err(Halt::Error(EvalError {
                message: format!(
                    "the tick was run again with its answers, but reached a different question ({} on {}) from the one answered ({} on {}), so it was abandoned",
                    key.reaction, key.roll, a.key.reaction, a.key.roll
                ),
                span: None,
            })),
            None => Ok(None),
        }
    }
}
