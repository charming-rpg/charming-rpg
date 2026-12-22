//! The in-process API (see The engine's API in docs/engine/worlds.md) and the tick loop (see Evaluation in
//! docs/features/evaluation.md, as simplified for the MVP).

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use charming_rpg_dsl::model::GameDefinition;

use crate::eval::{Eval, EvalError};
use crate::reading::Reading;
use crate::storage::{Clock, Storage, StorageError};
use crate::timeline::{Answerer, Entry, EntryKind, Lifecycle, Message, Segment};
use crate::view::Viewer;
use crate::world::{EntityId, Inputs, Location, Value, World};

mod abilities;
mod actions;
pub use actions::ModifierOption;
mod ask_requests;
mod asks;
#[cfg(not(target_arch = "wasm32"))]
mod assets;
mod chapter;
mod commands;
mod create;
mod decide;
mod decks;
mod edits;
mod effects;
mod endings;
mod gm_asks;
mod grants;
mod hands;
mod inputs;
mod library;
pub(crate) mod log;
mod map_edits;
mod origins;
mod pages;
pub use pages::Counts as PageCounts;
pub use spans::Fullness;
mod play;
mod prepared;
mod preview;
mod ready;
#[cfg(not(target_arch = "wasm32"))]
mod recipe_rolls;
mod recipes;
mod rewards;
mod roll;
mod routes;
mod run;
mod sessions;
mod setup;
mod sheets;
mod sites;
mod spans;
mod starting;
mod sustain;
mod tables;
mod tick;
mod time;
mod triggers;
mod turns;
mod undo;
mod walk;
mod zones;

pub use abilities::AbilityView;
pub(crate) use abilities::{draft_abilities, grant_held, uses_left};
pub use ask_requests::{AskRequestModel, AskRequestOffer};
pub use asks::{AskOffer, OpenAskModel, TogetherCount};
pub use chapter::{ChapterReport, CharacterReach, EndingNamed};
pub use commands::{
    CommandOffer, EncounterOffer, EventOffer, KindOffer, ParamKind, ParamOffer, PlaceOffer,
    TriggerOffers,
};
pub use decide::DecidableGrade;
pub use endings::EndingOffer;
pub use gm_asks::{AskFor, AskedLately, CardShown, DeckOffer, MAX_LATELY, MAX_REASON, SeenBy};
pub(crate) use gm_asks::{ask_label, gm_ask, is_gm_ask};
pub use grants::GrantView;
pub use inputs::{Choosing, InputOption, NextInput};
pub use library::{CharacterFit, ReturnedCharacter};
pub use prepared::{
    PreparedCreature, PreparedEncounter, PreparedStart, StandIn, Tier, Weighed, Worth, worth_label,
};
pub(crate) use prepared::{last_encounter_label, last_encounter_worth};
pub use ready::{HeldView, ReadyOffer, RefusedTurn, TurnHelp};
pub use recipes::{QuestionOffer, RecipeOffer, recipe_offers_in};
pub use rewards::{
    NewDefinition, NewField, NewOffer, OwnOffer, RewardOffer, RewardOffers, ToOffer,
};
pub use sessions::{SessionAnswer, SessionPlayer, SessionQuestion};
pub(crate) use setup::add_entities;
use setup::build_world;
pub use sites::{site_found, site_target};
pub use tables::{RandomTable, RowEncounter};
pub(crate) use tick::refill_to;
pub use time::{Passing, TimeCheck};
pub(crate) use triggers::{
    ANY_IN_A_SEAT, any_of_type, cells_it_would_set_off, cells_of, made_on_the_page, name_in_words,
    spent_for_all,
};
pub use turns::gm_mode;
pub(crate) use turns::next_up;
pub use undo::{MAX_RULES_TURNS, RulesTurn, Undoable};

/// The most Passes a tick may run before it is halted (see Errors while running in
/// docs/engine/ticks.md).
pub const PASS_LIMIT: u32 = 100;

/// How many of the last Passes' rules are reported when the limit is reached.
const REPORTED_PASSES: u32 = 10;

/// What a player is told of a halted tick: its reason may name what they
/// cannot see, or quote the GM's rules (see Errors while running in docs/engine/ticks.md).
pub const HALTED_FOR_PLAYERS: &str =
    "the game's rules hit a problem, so that did not happen. The GM can see what it was.";

/// What an action's reason starts with where the game's own rules have an
/// error, which names a file and a line.
pub const ERROR_PREFIX: &str = "Error: ";

/// What a player is told of an action whose rules have an error: not the
/// error, which names the server's files, but that the GM can see it.
pub const BROKEN_FOR_PLAYERS: &str = "cannot be taken now: the game has an error; tell the GM";

/// The most units of Game Time the automatic GM passes for one player action,
/// including time requested while that time passes (see Time passing in
/// docs/engine/time.md).
pub const AUTO_TIME_LIMIT: u64 = 100;

/// The most units of Game Time the GM passes at once without saying they are
/// sure: the automatic GM's limit (see Time passing in docs/engine/time.md).
pub const SURE_TIME_LIMIT: u64 = AUTO_TIME_LIMIT;

/// The most units of Game Time which pass at once, even when the GM is sure,
/// so a typing mistake cannot keep a world busy for hours. A request for more
/// is an error where it is made (see Time passing in docs/engine/time.md).
pub const MAX_TIME_AT_ONCE: u64 = 10_000;

/// The most units of Game Time a long request, asked for at length on
/// purpose (`long = true`), may be for: a week or a month of rounds. It is
/// answered once and passes in parts, and it is as much as a typing mistake
/// may keep a world busy with (see Time passing in docs/engine/time.md).
pub const MAX_LONG_TIME: u64 = 1_000_000;

/// How deeply rolls may be made inside the moments of other rolls, e.g. a
/// reaction which rolls (see The roll's moment in docs/engine/rolls.md).
pub const ROLL_DEPTH_LIMIT: usize = 10;

#[derive(Debug)]
pub enum GameError {
    /// The world's file could not be written.
    Storage(StorageError),
    /// The world's file could not be read, as it was opened.
    Read(StorageError),
    /// The game could not be set up, e.g. an error evaluating a starting value.
    Setup(String),
    /// The next chapter cannot start, for these reasons (see Chapters in docs/engine/worlds.md).
    Chapter(Vec<String>),
}

impl std::fmt::Display for GameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameError::Storage(e) => write!(f, "could not save the game: {e}"),
            GameError::Read(e) => write!(f, "could not read the game: {e}"),
            GameError::Setup(e) => f.write_str(e),
            GameError::Chapter(problems) => f.write_str(&problems.join(" ")),
        }
    }
}

impl std::error::Error for GameError {}

impl From<StorageError> for GameError {
    fn from(e: StorageError) -> Self {
        GameError::Storage(e)
    }
}

/// One entry in the list of actions: an action with its chosen inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionOption {
    pub action: String,
    pub inputs: Inputs,
    /// What the client must add, by input, for an action listed with none
    /// (see Inputs from a client in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wants: BTreeMap<String, WantedInput>,
    pub label: String,
    /// Why the action cannot be taken, if it cannot, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    /// The same, as a message, for the Timeline when the action is refused.
    #[serde(skip)]
    pub(crate) reason: Option<Message>,
    /// Who takes it, if not the seat's own character: an entity the seat
    /// commands (see Commanded entities in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<EntityId>,
    /// Where in its list an earlier option is the same choice, e.g. a card
    /// held twice, which a client can show as one (see Actions which are the
    /// same choice in docs/engine/worlds.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<usize>,
    /// A few words beside it, from the `option_note` of the input which
    /// lists it, e.g. "Neutral" for a target (see Several inputs in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Whether the game calls it housekeeping, which a client folds out of a
    /// fight's list (see Actions in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub housekeeping: bool,
    /// Whether the game keeps it in sight, which a client lists above the
    /// fold of what costs no part of the turn (see Actions in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_sight: bool,
    /// A question to ask before taking it, from the `option_ask` of the
    /// input which lists it (see Several inputs in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    /// What the actor pays, as far as it is known as it is listed, in the
    /// order the action writes its `costs`, so a client can group actions by
    /// what they cost in a turn (see Actions listed by what they cost in
    /// docs/engine/worlds.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub costs: Vec<ActionCost>,
}

/// One cost of an action, as it is listed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionCost {
    /// The attribute paid from.
    pub attribute: String,
    /// Its label, e.g. "Bonus actions".
    pub label: String,
    /// How much of it, a whole or part of a number.
    pub amount: charming_rpg_dsl::decimal::Decimal,
    /// Where it is among the budgets which fill again as a turn starts (the
    /// attributes with a `refill` on `engine.turn_started`, in the order the
    /// game lists them), if it is one of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<usize>,
}

/// What a client is asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WantedInput {
    /// `path`, `point` or `area`.
    pub kind: String,
    /// `"time"` for a path whose cost is Game Time, to be said as time,
    /// e.g. "3 hours" (see Inputs from a client in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<String>,
    /// What the module needs to preview it (see Map previews in docs/page/maps.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::previews::Plan>,
    /// True if it reads what cannot be sent, so only the server's `reach`,
    /// `area` and `choices` can preview it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub server: bool,
    /// True for an area which asks a question before it is taken, from its
    /// `ask`, which only the server's `area` can work out (see Inputs from a
    /// client in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asks: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    Accepted {
        tick: u64,
    },
    Rejected {
        reason: String,
    },
    /// The tick was rolled back, because of an error or the Pass limit.
    Halted {
        reason: String,
    },
    /// The tick stopped at a Prompt, and waits for an answer (see Rolls in docs/engine/rolls.md).
    Waiting {
        question: String,
    },
    /// Accepted, and a stretch of time is passing, a part at a time, after
    /// tick `tick`: `amount` units, `text` in the game's words. How far it
    /// has got, and how it ends, are told as it goes (see Time passing in
    /// docs/engine/time.md).
    Passing {
        tick: u64,
        amount: u64,
        text: String,
    },
}

/// Words which match a name: all of it, or else the start of each word,
/// e.g. "tree" or "tree bra" for "Tree branch". Lower case words match any
/// case.
pub fn words_match(words: &[String], name: &str) -> bool {
    let name: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
    !words.is_empty()
        && words
            .iter()
            .all(|w| name.iter().any(|x| x.starts_with(w.as_str())))
}

pub struct Game<S: Storage> {
    /// Shared, so a copy of the game for a preview, or a server reading it
    /// for a request, shares the definitions and does not copy them.
    pub(crate) game: std::sync::Arc<GameDefinition>,
    pub(crate) world: World,
    /// The Timeline: its newest entries held, the rest read from storage
    /// as asked for (see The Timeline in memory in docs/engine/timeline.md).
    timeline: crate::reads::Kept<crate::entries::Entries, { crate::reads::part::TIMELINE }>,
    storage: S,
    clock: Box<dyn Clock>,
    /// The entries of a run stopped at a Prompt, which are not committed.
    stopped_run: Vec<Entry>,
    /// A stretch of time passing, its ticks held to be stored together as
    /// it ends (see `pass_time`).
    held: Option<time::Held>,
    /// Whether a long stretch of time passes in parts (see `set_parts`).
    in_parts: bool,
    /// The stretch of time passing in parts, between its parts (see
    /// `pass_part`).
    stretch: Option<time::Stretch>,
    /// Whether a stretch of time with nothing in it passes in one step (see
    /// `jump_quiet`). On, but for a test comparing it with each unit passed.
    jumping: bool,
    /// How many units of time have passed in one step, not run, since this
    /// game was made (see `jump_quiet`).
    jumped: u64,
    /// Errors a view found, with the tick it found them in, not yet
    /// recorded: a read records nothing, so they wait for something to be
    /// done (see `note_errors`). Never stored.
    noted: Vec<(u64, String)>,
    /// Lines of sight, kept in memory and never stored (see `sight`).
    pub(crate) sight: std::cell::RefCell<crate::sight::SightCache>,
    /// What only the GM may know was recorded, never stored.
    secrets: std::cell::RefCell<crate::timeline::Secrets>,
    /// Each seat's page, kept until something it read changes (see
    /// `kept_page`). Never stored.
    pages: std::cell::RefCell<pages::Pages>,
}

impl<S: Storage> Game<S> {
    /// The world as it is now, to read (see `Reading`).
    pub fn reading(&self) -> Reading<'_> {
        Reading {
            game: &self.game,
            world: &self.world,
            timeline: &self.timeline,
            stored: &self.storage,
            sight: &self.sight,
            secrets: &self.secrets,
        }
    }

    /// Creates a new world from checked definitions, and stores it, with a
    /// random seed taken from the clock.
    pub fn create(
        game: GameDefinition,
        storage: S,
        clock: Box<dyn Clock>,
    ) -> Result<Self, GameError> {
        let seed = clock.now();
        Self::create_with(game, storage, clock, seed, false)
    }
    /// Creates a new world with a chosen random seed, so its rolls can be
    /// repeated exactly (e.g. for tests and transcripts), including after a
    /// restart.
    pub fn create_seeded(
        game: GameDefinition,
        storage: S,
        clock: Box<dyn Clock>,
        seed: u64,
    ) -> Result<Self, GameError> {
        Self::create_with(game, storage, clock, seed, true)
    }
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "create world", skip_all)
    )]
    fn create_with(
        game: GameDefinition,
        storage: S,
        clock: Box<dyn Clock>,
        seed: u64,
        fixed: bool,
    ) -> Result<Self, GameError> {
        // Its characters made by choices, worked out (see Characters made by
        // choices in docs/dsl/scenarios.md)
        #[cfg(not(target_arch = "wasm32"))]
        let game = {
            #[cfg(feature = "trace")]
            let _span = tracing::info_span!("work out choices").entered();
            let mut game = game;
            crate::draft::work_out_choices(&mut game).map_err(GameError::Setup)?;
            game
        };
        #[cfg(feature = "trace")]
        let build = tracing::info_span!("build world").entered();
        let mut world = build_world(&game, seed)?;
        #[cfg(feature = "trace")]
        drop(build);
        world.seed_fixed = fixed;
        let entry = |id, kind| Entry {
            id,
            tick: 0,
            pass: 0,
            sequence: 0,
            time: clock.now(),
            actor: "engine".into(),
            cause: None,
            target: None,
            apart: Some(Vec::new()),
            present: Vec::new(),
            kind,
        };
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut entries = vec![
            entry(
                1,
                EntryKind::Lifecycle {
                    what: Lifecycle::WorldCreated,
                },
            ),
            entry(2, EntryKind::Seed { seed }),
        ];
        // The house rules it is made with (see Content Layers in docs/dsl/content-layers.md),
        // which the browser's module never has
        #[cfg(not(target_arch = "wasm32"))]
        {
            let layers = crate::timeline::LayerUsed::of(&game);
            if !layers.is_empty() {
                entries.push(entry(3, EntryKind::LayersChanged { layers }));
            }
        }
        let mut made = Game {
            game: game.into(),
            world,
            timeline: crate::entries::Entries::new(entries).into(),
            storage,
            clock,
            stopped_run: Vec::new(),
            held: None,
            in_parts: false,
            stretch: None,
            jumping: true,
            jumped: 0,
            noted: Vec::new(),
            sight: Default::default(),
            secrets: Default::default(),
            pages: Default::default(),
        };
        #[cfg(feature = "trace")]
        let memory = tracing::info_span!("start memory").entered();
        let mut world = made.world.clone();
        // What each seat can see at the start, which is where memory starts.
        if let Some(last) = made.timeline.last().cloned() {
            let remembered = made.remember_after(&mut world, &last);
            made.timeline.extend(remembered);
        }
        made.world = world;
        #[cfg(feature = "trace")]
        drop(memory);
        made.storage
            .create(&made.game, &made.world, made.timeline.held())?;
        #[cfg(feature = "trace")]
        let starting = tracing::info_span!("start world").entered();
        made.give_granted(1)?;
        // If this halts, the Timeline says why, and the GM can run it again.
        made.run_chapter_event_automatically()?;
        #[cfg(feature = "trace")]
        drop(starting);
        Ok(made)
    }
    /// Resumes a stored world.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "resume", skip_all)
    )]
    pub fn resume(storage: S, clock: Box<dyn Clock>) -> Result<Self, GameError> {
        Self::resume_holding(storage, clock, crate::entries::HELD_ENTRIES)
    }
    /// Resumes a stored world holding `hold` of its newest entries in
    /// memory, at least one if it has any, where `resume` holds 10,000: for
    /// a test of what it reads from storage, which a few held make it read.
    pub fn resume_holding(
        mut storage: S,
        clock: Box<dyn Clock>,
        hold: usize,
    ) -> Result<Self, GameError> {
        let holding = hold.max(1);
        let (game, world) = storage.load_world().map_err(GameError::Read)?;
        // The Timeline read once, for what is looked up across it, and only
        // its newest entries held
        let mut index = crate::entries::Index::default();
        let mut secrets = crate::timeline::Secrets::default();
        let mut held = std::collections::VecDeque::new();
        let mut count = 0;
        storage
            .each_entry(&mut |e| {
                index.note(&e);
                secrets.read_entry(&e);
                count += 1;
                if held.len() == holding {
                    held.pop_front();
                }
                held.push_back(e);
            })
            .map_err(GameError::Read)?;
        let timeline = crate::entries::Entries::opened(count - held.len(), held.into(), index);
        let mut g = Game {
            game: game.into(),
            world,
            timeline: timeline.into(),
            storage,
            clock,
            stopped_run: Vec::new(),
            held: None,
            in_parts: false,
            stretch: None,
            jumping: true,
            jumped: 0,
            noted: Vec::new(),
            sight: Default::default(),
            secrets: secrets.into(),
            pages: Default::default(),
        };
        // One resume need not follow another with nothing between, so a
        // world opened and closed again and again does not grow its Timeline
        let resumed = |e: &Entry| {
            matches!(
                e.kind,
                EntryKind::Lifecycle {
                    what: Lifecycle::GameResumed
                }
            )
        };
        if !g.timeline.last().is_some_and(resumed) {
            let entry = g.entry(
                &Actor::Engine,
                None,
                None,
                EntryKind::Lifecycle {
                    what: Lifecycle::GameResumed,
                },
            );
            g.storage.append(std::slice::from_ref(&entry))?;
            g.timeline.push(entry);
        }
        Ok(g)
    }
    pub fn definition(&self) -> &GameDefinition {
        self.reading().definition()
    }
    /// The definitions, shared and not copied.
    pub fn shared_definition(&self) -> std::sync::Arc<GameDefinition> {
        std::sync::Arc::clone(&self.game)
    }
    pub fn world(&self) -> &World {
        self.reading().world()
    }
    /// The whole Timeline, oldest first: borrowed if the world holds it
    /// all, read from where it is stored if not (see The Timeline in
    /// memory in docs/engine/timeline.md).
    pub fn timeline(&self) -> Result<std::borrow::Cow<'_, [Entry]>, GameError> {
        Ok(self.timeline.after(0, &self.storage)?)
    }
    /// The entries the world holds in memory: the newest, and every one
    /// recorded since it was opened, oldest first.
    pub fn held_timeline(&self) -> &[Entry] {
        self.timeline.held()
    }
    /// The newest entry's id, or 0 if there is none.
    pub fn last_entry(&self) -> u64 {
        self.timeline.last().map_or(0, |e| e.id)
    }
    /// Entry `id` of the Timeline, if there is one.
    pub fn find_entry(&self, id: u64) -> Result<Option<Entry>, GameError> {
        Ok(self
            .timeline
            .get(id, &self.storage)?
            .map(std::borrow::Cow::into_owned))
    }
    pub fn storage(&self) -> &S {
        &self.storage
    }
    /// What the first seat plays, as the TTY has only that.
    pub fn player(&self) -> Option<EntityId> {
        let first = self.seats().first().copied()?;
        self.world.playing(first)
    }
    /// The seats in play, in the world's order (see Players and seats in docs/engine/seats.md). A seat is
    /// the entity it is named for, whatever it plays for now. One set aside
    /// is not among them.
    pub fn seats(&self) -> Vec<EntityId> {
        self.reading().seats()
    }
    /// Every seat of the world, those set aside too, in its order. Who
    /// holds a seat reads these, as a player keeps a seat set aside.
    pub fn all_seats(&self) -> Vec<EntityId> {
        self.world.all_seats()
    }
    /// What the seats play, in seat order (see Swap and possession in docs/engine/seats.md).
    pub fn played(&self) -> Vec<EntityId> {
        self.reading().played()
    }
    /// What a seat plays, or nothing.
    pub fn playing(&self, seat: EntityId) -> Option<EntityId> {
        self.world.playing(seat)
    }
    /// Who an entry says acted: the character, or the GM acting for it.
    fn acted_by(&self, character: Option<EntityId>, by: Answerer) -> Actor {
        match (by, character.and_then(|id| self.world.entity(id))) {
            (Answerer::Player, Some(e)) => e.key.clone().map_or(Actor::User, Actor::Character),
            (Answerer::Player, None) => Actor::User,
            (Answerer::Gm, _) => Actor::Gm,
            (Answerer::Rules, _) => Actor::Rules,
        }
    }
    /// The end of scenario message, once the scenario has ended.
    pub fn ended(&self) -> Option<String> {
        self.world.ended.as_ref().map(|m| self.render(m))
    }
    pub(crate) fn eval(&self) -> Eval<'_> {
        self.reading().eval()
    }
    pub fn name(&self, id: EntityId) -> String {
        self.reading().name(id)
    }
    /// What an entity is, in its own text: its description, worked out as
    /// it is read now, or nothing where it has none or cannot be said (see
    /// Items in PAGE.md).
    pub fn description(&self, id: EntityId) -> String {
        self.eval().description(id).unwrap_or_default()
    }
    /// Reads an attribute, as an expression would.
    pub fn attribute(&self, id: EntityId, attr: &str) -> Result<Value, EvalError> {
        self.eval().attribute(None, id, attr)
    }
    pub fn by_key(&self, key: &str) -> Option<EntityId> {
        self.world.by_key(key).map(|e| e.id)
    }
    /// Entities whose current name matches `name`, ignoring case and extra
    /// spaces. If none match exactly, entities whose name contains every word
    /// of `name` (e.g. "tree" for "Tree branch").
    pub fn find_by_name(&self, name: &str) -> Vec<EntityId> {
        self.matching(name, self.world.things().map(|e| e.id).collect())
    }
    /// Like `find_by_name`, but only what the player character could look at
    /// (see `nearby`).
    pub fn find_nearby(&self, name: &str) -> Vec<EntityId> {
        self.matching(name, self.nearby())
    }
    /// `find_nearby`, for one character.
    pub fn find_nearby_for(&self, character: EntityId, name: &str) -> Vec<EntityId> {
        self.matching(name, self.nearby_for(character))
    }
    /// What the player character could look at: itself, where it is, what
    /// is there, and what it carries, in entity order.
    pub fn nearby(&self) -> Vec<EntityId> {
        self.player()
            .map_or_else(Vec::new, |player| self.nearby_for(player))
    }
    /// What a character could look at (see `nearby`), of what it can see.
    pub fn nearby_for(&self, player: EntityId) -> Vec<EntityId> {
        let mut near = vec![player];
        near.extend(self.world.contents(player).map(|e| e.id));
        if let Some(place) = self
            .world
            .entity(player)
            .and_then(|e| e.location.as_ref())
            .map(Location::parent)
        {
            near.push(place);
            near.extend(self.world.contents(place).map(|e| e.id));
        }
        near.sort();
        near.dedup();
        near.retain(|id| self.can_see(*id, Viewer::player(Some(player))));
        near
    }
    fn matching(&self, name: &str, candidates: Vec<EntityId>) -> Vec<EntityId> {
        let words = |s: &str| {
            s.split_whitespace()
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        };
        let wanted = words(name);
        if wanted.is_empty() {
            return Vec::new();
        }
        let names: Vec<(EntityId, Vec<String>)> = candidates
            .into_iter()
            .map(|id| (id, words(&self.name(id))))
            .collect();
        let exact: Vec<EntityId> = names
            .iter()
            .filter(|(_, n)| *n == wanted)
            .map(|(id, _)| *id)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        names
            .iter()
            .filter(|(_, n)| {
                wanted
                    .iter()
                    .all(|w| n.iter().any(|x| x.starts_with(w.as_str())))
            })
            .map(|(id, _)| *id)
            .collect()
    }
    /// A reaction as a thing named, not asked: its label without the
    /// trailing question mark, "Cast Shield" for "Cast Shield?", or, where
    /// its label needs more than itself to be said, its key as words.
    pub fn reaction_name(&self, key: &str) -> String {
        self.reaction_label(key)
            .unwrap_or_else(|| key.replace('_', " "))
    }
    /// A reaction's label without the trailing question mark, if it can be
    /// said with nothing more than itself.
    fn reaction_label(&self, key: &str) -> Option<String> {
        self.game
            .reactions
            .iter()
            .find(|r| r.name == key)
            .and_then(|r| self.eval().text(&r.label, &crate::eval::Scope::new()).ok())
            .map(|label| label.trim().trim_end_matches('?').trim_end().to_string())
            .filter(|label| !label.is_empty())
    }
    /// A reaction answered, as the Event Log names it: its label, or where
    /// that needs the act it answers (Counterspell's names the spell), the
    /// question it asked, if that is a question, without its question mark.
    pub(super) fn reaction_answered(
        &self,
        key: &str,
        prompted: Option<u64>,
        viewer: Viewer,
    ) -> String {
        if let Some(label) = self.reaction_label(key) {
            return label;
        }
        let asked = prompted
            .and_then(|id| self.timeline.get(id, &self.storage).ok().flatten())
            .and_then(|e| match &e.kind {
                EntryKind::Prompted { reaction, question } if reaction == key => {
                    Some(self.render_for(question, viewer))
                }
                _ => None,
            })
            .map(|q| q.trim().to_string())
            // Only a question named as a thing: "Cast Counterspell on ...?"
            .filter(|q| q.ends_with('?'))
            .map(|q| q.trim_end_matches('?').trim_end().to_string())
            .filter(|q| !q.is_empty());
        asked.unwrap_or_else(|| key.replace('_', " "))
    }
    /// Where an entity is, in words, e.g. "Outside" or "Uugh's hand".
    pub fn whereabouts(&self, id: EntityId) -> String {
        match self.world.entity(id).and_then(|e| e.location.as_ref()) {
            Some(l) => match l.holder() {
                // The slot as words ("origin feat"), not as the game keys it
                Some(h) => {
                    let of = self.world.entity(l.parent()).map_or("", |p| &p.entity_type);
                    format!(
                        "{} {}",
                        possessive(&self.name(l.parent())),
                        self.game.holder_phrase(of, h)
                    )
                }
                None => self.name(l.parent()),
            },
            None => "nowhere".into(),
        }
    }
    /// Keeps errors from a view, to be recorded by `record_noted` as
    /// something is next done, as reading the world records nothing (see
    /// Errors while running in docs/engine/ticks.md).
    pub fn note_errors(&mut self, errors: &[String]) {
        let tick = *self.world.tick;
        self.noted.retain(|(t, _)| *t == tick);
        for message in errors {
            if !self.noted.iter().any(|(_, m)| m == message) {
                self.noted.push((tick, message.clone()));
            }
        }
    }
    /// Records the errors views found in this tick, before something is
    /// done. Those found in an earlier tick are let go, as the world they
    /// were found in has changed, and a view of this one finds them again.
    pub fn record_noted(&mut self) -> Result<(), GameError> {
        // Kept for once time has passed, as nothing is recorded meanwhile
        if self.stretch.is_some() {
            return Ok(());
        }
        let tick = *self.world.tick;
        let noted: Vec<String> = std::mem::take(&mut self.noted)
            .into_iter()
            .filter(|(t, _)| *t == tick)
            .map(|(_, m)| m)
            .collect();
        self.record_errors(&noted)
    }
    /// Records errors from a view on the Timeline (see Errors while running in
    /// docs/engine/ticks.md), once per tick for each different error.
    pub fn record_errors(&mut self, errors: &[String]) -> Result<(), GameError> {
        for message in errors {
            let already = self
                .timeline
                .back(&self.storage)
                .map_while(Result::ok)
                .take_while(|e| e.tick == *self.world.tick)
                .any(|e| matches!(&e.kind, EntryKind::Error { message: m } if m == message));
            if already {
                continue;
            }
            let entry = self.entry(
                &Actor::Engine,
                None,
                None,
                EntryKind::Error {
                    message: message.clone(),
                },
            );
            self.storage.append(std::slice::from_ref(&entry))?;
            self.timeline.push(entry);
        }
        Ok(())
    }
    /// Writes a message as text, filling in every entity's name. For the
    /// GM and the Timeline: anything for a player goes through `render_for`.
    pub fn render(&self, message: &Message) -> String {
        self.render_for(message, Viewer::everything())
    }
    /// A message as `viewer` reads it: an entity they cannot see is only
    /// "Something", "Something unseen" where it starts a sentence which goes
    /// on ("Something unseen yields"), or "An unseen creature" where it owns
    /// what follows ("An unseen creature's turn", not "Something's turn").
    pub fn render_for(&self, message: &Message, viewer: Viewer) -> String {
        let mut out = String::new();
        // Whether what was written last was a name ending in `s`, which a
        // following "'s" gives the apostrophe alone ("Temple guards' turn")
        let mut plural = false;
        for (at, s) in message.iter().enumerate() {
            let named = matches!(s, Segment::Entity(_) | Segment::Named(..));
            let text = match s {
                Segment::Text(t) if plural && t.starts_with("'s") => format!("'{}", &t[2..]),
                Segment::Text(t) => t.clone(),
                // Words for the GM alone
                Segment::Gm(said) if viewer.gm => self.render_for(said, viewer),
                Segment::Gm(_) => String::new(),
                // Words for the GM and the player of what was asked alone
                Segment::Told(id, said) if viewer.gm || self.may_answer(viewer, *id) => {
                    self.render_for(said, viewer)
                }
                Segment::Told(..) => String::new(),
                Segment::Entity(id) if self.can_see(*id, viewer) => self.name(*id),
                Segment::Named(id, name) if self.can_see(*id, viewer) => name.clone(),
                // Gone since, such as a potion drunk: its name as it was
                // written, to those who see what held it
                Segment::Named(id, name) if self.gone_but_seen(*id, viewer) => name.clone(),
                Segment::Entity(_) | Segment::Named(..) => {
                    // Capital only where a sentence starts
                    let starts = at == 0
                        || matches!(message.get(at - 1), Some(Segment::Text(t)) if t.trim_end().ends_with('.'));
                    match message.get(at + 1) {
                        Some(Segment::Text(t)) if t.starts_with("'s") => {
                            if starts {
                                "An unseen creature"
                            } else {
                                "an unseen creature"
                            }
                        }
                        // A name which starts a sentence which goes on is
                        // what does something: "Something unseen yields"
                        Some(_) if starts => "Something unseen",
                        _ => "Something",
                    }
                    .into()
                }
            };
            plural = named && text.ends_with(['s', 'S']);
            out.push_str(&text);
        }
        out
    }
    /// Whether an entity since removed was seen by `viewer`: the GM sees
    /// all, and a player what held it, if they see that, such as a potion
    /// in the pack of the one who drank it. Something nothing held, such
    /// as a creature hidden on a map, stays "Something" to players.
    fn gone_but_seen(&self, id: EntityId, viewer: Viewer) -> bool {
        if self.world.entity(id).is_some() {
            return false;
        }
        if viewer.gm {
            return true;
        }
        self.timeline.removed_from(id).is_some_and(|holder| {
            self.world.entity(holder).is_some() && self.can_see(holder, viewer)
        })
    }
    /// A value as the Timeline writes it, e.g. `"far"`, `[54, 62]`,
    /// `{advantage = 1, disadvantage = 0}`.
    pub fn read_text(&self, v: &Value) -> String {
        self.eval().read_text(v)
    }
    /// An evaluation error, with the DSL file and line which caused it.
    pub fn error_text(&self, e: &EvalError) -> String {
        self.reading().error_text(e)
    }
    /// Adds what each seat sees now to what it remembers, as a tick, restart,
    /// undo or chapter is kept. Sight changes no result, so a mistake in it
    /// stops nothing: memory is left as it was, and the mistake is given back
    /// as an error entry to follow `last`. A seat whose senses cannot be
    /// worked out sees nothing, and the entry says why.
    pub(super) fn remember_after(&self, world: &mut World, last: &Entry) -> Vec<Entry> {
        let error = self.remembering(world, last);
        let after = error.as_ref().unwrap_or(last).clone();
        let found = self.found_after(world, &after);
        error.into_iter().chain(found).collect()
    }

    fn remembering(&self, world: &mut World, last: &Entry) -> Option<Entry> {
        let (blind, failed) = match self.remember(world) {
            Ok(blind) => (blind, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let mut said: Vec<String> = failed
            .iter()
            .map(|e| {
                format!(
                    "What each seat sees could not be remembered: {}",
                    self.error_text(e)
                )
            })
            .collect();
        let eval = Eval::new(&self.game, world);
        for (id, e) in &blind {
            said.push(format!(
                "{} sees nothing, as what they sense could not be worked out: {}",
                eval.name_or_error(*id),
                self.error_text(e)
            ));
        }
        if said.is_empty() {
            return None;
        }
        let message = said.join(". ");
        let mut entry = self.entry(
            &Actor::Engine,
            Some(last.id),
            None,
            EntryKind::Error { message },
        );
        entry.id = last.id + 1;
        entry.tick = last.tick;
        Some(entry)
    }
}

/// An evaluation error, with the DSL file and line which caused it.
pub(crate) fn error_text(game: &GameDefinition, e: &EvalError) -> String {
    match e.span.and_then(|s| game.sources.location(s)) {
        Some(loc) => {
            let text = format!(
                "{} (at {}:{}:{})",
                e.message, loc.path, loc.line, loc.column
            );
            crate::trace::content_error(&text);
            text
        }
        None => e.message.clone(),
    }
}

impl<'a> Reading<'a> {
    pub fn definition(&self) -> &'a GameDefinition {
        self.game
    }

    pub fn world(&self) -> &'a World {
        self.world
    }

    /// The Timeline, its newest entries held (see `Entries`).
    pub(crate) fn entries(&self) -> &'a crate::entries::Entries {
        self.timeline
    }

    /// The seats in play, in the world's order (see Players and seats in docs/engine/seats.md). A seat is
    /// the entity it is named for, whatever it plays for now.
    pub fn seats(&self) -> Vec<EntityId> {
        self.world.seats()
    }

    /// What the seats play, in seat order (see Swap and possession in docs/engine/seats.md).
    pub fn played(&self) -> Vec<EntityId> {
        self.world.played()
    }

    pub(crate) fn eval(&self) -> Eval<'a> {
        Eval::new(self.game, self.world)
    }

    /// An entity's name, or as it was when removed, if it is gone.
    pub fn name(&self, id: EntityId) -> String {
        self.name_or_gone(id)
    }

    /// An evaluation error, with the DSL file and line which caused it.
    pub fn error_text(&self, e: &EvalError) -> String {
        error_text(self.game, e)
    }
}
