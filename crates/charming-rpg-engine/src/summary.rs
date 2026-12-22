//! The state of a world at a glance, for any concrete UI: its tick, Game
//! Time, and what it is waiting for (see Playing in docs/API.md).

use serde::{Deserialize, Serialize};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GmMode;

use crate::game::{Game, InputOption, NextInput, Outcome};
use crate::storage::Storage;
use crate::view::Viewer;
use crate::world::{EntityId, Input, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub tick: u64,
    /// The game system's id and the scenario's, which change with a chapter.
    #[serde(default)]
    pub system: String,
    #[serde(default)]
    pub scenario: String,
    /// Which scenario of this world is being played, from 1 (see Chapters in docs/engine/worlds.md).
    #[serde(default)]
    pub chapter: u64,
    /// Whether the scenario's `engine.chapter_started` rules wait for the GM.
    #[serde(default)]
    pub chapter_event: bool,
    /// The session being played, or the last one ended, between it and the
    /// next; none until the GM starts the first (see Sessions in docs/engine/seats.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<crate::world::Session>,
    /// The world's Content Layers under its scenario, by id, in order, which
    /// a character made for one of its seats is made with (see Content
    /// Layers in docs/dsl/content-layers.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<String>,
    /// The last Timeline entry, so a client can ask for what came after it.
    pub last_entry: u64,
    /// Game Time, if the game system has time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<GameTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<EntityId>,
    /// What the seat commands besides, whose actions, turns and Prompts are
    /// theirs too (see Commanded entities in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<EntityId>,
    /// Their seat plays nothing for now, so they can only watch (see
    /// Swap and possession in docs/engine/seats.md). Missing from servers before API 1.29.0.
    #[serde(default)]
    pub watching: bool,
    /// The seats the GM has set aside for now, which everyone at the table
    /// is told, as a seat is (see A seat set aside in docs/engine/seats.md). Missing
    /// from servers before API 1.279.0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<EntityId>,
    /// Who answers requests for time: `auto` or `manual` (see Time in docs/engine/time.md).
    /// The GM can switch it (see The GM's hands free in docs/engine/gm.md).
    pub gm: String,
    /// The characters the rules play, of those the viewer can see (see
    /// The GM's hands free in docs/engine/gm.md).
    #[serde(default)]
    pub rules_play: Vec<EntityId>,
    /// Whether the GM accepts each throw a player enters (see Own dice in
    /// docs/engine/randomness.md).
    #[serde(default)]
    pub accept_dice: bool,
    /// Whether time runs while exploring (see The GM's hands free in
    /// docs/engine/gm.md).
    #[serde(default)]
    pub time_runs: bool,
    /// The Prompt the world is waiting on, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<PromptSummary>,
    /// How many asks the viewer may answer are open: every one, for the GM
    /// (see Asks in docs/dsl/asks.md).
    #[serde(default)]
    pub asks: usize,
    /// How many requests for an ask the viewer may read wait for the GM:
    /// every one, for the GM, and a player's own (see Asks a player may ask
    /// for in docs/dsl/asks.md). Missing from servers before API 1.309.0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ask_requests: usize,
    /// The request for time waiting for the GM, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_request: Option<TimeRequestSummary>,
    /// How far a stretch of time passing in parts has got, while it does
    /// (see Time passing in docs/engine/time.md). Missing from servers before API
    /// 1.224.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passing: Option<crate::Passing>,
    /// The end of scenario message, once the scenario has ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// The ending it ended with, if any, as everyone at the table is told
    /// it: never the GM's notes (see Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<EndingSummary>,
    /// Where the turns have got to, if there are any (see Turns and Encounters in docs/engine/turns.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turns: Option<TurnSummary>,
    /// The label of the prepared encounter which ended last, for the GM, so
    /// the dialog as a fight ends says which it was; none if it was started
    /// by hand (see `last_encounter_label` in docs/dsl/commands.md). Missing from servers
    /// before API 1.286.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_encounter: Option<String>,
    pub free_move: FreeMoveSummary,
    /// The scene's clocks the viewer may see, every one for the GM (see
    /// Clocks in MVP36.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clocks: Vec<ClockSummary>,
    /// The names the engine numbered, of what the viewer can see, each with
    /// its name without the number, for a client which hides the numbers
    /// (see Names told apart in docs/engine/worlds.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub numbered: Vec<NumberedName>,
    /// The seats with a level due, which their players can gain: every one
    /// for the GM, and the viewer's own for a player (see Advancement in
    /// docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels_due: Vec<EntityId>,
    /// Mistakes in the game's rules met while working this out, e.g. an
    /// advancement's `available` which cannot be read: for the GM alone, so
    /// what is wrong is said, not taken as "no" (see Errors in AGENTS.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// A name the engine numbered, "Goblin warrior 2", and the same without its
/// number, "Goblin warrior".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumberedName {
    pub name: String,
    pub plain: String,
}

/// Whether free move is on, and what said so (see Free move in docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeMoveSummary {
    pub on: bool,
    /// `gm`, `scenario` or `system`.
    pub set_by: String,
    /// The maps which say otherwise for themselves (by id), where the GM has
    /// not set it: a map whose distances pass time says `false`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub maps: std::collections::BTreeMap<u64, bool>,
}

/// A map a slot's creature is on, and its name if the viewer may be told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnPlace {
    /// The slot, from 0.
    pub slot: usize,
    pub map: EntityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnSummary {
    /// The slots, first to last, by who rolled each.
    pub order: Vec<String>,
    /// The slot whose turn it is, from 0. The length of `order` once the
    /// round is over.
    pub current: usize,
    /// The slot which comes next, from 0, skipping those nobody can take, as
    /// one whose creature is dead: the next of this round, or else the first
    /// of the next. `null` if none could act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
    /// Everyone who may take the turn, of those the viewer can see. It can
    /// be empty while `current` points at a slot: `order` says "An unseen
    /// creature".
    pub who: Vec<EntityId>,
    /// Who rolled each slot, as `order`, or `null` where the viewer cannot
    /// see them (see The GM in docs/engine/gm.md).
    #[serde(default)]
    pub slots: Vec<Option<EntityId>>,
    /// The map a slot's creature stands on, for each slot (by its place in
    /// `order`) where it is not
    /// the map the viewer's character stands on (a GM has none, so all
    /// which stand on one). `name` is the GM's alone: a player is told only
    /// that it is on another map, not which (see Visibility in docs/engine/visibility.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<TurnPlace>,
    /// Everyone taking part, of those the viewer can see, in entity order.
    #[serde(default)]
    pub participants: Vec<EntityId>,
    /// Those of `slots` which are down, by their `token`'s `down`, e.g. dead,
    /// so out of the fight, whether they are on a map or not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub down: Vec<EntityId>,
    /// The actions held, of those the viewer can see (see Readied actions in
    /// docs/engine/turns.md).
    #[serde(default)]
    pub held: Vec<crate::game::HeldView>,
    /// Whoever ends their turn may hand it on, to a later slot (see Turns
    /// handed on in MVP36.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub handed_on: bool,
    /// What is left of a turn: for a player, of each of theirs taking
    /// part; for the GM, of whoever's turn it is (see Turns for players in
    /// docs/page/playing.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<TurnLeft>,
}

/// What is left of one entity's turn: each budget which fills again as its
/// turn starts, an attribute with a `refill` on `engine.turn_started`, which
/// is a number, not hidden, and which the viewer may see, e.g. a fifth edition game's
/// actions, bonus actions, movement and reactions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnLeft {
    pub entity: EntityId,
    pub budgets: Vec<TurnBudget>,
}

/// One budget of a turn, as it is now, and the most it fills again to, if
/// that is a number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnBudget {
    pub attribute: String,
    pub label: String,
    pub left: Decimal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameTime {
    pub now: u64,
    /// In the game's words, e.g. "3 rounds", or "8 hours" where it declares
    /// larger units.
    pub text: String,
    /// The same, with every unit which is not nought, e.g.
    /// "1 hour, 4 minutes and 5 rounds", for a tooltip.
    #[serde(default)]
    pub exact: String,
    /// The game's smallest unit, in the singular, e.g. "round", which
    /// `now` counts.
    #[serde(default)]
    pub unit: String,
    /// The game's larger units, smallest first, each with how many of the
    /// smallest it holds, so a client says an amount of time as the game
    /// does, e.g. a route's (see Time in docs/dsl/time.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub larger: Vec<TimeUnit>,
}

/// One of the game's larger units of time: `{"unit": "hour", "of": 600}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeUnit {
    pub unit: String,
    pub of: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptSummary {
    /// The Timeline entry which raised it, needed to answer it (see
    /// `Game::answer_prompt`).
    pub id: u64,
    /// Whose decision it is, if the viewer can see them. If not, `null`,
    /// and `reaction` is empty, as "Something" must carry nothing else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor: Option<EntityId>,
    pub reaction: String,
    pub question: String,
    /// e.g. "Waiting for Uugh: Duck? ..."
    pub waiting: String,
    /// What a yes chooses, each as the next input of an action is given
    /// (see A choice in a reaction in docs/engine/rolls.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<NextInput>,
    /// For a throw of a player's own dice, the dice it wants the faces of,
    /// in order (see Real dice in docs/engine/randomness.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dice: Vec<ThrowDie>,
    /// Only the GM may answer it, as when accepting a throw (see Own dice
    /// in docs/engine/randomness.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gm: bool,
    /// It cannot be answered no, only yes with what it chooses: the page has no No for it
    /// (see Required reactions in docs/dsl/rolls.md). Missing from servers before API 1.342.0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// Who answers it, as far as is known: `gm`, for what no seat plays or
    /// commands and for a Prompt which is the GM's alone; `player`, for
    /// what a seat plays or commands whose holder the server named in `by`;
    /// empty where it is not known (a seat nobody is known to hold, or a
    /// Prompt whose actor the viewer cannot see). The engine does not know
    /// who holds a seat, so it fills `seat` and `gm`, and the server the
    /// rest (see Who answers in ENGINE.md). Missing from servers before API
    /// 1.308.0.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answers: String,
    /// The seat which plays or commands the one it waits on, if the viewer
    /// can see them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<EntityId>,
    /// The name of the seat's holder, which only the server knows: left
    /// out where the engine is used with no server, or the holder has no name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// A die a throw wants the face of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThrowDie {
    /// e.g. `d20`, `d[boost]`
    pub die: String,
    pub sides: u32,
    /// For a declared die, what each face shows, e.g. `2 hit`, in order:
    /// a face is given by its place here, from 1. Empty for `NdM`, whose
    /// faces are its numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<String>,
}

/// The ending a scenario ended with, as the table is told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndingSummary {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_aloud: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewards: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeRequestSummary {
    pub amount: u64,
    /// e.g. "1 round"
    pub text: String,
    pub reasons: Vec<String>,
    /// Who asked for it, each once, in the order they first did, by the
    /// names the viewer may see: one they cannot see is left out. Empty for
    /// time no one's action asked for. Missing from servers before API
    /// 1.231.0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked_by: Vec<String>,
    /// The viewer's own character is one who asked, which a player's page
    /// uses to tell them the answer. Missing from servers before API 1.231.0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yours: bool,
    /// Asked for at length on purpose, so the GM is not asked to be sure.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub long: bool,
    /// The GM has held it: no time passes until they approve it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
}

impl<S: Storage> Game<S> {
    pub fn summary(&self) -> Summary {
        self.summary_for(self.player())
    }

    /// The summary as `viewer` is told it.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "summary", skip_all)
    )]
    pub fn summary_as(&self, viewer: Viewer) -> Summary {
        let mut summary = self.summary_seen(viewer);
        summary.tick = self.seen_tick(summary.tick, viewer);
        summary.last_entry = self.seen_entry(summary.last_entry, viewer);
        if let Some(prompt) = &mut summary.prompt {
            prompt.id = self.seen_entry(prompt.id, viewer);
        }
        summary
    }

    /// What became of something, as `viewer` is told it.
    pub fn outcome_as(&self, outcome: Outcome, viewer: Viewer) -> Outcome {
        match outcome {
            Outcome::Accepted { tick } => Outcome::Accepted {
                tick: self.seen_tick(tick, viewer),
            },
            Outcome::Passing { tick, amount, text } => Outcome::Passing {
                tick: self.seen_tick(tick, viewer),
                amount,
                text,
            },
            // It waits on a Prompt, which each viewer reads for themselves.
            Outcome::Waiting { question } => Outcome::Waiting {
                question: self.waiting_as(viewer).unwrap_or(question),
            },
            // The reason may name what they cannot see, or quote the GM's
            // rules, so a player is told only that it halted.
            Outcome::Halted { .. } if !viewer.gm => Outcome::Halted {
                reason: crate::game::HALTED_FOR_PLAYERS.to_string(),
            },
            // Refused as it waits, in the words the GM reads, which may name
            // what the viewer cannot see, e.g. by a chapter's event
            Outcome::Rejected { reason }
                if !viewer.gm && self.waiting().is_some_and(|w| w == reason) =>
            {
                Outcome::Rejected {
                    reason: self.waiting_as(viewer).unwrap_or(reason),
                }
            }
            other => other,
        }
    }

    /// The Prompt a number from `summary_as` means, if it is the one waiting.
    pub fn prompt_seen_as(&self, number: u64, viewer: Viewer) -> Option<u64> {
        let waiting = self.prompt_id()?;
        (self.seen_entry(waiting, viewer) == number).then_some(waiting)
    }

    /// The summary for a client playing `viewer`.
    pub fn summary_for(&self, viewer: Option<EntityId>) -> Summary {
        self.summary_seen(Viewer::player(viewer))
    }

    /// The seat which plays `actor` or commands it, if one does.
    fn answering_seat(&self, actor: EntityId) -> Option<EntityId> {
        let world = self.world();
        world.seats().into_iter().find(|seat| {
            world
                .playing(*seat)
                .is_some_and(|played| played == actor || self.commanding(played).contains(&actor))
        })
    }

    /// The Prompt waiting, as `viewer` reads it: what they cannot see of it
    /// is only "Something", and they are given nothing to know it by.
    fn prompt_as(&self, viewer: Viewer) -> Option<PromptSummary> {
        let (prompt, id, waiting) = (self.prompt()?, self.prompt_id()?, self.waiting_as(viewer)?);
        let seen = self.can_see(prompt.key.actor, viewer);
        let seat = self.answering_seat(prompt.key.actor);
        Some(PromptSummary {
            id,
            actor: seen.then_some(prompt.key.actor),
            reaction: if seen {
                prompt.key.reaction.clone()
            } else {
                String::new()
            },
            question: self.render_for(&prompt.question, viewer),
            waiting,
            inputs: prompt
                .inputs
                .iter()
                .map(|i| NextInput {
                    name: i.name.clone(),
                    kind: "choose".into(),
                    label: i
                        .label
                        .as_ref()
                        .map_or_else(|| i.name.clone(), |l| self.render_for(l, viewer)),
                    count: i.count,
                    min: (i.several && i.count.is_none()).then_some(i.min),
                    max: if i.several && i.count.is_none() {
                        i.max
                    } else {
                        None
                    },
                    repeat: i.repeat,
                    asks: false,
                    options: i
                        .options
                        .iter()
                        .map(|o| InputOption {
                            label: self.render_for(&o.label, viewer),
                            input: Input::of(&o.value),
                            note: o.note.as_ref().map(|n| self.render_for(n, viewer)),
                            ask: o.ask.as_ref().map(|n| self.render_for(n, viewer)),
                        })
                        .collect(),
                })
                .collect(),
            dice: prompt
                .dice
                .iter()
                .map(|d| ThrowDie {
                    die: d.text(),
                    sides: d.sides,
                    faces: d
                        .die
                        .as_deref()
                        .and_then(|name| self.definition().die_faces(name))
                        .unwrap_or_default()
                        .iter()
                        .map(face_text)
                        .collect(),
                })
                .collect(),
            gm: prompt.gm,
            required: prompt.required,
            answers: if prompt.gm || (seen && seat.is_none()) {
                "gm".to_string()
            } else {
                String::new()
            },
            seat: seen.then_some(seat).flatten(),
            by: None,
        })
    }

    /// Everything here is read as `viewer` reads it, as it is stored apart
    /// from who is looking (see Who sees what in docs/engine/maps.md).
    fn summary_seen(&self, viewer: Viewer) -> Summary {
        let world = self.world();
        let has_time = self.definition().system.time.is_some();
        let levels_due = self.levels_due_seen(viewer);
        let commands = match viewer.character {
            Some(c) if !viewer.watching => self.commanding(c),
            _ => Vec::new(),
        };
        let mut errors = if viewer.gm { levels_due.1 } else { Vec::new() };
        let left = self.turn_left_seen(viewer, &commands, &mut errors);
        Summary {
            tick: *world.tick,
            system: self.definition().system.id.clone(),
            scenario: self.definition().scenario.id.clone(),
            chapter: world.chapter,
            chapter_event: self.chapter_event_waiting(),
            session: self.world.session,
            layers: self
                .definition()
                .layers
                .iter()
                .filter(|l| !l.over)
                .map(|l| l.id.clone())
                .collect(),
            last_entry: self.last_entry(),
            time: has_time.then(|| GameTime {
                now: *world.time.now,
                text: self.time_elapsed(*world.time.now),
                exact: self.time_exact(*world.time.now),
                unit: self.time_unit(),
                larger: self.time_units(),
            }),
            player: viewer.character,
            commands,
            watching: viewer.watching,
            aside: (world.seats.iter())
                .filter(|s| s.aside)
                .map(|s| s.entity)
                .collect(),
            gm: match crate::game::gm_mode(self.definition(), self.world()) {
                GmMode::Auto => "auto",
                GmMode::Manual => "manual",
            }
            .into(),
            rules_play: world
                .rules_play
                .iter()
                .copied()
                .filter(|id| self.can_see(*id, viewer))
                .collect(),
            accept_dice: world.accept_dice,
            time_runs: world.time_runs,
            prompt: self.prompt_as(viewer),
            asks: self.open_asks(viewer).len(),
            ask_requests: self.ask_requests(viewer).len(),
            time_request: self.time_request().map(|r| TimeRequestSummary {
                amount: r.amount,
                text: self.time_amount(r.amount),
                reasons: r
                    .reasons
                    .iter()
                    .map(|m| self.render_for(m, viewer))
                    .collect(),
                asked_by: r
                    .asked_by
                    .iter()
                    .filter(|id| self.can_see(**id, viewer))
                    .map(|id| self.render_for(&vec![crate::timeline::Segment::Entity(*id)], viewer))
                    .collect(),
                yours: !viewer.watching
                    && viewer.character.is_some_and(|c| r.asked_by.contains(&c)),
                long: r.long,
                held: r.held,
            }),
            passing: self.passing(),
            ended: self
                .world()
                .ended
                .as_ref()
                .map(|m| self.render_for(m, viewer)),
            ending: self.ending().map(|e| EndingSummary {
                name: e.name,
                label: e.label,
                read_aloud: e.read_aloud,
                rewards: e.rewards,
            }),
            turns: self.world().time.turns.as_ref().map(|turns| {
                let name = |id| vec![crate::timeline::Segment::Entity(id)];
                TurnSummary {
                    order: turns
                        .slots
                        .iter()
                        .map(|s| {
                            // A slot of something unseen is kept, so the
                            // turn is not skipped without a word, but named
                            // in plain words, with nothing to know it by
                            if self.can_see(s.rolled_by, viewer) {
                                self.render_for(&name(s.rolled_by), viewer)
                            } else {
                                "An unseen creature".to_string()
                            }
                        })
                        .collect(),
                    current: turns.current,
                    next: crate::game::next_up(self.definition(), self.world(), turns),
                    who: self
                        .turn_of()
                        .into_iter()
                        .filter(|id| self.can_see(*id, viewer))
                        .collect(),
                    slots: turns
                        .slots
                        .iter()
                        .map(|s| Some(s.rolled_by).filter(|id| self.can_see(*id, viewer)))
                        .collect(),
                    places: {
                        let mine = viewer
                            .character
                            .and_then(|c| self.world().map_of(self.definition(), c));
                        turns
                            .slots
                            .iter()
                            .enumerate()
                            .filter_map(|(slot, s)| {
                                let map = self
                                    .world()
                                    .map_of(self.definition(), s.rolled_by)
                                    .filter(|_| self.can_see(s.rolled_by, viewer))?;
                                (viewer.gm || Some(map) != mine).then(|| TurnPlace {
                                    slot,
                                    map,
                                    name: viewer.gm.then(|| self.name(map)),
                                })
                            })
                            .collect()
                    },
                    down: turns
                        .slots
                        .iter()
                        .map(|s| s.rolled_by)
                        .filter(|id| self.can_see(*id, viewer) && self.reading().is_down(*id))
                        .collect(),
                    participants: turns
                        .participants
                        .iter()
                        .map(|(id, _)| *id)
                        .filter(|id| self.can_see(*id, viewer))
                        .collect(),
                    held: self
                        .held()
                        .into_iter()
                        .filter(|h| self.can_see(h.who, viewer))
                        .collect(),
                    handed_on: self
                        .definition()
                        .system
                        .turns
                        .as_ref()
                        .is_some_and(|t| t.handed_on),
                    left,
                }
            }),
            last_encounter: if viewer.gm {
                crate::game::last_encounter_label(self.definition(), self.world())
            } else {
                None
            },
            free_move: self.free_move_is(),
            clocks: self.clocks_seen(viewer),
            numbered: self.numbered_seen(viewer),
            levels_due: levels_due.0,
            errors,
        }
    }

    /// What is left of a turn, as `viewer` is told it: for a player, of
    /// their character and what it commands, each taking part; for the GM,
    /// of whoever's turn it is. A budget which cannot be read is left out,
    /// and said to the GM.
    fn turn_left_seen(
        &self,
        viewer: Viewer,
        commands: &[EntityId],
        errors: &mut Vec<String>,
    ) -> Vec<TurnLeft> {
        let Some(turns) = self.world().time.turns.as_ref() else {
            return Vec::new();
        };
        let ids: Vec<EntityId> = if viewer.gm {
            self.turn_of()
        } else if viewer.watching {
            Vec::new()
        } else {
            viewer
                .character
                .into_iter()
                .chain(commands.iter().copied())
                .filter(|id| turns.participants.iter().any(|(p, _)| p == id))
                .collect()
        };
        let eval = self.eval();
        let mut left = Vec::new();
        for id in ids {
            let Some(entity) = self.world().entity(id) else {
                continue;
            };
            let mut budgets = Vec::new();
            for a in self.definition().attributes_of(&entity.entity_type) {
                let each_turn = self.definition().refills_each_turn(a);
                if !each_turn || a.hidden || !self.sees_attribute(a.visible.as_ref(), id, viewer) {
                    continue;
                }
                let label = a.label.clone().unwrap_or_else(|| a.name.clone());
                let now = eval.attribute(None, id, &a.name);
                let most = crate::game::refill_to(&eval, a, id);
                match (now, most) {
                    (Ok(Value::Number(now)), Ok(most)) => budgets.push(TurnBudget {
                        attribute: a.name.clone(),
                        label,
                        left: now,
                        most: match most {
                            Some(Value::Number(n)) => Some(n),
                            _ => None,
                        },
                    }),
                    // A budget which is no number, e.g. a flag, is not one to count
                    (Ok(_), Ok(_)) => {}
                    (Err(e), _) | (_, Err(e)) => {
                        if viewer.gm {
                            errors.push(format!(
                                "{label} of {}: {}",
                                self.name(id),
                                self.error_text(&e)
                            ));
                        }
                    }
                }
            }
            if !budgets.is_empty() {
                left.push(TurnLeft {
                    entity: id,
                    budgets,
                });
            }
        }
        left
    }

    /// The seats with a level due which `viewer` is told of: each one, for
    /// the GM, and their own, for a player. A seat whose character was not
    /// made by the choice process cannot run the advancement, so has none.
    /// With the mistakes met in the advancement's `available`, each said.
    fn levels_due_seen(&self, viewer: Viewer) -> (Vec<EntityId>, Vec<String>) {
        let (mut due, mut errors) = (Vec::new(), Vec::new());
        if self.definition().advancement.is_none() {
            return (due, errors);
        }
        let seats = self.seats().into_iter();
        for id in seats.filter(|id| viewer.gm || viewer.character == Some(*id)) {
            if self.seat_choices(id).is_none() {
                continue;
            }
            match self.level_due(id) {
                Ok(true) => due.push(id),
                Ok(false) => {}
                Err(e) => errors.push(format!(
                    "Whether {} has a level due: {}",
                    self.name(id),
                    self.error_text(&e)
                )),
            }
        }
        (due, errors)
    }

    /// The numbered names of what `viewer` can see, in entity order. One an
    /// Status renames has no number to hide, so is left out.
    fn numbered_seen(&self, viewer: Viewer) -> Vec<NumberedName> {
        let reading = self.reading();
        let eval = reading.eval();
        self.world()
            .entities
            .iter()
            .filter_map(|e| {
                let n = e.number?;
                if !self.can_see(e.id, viewer) {
                    return None;
                }
                let name = eval.name(e.id).ok()?;
                let plain = name.strip_suffix(&format!(" {n}"))?.to_string();
                Some(NumberedName { name, plain })
            })
            .collect()
    }
}

/// What a declared die's face shows: its number and its symbols, or `blank`.
fn face_text(face: &charming_rpg_dsl::dice::Face) -> String {
    let said: Vec<String> = face
        .value
        .map(|v| v.to_string())
        .into_iter()
        .chain(face.symbols.iter().cloned())
        .collect();
    if said.is_empty() {
        "blank".into()
    } else {
        said.join(" ")
    }
}

/// A clock, as the page shows it: "The alarm, 2 of 6".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClockSummary {
    pub name: String,
    pub label: String,
    pub filled: String,
    pub segments: String,
}

impl<S: Storage> Game<S> {
    /// The clocks `viewer` may see: each with no `visible` is the GM's
    /// alone, and the rest are as it says (see Clocks in MVP36.md).
    pub fn clocks_seen(&self, viewer: Viewer) -> Vec<ClockSummary> {
        let reading = self.reading();
        let eval = reading.eval();
        let looking = viewer
            .character
            .map_or(crate::world::Value::Null, crate::world::Value::Entity);
        let scope = crate::eval::Scope::new().with("viewer", looking);
        self.definition()
            .clocks
            .iter()
            .filter(|c| {
                viewer.gm
                    || c.visible
                        .as_ref()
                        .is_some_and(|v| eval.condition(v, &scope).unwrap_or(false))
            })
            .map(|c| ClockSummary {
                name: c.name.clone(),
                label: eval
                    .text(&c.label, &scope)
                    .unwrap_or_else(|_| c.name.clone()),
                filled: self
                    .world()
                    .clocks
                    .get(&c.name)
                    .copied()
                    .unwrap_or(charming_rpg_dsl::decimal::Decimal::ZERO)
                    .to_string(),
                segments: eval
                    .eval(&c.segments, &scope)
                    .map(|v| eval.value_text(&v))
                    .unwrap_or_default(),
            })
            .collect()
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}
