//! Asks: what the GM asks of an entity, which whoever plays it answers in a
//! tick of its own, while play goes on (see Asks in docs/dsl/asks.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::model::{AskDef, InputDef};
use serde::{Deserialize, Serialize};

use super::commands::ParamOffer;
use super::inputs::{Judged, Judging, NextInput, bounds, raw_options};
use super::preview::{first_failing, with_inputs};
use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, Scope};
use crate::storage::Storage;
use crate::timeline::{Answerer, EntryKind, Segment};
use crate::view::Viewer;
use crate::world::{Asking, EntityId, Input, Inputs, OpenAsk, TickStart, Value, answer_values};

/// An ask, as the GM is offered it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskOffer {
    pub ask: String,
    pub label: String,
    /// The entity type it is asked of.
    pub on: String,
    /// Whether the GM's Secret box starts ticked.
    pub secret: bool,
    /// The names of the params a player may choose, asking the GM for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub players_may_ask: Vec<String>,
    pub params: Vec<ParamOffer>,
}

/// One entity's part of an asking, as whoever may answer it is shown it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenAskModel {
    /// What names it to answer or withdraw it: the Timeline entry which
    /// opened it, as the viewer is told its number.
    pub id: u64,
    /// The Timeline entry of the asking, which names it with `entity`.
    pub asked: u64,
    pub ask: String,
    pub entity: EntityId,
    /// What is asked, e.g. "Perception check".
    pub question: String,
    /// The first of its inputs, with its options, if it has any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<NextInput>,
    /// For the GM, of an ask with `together`: how many have answered, of
    /// how many are still part of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub together: Option<TogetherCount>,
    /// Of the GM's own ask, what it asks for, e.g. "Roll 1d12" or "Roll on
    /// Fate" (see The GM's own asks in docs/engine/gm.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// Whether it asks for a card drawn, which takes no dice of the
    /// player's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub draws: bool,
}

/// How far an asking with `together` has got, e.g. 2 of 3 answered. One
/// withdrawn is not counted, as `together` does not read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TogetherCount {
    pub answered: usize,
    pub of: usize,
}

/// Who answers an entity's part of an asking: a seat's player, or the rules
/// at once.
pub(super) fn answered_by_rules(
    game: &charming_rpg_dsl::model::GameDefinition,
    world: &crate::world::World,
    id: EntityId,
) -> bool {
    let seats = crate::commanders::controlled(game, world);
    let handed = world.rules_play.contains(&id)
        || crate::commanders::played_commander(game, world, id)
            .is_some_and(|c| world.rules_play.contains(&c));
    handed || !seats.contains(&id)
}

/// An ask's scope for one entity: itself, the GM's values, and the inputs
/// chosen.
fn ask_scope(
    id: EntityId,
    values: &BTreeMap<String, Value>,
    inputs: &BTreeMap<String, Value>,
) -> Scope {
    let scope = Scope::of_self(Some(id)).with("param", Value::Object(values.clone()));
    with_inputs(scope, inputs)
}

impl<S: Storage> Game<S> {
    /// The game system's asks, in the order written.
    pub fn asks(&self) -> Vec<AskOffer> {
        self.game
            .asks
            .iter()
            .map(|a| AskOffer {
                ask: a.name.clone(),
                label: a.label.clone(),
                on: a.on.clone(),
                secret: a.secret,
                players_may_ask: a.players_may_ask.clone(),
                params: self.param_offers(&a.params),
            })
            .collect()
    }

    /// The GM asks each of `on` it fits, in entity order, with `values`, as
    /// one tick. Those a seat plays wait for their answers; the rest are
    /// answered by the rules at once.
    pub fn ask(
        &mut self,
        ask: &str,
        on: &[EntityId],
        values: BTreeMap<String, Value>,
    ) -> Result<Outcome, GameError> {
        self.ask_tick(ask, on, values, None)
    }

    /// The GM asks secretly: nobody is asked, and each of `on` it fits is
    /// answered at once, by the GM with the inputs in `inputs` for it, or
    /// else by the rules with the first options. What it works out is for
    /// the GM alone, and no seat is offered a reaction to it; what it
    /// changes is seen as ever (see Secret rolls in docs/engine/visibility.md).
    pub fn ask_secretly(
        &mut self,
        ask: &str,
        on: &[EntityId],
        values: BTreeMap<String, Value>,
        inputs: &BTreeMap<EntityId, Inputs>,
    ) -> Result<Outcome, GameError> {
        self.ask_tick(ask, on, values, Some(inputs))
    }

    fn ask_tick(
        &mut self,
        ask: &str,
        on: &[EntityId],
        values: BTreeMap<String, Value>,
        secretly: Option<&BTreeMap<EntityId, Inputs>>,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(def) = self.game.ask(ask) else {
            return rejected(format!("This game system has no ask `{ask}`."));
        };
        if let Some(why) = self.busy() {
            return rejected(why);
        }
        let targets = self.of_type(on, &def.on);
        if targets.is_empty() {
            return rejected(format!(
                "{} is only for a {}, and none is chosen.",
                def.label, def.on
            ));
        }
        let given = match self.judge_params(&def.params, &def.label, &values) {
            Ok(given) => given,
            Err(reason) => return rejected(reason),
        };
        let mut chosen = BTreeMap::new();
        for (id, inputs) in secretly.into_iter().flatten() {
            if !targets.contains(id) {
                let name = self.eval().own_name(*id);
                return rejected(format!("{} is not asked of {name}.", def.label));
            }
            let asking = Asking {
                entry: 0,
                ask: ask.to_string(),
                values: given.clone(),
                open: Vec::new(),
                answers: Vec::new(),
            };
            match self.judge_answer(&asking, def, *id, inputs, Answerer::Gm, false) {
                Ok(Ok(judged)) => chosen.insert(*id, judged.recorded),
                Ok(Err(why)) => return rejected(why),
                Err(e) => return rejected(format!("Error: {}", self.error_text(&e))),
            };
        }
        let start = TickStart::Ask {
            ask: ask.to_string(),
            on: targets,
            values: given,
            secret: secretly.is_some(),
            inputs: chosen,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// Why nothing can be asked, answered or withdrawn now, if it cannot.
    fn busy(&self) -> Option<String> {
        self.tick_refusal()
    }

    /// The open asks `viewer` may answer, oldest first: every one, for the
    /// GM, and for a player, those of what their seat plays or commands.
    pub fn open_asks(&self, viewer: Viewer) -> Vec<OpenAskModel> {
        let mut out = Vec::new();
        for asking in &self.world.asks {
            for open in &asking.open {
                if !self.may_answer(viewer, open.entity) {
                    continue;
                }
                let next = self
                    .answering(asking.entry, open.entity, &Inputs::new())
                    .ok()
                    .and_then(Result::ok)
                    .flatten();
                let together = self
                    .game
                    .ask(&asking.ask)
                    .filter(|def| viewer.gm && def.together.is_some())
                    .map(|_| TogetherCount {
                        answered: asking.answers.len(),
                        of: asking.answers.len() + asking.open.len(),
                    });
                let gm = super::gm_ask(&asking.ask, &asking.values);
                let what = gm.as_ref().map(|gm| gm.what_text(&self.game, &self.world));
                let draws = gm.is_some_and(|gm| matches!(gm.what, super::AskFor::Card { .. }));
                out.push(OpenAskModel {
                    id: self.seen_entry(open.opened, viewer),
                    asked: asking.entry,
                    ask: asking.ask.clone(),
                    entity: open.entity,
                    question: self.render_for(&open.question, viewer),
                    next,
                    together,
                    what,
                    draws,
                });
            }
        }
        out
    }

    /// The asking and the entity of the open ask named `id`, as `viewer` was
    /// told it (see `OpenAskModel`), if it is still open.
    pub fn open_ask_named(&self, id: u64, viewer: Viewer) -> Option<(u64, EntityId)> {
        let opened = self.entry_seen_as(id, viewer);
        self.world.asks.iter().find_map(|a| {
            a.open
                .iter()
                .find(|o| o.opened == opened)
                .map(|o| (a.entry, o.entity))
        })
    }

    /// Whether `viewer` may answer for `entity`: the GM for anyone, and a
    /// player for what their seat plays, or what that commands.
    pub fn may_answer(&self, viewer: Viewer, entity: EntityId) -> bool {
        if viewer.gm {
            return true;
        }
        let Some(character) = viewer.character.filter(|_| !viewer.watching) else {
            return false;
        };
        entity == character
            || crate::commanders::played_commander(&self.game, &self.world, entity)
                == Some(character)
    }

    /// The part of the GM's own asking at `asked` waiting for `entity`, if
    /// one is (see The GM's own asks in docs/engine/gm.md).
    fn open_gm_ask(&self, asked: u64, entity: EntityId) -> Option<&Asking> {
        let asking = self.world.asks.iter().find(|a| a.entry == asked)?;
        asking.open.iter().find(|o| o.entity == entity)?;
        super::is_gm_ask(&asking.ask).then_some(asking)
    }

    /// The part of the asking at `asked` waiting for `entity`, and its ask.
    fn open_ask(&self, asked: u64, entity: EntityId) -> Option<(&Asking, &AskDef)> {
        let asking = self.world.asks.iter().find(|a| a.entry == asked)?;
        asking.open.iter().find(|o| o.entity == entity)?;
        Some((asking, self.game.ask(&asking.ask)?))
    }

    /// What is chosen so far for an answer, worked out in order, and the
    /// next input to choose with its options; none once all are chosen.
    /// It changes nothing.
    pub fn answering(
        &self,
        asked: u64,
        entity: EntityId,
        inputs: &Inputs,
    ) -> Result<Result<Option<NextInput>, String>, GameError> {
        if self.open_gm_ask(asked, entity).is_some() {
            return Ok(Ok(None));
        }
        let Some((asking, def)) = self.open_ask(asked, entity) else {
            return Ok(Err("Nothing is asked of that now.".into()));
        };
        self.next_of_answer(asking, def, entity, inputs, Answerer::Player)
    }

    /// `answering`, for the GM choosing `entity`'s inputs before asking
    /// secretly, with the values the GM gives (see Secret rolls in
    /// docs/engine/visibility.md). It changes nothing.
    pub fn choosing_secretly(
        &self,
        ask: &str,
        entity: EntityId,
        values: &BTreeMap<String, Value>,
        inputs: &Inputs,
    ) -> Result<Result<Option<NextInput>, String>, GameError> {
        let Some(def) = self.game.ask(ask) else {
            return Ok(Err(format!("This game system has no ask `{ask}`.")));
        };
        if self.of_type(&[entity], &def.on).is_empty() {
            let name = self.eval().own_name(entity);
            return Ok(Err(format!(
                "{} is only for a {}, and {name} is not one.",
                def.label, def.on
            )));
        }
        let given = match self.judge_params(&def.params, &def.label, values) {
            Ok(given) => given,
            Err(reason) => return Ok(Err(reason)),
        };
        let asking = Asking {
            entry: 0,
            ask: ask.to_string(),
            values: given,
            open: Vec::new(),
            answers: Vec::new(),
        };
        self.next_of_answer(&asking, def, entity, inputs, Answerer::Gm)
    }

    /// The next input of `entity`'s answer to `asking`, from what is
    /// chosen so far.
    fn next_of_answer(
        &self,
        asking: &Asking,
        def: &AskDef,
        entity: EntityId,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Result<Option<NextInput>, String>, GameError> {
        let judged = match self.judge_answer(asking, def, entity, inputs, by, true) {
            Ok(Ok(judged)) => judged,
            Ok(Err(why)) => return Ok(Err(why)),
            Err(e) => return Ok(Err(format!("Error: {}", self.error_text(&e)))),
        };
        let Some(i) = judged.next else {
            return Ok(Ok(None));
        };
        let base = ask_scope(entity, &asking.values, &BTreeMap::new());
        match self.next_input_in(&def.inputs[i], &base, entity, &judged.values) {
            Ok(next) => Ok(Ok(Some(next))),
            Err(e) => Ok(Err(format!("Error: {}", self.error_text(&e)))),
        }
    }

    fn judge_answer(
        &self,
        asking: &Asking,
        def: &AskDef,
        entity: EntityId,
        inputs: &Inputs,
        by: Answerer,
        partial: bool,
    ) -> crate::previews::Refusable<Judged> {
        if let Some(extra) = inputs
            .keys()
            .find(|k| !def.inputs.iter().any(|i| &i.name == *k))
        {
            return Ok(Err(format!("{} has no input `{extra}`.", def.label)));
        }
        let base = ask_scope(entity, &asking.values, &BTreeMap::new());
        let start = Judged {
            values: BTreeMap::new(),
            recorded: BTreeMap::new(),
            next: None,
        };
        let judging = Judging {
            player: entity,
            given: inputs,
            by,
            partial,
        };
        self.judge_each(&def.inputs, &base, start, &judging)
    }

    /// `entity`'s part of the asking at `asked` is answered, `by` its
    /// player or the GM, with `inputs`, in a tick of its own. A requirement
    /// which no longer holds refuses it, and it stays open.
    pub fn answer_ask(
        &mut self,
        asked: u64,
        entity: EntityId,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        self.answer_tick(asked, entity, inputs, by, false)
    }

    /// `answer_ask`, with the player's own dice: each throw of `entity`'s
    /// rolls stops the tick for its faces, given with `Game::enter_faces`,
    /// or rolled by the generator after all with `Game::roll_by_generator`
    /// (see Real dice in docs/engine/randomness.md). Other rolls are the generator's.
    pub fn answer_ask_by_hand(
        &mut self,
        asked: u64,
        entity: EntityId,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        self.answer_tick(asked, entity, inputs, by, true)
    }

    fn answer_tick(
        &mut self,
        asked: u64,
        entity: EntityId,
        inputs: &Inputs,
        by: Answerer,
        by_hand: bool,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        if let Some(why) = self.busy() {
            return rejected(why);
        }
        // The GM's own ask has nothing to choose, and no requirement
        if self.open_gm_ask(asked, entity).is_some() {
            if let Some(extra) = inputs.keys().next() {
                return rejected(format!("The GM's ask has no input `{extra}`."));
            }
            if self.world.entity(entity).is_none() {
                return rejected(
                    "What was asked is no longer there. The GM can withdraw it.".into(),
                );
            }
            let start = TickStart::Answer {
                asked,
                entity,
                inputs: Inputs::new(),
                by,
                by_hand,
            };
            let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
            return self.after_tick(outcome);
        }
        let Some((asking, def)) = self.open_ask(asked, entity) else {
            return rejected("Nothing is asked of that now.".into());
        };
        if self.world.entity(entity).is_none() {
            return rejected("What was asked is no longer there. The GM can withdraw it.".into());
        }
        let judged = match self.judge_answer(asking, def, entity, inputs, by, false) {
            Ok(Ok(judged)) => judged,
            Ok(Err(why)) => return rejected(why),
            Err(e) => return rejected(format!("Error: {}", self.error_text(&e))),
        };
        let scope = ask_scope(entity, &asking.values, &judged.values);
        match first_failing(&self.eval(), &def.requires, &scope) {
            Ok(Some(reason)) => {
                return rejected(self.render_for(&reason, Viewer::player(Some(entity))));
            }
            Ok(None) => {}
            Err(e) => return rejected(format!("Error: {}", self.error_text(&e))),
        }
        let start = TickStart::Answer {
            asked,
            entity,
            inputs: judged.recorded,
            by,
            by_hand,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The GM withdraws `entity`'s part of the asking at `asked`.
    pub fn withdraw_ask(&mut self, asked: u64, entity: EntityId) -> Result<Outcome, GameError> {
        if let Some(reason) = self.busy() {
            return Ok(Outcome::Rejected { reason });
        }
        if self.open_ask(asked, entity).is_none() && self.open_gm_ask(asked, entity).is_none() {
            return Ok(Outcome::Rejected {
                reason: "Nothing is asked of that now.".into(),
            });
        }
        let start = TickStart::Withdraw { asked, entity };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }
}

/// Who answered an ask, and the name the answer is recorded under.
struct Given<'a> {
    by: Answerer,
    acted: &'a Actor,
}

impl<'g> TickRun<'g> {
    /// The GM asks each of `on`: one whose requirement fails, or which has
    /// nothing to choose, is skipped; one nobody plays is answered by the
    /// rules now; the rest wait for their players. Asked `secretly`, each
    /// is answered now, by the GM with the inputs chosen for it, or else
    /// by the rules.
    pub(super) fn run_asking(
        &mut self,
        name: &str,
        on: &[EntityId],
        values: &BTreeMap<String, Value>,
        secretly: Option<&BTreeMap<EntityId, Inputs>>,
        entry: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        if super::is_gm_ask(name) {
            return self.run_gm_asking(name, on, values, secretly.is_some(), entry);
        }
        let Some(def) = game.ask(name) else {
            return Ok(());
        };
        let actor = Actor::Ask(name.to_string());
        let mut asking = Asking {
            entry,
            ask: name.to_string(),
            values: values.clone(),
            open: Vec::new(),
            answers: Vec::new(),
        };
        for id in on {
            let scope = ask_scope(*id, values, &BTreeMap::new());
            let eval = Eval::new(game, &self.world);
            if let Some(reason) = first_failing(&eval, &def.requires, &scope)? {
                let errors = eval.take_message_errors();
                let skipped = EntryKind::AskSkipped {
                    ask: name.to_string(),
                    reason,
                };
                let at = self.push(&actor, Some(entry), Some(*id), skipped);
                self.message_errors(errors, at, Some(*id));
                continue;
            }
            if let Some(inputs) = secretly.and_then(|chosen| chosen.get(id)) {
                let given = Given {
                    by: Answerer::Gm,
                    acted: &Actor::Gm,
                };
                let result = self.answer_one(def, &asking, *id, inputs, given)?;
                if def.together.is_some() {
                    asking.answers.push((*id, result));
                }
                continue;
            }
            if secretly.is_none() && !answered_by_rules(game, &self.world, *id) {
                let question = eval.message(&def.question, &scope);
                let errors = eval.take_message_errors();
                let opened = EntryKind::AskOpened {
                    ask: name.to_string(),
                    question: question.clone(),
                };
                let at = self.push(&actor, Some(entry), Some(*id), opened);
                self.message_errors(errors, at, Some(*id));
                asking.open.push(OpenAsk {
                    entity: *id,
                    question,
                    opened: at,
                });
                continue;
            }
            // The rules choose the first options, as for a reaction (see
            // Reactions for creatures nobody plays in docs/engine/turns.md)
            let Some(inputs) = self.rules_inputs(def, &scope)? else {
                let reason = vec![Segment::Text("There is nothing to choose.".into())];
                let skipped = EntryKind::AskSkipped {
                    ask: name.to_string(),
                    reason,
                };
                self.push(&actor, Some(entry), Some(*id), skipped);
                continue;
            };
            let given = Given {
                by: Answerer::Rules,
                acted: &Actor::Rules,
            };
            let result = self.answer_one(def, &asking, *id, &inputs, given)?;
            if def.together.is_some() {
                asking.answers.push((*id, result));
            }
        }
        if asking.open.is_empty() {
            self.together(def, &asking)
        } else {
            self.world.asks.push(asking);
            Ok(())
        }
    }

    /// The first options of each of an ask's inputs, in order, as the rules
    /// choose them; none if one has too few.
    fn rules_inputs(&self, def: &AskDef, scope: &Scope) -> Result<Option<Inputs>, Halt> {
        let eval = Eval::new(self.game, &self.world);
        let mut chosen = Inputs::new();
        for input in &def.inputs {
            let at = with_inputs(scope.clone(), &answer_values(&chosen));
            let Some(input_value) = first_options(&eval, input, &at)? else {
                return Ok(None);
            };
            chosen.insert(input.name.clone(), Input::of(&input_value));
        }
        Ok(Some(chosen))
    }

    /// An answer to the asking at `asked`, for `entity`, with what was
    /// chosen: the ask runs, and once nobody is left to answer, `together`.
    pub(super) fn run_answer(
        &mut self,
        asked: u64,
        entity: EntityId,
        inputs: &Inputs,
        by: Answerer,
        acted: &Actor,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(index) = self.world.asks.iter().position(|a| a.entry == asked) else {
            return Ok(());
        };
        let mut asking = self.world.asks.remove(index);
        if let Some(gm) = super::gm_ask(&asking.ask, &asking.values) {
            asking.open.retain(|o| o.entity != entity);
            self.answer_gm(&gm, &asking, entity, by, acted)?;
            if !asking.open.is_empty() {
                self.world.asks.insert(index, asking);
            }
            return Ok(());
        }
        let Some(def) = game.ask(&asking.ask) else {
            return Ok(());
        };
        asking.open.retain(|o| o.entity != entity);
        let result = self.answer_one(def, &asking, entity, inputs, Given { by, acted })?;
        if def.together.is_some() {
            asking.answers.push((entity, result));
        }
        self.close_or_keep(def, asking, index)
    }

    /// The GM withdraws `entity`'s part of the asking at `asked`.
    pub(super) fn run_withdraw(&mut self, asked: u64, entity: EntityId) -> Result<(), Halt> {
        let game = self.game;
        let Some(index) = self.world.asks.iter().position(|a| a.entry == asked) else {
            return Ok(());
        };
        let mut asking = self.world.asks.remove(index);
        asking.open.retain(|o| o.entity != entity);
        let withdrawn = EntryKind::AskWithdrawn {
            ask: asking.ask.clone(),
            asked,
        };
        self.push(&Actor::Gm, Some(asked), Some(entity), withdrawn);
        // The GM's own ask has no `together`
        let Some(def) = game
            .ask(&asking.ask)
            .filter(|_| !super::is_gm_ask(&asking.ask))
        else {
            if !asking.open.is_empty() {
                self.world.asks.insert(index, asking);
            }
            return Ok(());
        };
        self.close_or_keep(def, asking, index)
    }

    /// Puts an asking back where it was while some are still to answer, or
    /// runs its `together` once nobody is.
    fn close_or_keep(&mut self, def: &'g AskDef, asking: Asking, index: usize) -> Result<(), Halt> {
        if asking.open.is_empty() {
            return self.together(def, &asking);
        }
        self.world.asks.insert(index, asking);
        Ok(())
    }

    /// Runs an ask for one entity: its values, rolls and calls, its message
    /// and effects, as a command does. Gives its `result`.
    fn answer_one(
        &mut self,
        def: &'g AskDef,
        asking: &Asking,
        id: EntityId,
        inputs: &Inputs,
        given: Given<'_>,
    ) -> Result<Value, Halt> {
        let (values, asked) = (&asking.values, asking.entry);
        let Given { by, acted } = given;
        let answered = EntryKind::AskAnswered {
            ask: def.name.clone(),
            asked,
            by,
            inputs: inputs.clone(),
        };
        let cause = self.push(acted, Some(asked), Some(id), answered);
        let actor = Actor::Ask(def.name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        let mut scope = ask_scope(id, values, &answer_values(inputs));
        let inner = self.work_out(def.body(), &mut scope, &actor, cause, Some(id))?;
        let results = self.record_results(&def.results, &scope, &actor, cause, Some(id))?;
        if let Some(m) = &def.message {
            self.say(m, &scope, &actor, cause, Some(id));
        }
        let steps = self.plan(&def.effects, &scope, &actor, cause, inner)?;
        self.apply_all(steps)?;
        self.process()?;
        Ok(Value::Object(results))
    }

    /// Once everyone asked has answered or been withdrawn, `together` runs
    /// over the answers, in entity order, if the ask has one and anyone
    /// answered (see Together in docs/engine/gm.md).
    fn together(&mut self, def: &'g AskDef, asking: &Asking) -> Result<(), Halt> {
        let Some(together) = &def.together else {
            return Ok(());
        };
        if asking.answers.is_empty() {
            return Ok(());
        }
        let place = |id: &EntityId| self.world.entities.iter().position(|e| e.id == *id);
        let mut answers = asking.answers.clone();
        answers.sort_by_key(|(id, _)| place(id));
        let answers = answers
            .into_iter()
            .map(|(id, result)| {
                let mut fields = match result {
                    Value::Object(f) => f,
                    _ => BTreeMap::new(),
                };
                fields.insert("asked".into(), Value::Entity(id));
                Value::Object(fields)
            })
            .collect();
        let what = EntryKind::Together {
            ask: def.name.clone(),
            asked: asking.entry,
        };
        let cause = self.push(&Actor::Gm, Some(asking.entry), None, what);
        let actor = Actor::AskTogether(def.name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        let mut scope = Scope::of_self(None)
            .with("param", Value::Object(asking.values.clone()))
            .with("answers", Value::List(answers));
        let inner = self.work_out(together.body(), &mut scope, &actor, cause, None)?;
        if let Some(m) = &together.message {
            self.say(m, &scope, &actor, cause, None);
        }
        let steps = self.plan(&together.effects, &scope, &actor, cause, inner)?;
        self.apply_all(steps)?;
        self.process()
    }
}

/// What the rules choose for an input: its first option, or for one which
/// chooses several, its first as many as it needs; none if there are too
/// few.
fn first_options(eval: &Eval, input: &InputDef, scope: &Scope) -> Result<Option<Value>, Halt> {
    let options = raw_options(eval, input, scope)?;
    if !input.several() {
        return Ok(options.into_iter().next());
    }
    let (min, max) = bounds(eval, input, scope)?;
    // As many as it must choose, and at least one where it may, as for a
    // reaction's input
    let wanted = if input.count.is_some() {
        min
    } else {
        min.max(1).min(max)
    };
    let chosen = super::inputs::first_options(&options, wanted, input.repeat);
    if chosen.len() < min {
        return Ok(None);
    }
    Ok(Some(Value::List(chosen)))
}
