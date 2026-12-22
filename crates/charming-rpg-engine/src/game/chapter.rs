//! Starting the next chapter: another scenario in the same world (see
//! Chapters in docs/engine/worlds.md). `Game::check_scenario` and `Game::start_scenario` share one plan,
//! so what the GM reads is what happens.

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry as MapEntry;

use super::turns::gm_mode;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{AttributeDef, CHAPTER_STARTED, GameDefinition, GmMode, RuleTrigger};
use charming_rpg_dsl::version::is_older;
use serde::{Deserialize, Serialize};

use super::effects::value_problem;
use super::setup::{add_entities, becomes_states, number_made};
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, Scope};
use crate::maps::{Map, arrival_near_fight};
use crate::storage::Storage;
use crate::timeline::{Entry, EntryKind, Lifecycle, StatusEnd, TurnEntry};
use crate::world::{Entity, EntityId, Location, Placement, TickStart, Value, World};

/// What starting a scenario in this world would do, or did. Lists are in
/// entity order. If `problems` has anything in it, the chapter cannot start.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChapterReport {
    /// The number the new chapter would have.
    pub chapter: u64,
    pub scenario: String,
    /// Keys the scenario names which the world already has.
    pub carried: Vec<String>,
    /// Keys the scenario adds.
    pub new: Vec<String>,
    /// Keys in the world the scenario does not name. They stay.
    pub unmentioned: Vec<String>,
    /// What each key above is called, where it has a name of its own, for a
    /// page to show in place of the key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    /// e.g. "Uugh's FOCUS is added, as 3".
    pub added: Vec<String>,
    /// e.g. "Uugh's OLD is dropped, which was 3".
    pub dropped: Vec<String>,
    /// For a change of Content Layers, a value which was still as the
    /// definitions gave it, which follows them, e.g. "Stone's BONK goes from
    /// 1 to 2" (see Content Layers in docs/dsl/content-layers.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
    /// For a change of Content Layers, what it reaches in each seated
    /// character made by choices: what it may now take up, what it was never
    /// asked, and what it chose which the rules no longer allow, in words.
    /// Nothing is changed in any of them (see Characters made before the
    /// rules changed in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<CharacterReach>,
    /// For a chapter, the world's Content Layers it keeps, and those it
    /// drops, by name: a layer under the scenario is kept, and one over it
    /// only if the GM keeps it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers_kept: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers_dropped: Vec<String>,
    /// e.g. "Uugh moves to Outside".
    pub moved: Vec<String>,
    /// Maps of the world with no positions, which the scenario gives a grid.
    /// What is on them waits in the tray.
    #[serde(default)]
    pub grids: Vec<String>,
    /// Seats of the old scenario which the new one does not have.
    pub seats_gone: Vec<String>,
    /// Scheduled events the new definitions have no event for.
    pub events_dropped: Vec<String>,
    /// Definitions the new scenario lacks, kept for entities which use them.
    pub definitions_kept: Vec<String>,
    /// Statuses which end before the chapter starts, as it does not have
    /// them, e.g. "Uugh stops being Sheep". What they carry over is not in
    /// the rest of this report until they have.
    #[serde(default)]
    pub statuses_ended: Vec<String>,
    /// Rules, modifiers and the like which end with the old scenario.
    pub gone: Vec<String>,
    pub turns_end: bool,
    /// Whether the scenario has rules on `engine.chapter_started` for a GM
    /// to run when they choose.
    pub event_waits: bool,
    /// How those rules went, if they ran as the chapter started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_ran: Option<Outcome>,
    /// The ending the last chapter reached, if it ended with one (see
    /// Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reached: Option<EndingNamed>,
    /// The endings the GM may choose for the new chapter to follow from
    /// instead: the old scenario's, in its order, then any more the new
    /// one `follows`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endings: Vec<EndingNamed>,
    /// The key of the ending the new chapter follows from, which
    /// `previous_ending()` reads: the one reached, unless the GM chose
    /// another, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    pub problems: Vec<String>,
    /// What it says of the world is left out, for a keeper who is not its
    /// GM, whose secrets are kept from them (see `ChapterReport::withheld`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub withheld: bool,
}

/// What a change of rules reaches in one seated character.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CharacterReach {
    /// The seat's key.
    pub character: String,
    pub name: String,
    /// What is said to its player and the GM, a line to each thing.
    pub lines: Vec<String>,
    /// The steps of its making which it reaches, by id.
    pub steps: Vec<String>,
}

impl ChapterReport {
    /// The report for a keeper who is a player, e.g. the creator of a world
    /// with an automatic GM: whether it can start, and what it does to the
    /// seats and turns, but nothing it would say of entities, their values
    /// or the world's definitions, which may be secret (see A world with an
    /// automatic GM in docs/server/roles.md). Its problems are counted, not said.
    pub fn withheld(self) -> Self {
        let problems = match self.problems.len() {
            0 => Vec::new(),
            n => vec![format!(
                "The scenario cannot start here: {n} {} with the world, which only a GM is told.",
                if n == 1 {
                    "thing does not fit"
                } else {
                    "things do not fit"
                }
            )],
        };
        ChapterReport {
            chapter: self.chapter,
            scenario: self.scenario,
            seats_gone: self.seats_gone,
            turns_end: self.turns_end,
            event_waits: self.event_waits,
            event_ran: self.event_ran,
            // How it ended, all the table was told, but not the endings
            // it might have had, which are the GM's
            reached: self.reached,
            follows: self.follows,
            problems,
            withheld: true,
            ..ChapterReport::default()
        }
    }
}

/// An ending, by its key and what it is called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndingNamed {
    pub name: String,
    pub label: String,
}

/// One change, and the entity it is about, for the Timeline.
type Change = (Option<EntityId>, EntryKind);

/// Everything starting the chapter does.
struct Plan {
    report: ChapterReport,
    game: GameDefinition,
    world: World,
    changes: Vec<Change>,
}

/// Names which `old` has and `new` lacks, each with what kind of thing it is.
fn missing(kind: &str, old: Vec<&str>, new: Vec<&str>) -> Vec<String> {
    old.into_iter()
        .filter(|name| !new.contains(name))
        .map(|name| format!("{kind} {name}"))
        .collect()
}

/// What the Timeline says of an entity a new chapter brought.
fn created(name: String) -> EntryKind {
    EntryKind::EntityCreated {
        name,
        definition: None,
        values: BTreeMap::new(),
    }
}

impl<S: Storage> Game<S> {
    /// Says what starting this scenario would do. Nothing changes.
    pub fn check_scenario(&self, next: GameDefinition) -> ChapterReport {
        self.plan(next).report
    }

    /// Starts this scenario as the world's next chapter, as one tick,
    /// following from the ending the last chapter reached. If it cannot,
    /// the world is as it was, and the error says why.
    pub fn start_scenario(&mut self, next: GameDefinition) -> Result<ChapterReport, GameError> {
        let reached = self.reached_ending();
        self.start_scenario_following(next, reached)
    }

    /// Starts this scenario as the world's next chapter, following from the
    /// ending `follows`, or from none, whatever the last chapter reached:
    /// the GM's say over what the next chapter reads as `previous_ending()`
    /// (see Endings in docs/dsl/scenarios.md). It is one of the endings the report offers.
    pub fn start_scenario_following(
        &mut self,
        next: GameDefinition,
        follows: Option<String>,
    ) -> Result<ChapterReport, GameError> {
        if let Some(key) = &follows {
            let choices = self.ending_choices(&next);
            if !choices.iter().any(|e| &e.name == key) {
                let named: Vec<String> = choices.iter().map(|e| format!("`{}`", e.name)).collect();
                let or = match named.len() {
                    0 => "none".to_string(),
                    _ => format!("{}, or none", named.join(", ")),
                };
                return Err(GameError::Chapter(vec![format!(
                    "{} has no ending `{key}`, and {} follows none so named. It can follow {or}.",
                    self.game.scenario.name, next.scenario.name
                )]));
            }
        }
        let first = self.plan(next.clone());
        if !first.report.problems.is_empty() {
            return Err(GameError::Chapter(first.report.problems));
        }
        let ended = first.report.statuses_ended;
        // While the old definitions are here, as their `on_end` is in them.
        let statuses = self.statuses_going(&next);
        let plays = self.world.plays.iter().map(|p| p.id).collect();
        match self.leave(statuses, plays, StatusEnd::Chapter)? {
            None | Some(Outcome::Accepted { .. }) => {}
            Some(Outcome::Rejected { reason } | Outcome::Halted { reason }) => {
                return Err(GameError::Chapter(vec![reason]));
            }
            Some(Outcome::Waiting { question }) => {
                return Err(GameError::Chapter(vec![format!(
                    "A status is ending, and asks: {question} Answer it, then start the chapter again."
                )]));
            }
            Some(Outcome::Passing { text, .. }) => {
                return Err(GameError::Chapter(vec![format!(
                    "Time is passing as a status ends: {text}. Once it has passed, start the chapter again."
                )]));
            }
        }
        let Plan {
            mut report,
            game,
            world,
            changes,
        } = self.plan(next);
        if !report.problems.is_empty() {
            return Err(GameError::Chapter(report.problems));
        }
        report.statuses_ended = ended;
        let mut world = world;
        world.previous_ending.clone_from(&follows);
        report.follows = follows;
        let mut entries = self.chapter_entries(&game, &world, changes);
        // A chapter starts in its scenario's mode, and the rules go on
        // playing those still here (see The GM's hands free in docs/engine/gm.md).
        world.gm = None;
        world.rules_play = self
            .world
            .rules_play
            .iter()
            .copied()
            .filter(|id| world.entity(*id).is_some())
            .collect();
        if let Some(last) = entries.last() {
            let remembered = self.remember_after(&mut world, last);
            entries.extend(remembered);
        }
        // Undo goes back no further than a chapter's start, so what is
        // kept for it is forgotten as the chapter is stored.
        self.storage.start_chapter(&game, &world, &entries)?;
        self.game = game.into();
        self.world = world;
        self.timeline.extend(entries);
        let cause = self.timeline.last_chapter().unwrap_or(0);
        self.give_granted(cause)?;
        report.event_ran = self.run_chapter_event_automatically()?;
        Ok(report)
    }

    /// Says what changing the world's Content Layers to these definitions
    /// would do, the same scenario with other layers. Nothing changes (see
    /// Content Layers in docs/dsl/content-layers.md).
    pub fn check_layers(&self, next: GameDefinition) -> ChapterReport {
        let mut report = self
            .plan_from(next.clone(), self.world.clone(), false)
            .report;
        report.characters = self.characters_reached(&next);
        report
    }

    /// What these definitions, the same game with other layers, reach in each
    /// seated character made by choices, as it was made and is played now.
    /// A character which cannot be worked out says so in a line of its own.
    #[cfg(not(target_arch = "wasm32"))]
    fn characters_reached(&self, next: &GameDefinition) -> Vec<CharacterReach> {
        let mut out = Vec::new();
        for (id, kept) in &self.world.choices {
            let Some(key) = self.world.entity(*id).and_then(|e| e.key.clone()) else {
                continue;
            };
            let name = self.name(*id);
            let (lines, steps) = match crate::draft::reaching(&self.game, next, &kept.made_from) {
                Ok(reach) => (
                    reach.lines("The house rules"),
                    reach.steps.iter().map(|s| s.step.clone()).collect(),
                ),
                Err(e) => (
                    vec![format!(
                        "What the house rules reach in {name} could not be worked out: {e}"
                    )],
                    Vec::new(),
                ),
            };
            if !lines.is_empty() {
                out.push(CharacterReach {
                    character: key,
                    name,
                    lines,
                    steps,
                });
            }
        }
        out
    }

    /// What this world's rules reach in a seated character made by choices,
    /// set beside the game it was made by (`made_with`: its game system with
    /// the layers it was made with): what its player may now take up, and
    /// what to answer or put right. None if the seat has no choices.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn reach_of(
        &self,
        seat: EntityId,
        made_with: &GameDefinition,
    ) -> Option<Result<CharacterReach, String>> {
        let kept = self.world.choices.get(&seat)?;
        let key = self.world.entity(seat)?.key.clone()?;
        let source = if self.game.layers.is_empty() {
            "The world's rules"
        } else {
            "The house rules"
        };
        Some(
            crate::draft::reaching(made_with, &self.game, &kept.made_from)
                .map(|reach| CharacterReach {
                    character: key,
                    name: self.name(seat),
                    lines: reach.lines(source),
                    steps: reach.steps.iter().map(|s| s.step.clone()).collect(),
                })
                .map_err(|e| e.to_string()),
        )
    }

    #[cfg(target_arch = "wasm32")]
    fn characters_reached(&self, _next: &GameDefinition) -> Vec<CharacterReach> {
        Vec::new()
    }

    /// Changes the world's Content Layers, as one tick: its definitions are
    /// replaced by these, the same scenario with other layers, as a
    /// chapter's are, but nothing moves, time and turns go on, and the
    /// chapter is the same. If it cannot, the world is as it was.
    pub fn change_layers(&mut self, next: GameDefinition) -> Result<ChapterReport, GameError> {
        // As the characters were made and are played, before the change
        let reached = self.characters_reached(&next);
        let first = self.plan_from(next.clone(), self.world.clone(), false);
        if !first.report.problems.is_empty() {
            return Err(GameError::Chapter(first.report.problems));
        }
        let ended = first.report.statuses_ended;
        // While the old definitions are here, as their `on_end` is in them.
        let statuses = self.statuses_going(&next);
        match self.leave(statuses, Vec::new(), StatusEnd::Layers)? {
            None | Some(Outcome::Accepted { .. }) => {}
            Some(Outcome::Rejected { reason } | Outcome::Halted { reason }) => {
                return Err(GameError::Chapter(vec![reason]));
            }
            Some(Outcome::Waiting { question }) => {
                return Err(GameError::Chapter(vec![format!(
                    "A status is ending, and asks: {question} Answer it, then change the house rules again."
                )]));
            }
            Some(Outcome::Passing { text, .. }) => {
                return Err(GameError::Chapter(vec![format!(
                    "Time is passing as a status ends: {text}. Once it has passed, change the house rules again."
                )]));
            }
        }
        let Plan {
            mut report,
            game,
            world,
            changes,
        } = self.plan_from(next.clone(), self.world.clone(), false);
        if !report.problems.is_empty() {
            return Err(GameError::Chapter(report.problems));
        }
        report.statuses_ended = ended;
        report.characters = reached;
        // The chapter's start, as these definitions make it, so starting it
        // again keeps the house rules
        let start = match self.storage.chapter_start()? {
            Some(was) => {
                let tick = *was.tick;
                let mut start = self.plan_from(next, was, false).world;
                *start.tick = tick;
                Some(start)
            }
            None => None,
        };
        let first = self.entry(
            &Actor::Gm,
            None,
            None,
            EntryKind::LayersChanged {
                layers: crate::timeline::LayerUsed::of(&game),
            },
        );
        let id = first.id;
        let mut entries = vec![first];
        for (i, (target, kind)) in (1u64..).zip(changes) {
            let mut entry = self.entry(&Actor::Gm, Some(id), target, kind);
            entry.id = id + i;
            entry.sequence = u32::try_from(i).unwrap_or(u32::MAX);
            entries.push(entry);
        }
        for entry in &mut entries {
            entry.tick = *world.tick;
        }
        let mut world = world;
        if let Some(last) = entries.last() {
            let remembered = self.remember_after(&mut world, last);
            entries.extend(remembered);
        }
        // Undo goes back no further than a change of definitions, so what
        // is kept for it is forgotten as they are stored.
        self.storage
            .change_definitions(&game, &world, start.as_ref(), &entries)?;
        self.game = game.into();
        self.world = world;
        self.timeline.extend(entries);
        Ok(report)
    }

    /// Whether `engine.chapter_started` has yet to run for this chapter.
    pub fn chapter_event_waiting(&self) -> bool {
        self.world.chapter_event
    }

    /// The GM runs `engine.chapter_started`, once a chapter. They can also
    /// run it after it halted, once what stopped it is put right.
    pub fn run_chapter_event(&mut self) -> Result<Outcome, GameError> {
        if let Some(waiting) = self.waiting() {
            return Ok(Outcome::Rejected { reason: waiting });
        }
        if !self.world.chapter_event {
            return Ok(Outcome::Rejected {
                reason: "This chapter has nothing left to run as it starts.".into(),
            });
        }
        if self.world.ended.is_some() {
            return Ok(Outcome::Rejected {
                reason: "This chapter has ended.".into(),
            });
        }
        self.chapter_event(&Actor::Gm)
    }

    /// Without a human GM nobody would choose a moment, so it runs now.
    pub(super) fn run_chapter_event_automatically(&mut self) -> Result<Option<Outcome>, GameError> {
        if self.world.chapter_event && gm_mode(&self.game, &self.world) == GmMode::Auto {
            return self.chapter_event(&Actor::AutoGm).map(Some);
        }
        Ok(None)
    }

    fn chapter_event(&mut self, by: &Actor) -> Result<Outcome, GameError> {
        let cause = self.timeline.last_chapter().unwrap_or(0);
        let start = TickStart::Chapter {
            by: by.to_string(),
            cause,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The ending the scenario ended with, if it has ended with one.
    pub(super) fn reached_ending(&self) -> Option<String> {
        self.world.ended.as_ref()?;
        self.world.ending.clone()
    }

    /// The endings a chapter of `next` may follow from: this scenario's,
    /// then those `next` says it follows which this one lacks.
    fn ending_choices(&self, next: &GameDefinition) -> Vec<EndingNamed> {
        let mut choices: Vec<EndingNamed> = (self.game.endings.iter())
            .map(|e| EndingNamed {
                name: e.name.clone(),
                label: e.label().to_string(),
            })
            .collect();
        let expected = next.scenario.follows.iter().flat_map(|f| &f.endings);
        for key in expected {
            if !choices.iter().any(|e| &e.name == key) {
                choices.push(EndingNamed {
                    name: key.clone(),
                    label: key.clone(),
                });
            }
        }
        choices
    }

    fn chapter_entries(
        &self,
        game: &GameDefinition,
        world: &World,
        changes: Vec<Change>,
    ) -> Vec<Entry> {
        let first = self.entry(
            &Actor::Gm,
            None,
            None,
            EntryKind::ChapterStarted {
                chapter: world.chapter,
                scenario: game.scenario.id.clone(),
                name: game.scenario.name.clone(),
                scenario_version: game.scenario.version.clone(),
                system: game.system.id.clone(),
                system_version: game.system.version.clone(),
                follows: world.previous_ending.clone(),
                reached: self.reached_ending(),
            },
        );
        let id = first.id;
        let mut caused = Vec::new();
        if self.world.ended.is_none() {
            let what = Lifecycle::ScenarioEnded;
            caused.push((None, EntryKind::Lifecycle { what }));
        }
        caused.extend(changes);
        let mut entries = vec![first];
        for (i, (target, kind)) in (1u64..).zip(caused) {
            let mut entry = self.entry(&Actor::Gm, Some(id), target, kind);
            entry.id = id + i;
            entry.sequence = u32::try_from(i).unwrap_or(u32::MAX);
            entries.push(entry);
        }
        for entry in &mut entries {
            entry.tick = *world.tick;
        }
        entries
    }

    /// The statuses running which these definitions do not have.
    fn statuses_going(&self, next: &GameDefinition) -> Vec<(String, EntityId)> {
        let going = self.world.instances.iter();
        going
            .filter(|l| next.status(&l.status).is_none())
            .map(|l| (l.status.clone(), l.target))
            .collect()
    }

    fn plan(&self, next: GameDefinition) -> Plan {
        self.plan_from(next, self.world.clone(), true)
    }

    /// What these definitions make of `world`: as the next chapter's, or,
    /// not `chapter`, as the same chapter's with its Content Layers changed,
    /// where nothing moves and time and turns go on (see Content Layers in
    /// DSL.md).
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    fn plan_from(&self, mut next: GameDefinition, world: World, chapter: bool) -> Plan {
        // Its characters made by choices, worked out (see Characters made by
        // choices in docs/dsl/scenarios.md)
        #[cfg(not(target_arch = "wasm32"))]
        let unworked = crate::draft::work_out_choices(&mut next).err();
        #[cfg(target_arch = "wasm32")]
        let unworked: Option<String> = None;
        let mut plan = Plan {
            report: ChapterReport {
                chapter: world.chapter + u64::from(chapter),
                scenario: next.scenario.id.clone(),
                ..ChapterReport::default()
            },
            game: next,
            world,
            changes: Vec::new(),
        };
        *plan.world.tick += 1;
        if chapter {
            plan.world.chapter += 1;
            plan.world.ended = None;
            // What it ended with is the last chapter's now, which the new
            // one follows from, unless the GM chooses otherwise
            plan.world.ending = None;
            plan.world.previous_ending = self.reached_ending();
            plan.report.follows = self.reached_ending();
            plan.report.endings = self.ending_choices(&plan.game);
            plan.report.reached = self.reached_ending().map(|name| {
                let label = (self.game.ending(&name))
                    .map_or_else(|| name.clone(), |e| e.label().to_string());
                EndingNamed { name, label }
            });
        }
        plan.report.problems.extend(unworked);
        if chapter {
            for l in &self.game.layers {
                let kept = plan.game.layers.iter().any(|n| n.id == l.id);
                let list = if kept {
                    &mut plan.report.layers_kept
                } else {
                    &mut plan.report.layers_dropped
                };
                list.push(l.name.clone());
            }
        }
        if !chapter && plan.game.scenario.id != self.game.scenario.id {
            plan.report.problems.push(format!(
                "Changing the house rules keeps the scenario, {}; {} is another. Start it as the next chapter.",
                self.game.scenario.name, plan.game.scenario.name
            ));
        }
        self.check_can_start(&mut plan);
        self.keep_definitions(&mut plan);
        self.match_entities(&mut plan);
        plan.update_attributes(self);
        if !chapter {
            plan.follow_definitions(self);
            plan.follow_choices(self);
        }
        plan.add_new_entities();
        plan.name_keys();
        if chapter {
            self.settle_seats(&mut plan);
            self.give_grids(&mut plan);
            self.move_seats(&mut plan);
        }
        plan.settle_time(self, chapter);
        plan.settle_becomes();
        if chapter {
            plan.settle_chapter_event();
        }
        self.list_what_goes(&mut plan);
        self.switch_off_triggers(&mut plan);
        // What was made and kept up stays only while it does.
        let world = &mut plan.world;
        let gone: Vec<EntityId> = (world.made.iter())
            .filter(|m| world.entity(m.id).is_none())
            .map(|m| m.id)
            .collect();
        world.made.retain(|m| !gone.contains(&m.id));
        plan
    }

    fn check_can_start(&self, plan: &mut Plan) {
        let (old, new) = (&self.game.system, &plan.game.system);
        let problems = &mut plan.report.problems;
        if new.id != old.id {
            problems.push(format!(
                "This world plays {}, and {} is for {}.",
                old.name, plan.game.scenario.name, new.name
            ));
        } else if is_older(&new.version, &old.version) {
            problems.push(format!(
                "This world uses {} {}, and the server has {}. Use {} or later.",
                old.name, old.version, new.version, old.version
            ));
        }
        problems.extend(self.prompt_refusal());
        if self.world.time.request.is_some() {
            problems.push("A request for time is waiting. Answer it first.".into());
        }
    }

    /// An entity's definition stays with it, even if the new scenario lacks
    /// it, as a custom item must still be that item. Its place in a file means
    /// nothing in the new definitions.
    fn keep_definitions(&self, plan: &mut Plan) {
        for e in &plan.world.entities {
            let Some(name) = &e.definition else { continue };
            if plan.game.definition(name).is_some() {
                continue;
            }
            if let Some(old) = self.game.definition(name) {
                let mut kept = old.clone();
                kept.span = None;
                plan.game.definitions.push(kept);
                plan.game.forget_names();
                plan.report.definitions_kept.push(name.clone());
            }
        }
    }

    fn match_entities(&self, plan: &mut Plan) {
        let scenario = &plan.game.entities;
        for e in scenario {
            let key = &e.key;
            match plan.world.by_key(key) {
                None => plan.report.new.push(key.clone()),
                Some(found) if found.entity_type == e.entity_type => {
                    plan.report.carried.push(key.clone());
                }
                Some(found) => plan.report.problems.push(format!(
                    "`{key}` is a {} in this world, and a {} in {}. If it is something new, give it a new key.",
                    found.entity_type, e.entity_type, plan.game.scenario.name
                )),
            }
        }
        for e in &plan.world.entities {
            if let Some(key) = &e.key
                && !scenario.iter().any(|s| s.key == *key)
            {
                plan.report.unmentioned.push(key.clone());
            }
        }
    }

    /// A map the world has with no positions takes the grid the new scenario
    /// gives it. What is on it goes in the tray, as it has no position yet.
    fn give_grids(&self, plan: &mut Plan) {
        for e in &plan.game.entities {
            let (Some(def), Some(found)) = (&e.map, plan.world.by_key(&e.key)) else {
                continue;
            };
            let id = found.id;
            if let MapEntry::Vacant(slot) = plan.world.maps.entry(id) {
                slot.insert(Map::new(def));
                plan.report.grids.push(self.name(id));
            }
        }
    }

    /// The next chapter's seats are its scenario's, then those the GM added
    /// in play, which it keeps as it keeps carried seats. A seat set aside
    /// stays so (see Seats in docs/engine/seats.md).
    fn settle_seats(&self, plan: &mut Plan) {
        let written = self.game.scenario.seats();
        let added = self.world.seats.iter().filter(|s| {
            let key = self.world.entity(s.entity).and_then(|e| e.key.as_ref());
            !key.is_some_and(|k| written.contains(k))
        });
        let mut seats = plan.world.scenario_seats(&plan.game);
        for seat in &mut seats {
            seat.aside = self.world.aside(seat.entity);
        }
        for seat in added {
            if !seats.iter().any(|s| s.entity == seat.entity) {
                seats.push(seat.clone());
            }
        }
        plan.world.seats = seats;
    }

    /// A seat goes where the scenario puts it, with what it holds: at its
    /// `at`, or by an `entry`. Everything else stays where it is. A seat set
    /// aside stays off the maps until the GM brings it back.
    fn move_seats(&self, plan: &mut Plan) {
        let seats = plan.game.scenario.seats().to_vec();
        for key in &seats {
            if plan
                .world
                .by_key(key)
                .is_some_and(|e| plan.world.aside(e.id))
            {
                continue;
            }
            let def = plan.game.entities.iter().find(|e| e.key == *key);
            let (place, at) = (
                def.and_then(|e| e.location.as_deref()),
                def.and_then(|e| e.at),
            );
            let facing = def.map_or(0, |e| e.facing);
            let to = place.and_then(|l| plan.world.by_key(l)).map(|e| e.id);
            let Some(entity) = self.world.by_key(key) else {
                continue;
            };
            let (Some(to), id) = (to, entity.id) else {
                continue;
            };
            let from = entity.location.as_ref();
            let there = from.is_some_and(|l| l.parent() == to && l.holder().is_none());
            let moved_on_map = from.and_then(Location::placement).map(|p| p.at) != at;
            if there && (at.is_none() || !moved_on_map) {
                continue;
            }
            let eval = Eval::new(&plan.game, &plan.world);
            let came_from = plan.world.map_of(&plan.game, id);
            let spot = at.or_else(|| arrival_near_fight(&eval, id, to, came_from).ok().flatten());
            let (name, place) = (self.name(id), plan.name_of(to));
            plan.report.moved.push(format!("{name} moves to {place}"));
            plan.changes.push((
                Some(id),
                EntryKind::Moved {
                    from: from.map(Location::parent),
                    from_holder: from.and_then(|l| l.holder().map(String::from)),
                    to: Some(to),
                    to_holder: None,
                    from_at: from.and_then(Location::placement).map(|p| p.at),
                    to_at: spot,
                    cost: None,
                    free: false,
                    forced: None,
                },
            ));
            let mut location = plan.world.location_in(&plan.game, to, None);
            if let Location::Map { at, .. } = &mut location {
                *at = spot.map(|at| Placement { at, facing });
            }
            if let Some(moved) = plan.world.entity_mut(id) {
                moved.location = Some(location);
            }
            // What goes with it goes beside it (see Companions in docs/engine/worlds.md)
            for companion in crate::commanders::companions_of(&plan.game, &plan.world, id) {
                self.move_companion(plan, companion, to, spot, facing);
            }
        }
    }

    /// A seat's companion, beside the seat where the chapter has put it: at
    /// the nearest free cell to it, or in the same place with none.
    fn move_companion(
        &self,
        plan: &mut Plan,
        companion: EntityId,
        to: EntityId,
        spot: Option<charming_rpg_dsl::geometry::Point>,
        facing: i64,
    ) {
        let from = plan
            .world
            .entity(companion)
            .and_then(|e| e.location.clone());
        let eval = Eval::new(&plan.game, &plan.world);
        let at = spot.and_then(|s| {
            let free = crate::maps::nearest_free(&eval, to, companion, s);
            free.ok().flatten().or(Some(s))
        });
        plan.report.moved.push(format!(
            "{} moves to {}",
            self.name(companion),
            plan.name_of(to)
        ));
        plan.changes.push((
            Some(companion),
            EntryKind::Moved {
                from: from.as_ref().map(Location::parent),
                from_holder: from.as_ref().and_then(|l| l.holder().map(String::from)),
                to: Some(to),
                to_holder: None,
                from_at: from.as_ref().and_then(Location::placement).map(|p| p.at),
                to_at: at,
                cost: None,
                free: false,
                forced: None,
            },
        ));
        let mut location = plan.world.location_in(&plan.game, to, None);
        if let Location::Map { at: placed, .. } = &mut location {
            *placed = at.map(|at| Placement { at, facing });
        }
        if let Some(moved) = plan.world.entity_mut(companion) {
            moved.location = Some(location);
        }
    }

    /// A trigger stays with its map. One which runs `effect`s is switched off
    /// if the new definitions lack what those read, and says so. Notes always
    /// carry on (see Maps through chapters in docs/engine/maps.md).
    fn switch_off_triggers(&self, plan: &mut Plan) {
        // What the world keeps of the old scenario, which rules can still name.
        let mut game = plan.game.clone();
        for old in &self.game.entities {
            let kept = plan.world.by_key(&old.key).is_some();
            if kept && !game.entities.iter().any(|e| e.key == old.key) {
                game.entities.push(old.clone());
            }
        }
        let mut off = Vec::new();
        for (id, held) in &plan.world.maps {
            let Some(map) = plan.world.entity(*id) else {
                continue;
            };
            for t in held.def.triggers.iter().filter(|t| t.enabled) {
                if t.effects.is_empty() {
                    continue;
                }
                if !charming_rpg_dsl::trigger_problems(&game, &map.entity_type, t).is_empty() {
                    off.push((*id, t.id, t.name.clone()));
                }
            }
        }
        for (map, id, name) in off {
            let trigger = plan
                .world
                .maps
                .get_mut(&map)
                .and_then(|m| m.def.triggers.iter_mut().find(|t| t.id == id));
            if let Some(trigger) = trigger {
                trigger.enabled = false;
            }
            plan.report.gone.push(format!(
                "trigger {name} on {}, which is switched off, as what it does has gone",
                self.name(map)
            ));
            plan.changes.push((
                None,
                EntryKind::TriggerEdited {
                    map,
                    trigger: id,
                    what: "switched off".to_string(),
                },
            ));
        }
    }

    fn list_what_goes(&self, plan: &mut Plan) {
        let (old, new) = (&self.game, &plan.game);
        let report = &mut plan.report;
        report.seats_gone = old
            .scenario
            .seats()
            .iter()
            .filter(|s| !new.scenario.seats().contains(s))
            .cloned()
            .collect();
        macro_rules! names {
            ($game:expr, $list:ident) => {
                $game.$list.iter().map(|x| x.name.as_str()).collect()
            };
        }
        report
            .gone
            .extend(missing("rule", names!(old, rules), names!(new, rules)));
        report.gone.extend(missing(
            "watcher",
            names!(old, watchers),
            names!(new, watchers),
        ));
        report.gone.extend(missing(
            "roll modifier",
            names!(old, roll_modifiers),
            names!(new, roll_modifiers),
        ));
        report.gone.extend(missing(
            "status",
            names!(old, statuses),
            names!(new, statuses),
        ));
        report.statuses_ended = self
            .statuses_going(new)
            .iter()
            .map(|(status, entity)| {
                let eval = self.eval();
                let scope = Scope::of_self(Some(*entity));
                let label = self
                    .game
                    .status(status)
                    .map(|d| eval.text(&d.label, &scope));
                let label = label.and_then(Result::ok).unwrap_or_else(|| status.clone());
                format!("{} stops being {label}", eval.own_name(*entity))
            })
            .collect();
        report.gone.extend(missing(
            "reaction",
            names!(old, reactions),
            names!(new, reactions),
        ));
        report.gone.extend(missing(
            "action",
            names!(old, actions),
            names!(new, actions),
        ));
    }
}

impl Plan {
    fn name_of(&self, id: EntityId) -> String {
        Eval::new(&self.game, &self.world).name_or_error(id)
    }

    /// Fits what entities already hold to the new definitions (see When
    /// definitions have changed in docs/engine/worlds.md).
    fn update_attributes<S: Storage>(&mut self, old: &Game<S>) {
        let entities: Vec<Entity> = self.world.entities.to_vec();
        for e in entities {
            let name = old.name(e.id);
            if self.game.entity_type(&e.entity_type).is_none() {
                self.report.problems.push(format!(
                    "{name} is a {}, which {} does not have.",
                    e.entity_type, self.game.system.name
                ));
                continue;
            }
            let wanted: Vec<AttributeDef> = self
                .game
                .attributes_of(&e.entity_type)
                .into_iter()
                .cloned()
                .collect();
            for (attribute, before) in &e.stored {
                if !wanted.iter().any(|a| a.name == *attribute) {
                    self.drop_attribute(&e, &name, attribute, before, old);
                }
            }
            for a in &wanted {
                match e.stored.get(&a.name) {
                    None => self.add_attribute(&e, &name, a),
                    Some(Value::Null) => {}
                    Some(value) => {
                        let problem = value_problem(&self.game, &self.world, value, &a.ty);
                        if let Some(problem) = problem {
                            self.report.problems.push(format!(
                                "{} {} is now {}, but {problem}. Change it first.",
                                possessive(&name),
                                a.name,
                                a.ty.describe()
                            ));
                        }
                    }
                }
            }
        }
    }

    fn drop_attribute<S: Storage>(
        &mut self,
        e: &Entity,
        name: &str,
        attribute: &str,
        before: &Value,
        old: &Game<S>,
    ) {
        let was = old.read_text(before);
        self.report.dropped.push(format!(
            "{} {attribute} is dropped, which was {was}",
            possessive(name)
        ));
        self.changes.push((
            Some(e.id),
            EntryKind::AttributeChanged {
                attribute: attribute.into(),
                before: before.clone(),
                after: Value::Null,
                logged: false,
                held_from: None,
            },
        ));
        if let Some(found) = self.world.entity_mut(e.id) {
            found.stored.remove(attribute);
        }
    }

    fn add_attribute(&mut self, e: &Entity, name: &str, a: &AttributeDef) {
        let definition = e.definition.as_deref();
        let definition = definition.and_then(|d| self.game.definition(d));
        let expr = definition
            .and_then(|d| d.values.iter().find(|(n, _)| *n == a.name).map(|(_, v)| v))
            .or(self.game.default_of(&e.entity_type, &a.name));
        let eval = Eval::new(&self.game, &self.world);
        let value = match expr.map(|x| eval.eval(x, &Scope::of_self(Some(e.id)))) {
            None => Value::Null,
            Some(Ok(value)) => value,
            Some(Err(err)) => {
                self.report.problems.push(format!(
                    "{} new {} cannot be worked out: {}",
                    possessive(name),
                    a.name,
                    err.message
                ));
                return;
            }
        };
        let text = eval.value_text(&value);
        self.report.added.push(format!(
            "{} {} is added, as {text}",
            possessive(name),
            a.name
        ));
        self.changes.push((
            Some(e.id),
            EntryKind::AttributeChanged {
                attribute: a.name.clone(),
                before: Value::Null,
                after: value.clone(),
                logged: false,
                held_from: None,
            },
        ));
        if let Some(found) = self.world.entity_mut(e.id) {
            found.stored.insert(a.name.clone(), value);
        }
    }

    /// Each value still as the old definitions gave it, which the new ones
    /// give otherwise, takes the new one: a house rule reaches the stones
    /// already lying about. A value play has changed stays as it is.
    fn follow_definitions<S: Storage>(&mut self, old: &Game<S>) {
        let start = |game: &'_ GameDefinition, e: &Entity, attr: &AttributeDef| -> Option<Expr> {
            let own = e
                .key
                .as_ref()
                .and_then(|k| game.entities.iter().find(|s| s.key == *k))
                .and_then(|s| s.values.iter().find(|(n, _)| *n == attr.name));
            let defined = e
                .definition
                .as_deref()
                .and_then(|d| game.definition(d))
                .and_then(|d| d.values.iter().find(|(n, _)| *n == attr.name));
            own.or(defined)
                .map(|(_, v)| v.clone())
                .or_else(|| game.default_of(&e.entity_type, &attr.name).cloned())
        };
        let entities: Vec<Entity> = self.world.entities.to_vec();
        for e in &entities {
            let scope = Scope::of_self(Some(e.id));
            let attrs: Vec<AttributeDef> = self
                .game
                .attributes_of(&e.entity_type)
                .into_iter()
                .cloned()
                .collect();
            for a in attrs {
                let (Some(was), Some(now)) = (start(&old.game, e, &a), start(&self.game, e, &a))
                else {
                    continue;
                };
                let before = Eval::new(&old.game, &old.world).eval(&was, &scope);
                let after = Eval::new(&self.game, &self.world).eval(&now, &scope);
                let (Ok(before), Ok(after)) = (before, after) else {
                    continue;
                };
                if before == after || e.stored.get(&a.name) != Some(&before) {
                    continue;
                }
                let eval = Eval::new(&self.game, &self.world);
                let name = self.name_of(e.id);
                self.report.changed.push(format!(
                    "{} {} goes from {} to {}",
                    possessive(&name),
                    a.name,
                    eval.value_text(&before),
                    eval.value_text(&after)
                ));
                self.changes.push((
                    Some(e.id),
                    EntryKind::AttributeChanged {
                        attribute: a.name.clone(),
                        before,
                        after: after.clone(),
                        logged: false,
                        held_from: None,
                    },
                ));
                if let Some(found) = self.world.entity_mut(e.id) {
                    found.stored.insert(a.name, after);
                }
            }
        }
    }

    /// A seated character made by choices has the values its finish worked
    /// out, e.g. hit points from its class's Hit Die. Where the rules which
    /// worked them out change, such a value which play has not changed, still
    /// what the old finish gave, follows the new finish, as a value still as
    /// the definitions gave it does; one play has changed stays (see Changed
    /// in play in docs/dsl/content-layers.md).
    #[cfg(not(target_arch = "wasm32"))]
    fn follow_choices<S: Storage>(&mut self, old: &Game<S>) {
        for (id, kept) in &old.world.choices {
            let (Ok(was), Ok(now)) = (
                crate::draft::finish(&old.game, &kept.made_from),
                crate::draft::finish(&self.game, &kept.made_from),
            ) else {
                continue;
            };
            let Some(e) = self.world.entity(*id).cloned() else {
                continue;
            };
            for (attribute, after) in &now.attributes {
                let before = was.attributes.get(attribute);
                if before == Some(after) || e.stored.get(attribute) != before || before.is_none() {
                    continue;
                }
                let before = before.cloned().unwrap_or(Value::Null);
                let eval = Eval::new(&self.game, &self.world);
                let name = self.name_of(e.id);
                self.report.changed.push(format!(
                    "{} {attribute} goes from {} to {}",
                    possessive(&name),
                    eval.value_text(&before),
                    eval.value_text(after)
                ));
                self.changes.push((
                    Some(e.id),
                    EntryKind::AttributeChanged {
                        attribute: attribute.clone(),
                        before,
                        after: after.clone(),
                        logged: false,
                        held_from: None,
                    },
                ));
                if let Some(found) = self.world.entity_mut(e.id) {
                    found.stored.insert(attribute.clone(), after.clone());
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn follow_choices<S: Storage>(&mut self, _old: &Game<S>) {}

    /// Says what each key in the report is called, where that is not the key.
    fn name_keys(&mut self) {
        let keys: Vec<String> = [
            &self.report.carried,
            &self.report.new,
            &self.report.unmentioned,
        ]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
        for key in keys {
            let Some(id) = self.world.by_key(&key).map(|e| e.id) else {
                continue;
            };
            let named = Eval::new(&self.game, &self.world).name(id);
            if let Ok(name) = named
                && name != key
            {
                self.report.names.insert(key, name);
            }
        }
    }

    fn add_new_entities(&mut self) {
        let highest = self.world.entities.iter().map(|e| e.id.0).max();
        let first = (*self.world.time.next_entity).max(highest.unwrap_or(0) + 1);
        let start = self.world.entities.len();
        let new = self
            .game
            .entities
            .iter()
            .filter(|e| self.report.new.contains(&e.key));
        if let Err(e) = add_entities(&self.game, &mut self.world, new, first) {
            self.report.problems.push(e.to_string());
            return;
        }
        *self.world.time.next_entity = first + self.report.new.len() as u64;
        let made: Vec<EntityId> = self
            .world
            .entities
            .iter()
            .skip(start)
            .map(|e| e.id)
            .collect();
        number_made(&self.game, &mut self.world, &made);
        for i in start..self.world.entities.len() {
            let id = self.world.entities[i].id;
            let name = self.name_of(id);
            self.changes.push((Some(id), created(name)));
        }
    }

    /// Scheduled events the definitions no longer have are dropped; a new
    /// chapter also ends turns.
    fn settle_time<S: Storage>(&mut self, old: &Game<S>, chapter: bool) {
        let events = &self.game.events;
        let (kept, dropped): (Vec<_>, Vec<_>) = std::mem::take(&mut *self.world.time.queue)
            .into_iter()
            .partition(|s| events.iter().any(|e| e.name == s.event));
        self.world.time.queue = kept.into();
        for s in dropped {
            self.report
                .events_dropped
                .push(format!("{}, due at {}", s.event, s.due));
            self.changes.push((
                None,
                EntryKind::ScheduledDropped {
                    event: s.event,
                    due: s.due,
                },
            ));
        }
        if chapter && old.world.time.turns.is_some() {
            self.world.last_encounter = (old.world.time.turns.as_ref())
                .map(|t| t.prepared.clone())
                .unwrap_or_default();
            *self.world.time.turns = None;
            self.report.turns_end = true;
            self.changes.push((
                None,
                EntryKind::Turn {
                    what: TurnEntry::Finished,
                },
            ));
        }
    }

    /// Rules on `engine.chapter_started` wait to run. A world with no such
    /// rules leaves the GM nothing to do.
    fn settle_chapter_event(&mut self) {
        let on = RuleTrigger::On(CHAPTER_STARTED.into());
        self.world.chapter_event = self.game.rules.iter().any(|r| r.trigger == on);
        self.report.event_waits =
            self.world.chapter_event && gm_mode(&self.game, &self.world) == GmMode::Manual;
    }

    /// Each `becomes` starts from how things are, so nothing fires because a
    /// chapter began.
    fn settle_becomes(&mut self) {
        match becomes_states(&self.game, &self.world) {
            Ok(states) => {
                let states: BTreeMap<_, _> = states.into_iter().map(|c| (c.key, c.value)).collect();
                *self.world.becomes = states;
            }
            Err(e) => self.report.problems.push(e.message),
        }
    }
}
