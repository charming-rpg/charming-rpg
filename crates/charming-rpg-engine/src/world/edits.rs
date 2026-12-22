//! The changes a GM makes to a world, and what each carries (see GM edits in
//! docs/engine/gm.md).

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Point, WallLine};
use serde::{Deserialize, Serialize};

use super::{Attending, EntityId, Until, Value};

/// A change the GM makes to the world (see GM edits in docs/engine/gm.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    Set {
        entity: EntityId,
        attribute: String,
        value: Value,
    },
    /// The GM sets a clock (see Clocks in MVP36.md).
    Clock {
        clock: String,
        value: Decimal,
    },
    Move {
        entity: EntityId,
        to: EntityId,
        /// The slot or container, or `None` for directly in `to`.
        #[serde(skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
    },
    /// As `Move`, though a status holds it in place (see Held in place in
    /// docs/dsl/statuses.md): the GM forces it, and the Timeline says so.
    MoveAnyway {
        entity: EntityId,
        to: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
    },
    Create {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        name: String,
        /// What is seen there, said in words, or `None` for its definition's or none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(target_arch = "wasm32", serde(skip))]
        description: Option<String>,
        /// Its type, unless it comes from a definition.
        #[serde(skip_serializing_if = "Option::is_none")]
        entity_type: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        definition: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        location: Option<EntityId>,
        /// The slot or container of `location` it is made in, or `None`
        /// for directly in it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
        values: BTreeMap<String, Value>,
    },
    Remove {
        entity: EntityId,
    },
    /// Gives it a name of the GM's, in place of its own and any number (see
    /// Names told apart in docs/engine/worlds.md).
    Rename {
        entity: EntityId,
        name: String,
    },
    /// Starts a status, with no `on_start`, as an edit sets nothing off.
    StartStatus {
        entity: EntityId,
        status: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        lasts: Option<u64>,
        /// Starts it though it would be refused, by immunity or a
        /// `require` (see Immunity in docs/dsl/statuses.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        anyway: bool,
        /// When it ends, of the turns of its target, as a status's own
        /// `ends_on` says (see How one ends in docs/dsl/statuses.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<Until>,
        /// Who it came from, as an effect's `source` (see The GM starting a
        /// status in docs/engine/statuses.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<EntityId>,
    },
    /// Ends every instance of a status on an entity, with no `on_end`.
    EndStatus {
        entity: EntityId,
        status: String,
    },
    /// Its source stops keeping up the use of an instance, with no `on_end`.
    EndSustain {
        instance: EntityId,
    },
    /// A seat plays something else, or nothing, setting nothing off.
    Play {
        seat: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        entity: Option<EntityId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        lasts: Option<u64>,
    },
    /// The latest `play` of a seat ends, setting nothing off.
    EndPlay {
        seat: EntityId,
    },
    /// Stands it at a point: on `map`, or the map it is on.
    Place {
        entity: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        map: Option<EntityId>,
        at: Point,
        #[serde(skip_serializing_if = "Option::is_none")]
        facing: Option<Decimal>,
    },
    /// Stands a barrier along a line of a map (see Doors are entities in
    /// docs/engine/maps.md): `entity`, one there is, on its map or on `map`; or one
    /// made as `new` says, on `map`. It stands where the line starts. With
    /// `clear_walls`, what of the map's walls lies along the line is taken
    /// out from under it, as a wall there would block it open.
    Barrier {
        #[serde(skip_serializing_if = "Option::is_none")]
        entity: Option<EntityId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        new: Option<NewBarrier>,
        #[serde(skip_serializing_if = "Option::is_none")]
        map: Option<EntityId>,
        line: WallLine,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        clear_walls: bool,
    },
    /// Leaves it on its map, with no position, in the GM's tray.
    Unplace {
        entity: EntityId,
    },
    OffMap {
        entity: EntityId,
    },
    /// The GM's choice of free move. `None` goes back to what the scenario
    /// or game system says.
    FreeMove {
        #[serde(skip_serializing_if = "Option::is_none")]
        on: Option<bool>,
    },
    /// A seat's player rolls their own dice, or stops (see Own dice in
    /// docs/engine/randomness.md).
    OwnDice {
        seat: EntityId,
        on: bool,
    },
    /// The GM accepts each throw a player enters, or stops.
    AcceptDice {
        on: bool,
    },
    /// The GM decides how `roller`'s next roll named `roll` comes out, to
    /// be used as that roll is made (see Deciding a roll in docs/engine/gm.md).
    DecideRoll {
        roller: EntityId,
        roll: String,
        succeeded: bool,
        /// The grade, for a roll with an outcome.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grade: Option<String>,
    },
    /// Time runs while exploring, or waits for the GM (see The GM's hands
    /// free in docs/engine/gm.md).
    TimeRuns {
        on: bool,
    },
    /// The GM switches their mode (see The GM's hands free in docs/engine/gm.md).
    Gm {
        mode: charming_rpg_dsl::model::GmMode,
    },
    /// The rules play a character, or stop playing it (see The GM's hands free in docs/engine/gm.md).
    RulesPlay {
        entity: EntityId,
        on: bool,
    },
    /// Adds a wall, or removes one by its number.
    Wall {
        map: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        add: Option<NewWall>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remove: Option<u64>,
    },
    /// Puts terrain on cells, or takes it off them.
    Paint {
        map: EntityId,
        terrain: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<String>,
        cells: Vec<Point>,
        on: bool,
    },
    /// Puts a ground of the map's tile sets on cells, or takes it off them:
    /// presentation alone, which no rule reads (see Tile sets in docs/dsl/maps.md).
    Ground {
        map: EntityId,
        ground: String,
        cells: Vec<Point>,
        on: bool,
    },
    /// Makes a region, or changes which cells it has, or removes it.
    Region {
        map: EntityId,
        name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        visible: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cells: Option<Vec<Point>>,
        remove: bool,
    },
    /// Reveals or hides cells, or starts a group's memory again (see Who sees what in docs/engine/maps.md).
    Fog {
        map: EntityId,
        change: FogChange,
    },
    /// Adds a layer, changes it or removes it (see Layers in docs/engine/maps.md).
    Layer {
        map: EntityId,
        name: String,
        change: LayerChange,
    },
    /// Shows one of the world's pictures, by its number, to these seats,
    /// or to everyone; shown to some already, it is shown to these too (see
    /// Assets in a world in docs/server/api-server.md). Its label is the world's, given by
    /// whoever keeps the world's assets, as the engine keeps none.
    Show {
        asset: u64,
        label: String,
        /// The seats, or everyone.
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<Vec<EntityId>>,
    },
    /// Takes a picture back from these seats, or from everyone.
    Hide {
        asset: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<Vec<EntityId>>,
    },
    /// Tells a hidden grant of an item to its bearer's player before it is
    /// given (see Hidden until it is given in docs/dsl/abilities.md).
    Reveal {
        entity: EntityId,
        grant: String,
    },
    /// Makes one of the world's pictures an entity's portrait, or takes its
    /// portrait off (see Assets in a world in docs/server/api-server.md).
    Portrait {
        entity: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        asset: Option<u64>,
        #[serde(default)]
        label: String,
    },
    /// Adds a mark to a layer, or removes one by its number.
    Mark {
        map: EntityId,
        layer: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        add: Option<NewMark>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remove: Option<u64>,
    },
    /// Changes a map's settings, and can change its kind.
    Map {
        map: EntityId,
        set: MapSettings,
    },
    /// Brings every seat to a map, but those in `leave_out`. Each stands at
    /// an `entry` if it has one, and otherwise is placed near the fight.
    Bring {
        map: EntityId,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        leave_out: Vec<EntityId>,
    },
    /// A trigger, on a map (see Triggers in docs/engine/maps.md).
    Trigger {
        map: EntityId,
        change: TriggerChange,
    },
    /// A site on a map, which leads to another (see Sites in docs/dsl/maps.md).
    Site {
        map: EntityId,
        site: String,
        change: SiteChange,
    },
    /// A seat of the world added, set aside or brought back (see Seats in
    /// docs/engine/seats.md).
    Seat {
        entity: EntityId,
        change: SeatChange,
    },
    /// Who came to a session, as the GM says now, in place of what was
    /// recorded (see Attendance in docs/engine/seats.md).
    Attendance {
        session: u64,
        people: Vec<Attending>,
        /// The GMs who ran it, said again, or `None` to leave it as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ran: Option<Vec<String>>,
    },
    /// A session played away from Charming, which the GM records after the
    /// fact: the next number, ended, with when it was (a date, in real time,
    /// milliseconds since 1970), who came, which GMs ran it, and counted for
    /// each of `played`. It sends no event (see Attendance in docs/engine/seats.md).
    AwaySession {
        started: u64,
        people: Vec<Attending>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ran: Vec<String>,
        played: Vec<EntityId>,
    },
    /// A new seat of the world: a character of the seats' type, named
    /// `name`, with a key made from it, standing beside the party (see A
    /// seat added in play in docs/engine/seats.md).
    NewSeat {
        name: String,
        /// The key to give it, as a restart gives a seat back the key it
        /// had, or `None` for one made from the name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
    },
    /// All of these as one tick, or none of them.
    Batch {
        edits: Vec<Edit>,
    },
}

/// What the GM does to a seat of the world (see Seats in docs/engine/seats.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatChange {
    /// Makes an entity a seat of the world, after the others.
    Add,
    /// Takes a seat out of play: off the maps and out of the turns,
    /// keeping everything, and its player keeping the seat.
    Aside,
    /// Brings a seat set aside back into play, beside the party.
    Back,
}

/// What the GM can do to a trigger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerChange {
    Add(Box<NewTrigger>),
    Set {
        id: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        enabled: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remind: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stop: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        /// These four only for a trigger the page could have made (see
        /// Triggers in docs/engine/maps.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        who: Option<TriggerWho>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repeat: Option<String>,
        /// `Some(None)` leaves it a note, or a stop, alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        does: Option<Option<TriggerDoes>>,
    },
    /// Sets one which was spent back.
    Rearm {
        id: u64,
    },
    Remove {
        id: u64,
    },
}

/// Who a trigger made on the page is for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerWho {
    /// Characters in a seat.
    #[default]
    Seats,
    One(EntityId),
    /// Anyone of an entity type, or of a type extending it, written
    /// `is_a(each, entity_type.<type>)`.
    Type(String),
}

/// What a trigger made on the page does, beside its note and stop, to
/// whoever set it off (see Triggers in docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerDoes {
    /// Sends one of the events the game offers the GM, with these values:
    /// those of its parameters left out take their defaults.
    Event {
        event: String,
        args: BTreeMap<String, Value>,
    },
    /// Moves them to a place which holds a map, where its `entry` says.
    Move(EntityId),
    /// Starts one of the scenario's prepared encounters.
    Encounter(String),
    /// Ends the scenario with one of its endings.
    EndScenario(String),
}

/// A trigger made on the page, which has these choices and no expressions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewTrigger {
    pub on: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells: Option<Vec<Point>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub around: Option<EntityId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    pub who: TriggerWho,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind: Option<String>,
    pub stop: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<TriggerDoes>,
}

impl Edit {
    /// Whether only the GM may know this was done.
    pub fn is_secret(&self) -> bool {
        match self {
            Edit::Trigger { .. } => true,
            // A picture shown to some seats is told to them by the Log, and
            // to nobody else; a portrait, to those who see what it is of
            // (see Assets in a world in docs/server/api-server.md)
            Edit::Show { to: Some(_), .. }
            | Edit::Hide { from: Some(_), .. }
            | Edit::Portrait { .. } => true,
            Edit::Batch { edits } => !edits.is_empty() && edits.iter().all(Edit::is_secret),
            _ => false,
        }
    }
}

/// What the GM's **Fog** tool does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FogChange {
    /// Shows these cells, or takes them away.
    Cells { cells: Vec<Point>, revealed: bool },
    /// Shows all of the map, or none of it.
    All { revealed: bool },
    /// Forgets what a group has seen, or every group, and what was revealed.
    Reset {
        #[serde(skip_serializing_if = "Option::is_none")]
        group: Option<String>,
    },
}

/// What an edit can say of a layer. Anything left out stays as it is, or for a
/// new layer takes a plain default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sense: Option<String>,
    /// Whether players may see it. It replaces any expression it had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    /// `grey`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<bool>,
    /// Its picture, by number in the world's pictures. 0 takes it away.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<u64>,
    /// Puts it under this layer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LayerChange {
    Add(LayerSettings),
    Set(LayerSettings),
    Remove,
}

/// What the GM can do to a site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SiteChange {
    /// Puts a new one on the map.
    Add(NewSite),
    /// Says all of it again, where it is too.
    Set(NewSite),
    Move {
        at: Point,
    },
    /// The players know of it, or no longer do but by sight.
    Found {
        found: bool,
    },
    /// Shows it to players, or hides it from them.
    Show {
        visible: bool,
    },
    Remove,
}

/// A site as the GM puts it on a map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewSite {
    pub at: Point,
    /// The map it leads to.
    pub to: EntityId,
    /// One of the site icons; a pin if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub found: bool,
    #[serde(default = "shown")]
    pub visible: bool,
}

fn shown() -> bool {
    true
}

/// A note the GM puts on a layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewMark {
    pub at: Point,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// A barrier the GM makes along a line: of a type or a definition, as
/// `Create` makes anything.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewBarrier {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// With none, its definition's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    /// What it is made with, in place of its type's or definition's, e.g.
    /// a door locked, as `Create`'s `values` are.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
}

/// A wall the GM draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewWall {
    pub line: WallLine,
    /// `"move"`, the names of senses, and `"senses"`. By default both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stops: Option<Vec<String>>,
    /// A wall of the map's tile sets it is drawn with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
}

/// What the GM can say of a map. Anything left out stays as it is, or for a
/// new kind of map takes a plain default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MapSettings {
    /// `square`, `hex`, `measured` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<Decimal>,
    /// `flat` or `pointy`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Decimal>,
    /// `off`, `manual` or `sight`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fog: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Decimal>,
    /// The tile sets its grounds and walls are drawn from, lowest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilesets: Option<Vec<String>>,
    /// The ground of every cell painted with none; empty for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// The look of a wall which names none; empty for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_look: Option<String>,
}
