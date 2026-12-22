//! The game world's state: entities, where they are, and their stored
//! attributes. Derived Attributes are not stored; they are calculated when read
//! (see eval/mod.rs).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{BlockKind, GameDefinition};
use serde::{Deserialize, Serialize};

use crate::reads::{Kept, part};
use crate::timeline::{Answerer, StatusEnd};

mod edits;
mod entities;
mod inputs;
mod prompts;

pub use edits::{
    Edit, FogChange, LayerChange, LayerSettings, MapSettings, NewBarrier, NewMark, NewSite,
    NewTrigger, NewWall, SeatChange, SiteChange, TriggerChange, TriggerDoes, TriggerWho,
};
pub use entities::{Entities, Entity, EntityId, EntityIter, Location, Placement, Value};
pub(crate) use inputs::pair;
pub use inputs::{Input, Inputs, input_values};
pub use prompts::{
    ACCEPT_THROW, Answer, Prompt, PromptInput, PromptKey, PromptOption, THROW, WantedDie,
    answer_values, check_faces, dice_text, judge_answer,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub entities: Entities,
    pub tick: Kept<u64, { part::TICK }>,
    /// The end of scenario message, once the scenario has ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<crate::timeline::Message>,
    /// The ending it ended with, if any (see Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<String>,
    /// The ending this chapter follows from: the one the last chapter
    /// reached, or the one the GM chose as it started, by its key, read as
    /// `previous_ending()`; none in the first chapter, or after one which
    /// ended with none (see Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub previous_ending: Option<String>,
    /// The last value of each `becomes` condition, keyed by rule or watcher
    /// and entity, for edge detection.
    pub becomes: Kept<BTreeMap<String, bool>, { part::BECOMES }>,
    /// The random number generator's seed, chosen when the world was created.
    pub seed: u64,
    /// The generator's current state (see rng.rs).
    #[serde(default)]
    pub rng: Kept<u64, { part::RNG }>,
    /// Whether the seed was chosen (e.g. with `--seed`), so a restart replays
    /// the same rolls. Otherwise a restart picks a new seed.
    #[serde(default)]
    pub seed_fixed: bool,
    /// Game Time, and what waits for it (see Time in docs/engine/time.md).
    pub time: Time,
    /// A tick stopped at a Prompt, waiting for an answer (see Prompts and stopped ticks in docs/engine/rolls.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    /// Which scenario of this world is being played, from 1 (see Chapters in docs/engine/worlds.md).
    pub chapter: u64,
    /// The session being played, or the last one ended; none until the GM
    /// starts the first, so a world which never does plays as it did (see
    /// Sessions in docs/engine/seats.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Session>,
    /// Who came to each session, oldest first, as the GM said (see
    /// Attendance in docs/engine/seats.md). A rule reads it only by `present()`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub attendance: Vec<Attendance>,
    /// Whether `engine.chapter_started` has yet to run for this chapter, for
    /// a GM who chooses when (see Chapters in docs/engine/worlds.md).
    #[serde(default)]
    pub chapter_event: bool,
    /// The segments each clock has filled, by name; none, nothing (see
    /// Clocks in MVP36.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub clocks: BTreeMap<String, Decimal>,
    /// The prepared encounters which have been started, by name (see The
    /// `encounter` block in MVP44.md).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub prepared_started: BTreeSet<String>,
    /// The prepared encounters whose treasure the GM has given, by name,
    /// until one is started again (see Encounters in DSL.md).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub treasure_given: BTreeSet<String>,
    /// The prepared encounters which made up the Encounter which ended last,
    /// each as it started; none if it was started by hand, or none has ended
    /// (see `last_encounter_label` in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_encounter: Vec<PreparedRun>,
    /// The maps with positions, which are this world's own copies (see
    /// Maps in docs/engine/maps.md). One with `grid = "none"` stores nothing here.
    pub maps: BTreeMap<EntityId, crate::maps::Map>,
    /// The GM's choice of free move, if they have made one (see Free move in
    /// docs/engine/maps.md). It lasts through chapters until they change it.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_move: Option<bool>,
    /// The seats whose players roll their own dice, so every roll of what
    /// they play stops for its faces (see Own dice in docs/engine/randomness.md).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub own_dice: BTreeSet<EntityId>,
    /// Whether the GM accepts each throw a player enters before the tick
    /// goes on (see Own dice in docs/engine/randomness.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accept_dice: bool,
    /// Whether time runs while exploring: with a manual GM, outside an
    /// Encounter, each request for time is approved as it is asked (see The
    /// GM's hands free in docs/engine/gm.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub time_runs: bool,
    /// The GM's mode, if the GM has switched it; otherwise the scenario's
    /// (see The GM's mode in docs/engine/gm.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub gm: Option<charming_rpg_dsl::model::GmMode>,
    /// The characters the GM has handed to the rules, in the order handed
    /// (see The rules play a character in docs/engine/gm.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub rules_play: Vec<EntityId>,
    /// Rolls the GM has decided before they are made again: each is used by
    /// the next roll of that name by that roller, and goes (see Deciding a
    /// roll in docs/engine/gm.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decided_rolls: Vec<DecidedRoll>,
    /// Notes waiting for the GM, oldest first (see Reminders change nothing
    /// in docs/engine/maps.md). Nothing reads them, so they change no result.
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    /// What the GM has asked and is still waiting for, oldest first (see
    /// Asks in docs/dsl/asks.md). Each answer is a tick of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Asking>,
    /// What players have asked the GM to ask them, and the GM has not
    /// answered, oldest first (see Asks a player may ask for in docs/dsl/asks.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ask_requests: Vec<AskRequest>,
    /// The statuses' instances, in the order they started (see Instances in
    /// docs/engine/statuses.md). Each is an entity, which holds what it stores.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub instances: Kept<Vec<Instance>, { part::INSTANCES }>,
    /// What `create` made which is kept up, or lasts a while, in the order
    /// made (see Keeping up what was made in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub made: Vec<Made>,
    /// What made each status instance and each entity a `create` made, as
    /// `instance.origin` reads it, and as a zone acts for (see Origins in
    /// DSL.md). One made by no act, e.g. by the GM's edit, has none.
    #[serde(default, skip_serializing_if = "crate::reads::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub origins: Kept<BTreeMap<EntityId, Origin>, { part::ORIGINS }>,
    /// Who each zone's triggers have fired for, as `repeat` counts it (see
    /// Zones in docs/dsl/maps.md), in the order first fired.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub zone_spent: Vec<ZoneSpent>,
    /// The statuses zones gave, to end as their takers leave (see Zones in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub zone_given: Vec<ZoneGiven>,
    /// The statuses definitions' `grant` blocks gave, to end as they stop
    /// giving them (see What a definition gives in docs/dsl/abilities.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub grant_given: Vec<GrantGiven>,
    /// The hidden grants of each item which have been given, or revealed by
    /// the GM, by their names, so its bearer's player is told of them from
    /// then on (see Hidden until it is given in docs/dsl/abilities.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub grants_shown: BTreeMap<EntityId, BTreeSet<String>>,
    /// Where each entity lies in the ordered container it is in, lowest first
    /// (see Decks and making entities in docs/engine/decks.md). One with no place comes first, then by creation.
    /// Nothing sends this to a player.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub places: BTreeMap<EntityId, u64>,
    /// The other slots each entity fills, besides the one it is located in
    /// (see Filling several slots in docs/dsl/containers.md). An entry holds only while the
    /// entity is still in the slot it was written for.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub spans: BTreeMap<EntityId, Spread>,
    /// The world's own seats, in order: the scenario's as the world began,
    /// then any the GM added, each with whether it is set aside for now
    /// (see Seats in docs/engine/seats.md). The scenario's `players` stays as written.
    pub seats: Vec<Seat>,
    /// Seats playing something else, in the order they started (see Swap and possession in docs/engine/seats.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub plays: Vec<Playing>,
    /// The abilities entities have, in the order gained (see Abilities in docs/dsl/abilities.md). Each
    /// is an entity, on its holder, which holds its attributes.
    #[serde(default, skip_serializing_if = "crate::reads::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub abilities: Kept<Vec<Known>, { part::ABILITIES }>,
    /// The choices each seated library character was made from, and the
    /// edits applied to it here, kept beside the entity so no rule reads
    /// them (see Where a character's choices live in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub choices: BTreeMap<EntityId, crate::edit::SeatChoices>,
    /// The library character in each seat, by its id in the users' store,
    /// which says nothing of whose it is. The server holds the library to
    /// it, so the two agree after an undo, a restart or a request cut short
    /// (see Leaving a world in docs/engine/statuses.md). Nothing sends this to a player.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub library: BTreeMap<EntityId, String>,
    /// The highest number given to each name of something made to stand on
    /// a map, 1 for the first, which has none, so no number is given twice
    /// (see Names told apart in docs/engine/worlds.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub numbered: BTreeMap<String, u32>,
    /// The site each character last went in by, as its map and name, so
    /// coming out goes back there (see Sites in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub came_in_by: BTreeMap<EntityId, (EntityId, String)>,
    /// The pictures the GM has shown, by the number of the world's asset,
    /// and to whom (see Assets in a world in docs/server/api-server.md). Nothing reads them, so
    /// they change no result.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg(not(target_arch = "wasm32"))]
    pub shown: BTreeMap<u64, Showing>,
    /// Each entity's portrait, by the number of the world's asset (see
    /// Assets in a world in docs/server/api-server.md). Nothing reads them, so they change no result.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg(not(target_arch = "wasm32"))]
    pub portraits: BTreeMap<EntityId, Portrait>,
    /// The options a step of making a character is judging, each made from
    /// its definition once, apart from any world, and shared: `entity` finds
    /// them by id, but they are no part of this world, so nothing lists,
    /// holds or keeps them (see Options judged in docs/engine/characters.md). Only a draft's
    /// trial world has them.
    #[serde(skip)]
    pub stand_ins: Option<std::sync::Arc<Entities>>,
}

/// A picture the GM has shown (see Assets in a world in docs/server/api-server.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Showing {
    /// Its label as it was shown, for the Log.
    pub label: String,
    /// The seats it is shown to, or everyone.
    pub to: ShownTo,
    /// The Timeline entry which last showed it, so the newest is first.
    pub at: u64,
}

/// Who a picture is shown to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShownTo {
    Everyone,
    Seats(BTreeSet<EntityId>),
}

impl ShownTo {
    pub fn includes(&self, seat: EntityId) -> bool {
        match self {
            ShownTo::Everyone => true,
            ShownTo::Seats(seats) => seats.contains(&seat),
        }
    }
}

/// An entity's portrait: one of the world's pictures, by its number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Portrait {
    pub asset: u64,
    /// Its label as it was set, for the Timeline.
    pub label: String,
}

/// An ability an entity has (see Abilities in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Its entity, which holds its attributes.
    pub id: EntityId,
    /// Who has it.
    pub holder: EntityId,
    /// Its definition.
    pub ability: String,
    /// What it came from, if anything, with its name then, so one which has
    /// gone is still named.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<EntityId>,
    #[serde(default)]
    pub source_name: String,
    /// Granted by its source, held in a slot: it goes when that does.
    #[serde(default)]
    pub granted: bool,
    pub ready: bool,
    /// Uses spent since it last recovered.
    #[serde(default)]
    pub used: u64,
}

/// A seat of a world, the entity it is named for (see Seats in docs/engine/seats.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub entity: EntityId,
    /// Set aside by the GM: off the maps and out of the turns, keeping
    /// everything, its player keeping the seat (see A seat set aside in
    /// docs/engine/seats.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub aside: bool,
}

/// The other slots of an entity which something in `holder` fills as well.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spread {
    pub parent: EntityId,
    /// The slot the entity is in, which has the entity's location.
    pub holder: String,
    /// The other slots it fills, in the order the slot named them.
    pub also: Vec<String>,
}

/// A seat playing something other than itself, or nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playing {
    /// The Timeline entry which started it, so it is never used again.
    pub id: u64,
    pub seat: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
    /// When it ends, in Game Time, if it does by itself.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<u64>,
}

/// A use: everything one `status` or `create` effect made at once, which
/// shares a source, a sustain and when it started (see Uses in docs/engine/statuses.md, and
/// Keeping up what was made in docs/dsl/statuses.md).
#[derive(Debug, Clone, PartialEq)]
pub struct Use<'a> {
    pub id: u64,
    pub source: Option<EntityId>,
    pub sustain: Option<&'a str>,
    /// When it started, in Game Time.
    pub started: u64,
    /// When it ends, in Game Time, if it does by itself.
    pub due: Option<u64>,
    /// Every instance still going, in the order they started.
    pub instances: Vec<&'a Instance>,
    /// Every entity it made which is still there, in the order made. A use
    /// with neither left has ended.
    pub made: Vec<&'a Made>,
}

impl Use<'_> {
    /// What names the use to the engine's `end_sustain` action: its first
    /// instance, or else the first thing it made.
    pub fn handle(&self) -> Option<EntityId> {
        let instance = self.instances.first().map(|i| i.id);
        instance.or_else(|| self.made.first().map(|m| m.id))
    }
}

/// A status a definition's `grant` gave its bearer, while it holds (see
/// What a definition gives in docs/dsl/abilities.md). `instance` is the one it started, if
/// it started one rather than landing on one already there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantGiven {
    /// What gives it: the entity made from the definition.
    pub item: EntityId,
    /// The `grant` block, by its name.
    pub grant: String,
    pub bearer: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<EntityId>,
}

/// Who one zone's trigger has fired for, by what carries the zone: its
/// entity, or a status's instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneSpent {
    pub carrier: EntityId,
    pub trigger: String,
    /// Its `repeat`, so a new turn knows which to clear.
    pub repeat: charming_rpg_dsl::model::TriggerRepeat,
    pub spent: crate::maps::Spent,
}

/// A zone's `status`, given to one it reaches while they stay in it (see
/// Zones in docs/dsl/maps.md). `instance` is the one it started, if it started one rather
/// than landing on one already there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneGiven {
    pub carrier: EntityId,
    pub entity: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<EntityId>,
}

/// Where something came from: the act it was done for, as content reads
/// it as `trigger.origin` and `instance.origin` (see Origins in docs/dsl/rules.md).
/// It is what the act was, so it holds ids, and an actor or ability which
/// has gone since reads as `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// The act's Timeline entry, the same for everything it set off.
    pub id: u64,
    /// `"action"`, `"reaction"`, `"command"`, `"ask"`, `"turn"` or
    /// `"trigger"` (`charming_rpg_dsl::model::ORIGIN_KINDS`).
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<EntityId>,
    /// The action, for an action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// The ability it was taken with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<EntityId>,
}

/// The fields of an origin as content reads it (see Origins in docs/dsl/rules.md).
const ORIGIN_FIELDS: [&str; 5] = ["kind", "actor", "action", "source", "id"];

/// Whether a record is an origin, as `Origin::value` gives it, so a read of
/// one can be said in words.
pub fn is_origin(fields: &BTreeMap<String, Value>) -> bool {
    fields.len() == ORIGIN_FIELDS.len() && ORIGIN_FIELDS.iter().all(|f| fields.contains_key(*f))
}

impl Origin {
    /// The origin as content reads it, in `world` as it is now.
    pub fn value(&self, world: &World) -> Value {
        let there = |e: Option<EntityId>| {
            e.filter(|e| world.entity(*e).is_some())
                .map_or(Value::Null, Value::Entity)
        };
        let id = i64::try_from(self.id)
            .ok()
            .and_then(Decimal::from_int)
            .map_or(Value::Null, Value::Number);
        Value::Object(BTreeMap::from([
            ("kind".to_string(), Value::String(self.kind.clone())),
            ("actor".to_string(), there(self.actor)),
            (
                "action".to_string(),
                self.action
                    .as_deref()
                    .map_or(Value::Null, |a| Value::block(BlockKind::Action, a)),
            ),
            ("source".to_string(), there(self.source)),
            ("id".to_string(), id),
        ]))
    }
}

/// Something `create` made which a use keeps up, or which lasts a while
/// (see Keeping up what was made in docs/dsl/statuses.md). It goes when the use ends or
/// its time is up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// The entity made.
    pub id: EntityId,
    /// Numbered by the Timeline entry which made it, as a status's use is.
    #[serde(rename = "use")]
    pub use_id: u64,
    /// Who keeps it up, if anything, with its name then, so one which has
    /// gone is still named.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<EntityId>,
    #[serde(default)]
    pub source_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustain: Option<String>,
    /// When it was made, in Game Time.
    #[serde(default)]
    pub started: u64,
    /// When it goes, in Game Time, if it does by itself.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<u64>,
}

/// When the GM has a status end, in the turns of its target (see How one
/// ends in docs/dsl/statuses.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Until {
    /// As its target's next turn starts.
    TurnStart,
    /// As its target's turn ends, this one if it is going.
    TurnEnd,
    /// As the end of its target's next turn, as `next = true` says.
    NextTurnEnd,
}

/// An instance of a status on an entity (see Statuses in docs/dsl/statuses.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    /// Its entity, which holds what it stores.
    pub id: EntityId,
    /// The name of its `status` block.
    pub status: String,
    /// What it is on.
    pub target: EntityId,
    /// Where it came from, if anything, with its name then, so one which has
    /// gone is still named.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<EntityId>,
    #[serde(default)]
    pub source_name: String,
    /// Everything one `status` effect made at once shares a use, numbered by
    /// the Timeline entry of its first instance, and so does what its act
    /// starts later with the same sustain and source (see Uses in
    /// docs/engine/statuses.md).
    #[serde(default, rename = "use")]
    pub use_id: u64,
    /// When it started, in Game Time.
    #[serde(default)]
    pub started: u64,
    /// When it ends, in Game Time, if it does by itself.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<u64>,
    /// The bonuses it worked out as it started, which it keeps, so they are
    /// exact and can be explained (see Bonuses and final values in docs/dsl/statuses.md). A `live` one is
    /// worked out when read instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonuses: Vec<Bonus>,
    /// The sustain its use counts towards, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustain: Option<String>,
    /// Its `ends_on` blocks, by number, which let one event pass first:
    /// the end of a turn already going, with `next`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<usize>,
    /// Ends of its own, which the GM gave it as it started, after those its
    /// status declares: `waits` counts them on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends: Vec<charming_rpg_dsl::model::EndsOnDef>,
}

/// One number a status adds to, and by how much.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bonus {
    pub attribute: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stacking: Option<String>,
    pub by: Decimal,
}

/// A note waiting for the GM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    /// The Timeline entry which records it.
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<EntityId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<crate::map_view::At>,
    pub tick: u64,
    /// What happened, for the top of the note, e.g. "Uugh reached the well."
    #[serde(default)]
    pub title: String,
    /// Game Time then, e.g. `Round 4`, if the game has time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The trigger which left it, on `map`, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<u64>,
    pub note: String,
    /// A command the GM may run from it, which a rule's `remind` offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<ReminderCommand>,
}

/// A command a note offers the GM to run, and on whom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderCommand {
    pub name: String,
    pub label: String,
    pub on: Vec<EntityId>,
}

/// One asking by the GM: an ask, the values the GM gave, who is still to
/// answer, and what those who have answered gave `together` (see Asks in docs/dsl/asks.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asking {
    /// The Timeline entry which records it, which names it.
    pub entry: u64,
    pub ask: String,
    pub values: BTreeMap<String, Value>,
    /// Those still to answer, in entity order.
    pub open: Vec<OpenAsk>,
    /// Each answer's `result`, by who gave it, for `together`. Empty for an
    /// ask without `together`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<(EntityId, Value)>,
}

/// One entity's part of an asking, waiting for its answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenAsk {
    pub entity: EntityId,
    /// What its player is asked, worked out as it was asked.
    pub question: crate::timeline::Message,
    /// The Timeline entry which opened it, which names it to clients.
    #[serde(default)]
    pub opened: u64,
}

/// A tick stopped at a Prompt. Its progress is not kept: it is run again
/// from its start, with the answers given so far.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stopped {
    pub start: TickStart,
    pub answers: Vec<Answer>,
    pub prompt: Prompt,
    /// For a unit of time, the units still to pass after it, and the answer
    /// to the request which they belong to.
    pub then_time: u64,
    /// How far each walk had got, for what viewers read while it waits. The
    /// world keeps them where the tick found them, as it is run again from
    /// its start, and no rule reads this (see `Game::shown_position`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub walked: BTreeMap<EntityId, Point>,
}

/// Who came to one session, as the GM said as it started, or changed since
/// (see Attendance in docs/engine/seats.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attendance {
    pub session: u64,
    /// When it started, in real time, milliseconds since 1970, for its date
    /// alone: no rule reads it.
    pub started: u64,
    pub people: Vec<Attending>,
    /// The GMs who ran it, by the server's id for them, as the one who
    /// started it, or as the GM said since. Empty where none was said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ran: Vec<String>,
}

/// A member of the world at a session, by the server's id for them, which
/// says nothing of who they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attending {
    pub member: String,
    pub here: Here,
    /// The seat they hold, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<EntityId>,
    /// Who plays their seat while they are away, if the GM said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered: Option<Cover>,
}

impl Attending {
    /// Whether their seat was at the table: they came, or the GM or another
    /// member played it for them.
    pub fn at_table(&self) -> bool {
        self.here != Here::Away || matches!(self.covered, Some(Cover::Gm | Cover::Member { .. }))
    }
}

/// Whether a member came to a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Here {
    Present,
    /// Came part way through, which counts as coming.
    Late,
    Away,
}

/// Who plays an away member's seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    Gm,
    /// Another member, by the server's id for them.
    Member {
        member: String,
    },
    /// Nobody: the seat sits the session out, set aside (see A seat set
    /// aside in docs/engine/seats.md).
    SatOut,
}

/// A session of play, by its number from 1 (see Sessions in docs/engine/seats.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub number: u64,
    /// Whether it is being played; else it has ended, and the world is
    /// between it and the next, when only downtime is taken.
    pub open: bool,
}

impl World {
    /// Whether the world is between two sessions, when only downtime is
    /// offered or taken.
    pub fn between_sessions(&self) -> bool {
        self.session.is_some_and(|s| !s.open)
    }
}

/// An outcome the GM decided for a roll not yet made again (see Deciding a
/// roll in docs/engine/gm.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecidedRoll {
    pub roller: EntityId,
    pub roll: String,
    pub succeeded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<String>,
}

/// What started a tick, so it can be run again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TickStart {
    Action {
        action: String,
        inputs: BTreeMap<String, Value>,
        /// The character acting.
        #[serde(skip_serializing_if = "Option::is_none")]
        actor: Option<EntityId>,
        /// Who is acting for it. Missing, likewise, means the player.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        by: Option<Answerer>,
        /// The inputs as they go on the Timeline.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        recorded: Inputs,
    },
    /// Something done to the order of turns.
    Turns {
        command: TurnCommand,
        #[serde(skip_serializing_if = "Option::is_none")]
        character: Option<EntityId>,
        by: Answerer,
    },
    /// The GM runs a command on each of `on`, with `values` (see Commands
    /// in docs/engine/gm.md).
    Command {
        command: String,
        on: Vec<EntityId>,
        values: BTreeMap<String, Value>,
        /// Whether the GM runs it secretly (see Secret rolls in docs/engine/visibility.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    /// The GM asks `on` with `values` (see Asks in docs/dsl/asks.md).
    Ask {
        ask: String,
        on: Vec<EntityId>,
        values: BTreeMap<String, Value>,
        /// Whether the GM asks secretly, so each is answered at once, with
        /// the inputs the GM chose for it, or else the first options.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        inputs: BTreeMap<EntityId, Inputs>,
    },
    /// An answer to the asking recorded at `asked`, for `entity`, with what
    /// was chosen.
    Answer {
        asked: u64,
        entity: EntityId,
        inputs: Inputs,
        by: Answerer,
        /// Whether its rolls are thrown with the player's own dice, each
        /// throw stopping the tick for its faces (see Real dice in
        /// docs/engine/randomness.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_hand: bool,
    },
    /// The GM withdraws `entity`'s part of the asking at `asked`.
    Withdraw { asked: u64, entity: EntityId },
    /// A player asks the GM to ask `entity` for `ask`, choosing `values`
    /// of it (see Asks a player may ask for in docs/dsl/asks.md).
    AskRequest {
        ask: String,
        entity: EntityId,
        values: BTreeMap<String, Value>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
        by: Answerer,
    },
    /// The GM answers the request recorded at `request`.
    AskRequestAnswer {
        request: u64,
        answer: AskRequestAnswer,
    },
    /// A unit of time passing, caused by the GM's answer `cause`.
    Time { cause: u64 },
    /// `engine.chapter_started`, for the chapter which began at `cause`.
    Chapter { by: String, cause: u64 },
    /// What definitions' `grant` blocks give, as the world or the chapter
    /// which began at `cause` starts (see What a definition gives in
    /// DSL.md).
    Grants { cause: u64 },
    /// The GM ends the scenario, with one of its endings or none (see
    /// Endings in docs/dsl/scenarios.md).
    End { ending: Option<String> },
    /// The GM gives the treasure of a prepared encounter (see Encounters in
    /// DSL.md).
    Treasure { encounter: String },
    /// The GM rolls on a random table, in the open or secretly (see Random
    /// tables in docs/dsl/tables.md). The module rolls on none.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    TableRoll {
        table: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    /// The GM starts the next session, with who is here (see Sessions in docs/engine/seats.md, and
    /// Attendance in ENGINE.md).
    SessionStart {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attendance: Vec<Attending>,
        /// The GMs running it, by the server's id for them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ran: Vec<String>,
    },
    /// The GM ends the session, counting it for each of `played`.
    SessionEnd { played: Vec<EntityId> },
    /// Going into `site` of `map`, to the map `to`, or coming out of it
    /// onto `at`, for `who`, the first the one who went (see Sites in docs/dsl/maps.md).
    Site {
        map: EntityId,
        site: String,
        to: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Point>,
        who: Vec<EntityId>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        out: bool,
        by: Answerer,
    },
    /// These statuses end, as what they are on, or come from, is leaving.
    Leaving {
        statuses: Vec<(String, EntityId)>,
        /// These seats' `play`s end with them.
        plays: Vec<u64>,
        how: StatusEnd,
    },
}

impl TickStart {
    /// What started the tick, as its span says (see Traces, logs and
    /// metrics in docs/server/api-server.md).
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            TickStart::Action { .. } => "action",
            TickStart::Turns { .. } => "turns",
            TickStart::Command { .. } => "command",
            TickStart::Ask { .. } => "ask",
            TickStart::Answer { .. } => "answer",
            TickStart::Withdraw { .. } => "withdraw",
            TickStart::AskRequest { .. } | TickStart::AskRequestAnswer { .. } => "ask request",
            TickStart::Time { .. } => "time",
            TickStart::Chapter { .. } => "chapter",
            TickStart::Grants { .. } => "grants",
            TickStart::End { .. } => "end",
            TickStart::Treasure { .. } => "treasure",
            TickStart::TableRoll { .. } => "table",
            TickStart::SessionStart { .. } | TickStart::SessionEnd { .. } => "session",
            TickStart::Site { .. } => "site",
            TickStart::Leaving { .. } => "leaving",
        }
    }
}

/// What can be asked of the order of turns, outside an action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TurnCommand {
    /// Turns start, with these taking part, or as the rules choose (see Who is in an Encounter in docs/engine/turns.md).
    Start {
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        with: Option<Vec<EntityId>>,
    },
    Stop,
    /// A prepared encounter starts: its creatures, but those left out, made
    /// or moved into its place, and turns start with them and `with`, or as
    /// the rules choose (see The `encounter` block in MVP44.md).
    StartPrepared {
        encounter: String,
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        with: Option<Vec<EntityId>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        leave_out: Vec<String>,
        /// How many of a creature the GM chose, in place of its `count`
        /// or its points, by its name.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        counts: BTreeMap<String, u32>,
    },
    /// The turn is over.
    End,
    /// The turn is over, and handed on to one yet to act this round (see
    /// Turns handed on in MVP36.md).
    HandOn {
        next: EntityId,
    },
    /// The rules take the turn (see Who takes a turn nobody plays in docs/engine/turns.md).
    Rules,
    /// Someone joins part way through, rolling for a slot of their own.
    Join {
        who: EntityId,
    },
    /// Someone leaves, and their slot goes.
    Leave {
        who: EntityId,
    },
    /// A slot, by who rolled it, moves to after another, or first.
    Move {
        slot: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        after: Option<EntityId>,
    },
    /// The current slot goes after a later one (see The order of turns in docs/engine/turns.md).
    Delay {
        after: EntityId,
    },
    /// The GM brings a slot up now, as a surprise opener: it takes the
    /// current place, and whoever was up comes straight after it.
    Now {
        slot: EntityId,
    },
    /// The GM gives someone an action, whoever's turn it is.
    Give {
        who: EntityId,
    },
    /// The GM takes back an action given and not taken.
    TakeBack {
        who: EntityId,
    },
    /// The GM refuses an action asked out of turn, which `who` asked.
    Refuse {
        who: EntityId,
        action: String,
    },
    /// Whoever's turn it is holds an action, to take when a `ready` block's
    /// trigger happens (see Readied actions in docs/engine/turns.md).
    Ready {
        who: EntityId,
        action: String,
        inputs: Inputs,
        ready: String,
    },
    /// The GM has a held action taken now.
    Fire {
        who: EntityId,
    },
}

/// Game Time, the request waiting for the GM, and the Queue.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Time {
    pub now: Kept<u64, { part::NOW }>,
    #[serde(skip_serializing_if = "crate::reads::is_none")]
    pub request: Kept<Option<TimeRequest>, { part::REQUEST }>,
    /// Scheduled events, in the order they were scheduled.
    pub queue: Kept<Vec<Scheduled>, { part::QUEUE }>,
    /// The order of turns, while there is one (see Turns and Encounters in docs/engine/turns.md).
    #[serde(skip_serializing_if = "crate::reads::is_none")]
    pub turns: Kept<Option<Turns>, { part::TURNS }>,
    /// The next id for an entity made while playing, so that no id is used
    /// twice.
    pub next_entity: Kept<u64, { part::NEXT_ENTITY }>,
}

/// One place in the order of turns. Who may fill it is whoever has its `side`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub rolled_by: EntityId,
    pub side: String,
    pub total: Decimal,
    /// What put it where it is, where the turns say what orders them: first
    /// to last, the highest first. Where they do not, the order is its total.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rank: Vec<Decimal>,
    /// Why it is there, as the turns say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked: Option<String>,
    /// Whether Initiative was rolled for it. A participant the turns' roll
    /// says (with its `when`) does not roll has a `total` of 0, which is not
    /// shown, and is placed by its rank alone.
    #[serde(default = "rolled_slot", skip_serializing_if = "is_rolled")]
    pub rolled: bool,
}

fn rolled_slot() -> bool {
    true
}

fn is_rolled(rolled: &bool) -> bool {
    *rolled
}

impl Slot {
    /// What orders it among the slots: its rank, or else its total.
    pub fn key(&self) -> Vec<Decimal> {
        if self.rank.is_empty() {
            vec![self.total]
        } else {
            self.rank.clone()
        }
    }
}

/// Where a round of turns has got to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Turns {
    pub slots: Vec<Slot>,
    /// Everyone taking part, with their side, in entity order.
    pub participants: Vec<(EntityId, String)>,
    /// The slot whose turn it is. Past the last, the round is over.
    pub current: usize,
    /// Who has taken a turn this round.
    pub acted: Vec<EntityId>,
    /// Who has taken this slot, once someone has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filler: Option<EntityId>,
    /// Actions counted in this slot.
    pub actions: u64,
    /// Those the GM gave an action to, out of turn, not yet taken (see
    /// Accommodating players in docs/engine/gm.md).
    #[serde(default)]
    pub granted: Vec<EntityId>,
    /// Actions held, waiting for a trigger, in the order they were held (see
    /// Readied actions in docs/engine/turns.md).
    #[serde(default)]
    pub held: Vec<Held>,
    /// The prepared encounters which began it, or joined it, each as it
    /// started, for what it was worth once it ends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<PreparedRun>,
}

/// A prepared encounter as it started: what was left out, and how many of
/// each creature made from a definition came, rolled or set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedRun {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leave_out: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub counts: BTreeMap<String, u32>,
}

/// An action a character holds, with its inputs, until a `ready` block's
/// trigger happens or their next turn starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub who: EntityId,
    pub action: String,
    pub inputs: Inputs,
    pub ready: String,
}

/// A player's request to the GM, to ask them for a roll of their choosing,
/// not yet answered (see Asks a player may ask for in docs/dsl/asks.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskRequest {
    /// The Timeline entry of the request, which names it.
    pub entry: u64,
    pub ask: String,
    /// The character to be asked.
    pub entity: EntityId,
    /// What the player chose of the ask's parameters.
    pub values: BTreeMap<String, Value>,
    /// What the player said it is for, e.g. who it is about.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// How the GM answers a player's request for an ask.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AskRequestAnswer {
    /// The GM asks, with these values for every parameter.
    Approved { values: BTreeMap<String, Value> },
    /// The GM does not ask, saying why if they like.
    Refused {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        reason: String,
    },
}

/// Requests for time not yet answered, combined into one, for the largest
/// amount asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeRequest {
    pub amount: u64,
    pub reasons: Vec<crate::timeline::Message>,
    /// Who asked, each once, in the order they first did: the entities whose
    /// actions added to it. Empty for a request no one's action made, and in
    /// a world stored before it was kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked_by: Vec<EntityId>,
    /// The Timeline entry of the request which asked for the most.
    pub cause: u64,
    /// Whether that request was for time asked for at length on purpose,
    /// such as a rest, which the automatic GM passes however long. False
    /// in a world stored before it was kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub long: bool,
    /// Whether the GM has held it: it waits, in sight, until they approve it
    /// or pass time, and the automatic GM leaves it alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Whether every request in it is the turns' own, asking for the round
    /// which has just ended to pass, so it goes with the encounter.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    /// Each request which was combined into it, in the order they came, so
    /// that one withdrawn (see `unschedule` in docs/dsl/effects.md) leaves the rest as
    /// they asked. Empty in a world stored before it was kept, where the
    /// fields above are the one request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Ask>,
}

/// One request for time, as it was made, within a `TimeRequest`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub amount: u64,
    pub reason: Option<crate::timeline::Message>,
    pub asked_by: Option<EntityId>,
    /// The Timeline entry of this request.
    pub cause: u64,
    pub long: bool,
    pub round: bool,
    /// What `unschedule` withdraws it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Value>,
}

/// An event waiting on the Queue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scheduled {
    pub due: u64,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    pub args: BTreeMap<String, Value>,
    /// The Timeline entry which scheduled it.
    pub cause: u64,
    /// The act it was scheduled for, which it is emitted for when it is
    /// due (see Origins in docs/dsl/rules.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// What `unschedule` cancels it by, if it was given one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Value>,
}

impl World {
    /// The first Game Time at which something comes due: a status or
    /// something made ending, a seat's playing ending, or a scheduled
    /// event. Nothing is until then which time alone brings about.
    pub fn next_due(&self) -> Option<u64> {
        let instances = self.instances.iter().filter_map(|i| i.due);
        let made = self.made.iter().filter_map(|m| m.due);
        let plays = self.plays.iter().filter_map(|p| p.due);
        let queue = self.time.queue.iter().map(|s| s.due);
        instances.chain(made).chain(plays).chain(queue).min()
    }

    /// A world with nothing in it, at its first chapter.
    pub(crate) fn empty(seed: u64) -> World {
        World {
            seed,
            rng: Kept::new(seed),
            seed_fixed: false,
            entities: Entities::default(),
            tick: Kept::new(0),
            ended: None,
            ending: None,
            previous_ending: None,
            becomes: Kept::new(BTreeMap::new()),
            time: Time::default(),
            stopped: None,
            chapter: 1,
            chapter_event: false,
            session: None,
            attendance: Vec::new(),
            clocks: BTreeMap::new(),
            prepared_started: BTreeSet::new(),
            treasure_given: BTreeSet::new(),
            last_encounter: Vec::new(),
            maps: BTreeMap::new(),
            free_move: None,
            own_dice: BTreeSet::new(),
            accept_dice: false,
            time_runs: false,
            gm: None,
            rules_play: Vec::new(),
            decided_rolls: Vec::new(),
            reminders: Vec::new(),
            asks: Vec::new(),
            ask_requests: Vec::new(),
            instances: Kept::new(Vec::new()),
            made: Vec::new(),
            origins: Kept::new(BTreeMap::new()),
            zone_spent: Vec::new(),
            zone_given: Vec::new(),
            grant_given: Vec::new(),
            grants_shown: BTreeMap::new(),
            plays: Vec::new(),
            abilities: Kept::new(Vec::new()),
            places: BTreeMap::new(),
            spans: BTreeMap::new(),
            seats: Vec::new(),
            choices: BTreeMap::new(),
            library: BTreeMap::new(),
            numbered: BTreeMap::new(),
            came_in_by: BTreeMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            shown: BTreeMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            portraits: BTreeMap::new(),
            stand_ins: None,
        }
    }

    /// What changed from `before` to this world, as a page's reads are
    /// compared with it (see `reads`): each entity changed, made or gone, and
    /// what held it before and after, whose contents changed; and each other
    /// part of the world which changed. A part not kept on its own is `REST`,
    /// so a change to it builds every page again.
    pub fn changes(&self, before: &World) -> crate::reads::Reads {
        use crate::reads::part;
        let mut out = crate::reads::Reads::default();
        let mut whole = |p: u8, changed: bool| {
            if changed {
                out.parts |= 1 << p;
            }
        };
        // Every part, so a new one is not left out
        let World {
            entities,
            tick,
            ended,
            ending,
            previous_ending,
            becomes,
            seed,
            rng,
            seed_fixed,
            time,
            stopped,
            chapter,
            session,
            attendance,
            chapter_event,
            clocks,
            prepared_started,
            treasure_given,
            last_encounter,
            maps,
            free_move,
            own_dice,
            accept_dice,
            time_runs,
            gm,
            rules_play,
            decided_rolls,
            reminders,
            asks,
            ask_requests,
            instances,
            made,
            origins,
            zone_spent,
            zone_given,
            grant_given,
            grants_shown,
            places,
            spans,
            seats,
            plays,
            abilities,
            choices,
            library,
            numbered,
            came_in_by,
            #[cfg(not(target_arch = "wasm32"))]
            shown,
            #[cfg(not(target_arch = "wasm32"))]
            portraits,
            stand_ins,
        } = self;
        let Time {
            now,
            request,
            queue,
            turns,
            next_entity,
        } = time;
        whole(part::TICK, tick.quietly() != before.tick.quietly());
        whole(part::BECOMES, becomes.quietly() != before.becomes.quietly());
        whole(part::RNG, rng.quietly() != before.rng.quietly());
        whole(part::NOW, now.quietly() != before.time.now.quietly());
        let was = &before.time;
        whole(part::REQUEST, request.quietly() != was.request.quietly());
        whole(part::QUEUE, queue.quietly() != was.queue.quietly());
        whole(part::TURNS, turns.quietly() != was.turns.quietly());
        let next = next_entity.quietly() != was.next_entity.quietly();
        whole(part::NEXT_ENTITY, next);
        whole(
            part::INSTANCES,
            instances.quietly() != before.instances.quietly(),
        );
        whole(part::ORIGINS, origins.quietly() != before.origins.quietly());
        whole(
            part::ABILITIES,
            abilities.quietly() != before.abilities.quietly(),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let pictures = shown != &before.shown || portraits != &before.portraits;
        #[cfg(target_arch = "wasm32")]
        let pictures = false;
        let rest = ended != &before.ended
            || ending != &before.ending
            || previous_ending != &before.previous_ending
            || seed != &before.seed
            || seed_fixed != &before.seed_fixed
            || stopped != &before.stopped
            || chapter != &before.chapter
            || session != &before.session
            || attendance != &before.attendance
            || chapter_event != &before.chapter_event
            || clocks != &before.clocks
            || prepared_started != &before.prepared_started
            || treasure_given != &before.treasure_given
            || last_encounter != &before.last_encounter
            || maps != &before.maps
            || free_move != &before.free_move
            || own_dice != &before.own_dice
            || seats != &before.seats
            || accept_dice != &before.accept_dice
            || time_runs != &before.time_runs
            || gm != &before.gm
            || rules_play != &before.rules_play
            || decided_rolls != &before.decided_rolls
            || reminders != &before.reminders
            || asks != &before.asks
            || ask_requests != &before.ask_requests
            || made != &before.made
            || zone_spent != &before.zone_spent
            || zone_given != &before.zone_given
            || grant_given != &before.grant_given
            || grants_shown != &before.grants_shown
            || places != &before.places
            || spans != &before.spans
            || plays != &before.plays
            || choices != &before.choices
            || library != &before.library
            || numbered != &before.numbered
            || came_in_by != &before.came_in_by
            || pictures
            || stand_ins.as_ref().map(std::sync::Arc::as_ptr)
                != before.stand_ins.as_ref().map(std::sync::Arc::as_ptr);
        whole(part::REST, rest);
        // The entities, both in order of id
        let (mut old, mut new) = (
            before.entities.0.iter().peekable(),
            entities.0.iter().peekable(),
        );
        let mut changed = |e: &Entity| {
            out.entities.insert(e.id);
            if let Some(l) = &e.location {
                out.contents.insert(l.parent());
            }
        };
        let mut keys = false;
        loop {
            match (old.peek(), new.peek()) {
                (None, None) => break,
                (Some(o), Some(n)) if o.id == n.id => {
                    if o != n {
                        changed(o);
                        changed(n);
                        keys |= o.key != n.key;
                    }
                    old.next();
                    new.next();
                }
                (Some(o), n) if n.is_none_or(|n| o.id < n.id) => {
                    changed(o);
                    keys |= o.key.is_some();
                    old.next();
                }
                (_, Some(n)) => {
                    changed(n);
                    keys |= n.key.is_some();
                    new.next();
                }
                (Some(_), None) => break,
            }
        }
        if keys {
            out.parts |= 1 << part::KEYS;
        }
        // Each instance and ability changed, made or gone touches what it is
        // on, as its entity does
        let (old, new) = (before.instances.quietly(), instances.quietly());
        for i in differing(old, new, |i| i.id) {
            out.entities.insert(i.id);
            out.contents.insert(i.target);
            // As what it came from reads its uses by it (see `uses_by`)
            if let Some(source) = i.source {
                out.contents.insert(source);
            }
        }
        let (old, new) = (before.abilities.quietly(), abilities.quietly());
        for k in differing(old, new, |k| k.id) {
            out.entities.insert(k.id);
            out.contents.insert(k.holder);
        }
        out
    }

    /// A status's instance, by its id. A page which reads it is built again
    /// only when it changes (see `changes`).
    pub fn instance(&self, id: EntityId) -> Option<&Instance> {
        crate::reads::read_entity(id);
        self.instances.quietly().iter().find(|i| i.id == id)
    }

    /// The instances on an entity, in the order they started. A page which
    /// reads them is built again only when they change.
    pub fn instances_on(&self, target: EntityId) -> impl Iterator<Item = &Instance> {
        crate::reads::read_contents(target);
        self.instances
            .quietly()
            .iter()
            .filter(move |i| i.target == target)
    }

    /// An ability someone has, by its id.
    pub fn ability(&self, id: EntityId) -> Option<&Known> {
        crate::reads::read_entity(id);
        self.abilities.quietly().iter().find(|k| k.id == id)
    }

    /// The abilities an entity has, in the order gained.
    pub fn abilities_of(&self, holder: EntityId) -> impl Iterator<Item = &Known> {
        crate::reads::read_contents(holder);
        self.abilities
            .quietly()
            .iter()
            .filter(move |k| k.holder == holder)
    }

    /// Whether an entity takes part in the order of turns, while there is
    /// one. A page which asks is built again only when the answer changes.
    pub fn in_encounter(&self, id: EntityId) -> bool {
        let turns = self.time.turns.quietly().as_ref();
        let answer = turns.is_some_and(|t| t.participants.iter().any(|(e, _)| *e == id));
        crate::reads::read_asked(crate::reads::Asked::InEncounter(id, answer));
        answer
    }

    /// Whether it is an entity's own turn: the slot up is its own. A page
    /// which asks is built again only when the answer changes.
    pub fn has_turn(&self, id: EntityId) -> bool {
        let turns = self.time.turns.quietly().as_ref();
        let answer =
            turns.is_some_and(|t| t.slots.get(t.current).is_some_and(|s| s.rolled_by == id));
        crate::reads::read_asked(crate::reads::Asked::HasTurn(id, answer));
        answer
    }

    /// The seats in play, in the world's order: every seat of the world
    /// but those set aside (see Seats in docs/engine/seats.md). The turns, the party,
    /// `seated()` and what the seats see read these.
    pub fn seats(&self) -> Vec<EntityId> {
        let in_play = self.seats.iter().filter(|s| !s.aside);
        in_play.map(|s| s.entity).collect()
    }

    /// Every seat of the world, set aside or not, in its order. Who holds a
    /// seat reads these, as a player keeps a seat set aside.
    pub fn all_seats(&self) -> Vec<EntityId> {
        self.seats.iter().map(|s| s.entity).collect()
    }

    /// Whether this is a seat set aside for now.
    pub fn aside(&self, seat: EntityId) -> bool {
        self.seats.iter().any(|s| s.entity == seat && s.aside)
    }

    /// The seats of a world as it begins: the scenario's, in its order,
    /// each found by its key.
    pub fn scenario_seats(&self, game: &GameDefinition) -> Vec<Seat> {
        let keys = game.scenario.seats().iter();
        keys.filter_map(|key| self.by_key(key).map(|e| e.id))
            .map(|entity| Seat {
                entity,
                aside: false,
            })
            .collect()
    }

    /// The latest instance of a seat, which is the one which counts.
    fn latest_play(&self, seat: EntityId) -> Option<&Playing> {
        self.plays.iter().rev().find(|p| p.seat == seat)
    }

    /// What a seat plays: itself, unless something says otherwise. A seat
    /// going back to something a later instance has taken plays nothing
    /// until it is free (see A seat and what it plays in docs/engine/seats.md).
    pub fn playing(&self, seat: EntityId) -> Option<EntityId> {
        let holds = |o: &Playing, e: EntityId| {
            o.seat != seat
                && o.entity == Some(e)
                && self.latest_play(o.seat).map(|l| l.id) == Some(o.id)
        };
        match self.latest_play(seat) {
            None if self.plays.iter().any(|o| holds(o, seat)) => None,
            None => Some(seat),
            Some(mine) => {
                let entity = mine.entity?;
                let later = |o: &Playing| o.id > mine.id && holds(o, entity);
                (!self.plays.iter().any(later)).then_some(entity)
            }
        }
    }

    /// What the seats play, in seat order. Nobody else's is a seat's.
    pub fn played(&self) -> Vec<EntityId> {
        let seats = self.seats().into_iter();
        seats.filter_map(|s| self.playing(s)).collect()
    }

    /// The seat playing an entity, if one is.
    pub fn seat_playing(&self, entity: EntityId) -> Option<EntityId> {
        let mut seats = self.seats().into_iter();
        seats.find(|s| self.playing(*s) == Some(entity))
    }

    pub fn entity(&self, id: EntityId) -> Option<&Entity> {
        crate::reads::read_entity(id);
        match self.entities.position(id) {
            Some(i) => Some(&*self.entities.0[i]),
            None => {
                let options = self.stand_ins.as_deref()?;
                options.position(id).map(|i| &*options.0[i])
            }
        }
    }

    pub fn entity_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        crate::reads::read_entity(id);
        let i = self.entities.position(id)?;
        Some(Arc::make_mut(&mut self.entities.0[i]))
    }

    /// The uses of what came from `source` which `keep` picks, as `uses`
    /// gives them. A page which reads them is built again only when an
    /// instance from it changes, or anything made (see `changes`).
    pub fn uses_by(&self, source: EntityId, keep: impl Fn(&Use<'_>) -> bool) -> Vec<Use<'_>> {
        crate::reads::read_contents(source);
        let mut out = self.uses_numbered(|_| true);
        out.retain(|u| u.source == Some(source) && keep(u));
        out
    }

    /// The uses `keep` picks, oldest first, each with its instances in the
    /// order they started and what it made in the order made (see Uses in
    /// docs/engine/statuses.md).
    pub fn uses(&self, keep: impl Fn(&Use<'_>) -> bool) -> Vec<Use<'_>> {
        crate::reads::read_part(part::INSTANCES);
        let mut out = self.uses_numbered(|_| true);
        out.retain(|u| keep(u));
        out
    }

    /// The uses whose number `wanted` picks, built as `uses` builds them.
    fn uses_numbered(&self, wanted: impl Fn(u64) -> bool) -> Vec<Use<'_>> {
        let mut out: Vec<Use<'_>> = Vec::new();
        for i in self.instances.quietly().iter().filter(|i| wanted(i.use_id)) {
            match out.iter_mut().find(|u| u.id == i.use_id) {
                Some(u) => u.instances.push(i),
                None => out.push(Use {
                    id: i.use_id,
                    source: i.source,
                    sustain: i.sustain.as_deref(),
                    started: i.started,
                    due: i.due,
                    instances: vec![i],
                    made: Vec::new(),
                }),
            }
        }
        for m in self.made.iter().filter(|m| wanted(m.use_id)) {
            match out.iter_mut().find(|u| u.id == m.use_id) {
                Some(u) => u.made.push(m),
                None => out.push(Use {
                    id: m.use_id,
                    source: m.source,
                    sustain: m.sustain.as_deref(),
                    started: m.started,
                    due: m.due,
                    instances: Vec::new(),
                    made: vec![m],
                }),
            }
        }
        // Each is numbered by the entry which started it, so this is the
        // order they started.
        out.sort_by_key(|u| u.id);
        out
    }

    /// A use, with every instance and thing made it still has, or none if
    /// all have ended.
    pub fn use_of(&self, id: u64) -> Option<Use<'_>> {
        crate::reads::read_part(part::INSTANCES);
        self.uses_numbered(|n| n == id).into_iter().next()
    }

    /// Every entity which is a thing in the world: all but statuses'
    /// instances, which are met only by asking for them. Walks over every
    /// entity use this, so none meets an instance by accident (see Instances
    /// in docs/engine/statuses.md).
    pub fn things(&self) -> impl Iterator<Item = &Entity> {
        self.entities.iter().filter(|e| !e.is_instance())
    }

    /// A number for a new entity, never used before.
    pub(crate) fn new_entity_id(&mut self) -> EntityId {
        let highest = self.entities.last().map_or(0, |e| e.id.0);
        let id = EntityId((*self.time.next_entity).max(highest + 1));
        *self.time.next_entity = id.0 + 1;
        id
    }

    pub fn by_key(&self, key: &str) -> Option<&Entity> {
        crate::reads::read_part(part::KEYS);
        let found = self
            .entities
            .0
            .iter()
            .map(|e| &**e)
            .find(|e| e.key.as_deref() == Some(key));
        if let Some(e) = found {
            crate::reads::read_entity(e.id);
        }
        found
    }

    /// Entities located directly in `parent` (in any of its slots or
    /// containers, or directly), in creation order.
    pub fn contents(&self, parent: EntityId) -> impl Iterator<Item = &Entity> {
        crate::reads::read_contents(parent);
        let found = self.entities.0.iter().map(|e| &**e).filter(move |e| {
            e.location
                .as_ref()
                .is_some_and(|l| l.parent() == parent && !matches!(l, Location::On { .. }))
        });
        // Whatever changes in it touches its contents (see `World::changes`)
        found
    }

    /// Entities in one slot or container of `parent`, and those which fill a
    /// slot as well as the one they are in (see Filling several slots in docs/dsl/containers.md).
    pub fn held(&self, parent: EntityId, holder: &str) -> impl Iterator<Item = &Entity> {
        crate::reads::read_contents(parent);
        let found = self.entities.0.iter().map(|e| &**e).filter(move |e| {
            e.location.as_ref().is_some_and(|l| {
                l.parent() == parent && l.holder() == Some(holder)
                    || self.also_fills(e.id, l, parent, holder)
            })
        });
        // Whatever changes in it touches its contents (see `World::changes`)
        found
    }

    /// Whether an entity in `location` also fills `parent`'s slot `holder`.
    fn also_fills(
        &self,
        id: EntityId,
        location: &Location,
        parent: EntityId,
        holder: &str,
    ) -> bool {
        self.spans.get(&id).is_some_and(|s| {
            s.parent == parent
                && location.parent() == parent
                && location.holder() == Some(s.holder.as_str())
                && s.also.iter().any(|a| a == holder)
        })
    }

    /// Whether `id` is in `parent`'s `holder` by filling it as well as the
    /// slot it is located in, and not by being located there.
    pub fn fills_besides(&self, id: EntityId, parent: EntityId, holder: &str) -> bool {
        self.entity(id)
            .and_then(|e| e.location.as_ref())
            .is_some_and(|l| l.holder() != Some(holder) && self.also_fills(id, l, parent, holder))
    }

    /// Entities in one ordered container of `parent`, top first.
    pub fn pile(&self, parent: EntityId, holder: &str) -> Vec<&Entity> {
        let mut pile: Vec<&Entity> = self.held(parent, holder).collect();
        // Stable, so those with the same place stay in creation order.
        pile.sort_by_key(|e| self.places.get(&e.id).copied().unwrap_or(0));
        pile
    }

    /// The place at the bottom of an ordered container.
    pub fn bottom_of(&self, parent: EntityId, holder: &str) -> u64 {
        let places = self.held(parent, holder).map(|e| self.places.get(&e.id));
        places.flatten().max().map_or(1, |p| p.saturating_add(1))
    }

    /// Whether `id` is `ancestor`, or located inside it at any depth.
    pub fn is_inside(&self, id: EntityId, ancestor: EntityId) -> bool {
        let mut current = Some(id);
        let mut steps = 0;
        while let Some(c) = current {
            if c == ancestor {
                return true;
            }
            steps += 1;
            if steps > self.entities.0.len() {
                return false;
            }
            current = self
                .entity(c)
                .and_then(|e| e.location.as_ref())
                .map(Location::parent);
        }
        false
    }

    /// The point it stands on, or its holder's, if it has one.
    pub fn position(&self, id: EntityId) -> Option<Point> {
        let mut current = id;
        for _ in 0..=self.entities.0.len() {
            let location = self.entity(current)?.location.as_ref()?;
            if let Some(placement) = location.placement() {
                return Some(placement.at);
            }
            // An instance stands on no map (see Instances in docs/engine/statuses.md).
            if let Location::On { .. } = location {
                return None;
            }
            current = location.parent();
        }
        None
    }

    /// Which way it faces, or its holder, if it stands on a map.
    pub fn facing(&self, id: EntityId) -> Option<i64> {
        let mut current = id;
        for _ in 0..=self.entities.0.len() {
            let location = self.entity(current)?.location.as_ref()?;
            if let Some(placement) = location.placement() {
                return Some(placement.facing);
            }
            if let Location::On { .. } = location {
                return None;
            }
            current = location.parent();
        }
        None
    }

    /// The map it is on, directly or through what holds it. A map is its own.
    pub fn map_of(&self, game: &GameDefinition, id: EntityId) -> Option<EntityId> {
        let mut current = id;
        for _ in 0..=self.entities.0.len() {
            let entity = self.entity(current)?;
            match &entity.location {
                Some(Location::Map { map, .. }) => return Some(*map),
                Some(Location::Held { parent, .. }) => current = *parent,
                Some(Location::On { .. }) => return None,
                None if game.is_map(&entity.entity_type) => return Some(current),
                None => return None,
            }
        }
        None
    }

    /// Who, of the seats and what they play, is on a map other than the one
    /// `subject` is on, now: those an entry about it is no news to (see
    /// `Entry::apart`); and who else is there, the rest (`Entry::present`).
    /// Nobody is apart if it is on no map.
    pub fn apart_from(
        &self,
        game: &GameDefinition,
        subject: Option<EntityId>,
    ) -> (Vec<EntityId>, Vec<EntityId>) {
        let there = subject.and_then(|s| self.map_of(game, s));
        let (mut apart, mut present) = (Vec::new(), Vec::new());
        for seat in self.seats() {
            for who in [Some(seat), self.playing(seat)].into_iter().flatten() {
                if apart.contains(&who) || present.contains(&who) {
                    continue;
                }
                let here = self.map_of(game, who);
                if there.is_some_and(|there| here.is_some_and(|here| here != there)) {
                    apart.push(who);
                } else {
                    present.push(who);
                }
            }
        }
        apart.sort();
        present.sort();
        (apart, present)
    }

    /// Where something put in `parent`'s `holder` is, with no position.
    pub fn location_in(
        &self,
        game: &GameDefinition,
        parent: EntityId,
        holder: Option<String>,
    ) -> Location {
        let on_map = holder.is_none()
            && self
                .entity(parent)
                .is_some_and(|p| game.is_map(&p.entity_type));
        if on_map {
            Location::Map {
                map: parent,
                at: None,
            }
        } else {
            Location::Held { parent, holder }
        }
    }

    /// Makes anything directly in a map be on it, and each status's instance
    /// be on what it affects, as a world file keeps both as held. Everything
    /// which makes a location from an id, including reading a world file,
    /// ends up here.
    pub fn settle_locations(&mut self, game: &GameDefinition) {
        let targets: BTreeMap<EntityId, EntityId> =
            self.instances.iter().map(|i| (i.id, i.target)).collect();
        let settled: Vec<Option<Location>> = self
            .entities
            .iter()
            .map(|e| match &e.location {
                Some(Location::Held { .. }) if targets.contains_key(&e.id) => {
                    targets.get(&e.id).map(|t| Location::On { target: *t })
                }
                Some(Location::Held {
                    parent,
                    holder: None,
                }) => Some(self.location_in(game, *parent, None)),
                other => other.clone(),
            })
            .collect();
        for (entity, location) in self.entities.iter_mut().zip(settled) {
            entity.location = location;
        }
    }
}

/// Those of `old` and `new` which are not the same in both, matched by id.
fn differing<'a, T: PartialEq>(
    old: &'a [T],
    new: &'a [T],
    id: impl Fn(&T) -> EntityId,
) -> Vec<&'a T> {
    if old == new {
        return Vec::new();
    }
    let same = |a: &T, list: &[T]| list.iter().any(|b| id(a) == id(b) && a == b);
    let gone = old.iter().filter(|o| !same(o, new));
    gone.chain(new.iter().filter(|n| !same(n, old))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use charming_rpg_dsl::geometry::Area;
    use charming_rpg_dsl::wire::wire;
    use serde_json::json;

    fn number(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    fn point(x: &str, y: &str) -> Point {
        Point::new(number(x), number(y))
    }

    /// A value as it is stored, and as the API sends it, each read back in
    /// its own form only (see Types of its own in docs/API.md).
    #[test]
    fn a_value_is_stored_as_it_was_and_sent_tagged_by_kind() {
        let circle = Area::Circle {
            centre: point("1", "2"),
            radius: number("3"),
        };
        let values = [
            (Value::Null, json!("Null"), json!({"kind": "none"})),
            (
                Value::Bool(true),
                json!({"Bool": true}),
                json!({"kind": "bool", "value": true}),
            ),
            (
                Value::Number(number("40.1")),
                json!({"Number": "40.1"}),
                json!({"kind": "number", "value": "40.1"}),
            ),
            (
                Value::String("Ugg".into()),
                json!({"String": "Ugg"}),
                json!({"kind": "string", "value": "Ugg"}),
            ),
            (
                Value::Entity(EntityId(3)),
                json!({"Entity": 3}),
                json!({"kind": "entity", "value": 3}),
            ),
            (
                Value::List(vec![Value::whole(1), Value::Null]),
                json!({"List": [{"Number": "1"}, "Null"]}),
                json!({"kind": "list", "value": [{"kind": "number", "value": "1"}, {"kind": "none"}]}),
            ),
            (
                Value::Object(BTreeMap::from([("a".into(), Value::Bool(false))])),
                json!({"Object": {"a": {"Bool": false}}}),
                json!({"kind": "object", "value": {"a": {"kind": "bool", "value": false}}}),
            ),
            (
                Value::Point(point("3", "4")),
                json!({"Point": {"x": "3", "y": "4"}}),
                json!({"kind": "point", "at": {"x": "3", "y": "4"}}),
            ),
            (
                Value::Area(circle),
                json!({"Area": {"Circle": {"centre": {"x": "1", "y": "2"}, "radius": "3"}}}),
                json!({"kind": "area", "area": {"kind": "circle", "centre": {"x": "1", "y": "2"}, "radius": "3"}}),
            ),
            (
                Value::block(BlockKind::Status, "sheep"),
                json!({"Block": {"kind": "status", "name": "sheep"}}),
                json!({"kind": "block", "block": "status", "name": "sheep"}),
            ),
        ];
        for (value, stored, sent) in values {
            assert_eq!(serde_json::to_value(&value).unwrap(), stored);
            assert_eq!(wire(|| serde_json::to_value(&value)).unwrap(), sent);
            assert_eq!(
                serde_json::from_value::<Value>(stored.clone()).unwrap(),
                value
            );
            assert_eq!(
                wire(|| serde_json::from_value::<Value>(sent.clone())).unwrap(),
                value
            );
            assert!(wire(|| serde_json::from_value::<Value>(stored)).is_err());
            assert!(serde_json::from_value::<Value>(sent).is_err());
        }
        let unknown = json!({"kind": "number", "value": "1", "extra": true});
        assert!(wire(|| serde_json::from_value::<Value>(unknown)).is_err());
    }

    /// An input as it is stored, untagged, and as the API sends it.
    #[test]
    fn an_input_is_stored_untagged_and_sent_tagged_by_kind() {
        let inputs = [
            (
                Input::Entity(EntityId(3)),
                json!(3),
                json!({"kind": "entity", "value": 3}),
            ),
            (
                Input::Path {
                    path: vec![point("1", "2"), point("2", "2")],
                    version: Some(4),
                },
                json!({"path": [{"x": "1", "y": "2"}, {"x": "2", "y": "2"}], "version": 4}),
                json!({"kind": "path", "points": [{"x": "1", "y": "2"}, {"x": "2", "y": "2"}], "version": 4}),
            ),
            (
                Input::Point {
                    point: point("3", "4"),
                    version: None,
                },
                json!({"point": {"x": "3", "y": "4"}}),
                json!({"kind": "point", "at": {"x": "3", "y": "4"}}),
            ),
            (
                Input::Area {
                    area: point("3", "4"),
                    shape: None,
                    version: None,
                },
                json!({"area": {"x": "3", "y": "4"}}),
                json!({"kind": "area", "at": {"x": "3", "y": "4"}}),
            ),
            (
                Input::Value {
                    value: Value::whole(2),
                },
                json!({"value": {"Number": "2"}}),
                json!({"kind": "value", "value": {"kind": "number", "value": "2"}}),
            ),
            (
                Input::List(vec![Input::Entity(EntityId(1)), Input::Entity(EntityId(2))]),
                json!([1, 2]),
                json!({"kind": "list", "value": [{"kind": "entity", "value": 1}, {"kind": "entity", "value": 2}]}),
            ),
        ];
        for (input, stored, sent) in inputs {
            assert_eq!(serde_json::to_value(&input).unwrap(), stored);
            assert_eq!(wire(|| serde_json::to_value(&input)).unwrap(), sent);
            assert_eq!(
                serde_json::from_value::<Input>(stored.clone()).unwrap(),
                input
            );
            assert_eq!(
                wire(|| serde_json::from_value::<Input>(sent.clone())).unwrap(),
                input
            );
            assert!(wire(|| serde_json::from_value::<Input>(stored)).is_err());
        }
        // A point is an object in the API's form, never a pair.
        let pair = json!({"kind": "point", "at": ["3", "4"]});
        assert!(wire(|| serde_json::from_value::<Input>(pair)).is_err());
    }

    fn thing(id: u64) -> Entity {
        Entity {
            id: EntityId(id),
            key: Some(format!("thing{id}")),
            entity_type: "thing".to_string(),
            definition: None,
            location: None,
            stored: BTreeMap::new(),
            name: None,
            description: None,
            number: None,
            sessions: 0,
        }
    }

    fn found(world: &World) -> Vec<bool> {
        (1..=3)
            .map(|id| world.entity(EntityId(id)).is_some())
            .collect()
    }

    #[test]
    fn entities_added_out_of_order_are_found() {
        let mut world = World::empty(0);
        for id in [3, 1, 2] {
            world.entities.insert(thing(id));
        }
        assert_eq!(found(&world), [true; 3]);
        world.entities.insert(thing(2));
        assert_eq!(world.entities.len(), 3, "the same id replaces");
        assert_eq!(world.entities.remove(EntityId(1)).unwrap().id, EntityId(1));
        assert_eq!(found(&world), [false, true, true]);
    }

    #[test]
    fn entities_from_a_list_are_found() {
        let mut world = World::empty(0);
        world.entities = vec![thing(2), thing(3), thing(1)].into();
        assert_eq!(found(&world), [true; 3]);
        let json = serde_json::to_string(&vec![thing(3), thing(1), thing(2)]).unwrap();
        world.entities = serde_json::from_str(&json).unwrap();
        assert_eq!(found(&world), [true; 3]);
    }

    /// A request stored before its asks were kept is read as the one request
    /// it says, and writes none.
    #[test]
    fn a_request_stored_without_its_asks_is_read_with_none() {
        let old = json!({"amount": 600, "reasons": [], "cause": 4, "long": true});
        let request: TimeRequest = serde_json::from_value(old.clone()).unwrap();
        assert!(request.asks.is_empty());
        assert_eq!(serde_json::to_value(&request).unwrap(), old);
    }
}
