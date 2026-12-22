//! Running a tick to its end, or to a Prompt, and answering Prompts.

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::GmMode;

use super::tick::{Halt, TickRun};
use super::triggers::Firing;
use super::turns::{Counted, eligible, gm_mode};
use super::{Game, GameError, Outcome, PASS_LIMIT};
use crate::reading::Reading;
use crate::storage::{Storage, Undo};
use crate::timeline::{Answerer, Entry, EntryKind, Segment, TurnEntry};
use crate::trace::{Phase, PhaseSpan};
use crate::view::Viewer;
use crate::world::{
    Answer, EntityId, Inputs, Prompt, Stopped, TickStart, Value, World, judge_answer,
};

/// What is kept of a tick stopped at a Prompt, besides the Prompt itself.
pub(super) struct Stop {
    pub(super) start: TickStart,
    pub(super) answers: Vec<Answer>,
    pub(super) then_time: u64,
    pub(super) walked: BTreeMap<EntityId, Point>,
}

impl TickRun<'_> {
    /// What comes once a tick has settled (see `after_settling`).
    fn settling(&mut self, start: &TickStart) -> Result<(), Halt> {
        let first = self.written.entries.first().map_or(0, |e| e.id);
        let cause = match start {
            TickStart::Time { cause }
            | TickStart::Chapter { cause, .. }
            | TickStart::Grants { cause } => *cause,
            _ => first,
        };
        self.after_settling(cause, Firing::Rules)
    }
}

impl<S: Storage> Game<S> {
    /// Once a tick is done, an automatic GM approves any time it asked for,
    /// and so does time running while exploring, outside an Encounter.
    pub(super) fn after_tick(&mut self, outcome: Outcome) -> Result<Outcome, GameError> {
        if matches!(outcome, Outcome::Accepted { .. })
            && (gm_mode(&self.game, &self.world) == GmMode::Auto || self.time_runs_now())
        {
            return self.answer_automatically(outcome);
        }
        Ok(outcome)
    }

    /// Whether time runs by itself now: the GM has let it, and no
    /// Encounter is running.
    pub(super) fn time_runs_now(&self) -> bool {
        self.world.time_runs && self.world.time.turns.is_none()
    }
    /// The start of a tick for an action: the action is put on the Timeline, and
    /// worked out, with the turn it takes or the one the GM granted.
    fn start_action(
        &self,
        run: &mut TickRun<'_>,
        player: Option<EntityId>,
        by: Option<Answerer>,
        action: &str,
        inputs: &BTreeMap<String, Value>,
        recorded: &Inputs,
    ) -> Result<(), Halt> {
        let acted = self.acted_by(player, by.unwrap_or(Answerer::Player));
        // Whose turn it is, or why that cannot be worked out, which
        // halts the tick once it is on the Timeline.
        let (in_turn, unknown) = match (player, run.world.time.turns.as_ref()) {
            (Some(p), Some(turns)) => match eligible(&self.game, &run.world, turns) {
                Ok(who) => (who.contains(&p), None),
                Err(e) => (false, Some(e)),
            },
            _ => (false, None),
        };
        let free = action == charming_rpg_dsl::model::END_SUSTAIN
            || self.game.action(action).is_some_and(|a| a.free);
        let ends_turn = self.game.action(action).is_some_and(|a| a.ends_turn);
        let entry = run.push(
            &acted,
            None,
            player,
            EntryKind::Action {
                action: action.to_string(),
                inputs: recorded.clone(),
            },
        );
        // An action the GM gave is used up, and counts against
        // nobody's turn (see Accommodating players in docs/engine/gm.md).
        let given = !in_turn
            && by.unwrap_or(Answerer::Player) != Answerer::Gm
            && player.is_some_and(|p| {
                run.world
                    .time
                    .turns
                    .as_ref()
                    .is_some_and(|t| t.granted.contains(&p))
            });
        if let (true, Some(p), Some(turns)) = (given, player, &mut *run.world.time.turns) {
            turns.granted.retain(|g| *g != p);
            run.push_turn(entry, TurnEntry::Allowed { who: p });
        }
        unknown
            .map_or(Ok(()), |e| Err(e.into()))
            .and_then(|()| run.run_action(action, inputs, player, entry))
            .and_then(|()| run.process())
            .and_then(|()| {
                // The GM stepping in uses up nobody's turn.
                if in_turn {
                    run.count_action(player, Counted { free, ends_turn }, entry)?;
                }
                run.settle_encounter(entry)
            })
    }

    /// Runs a tick from its start, with the answers given so far to its
    /// Prompts, and commits it, or stops it at its next Prompt (see How a stopped tick is kept: replay in docs/engine/rolls.md). `then_time` is the time still to
    /// pass after a unit of time.
    pub(super) fn run_tick(
        &mut self,
        start: &TickStart,
        answers: Vec<Answer>,
        context: &str,
        then_time: u64,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.passing_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let first = self.player();
        let mut run = TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            start.kind(),
        );
        run.replay.answers = answers.clone();
        let rules = PhaseSpan::start(Phase::Rules);
        let result = match start {
            TickStart::Action {
                action,
                inputs,
                actor,
                by,
                recorded,
            } => self.start_action(&mut run, actor.or(first), *by, action, inputs, recorded),
            TickStart::Turns {
                command,
                character,
                by,
            } => {
                let acted = self.acted_by(*character, *by);
                let what = TurnEntry::Asked {
                    command: command.clone(),
                };
                let entry = run.push(&acted, None, *character, EntryKind::Turn { what });
                run.run_turn_command(command.clone(), *character, entry)
                    .and_then(|()| run.process())
            }
            TickStart::Command {
                command,
                on,
                values,
                secret,
            } => {
                let what = EntryKind::Command {
                    command: command.clone(),
                    on: on.clone(),
                    values: values.clone(),
                    secret: *secret,
                };
                let entry = run.push(&Actor::Gm, None, None, what);
                on.iter()
                    .enumerate()
                    .try_for_each(|(at, id)| {
                        let own = shared_out(self.game.command(command), values, at, on.len());
                        run.run_command(command, *id, &own, entry)
                            .and_then(|()| run.process())
                    })
                    .and_then(|()| run.settle_encounter(entry))
            }
            TickStart::Ask {
                ask,
                on,
                values,
                secret,
                inputs,
            } => {
                let what = EntryKind::Asked {
                    ask: ask.clone(),
                    on: on.clone(),
                    values: values.clone(),
                    secret: *secret,
                };
                let entry = run.push(&Actor::Gm, None, None, what);
                let secretly = secret.then_some(inputs);
                run.run_asking(ask, on, values, secretly, entry)
                    .and_then(|()| run.settle_encounter(entry))
            }
            TickStart::Answer {
                asked,
                entity,
                inputs,
                by,
                by_hand,
            } => {
                let acted = self.acted_by(Some(*entity), *by);
                run.own_dice = by_hand.then_some(*entity);
                run.run_answer(*asked, *entity, inputs, *by, &acted)
                    .and_then(|()| run.settle_encounter(*asked))
            }
            TickStart::TableRoll { table, secret } => {
                let what = EntryKind::TableAsked {
                    table: table.clone(),
                    secret: *secret,
                };
                let entry = run.push(&Actor::Gm, None, None, what);
                run.run_table_roll(table, entry)
            }
            TickStart::SessionEnd { played } => run.run_session_end(played),
            TickStart::SessionStart { attendance, ran } => run.run_session_start(attendance, ran),
            TickStart::Site {
                map,
                site,
                to,
                at,
                who,
                out,
                by,
            } => {
                let actor = self.acted_by(who.first().copied(), *by);
                run.run_site((*map, site, *to), *at, who, *out, &actor)
            }
            TickStart::End { ending } => {
                let what = EntryKind::EndAsked {
                    ending: ending.clone(),
                };
                let entry = run.push(&Actor::Gm, None, None, what);
                run.end_scenario(None, ending.clone(), &Actor::Gm, entry)
            }
            TickStart::Treasure { encounter } => {
                let what = EntryKind::TreasureAsked {
                    encounter: encounter.clone(),
                };
                let entry = run.push(&Actor::Gm, None, None, what);
                run.run_treasure(encounter, entry)
                    .and_then(|()| run.settle_encounter(entry))
            }
            TickStart::Withdraw { asked, entity } => run
                .run_withdraw(*asked, *entity)
                .and_then(|()| run.settle_encounter(*asked)),
            TickStart::AskRequest {
                ask,
                entity,
                values,
                note,
                by,
            } => {
                let acted = self.acted_by(Some(*entity), *by);
                run.run_ask_request(&acted, ask, *entity, values, note);
                Ok(())
            }
            TickStart::AskRequestAnswer { request, answer } => {
                run.run_ask_request_answer(*request, answer)
            }
            TickStart::Time { cause } => {
                *run.world.time.now += 1;
                let now = *run.world.time.now;
                let entry = run.push(
                    &Actor::Engine,
                    Some(*cause),
                    None,
                    EntryKind::TimePassed { now },
                );
                run.pass_time(entry).and_then(|()| {
                    let over = run
                        .world
                        .time
                        .turns
                        .as_ref()
                        .is_some_and(|t| t.current >= t.slots.len());
                    if over {
                        run.new_round(entry)?;
                        run.begin_slot(entry)?;
                    }
                    run.settle_encounter(entry)
                })
            }
            TickStart::Leaving {
                statuses,
                plays,
                how,
            } => {
                let what = EntryKind::StatusesLeaving { how: *how };
                let entry = run.push(&Actor::Engine, None, None, what);
                run.end_all(statuses, *how, entry)
                    .and_then(|()| {
                        run.end_plays(plays, *how, &Actor::Engine, entry)
                            .map_err(Halt::Error)
                    })
                    .and_then(|()| run.process())
            }
            TickStart::Grants { .. } => run.check_status_grants().and_then(|()| run.process()),
            TickStart::Chapter { by, cause } => {
                run.world.chapter_event = false;
                let chapter = run.world.chapter;
                let what = EntryKind::ChapterEvent { chapter };
                let entry = run.push(&Actor::Recorded(by.clone()), Some(*cause), None, what);
                run.chapter_event(entry)
                    .and_then(|()| run.settle_encounter(entry))
            }
        };
        // A walk started as turns began has steps still to take.
        let result = result
            .and_then(|()| run.finish_walks())
            .and_then(|()| run.settling(start))
            .and_then(|()| run.settle_end());
        rules.end();
        let walked = run.walked();
        let (world, entries, result) = run.end(result);
        if let Err(Halt::Prompt(prompt)) = result {
            let stop = Stop {
                start: start.clone(),
                answers,
                then_time,
                walked,
            };
            return self.stop(stop, *prompt, entries);
        }
        self.stopped_run.clear();
        self.finish(world, entries, result, context)
    }
    /// Stops a tick at a Prompt. Nothing it did is committed; the world
    /// keeps how to run it again.
    pub(super) fn stop(
        &mut self,
        stop: Stop,
        prompt: Prompt,
        entries: Vec<Entry>,
    ) -> Result<Outcome, GameError> {
        let Stop {
            start,
            answers,
            then_time,
            walked,
        } = stop;
        self.stopped_run = entries;
        let cause = match &start {
            TickStart::Time { cause }
            | TickStart::Chapter { cause, .. }
            | TickStart::Grants { cause } => Some(*cause),
            TickStart::Action { .. }
            | TickStart::Turns { .. }
            | TickStart::Command { .. }
            | TickStart::Ask { .. }
            | TickStart::Answer { .. }
            | TickStart::Withdraw { .. }
            | TickStart::AskRequest { .. }
            | TickStart::AskRequestAnswer { .. }
            | TickStart::End { .. }
            | TickStart::Treasure { .. }
            | TickStart::TableRoll { .. }
            | TickStart::SessionStart { .. }
            | TickStart::SessionEnd { .. }
            | TickStart::Site { .. }
            | TickStart::Leaving { .. } => None,
        };
        let entry = self.entry(
            &Actor::Engine,
            cause,
            Some(prompt.key.actor),
            EntryKind::Prompted {
                reaction: prompt.key.reaction.clone(),
                question: prompt.question.clone(),
            },
        );
        // What went wrong in its question, caused by it, as for a message.
        let asked = entry.id;
        let mut entries = vec![entry];
        for message in &prompt.errors {
            let mut error = self.entry(
                &Actor::Engine,
                Some(asked),
                Some(prompt.key.actor),
                EntryKind::Error {
                    message: message.clone(),
                },
            );
            error.id = entries.last().map_or(asked, |e| e.id) + 1;
            entries.push(error);
        }
        let waiting = self.waiting_text(&prompt, Viewer::everything());
        self.world.stopped = Some(Stopped {
            start,
            answers,
            prompt,
            then_time,
            walked,
        });
        if self.held.is_none() {
            self.storage.commit(&self.world, &entries)?;
        }
        self.timeline.extend(entries);
        Ok(Outcome::Waiting { question: waiting })
    }
    /// e.g. "Waiting for Uugh: Duck? ..."
    pub(super) fn waiting_text(&self, prompt: &Prompt, viewer: Viewer) -> String {
        let who = if prompt.gm {
            "the GM".to_string()
        } else {
            self.render_for(&vec![Segment::Entity(prompt.key.actor)], viewer)
        };
        format!(
            "Waiting for {who}: {}",
            self.render_for(&prompt.question, viewer)
        )
    }
    /// The question a stopped tick is waiting on, if any.
    pub fn prompt(&self) -> Option<&Prompt> {
        self.world.stopped.as_ref().map(|s| &s.prompt)
    }
    /// The Timeline entry which raised the waiting Prompt, if any. It
    /// identifies the Prompt: no two Prompts have the same one.
    pub fn prompt_id(&self) -> Option<u64> {
        self.prompt()?;
        self.timeline
            .back(&self.storage)
            .map_while(Result::ok)
            .find(|e| matches!(e.kind, EntryKind::Prompted { .. }))
            .map(|e| e.id)
    }
    /// An entry recording the tick waiting at a Prompt, if one is, as a
    /// restart or an undo abandons it, so the Timeline says what started
    /// it: an action is recorded only as its tick completes.
    pub(super) fn abandoned(&self) -> Option<Entry> {
        let stopped = self.world.stopped.as_ref()?;
        let secret = matches!(
            stopped.start,
            TickStart::Command { secret: true, .. }
                | TickStart::Ask { secret: true, .. }
                | TickStart::TableRoll { secret: true, .. }
        );
        let kind = EntryKind::Abandoned {
            start: Box::new(stopped.start.clone()),
            secret,
        };
        Some(self.entry(
            &Actor::Gm,
            self.prompt_id(),
            Some(stopped.prompt.key.actor),
            kind,
        ))
    }
    /// Why no tick can start while a Prompt waits, if one does: part of a
    /// tick is in hand, and it reruns from the world as it was. Only one
    /// waits at a time, so it says whose question it is and what it asks, in
    /// the game's words: "Tamsin's question waits: ... Answer it first, as
    /// only one question waits at a time." It does not say who must answer,
    /// which the engine does not know (the GM may be playing Tamsin). A
    /// secret one says whose, not what.
    pub fn prompt_refusal(&self) -> Option<String> {
        let stopped = self.world.stopped.as_ref()?;
        let secret = matches!(
            stopped.start,
            TickStart::Command { secret: true, .. }
                | TickStart::Ask { secret: true, .. }
                | TickStart::TableRoll { secret: true, .. }
        );
        let prompt = &stopped.prompt;
        let whose = if prompt.gm {
            "The GM's question".to_string()
        } else {
            let who = self.render_for(
                &vec![Segment::Entity(prompt.key.actor)],
                Viewer::everything(),
            );
            format!("{who}'s question")
        };
        let what = if secret {
            format!("{whose} waits")
        } else {
            let question = self.render_for(&prompt.question, Viewer::everything());
            format!("{whose} waits: {question}")
        };
        let what = what.trim_end_matches(['.', '?', ':', ' ']);
        Some(format!(
            "{what}. Answer it first, as only one question waits at a time."
        ))
    }
    /// Why no tick can start now, if none can: a Prompt waits, or the
    /// scenario has ended.
    pub(super) fn tick_refusal(&self) -> Option<String> {
        self.prompt_refusal().or_else(|| {
            self.world
                .ended
                .is_some()
                .then(|| "The scenario has ended.".to_string())
        })
    }
    /// What the game is waiting for, e.g. "Waiting for Uugh: Duck? ...".
    pub fn waiting(&self) -> Option<String> {
        self.waiting_as(Viewer::everything())
    }
    /// What the game is waiting for, as `viewer` reads it.
    pub fn waiting_as(&self, viewer: Viewer) -> Option<String> {
        self.prompt().map(|p| self.waiting_text(p, viewer))
    }
    /// Where a viewer is shown something standing. While a tick waits at a
    /// Prompt, a walker is shown as far as its walk has got, though the world
    /// holds it where it started until the tick is done. This is for showing
    /// alone: rules, and whether something can be done, read the world.
    pub fn shown_position(&self, id: EntityId) -> Option<Point> {
        self.reading().shown_position(id)
    }
    /// The entries of the run which stopped at the Prompt, which were not
    /// committed. Empty after resuming.
    pub fn stopped_run(&self) -> &[Entry] {
        &self.stopped_run
    }
    /// Answers the waiting Prompt, by the player or the GM for them (see
    /// Acting for a player in docs/features/visibility.md), and runs the stopped tick again
    /// with the answer. Any time still to pass then passes.
    pub fn answer(&mut self, yes: bool, by: Answerer) -> Result<Outcome, GameError> {
        self.answer_with(yes, &Inputs::new(), by)
    }
    /// Answers the waiting Prompt, a yes with what it chooses for the
    /// reaction's inputs (see A choice in a reaction in docs/engine/rolls.md). A choice which does not fit is
    /// refused, and the Prompt goes on waiting. A throw waiting for its
    /// faces takes no yes; a no rolls it by the generator instead.
    pub fn answer_with(
        &mut self,
        yes: bool,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        let nothing = || {
            Ok(Outcome::Rejected {
                reason: "Nothing is waiting for an answer.".into(),
            })
        };
        let Some(stopped) = &self.world.stopped else {
            return nothing();
        };
        if stopped.prompt.gm && by != Answerer::Gm {
            return Ok(Outcome::Rejected {
                reason: "Only the GM can answer this.".into(),
            });
        }
        if !stopped.prompt.dice.is_empty() {
            if !yes {
                return self.answer_throw(by, Vec::new(), true);
            }
            return Ok(Outcome::Rejected {
                reason: format!(
                    "This wants the faces of {}, not yes or no.",
                    crate::world::dice_text(&stopped.prompt.dice)
                ),
            });
        }
        if !yes && stopped.prompt.required {
            return Ok(Outcome::Rejected {
                reason: "This cannot be answered no: it has to be made. Answer yes (the GM can answer for the player).".into(),
            });
        }
        let chosen = if yes {
            match judge_answer(&stopped.prompt.inputs, inputs) {
                Ok(chosen) => chosen,
                Err(reason) => return Ok(Outcome::Rejected { reason }),
            }
        } else {
            Inputs::new()
        };
        self.resume_with(yes, by, chosen, Vec::new(), false)
    }
    /// Gives the faces of the throw waiting, entered by its player or the GM
    /// for them, in the order of its dice, and runs the stopped tick again
    /// with them (see Real dice in docs/engine/randomness.md). A face of `NdM` is its number,
    /// and of a declared die its place among the die's faces, from 1. Faces
    /// which do not fit are refused, and the throw goes on waiting.
    pub fn enter_faces(
        &mut self,
        prompt: u64,
        faces: &[u32],
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        if let Some(refused) = self.not_this_throw(prompt, by) {
            return Ok(refused);
        }
        let dice = self.prompt().map(|p| p.dice.clone()).unwrap_or_default();
        if let Err(reason) = crate::world::check_faces(&dice, faces) {
            return Ok(Outcome::Rejected { reason });
        }
        self.answer_throw(by, faces.to_vec(), false)
    }
    /// Rolls the throw waiting by the generator after all, and every later
    /// throw of its tick: the player's choice, or the GM's for them, ending
    /// the wait (see Real dice in docs/engine/randomness.md).
    pub fn roll_by_generator(&mut self, prompt: u64, by: Answerer) -> Result<Outcome, GameError> {
        if let Some(refused) = self.not_this_throw(prompt, by) {
            return Ok(refused);
        }
        self.answer_throw(by, Vec::new(), true)
    }
    /// Why the Prompt raised by `prompt` is not a throw which can be given
    /// faces now, if it is not.
    fn not_this_throw(&self, prompt: u64, by: Answerer) -> Option<Outcome> {
        let actor = self.prompt().map(|p| p.key.actor);
        let waiting = self.waiting_as(Self::chooser(actor, by));
        let reason = match (self.prompt(), self.prompt_id()) {
            (Some(p), Some(id)) if id == prompt && !p.dice.is_empty() => return None,
            (Some(_), Some(id)) if id == prompt => {
                "This is a question to answer yes or no, not a throw.".to_string()
            }
            (Some(_), Some(_)) => format!(
                "That throw has been answered already. {}",
                waiting.unwrap_or_default()
            ),
            _ => "Nothing is waiting for an answer.".to_string(),
        };
        Some(Outcome::Rejected { reason })
    }
    /// Answers a throw: with `faces`, or by the generator.
    fn answer_throw(
        &mut self,
        by: Answerer,
        faces: Vec<u32>,
        generator: bool,
    ) -> Result<Outcome, GameError> {
        self.resume_with(true, by, Inputs::new(), faces, generator)
    }
    /// Records the answer to the waiting Prompt, and runs the stopped tick
    /// again with it. Any time still to pass then passes.
    fn resume_with(
        &mut self,
        yes: bool,
        by: Answerer,
        chosen: Inputs,
        faces: Vec<u32>,
        generator: bool,
    ) -> Result<Outcome, GameError> {
        let asked = self.prompt_id();
        let Some(mut stopped) = self.world.stopped.take() else {
            return Ok(Outcome::Rejected {
                reason: "Nothing is waiting for an answer.".into(),
            });
        };
        let entry = self.entry(
            &self.acted_by(Some(stopped.prompt.key.actor), by),
            asked,
            Some(stopped.prompt.key.actor),
            EntryKind::Answered {
                reaction: stopped.prompt.key.reaction.clone(),
                yes,
                by,
                inputs: chosen.clone(),
                faces: faces.clone(),
                generator,
            },
        );
        stopped.answers.push(Answer {
            key: stopped.prompt.key.clone(),
            yes,
            inputs: chosen,
            by,
            entry: entry.id,
            faces,
            generator,
        });
        // Committed with the answer, so a failed rerun leaves nothing waiting.
        self.storage
            .commit(&self.world, std::slice::from_ref(&entry))?;
        self.timeline.push(entry);
        let outcome = self.run_tick(&stopped.start, stopped.answers, "", stopped.then_time)?;
        if !matches!(outcome, Outcome::Accepted { .. }) {
            return Ok(outcome);
        }
        if let TickStart::Time { cause } = stopped.start
            && stopped.then_time > 0
        {
            let then = super::time::Then::AfterTick(outcome.clone());
            let o = self.pass_time(stopped.then_time, cause, then)?;
            if !matches!(o, Outcome::Accepted { .. }) {
                return Ok(o);
            }
        }
        self.after_tick(outcome)
    }
    /// Answers the Prompt raised by Timeline entry `prompt` (see
    /// `prompt_id`), and only that one, so an answer meant for an earlier
    /// Prompt is not given to a later one, e.g. an answer sent over a network
    /// after someone else answered.
    pub fn answer_prompt(
        &mut self,
        prompt: u64,
        yes: bool,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        let actor = self.prompt().map(|p| p.key.actor);
        match (self.prompt_id(), self.waiting_as(Self::chooser(actor, by))) {
            (Some(id), _) if id == prompt => self.answer_with(yes, inputs, by),
            (Some(_), Some(waiting)) => Ok(Outcome::Rejected {
                reason: format!("That question has been answered already. {waiting}"),
            }),
            _ => Ok(Outcome::Rejected {
                reason: "Nothing is waiting for an answer.".into(),
            }),
        }
    }
    /// The GM cancels the waiting Prompt, which answers no for the player.
    pub fn cancel_prompt(&mut self) -> Result<Outcome, GameError> {
        self.answer(false, Answerer::Gm)
    }
    /// Commits a tick, or, if it was halted, rolls it back and records only
    /// its first entry (the action, or the unit of time passing) and why it
    /// was halted. `context` is added to the reason.
    pub(super) fn finish(
        &mut self,
        world: World,
        entries: Vec<Entry>,
        result: Result<(), Halt>,
        context: &str,
    ) -> Result<Outcome, GameError> {
        // Nothing is done while time passes in parts but its own units,
        // which pass with the stretch taken out (see `pass_part`)
        if let Some(reason) = self.passing_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        match result {
            Ok(()) => {
                let tick = *world.tick;
                let (mut world, mut entries) = (world, entries);
                if let Some(last) = entries.last() {
                    let remembered = self.remember_after(&mut world, last);
                    entries.extend(remembered);
                }
                // The world as it was before, for undo, without the tick in
                // hand which this is.
                let mut before = std::mem::replace(&mut self.world, world);
                let stopped = before.stopped.take();
                // A stretch of time stores its ticks together as it ends
                if let Some(held) = self.held.as_mut() {
                    held.keep(tick, before);
                    self.timeline.extend(entries);
                    return Ok(Outcome::Accepted { tick });
                }
                let storing = PhaseSpan::start(Phase::Store);
                let stored =
                    self.storage
                        .commit_tick(&self.world, &entries, Undo::Keep(tick, &before));
                storing.end();
                if let Err(e) = stored {
                    // Nothing was stored: the world stays as it was.
                    before.stopped = stopped;
                    self.world = before;
                    return Err(e.into());
                }
                self.timeline.extend(entries);
                Ok(Outcome::Accepted { tick })
            }
            Err(e) => {
                let reason = match &e {
                    Halt::Error(e) => self.error_text(e),
                    Halt::Budget(usage) => usage.reason(),
                    Halt::PassLimit(rules) => format!(
                        "the tick was halted after {PASS_LIMIT} Passes, as rules kept triggering each other; involved: {}",
                        rules.join(", ")
                    ),
                    // Stopped ticks are handled by `run_tick`.
                    Halt::Prompt(p) => format!("the tick stopped at {}", p.key.reaction),
                };
                let reason = format!("{reason}{context}");
                let Some(first) = entries.into_iter().next() else {
                    return Ok(Outcome::Halted { reason });
                };
                let mut halted = self.entry(
                    &Actor::Engine,
                    Some(first.id),
                    first.target,
                    EntryKind::Halted {
                        reason: reason.clone(),
                    },
                );
                halted.id = first.id + 1;
                halted.tick = first.tick;
                let entries = vec![first, halted];
                if self.held.is_none() {
                    self.storage.append(&entries)?;
                }
                self.timeline.extend(entries);
                Ok(Outcome::Halted { reason })
            }
        }
    }
}

impl<'a> Reading<'a> {
    /// Where a viewer is shown something standing. While a tick waits at a
    /// Prompt, a walker is shown as far as its walk has got, though the world
    /// holds it where it started until the tick is done. This is for showing
    /// alone: rules, and whether something can be done, read the world.
    pub fn shown_position(&self, id: EntityId) -> Option<Point> {
        let walked = self.world.stopped.as_ref();
        walked
            .and_then(|s| s.walked.get(&id).copied())
            .or_else(|| self.world.position(id))
    }
}

/// The values a command is run with for the one at `at` of `count` it runs
/// on: a number its parameter `share`s is divided between them, whole, the
/// first of them in entity order taking what is left over one each, and
/// the sign kept, so -100 among three is -34, -33 and -33 (see Commands in
/// DSL.md).
fn shared_out(
    command: Option<&charming_rpg_dsl::model::CommandDef>,
    values: &BTreeMap<String, Value>,
    at: usize,
    count: usize,
) -> BTreeMap<String, Value> {
    let mut own = values.clone();
    let (Some(command), Ok(count)) = (command, i64::try_from(count)) else {
        return own;
    };
    for p in command.params.iter().filter(|p| p.share) {
        let Some(Value::Number(n)) = values.get(&p.name) else {
            continue;
        };
        let Some(total) = n.to_int() else {
            continue;
        };
        let (each, left) = (total / count, total % count);
        let at = i64::try_from(at).unwrap_or(0);
        let extra = if at < left.abs() { left.signum() } else { 0 };
        own.insert(p.name.clone(), Value::whole(each + extra));
    }
    own
}
