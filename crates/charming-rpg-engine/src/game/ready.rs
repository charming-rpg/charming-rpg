//! Readied actions: a character holds an action on their turn, and takes it
//! when a `ready` block's trigger happens (see Readied actions in docs/engine/turns.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::model::{ActionDef, ReadyDef, SOURCE};
use serde::{Deserialize, Serialize};

use super::actions::{CHOOSE, Chosen};
use super::inputs::{judge_choice, listed_with, raw_options};
use super::preview::with_inputs;
use super::tick::{Halt, TickRun};
use super::turns::Counted;
use super::{Game, GameError, Outcome, error_text};
use crate::eval::{Eval, EvalError, Scope};
use crate::storage::Storage;
use crate::timeline::{Answerer, EntryKind, Segment, TurnEntry};
use crate::world::{
    EntityId, Held, Input, Inputs, Prompt, PromptKey, TurnCommand, Value, input_values,
};

/// A `ready` block a character can hold an action for, as offered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadyOffer {
    pub ready: String,
    pub label: String,
}

/// A held action, in words, for whoever is told of the turns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeldView {
    pub who: EntityId,
    pub action: String,
    pub inputs: Inputs,
    /// The action's label, with its inputs, e.g. "Strike Ghoul".
    pub label: String,
    pub ready: String,
    /// What it waits for, e.g. "When one of the watch is hurt".
    pub waits_for: String,
}

impl<'g> TickRun<'g> {
    /// After the rules on an event have run, each held action waiting for it
    /// whose `when` is true is offered to its holder, in the order they
    /// were held.
    pub(super) fn offer_held(
        &mut self,
        event: &str,
        target: Option<EntityId>,
        args: &BTreeMap<String, Value>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(turns) = &*self.world.time.turns else {
            return Ok(());
        };
        let waiting: Vec<Held> = turns
            .held
            .iter()
            .filter(|h| game.ready(&h.ready).is_some_and(|r| r.on == event))
            .cloned()
            .collect();
        for held in waiting {
            // An earlier one may have ended it.
            let still = self
                .world
                .time
                .turns
                .as_ref()
                .is_some_and(|t| t.held.contains(&held));
            let (Some(ready), Some(action)) = (game.ready(&held.ready), game.action(&held.action))
            else {
                continue;
            };
            if !still {
                continue;
            }
            let trigger = self.trigger_of(event, target, args, cause);
            let scope = Scope::of_self(Some(held.who)).with("trigger", trigger);
            if let Some(when) = &ready.when
                && !Eval::new(game, &self.world).condition(when, &scope)?
            {
                continue;
            }
            // An action which cannot be taken now, or costs which cannot be
            // paid, wait on, and nobody is asked.
            if !self.can_take_held(action, &held)? {
                continue;
            }
            let Some(costs) = self.costs_left(&ready.costs, held.who, &scope)? else {
                continue;
            };
            let key = PromptKey {
                index: self.replay.prompts,
                reaction: format!("ready {}", ready.name),
                actor: held.who,
                roll: format!("{event} ({})", held.action),
            };
            self.replay.prompts += 1;
            let (yes, by) = match self.replay.answers.get(key.index) {
                Some(a) if a.key == key => (a.yes, a.by),
                Some(a) => {
                    return Err(Halt::Error(EvalError {
                        message: format!(
                            "the tick was run again with its answers, but reached a different question ({} on {}) from the one answered ({} on {}), so it was abandoned",
                            key.reaction, key.roll, a.key.reaction, a.key.roll
                        ),
                        span: ready.span,
                    }));
                }
                None => {
                    let (question, errors) = self.held_question(action, ready, &held, &scope);
                    return Err(Halt::Prompt(Box::new(Prompt {
                        key,
                        question,
                        inputs: Vec::new(),
                        dice: Vec::new(),
                        gm: false,
                        required: false,
                        errors,
                    })));
                }
            };
            let name = key.reaction;
            let actor = Actor::Recorded(name.clone());
            let answered = self.push(
                &actor,
                Some(cause),
                Some(held.who),
                EntryKind::Reaction {
                    reaction: name,
                    yes,
                    by,
                    inputs: crate::world::Inputs::new(),
                },
            );
            if !yes {
                continue;
            }
            self.pay(costs, held.who, &actor, answered, ready.span)?;
            self.take_held(&held, answered)?;
        }
        Ok(())
    }

    /// "Strike Ghoul now? (When one of the watch is hurt)", with what went
    /// wrong in it.
    fn held_question(
        &self,
        action: &ActionDef,
        ready: &ReadyDef,
        held: &Held,
        scope: &Scope,
    ) -> (crate::timeline::Message, Vec<String>) {
        let eval = Eval::new(self.game, &self.world);
        let with = with_inputs(Scope::of_self(Some(held.who)), &input_values(&held.inputs));
        let mut question = eval.message(&action.label, &with);
        question.push(Segment::Text(" now? (".into()));
        question.extend(eval.message(&ready.label, scope));
        question.push(Segment::Text(")".into()));
        let errors = eval.take_message_errors();
        let errors = errors.iter().map(|e| error_text(self.game, e)).collect();
        (question, errors)
    }

    /// Whether a held action could be taken now, as it was held: its actor,
    /// its `when`, its input still one of its options, and its requirements.
    fn can_take_held(&self, action: &ActionDef, held: &Held) -> Result<bool, Halt> {
        let eval = Eval::new(self.game, &self.world);
        if !eval.can_take(held.who, action) || (!action.unable && eval.cannot_act(held.who)?) {
            return Ok(false);
        }
        let base = Scope::of_self(Some(held.who));
        if let Some(when) = &action.when
            && !eval.condition(when, &base)?
        {
            return Ok(false);
        }
        // Each input must still be among its options, in order (see
        // Several inputs in docs/dsl/actions.md). An input chosen on the map is never held.
        let mut values = BTreeMap::new();
        if let Some(source) = held.inputs.get(SOURCE).and_then(Input::value) {
            values.insert(SOURCE.to_string(), source);
        }
        for input in &action.inputs {
            let scope = with_inputs(base.clone(), &values);
            let Some(given) = held.inputs.get(&input.name) else {
                return Ok(false);
            };
            let options = raw_options(&eval, input, &scope)?;
            match judge_choice(&eval, input, &scope, &options, given)? {
                Ok(v) => {
                    values.insert(input.name.clone(), v);
                }
                Err(_) => return Ok(false),
            }
        }
        let scope = with_inputs(base, &values);
        for r in &action.requires {
            if !eval.condition(&r.condition, &scope)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The held action is taken, as its holder, and the hold is over. It
    /// uses up nobody's turn.
    pub(super) fn take_held(&mut self, held: &Held, cause: u64) -> Result<(), Halt> {
        if let Some(turns) = &mut *self.world.time.turns {
            turns.held.retain(|h| h.who != held.who);
        }
        let fired = self.push_turn(
            cause,
            TurnEntry::Fired {
                who: held.who,
                action: held.action.clone(),
            },
        );
        let actor = self
            .world
            .entity(held.who)
            .and_then(|e| e.key.clone())
            .map_or(Actor::User, Actor::Character);
        let entry = self.push(
            &actor,
            Some(fired),
            Some(held.who),
            EntryKind::Action {
                action: held.action.clone(),
                inputs: held.inputs.clone(),
            },
        );
        self.run_action(
            &held.action,
            &input_values(&held.inputs),
            Some(held.who),
            entry,
        )
    }

    /// Holds an action for whoever's turn it is, in place of any they held,
    /// as one of the turn's actions.
    pub(super) fn hold_action(&mut self, held: Held, cause: u64) -> Result<(), Halt> {
        let Some(turns) = &mut *self.world.time.turns else {
            return Ok(());
        };
        turns.held.retain(|h| h.who != held.who);
        turns.held.push(held.clone());
        self.push_turn(
            cause,
            TurnEntry::Readied {
                who: held.who,
                action: held.action,
                ready: held.ready,
            },
        );
        self.count_action(Some(held.who), Counted::ONE, cause)
    }

    /// The holds of `who` end unused, e.g. as their turn comes round. With
    /// None, every hold ends, as the Encounter does.
    pub(super) fn end_holds(&mut self, who: Option<EntityId>, cause: u64) {
        let Some(turns) = &mut *self.world.time.turns else {
            return;
        };
        let (ending, kept): (Vec<Held>, Vec<Held>) = std::mem::take(&mut turns.held)
            .into_iter()
            .partition(|h| who.is_none_or(|w| h.who == w));
        turns.held = kept;
        for h in ending {
            self.push_turn(
                cause,
                TurnEntry::HoldEnded {
                    who: h.who,
                    action: h.action,
                },
            );
        }
    }

    /// Whether any hold waits for `event`, so a Pass keeps it to offer.
    pub(super) fn waits_for(&self, event: &str) -> bool {
        self.world.time.turns.as_ref().is_some_and(|t| {
            t.held
                .iter()
                .any(|h| self.game.ready(&h.ready).is_some_and(|r| r.on == event))
        })
    }
}

impl<S: Storage> Game<S> {
    /// The `ready` blocks `who` can hold an action for, in the order written.
    pub fn ready_for(&self, who: EntityId) -> Vec<ReadyOffer> {
        let Some(entity) = self.world.entity(who) else {
            return Vec::new();
        };
        let eval = self.eval();
        let scope = Scope::of_self(Some(who));
        self.game
            .ready
            .iter()
            .filter(|r| self.game.is_a(&entity.entity_type, &r.actor))
            .map(|r| ReadyOffer {
                ready: r.name.clone(),
                label: self.render(&eval.message(&r.label, &scope)),
            })
            .collect()
    }

    /// The actions held now, in the order they were held.
    pub fn held(&self) -> Vec<HeldView> {
        let Some(turns) = &*self.world.time.turns else {
            return Vec::new();
        };
        let eval = self.eval();
        turns
            .held
            .iter()
            .map(|h| {
                let base = Scope::of_self(Some(h.who));
                let with = with_inputs(base.clone(), &input_values(&h.inputs));
                let label = self.game.action(&h.action).map_or_else(
                    || h.action.clone(),
                    |a| self.render(&eval.message(&a.label, &with)),
                );
                let waits_for = self.game.ready(&h.ready).map_or_else(
                    || h.ready.clone(),
                    |r| self.render(&eval.message(&r.label, &base)),
                );
                HeldView {
                    who: h.who,
                    action: h.action.clone(),
                    inputs: h.inputs.clone(),
                    label,
                    ready: h.ready.clone(),
                    waits_for,
                }
            })
            .collect()
    }

    /// Whoever's turn it is holds an action, with its inputs, for a `ready`
    /// block: its player, or the GM.
    pub fn ready_action(
        &mut self,
        character: Option<EntityId>,
        by: Answerer,
        action: &str,
        inputs: &Inputs,
        ready: &str,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        if let Some(reason) = self.out_of_turn(character, by) {
            return rejected(self.render_for(&reason, Self::chooser(character, by)));
        }
        let turn_of = self.turn_of();
        let Some(who) = character
            .filter(|c| turn_of.contains(c))
            .or_else(|| turn_of.first().copied())
        else {
            return rejected("There are no turns just now.".into());
        };
        let Some(def) = self.game.ready(ready) else {
            return rejected(format!("This game system has no ready block `{ready}`."));
        };
        let name = self.name(who);
        let fits = self
            .world
            .entity(who)
            .is_some_and(|e| self.game.is_a(&e.entity_type, &def.actor));
        if !fits {
            return rejected(format!("{name} cannot hold an action for that."));
        }
        let option = self
            .options_for(who)
            .into_iter()
            .find(|o| o.action == action && listed_with(o, inputs));
        let Some(option) = option else {
            return rejected("That action is not available.".into());
        };
        if let Some(reason) = &option.unavailable {
            return rejected(reason.clone());
        }
        if option.wants.values().any(|w| w.kind != CHOOSE) {
            return rejected(format!(
                "{} needs a place chosen as it is taken, so it cannot be held.",
                option.label
            ));
        }
        // Held with every input, each checked as if it were taken now.
        let mut inputs = inputs.clone();
        if let Some(def) = self
            .game
            .action(action)
            .filter(|d| d.wanted_inputs().next().is_some())
        {
            let judged = match self.judge_inputs(def, who, &inputs, by, false) {
                Ok(Ok(judged)) => judged,
                Ok(Err(why)) => return rejected(why),
                Err(e) => return rejected(format!("Error: {}", self.error_text(&e))),
            };
            let chosen = Chosen {
                inputs: &inputs,
                values: &judged.values,
                wants: BTreeMap::new(),
            };
            let base = Scope::of_self(Some(who));
            let now = self
                .option_with(def, who, &base, chosen)
                .unwrap_or_else(|e| self.broken_option(action, inputs.clone(), action, &e));
            if let Some(reason) = now.unavailable {
                return rejected(reason);
            }
            inputs = judged.recorded;
        }
        if self.game.action(action).is_some_and(|a| a.free) {
            return rejected(format!(
                "{} costs nothing to take now, so there is no need to hold it.",
                option.label
            ));
        }
        let command = TurnCommand::Ready {
            who,
            action: action.to_string(),
            inputs,
            ready: ready.to_string(),
        };
        self.turn_tick(command, Some(who), by)
    }

    /// The GM has `who`'s held action taken now, with no Prompt and no
    /// costs.
    pub fn fire_held(&mut self, who: EntityId) -> Result<Outcome, GameError> {
        let holds = self
            .world
            .time
            .turns
            .as_ref()
            .is_some_and(|t| t.held.iter().any(|h| h.who == who));
        if !holds {
            return Ok(Outcome::Rejected {
                reason: format!("{} holds no action.", self.name(who)),
            });
        }
        self.turn_tick(TurnCommand::Fire { who }, None, Answerer::Gm)
    }
}

impl<S: Storage> Game<S> {
    /// How hard an Encounter with `with` is, as the game system's
    /// `difficulty` function says (see How hard a fight is in docs/engine/turns.md). An
    /// error in it is said as the difficulty, and stops nothing.
    pub fn difficulty(&self, with: &[EntityId]) -> Option<String> {
        super::prepared::difficulty_in(&self.game, &self.world, with, |e| self.error_text(e))
    }
}

/// An action refused for being out of turn, in words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefusedTurn {
    pub entry: u64,
    pub what: String,
}

/// What the GM can do for players about turns: actions given and not taken,
/// and actions refused for being out of turn, as `viewer` may see them (see
/// The GM in docs/engine/gm.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnHelp {
    pub given: Vec<EntityId>,
    pub refused: Vec<RefusedTurn>,
    /// The actions held, as the viewer may see them (see Turns and Encounters in docs/engine/turns.md).
    pub held: Vec<HeldView>,
    /// What the character whose turn it is can hold an action for: the
    /// viewer's own, for a player.
    pub ready: Vec<ReadyOffer>,
    /// The turns the rules took since someone else last ended one, and
    /// what each did, for the GM (see What the rules did, said in
    /// docs/engine/gm.md).
    pub by_rules: Vec<super::RulesTurn>,
}

impl<S: Storage> Game<S> {
    /// The help about turns, for `viewer`: a player is told of what they
    /// can see of the actions held, and what their own character can hold
    /// one for; the GM, also of the actions given, those refused and the
    /// turns the rules took.
    pub fn turn_help_as(&mut self, viewer: crate::view::Viewer) -> Result<TurnHelp, GameError> {
        let held = self
            .held()
            .into_iter()
            .filter(|h| self.can_see(h.who, viewer))
            .collect();
        // A player's own character, in its turn; for the GM, whoever's turn
        // it is.
        let turn_of = self.turn_of();
        let own = viewer.character.filter(|c| turn_of.contains(c));
        let whose = if viewer.gm {
            own.or_else(|| turn_of.first().copied())
        } else {
            own
        };
        let ready = whose.map_or_else(Vec::new, |w| self.ready_for(w));
        if !viewer.gm {
            return Ok(TurnHelp {
                given: Vec::new(),
                refused: Vec::new(),
                held,
                ready,
                by_rules: Vec::new(),
            });
        }
        let given = self
            .world()
            .time
            .turns
            .as_ref()
            .map_or_else(Vec::new, |t| t.granted.clone());
        let refused = self
            .refused_out_of_turn()
            .into_iter()
            .map(|entry| RefusedTurn {
                entry,
                what: self.refused_words(entry),
            })
            .collect();
        let by_rules = self.rules_did(viewer)?;
        Ok(TurnHelp {
            given,
            refused,
            held,
            ready,
            by_rules,
        })
    }
}
