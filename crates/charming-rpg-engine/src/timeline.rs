//! The Timeline: the append-only record of everything which happens in a game
//! world (see Entries in docs/engine/timeline.md).

use charming_rpg_dsl::model::BlockKind;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;

use crate::world::{EntityId, Inputs, Value};

/// A message for the Event Log, stored as segments so that entity names are
/// filled in when the log is shown (see Log messages in docs/dsl/text-templates.md).
pub type Message = Vec<Segment>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Segment {
    Text(String),
    Entity(EntityId),
    /// An entity's name as it was when written: `${x.name}` in a template.
    /// It reads the same for ever, and only "Something" to a viewer who
    /// cannot see the entity.
    Named(EntityId, String),
    /// Words for the GM alone, from `${for_gm("...")}` in a template: a
    /// player's Event Log leaves them out (see Log messages in docs/dsl/text-templates.md).
    Gm(Vec<Segment>),
    /// Words for the GM and whoever plays the entity alone: what the GM's
    /// own ask, asked to be seen by the player and the GM, came to (see The
    /// GM's own asks in docs/engine/gm.md). Everyone else's Event Log leaves them out.
    Told(EntityId, Vec<Segment>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub tick: u64,
    pub pass: u32,
    pub sequence: u32,
    /// Milliseconds since the Unix epoch.
    pub time: u64,
    /// Who or what caused the entry, e.g. `user`, `rule become_bonked`.
    pub actor: String,
    /// The entry which led to this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    /// Who, of those a Log is read as (the seats, and what they play), the
    /// entry's subject was on another map from, when it was recorded: what
    /// happened there is no news to them (see Visibility in docs/engine/visibility.md).
    /// None for an entry recorded before this was kept, which is read by
    /// where its subject and the viewer are now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apart: Option<Vec<EntityId>>,
    /// Those, of the same, who were there and not apart from it: any other
    /// (a seat, or a character in one, which did not exist yet) is read
    /// as an entry with no `apart` is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub present: Vec<EntityId>,
    pub kind: EntryKind,
}

impl Entry {
    /// Who the entry is about, for what map it happened on: its target, or
    /// for a turn starting, whose it is.
    pub fn subject(&self) -> Option<EntityId> {
        subject_of(&self.kind, self.target)
    }
}

/// Who an entry of this kind and target is about.
pub fn subject_of(kind: &EntryKind, target: Option<EntityId>) -> Option<EntityId> {
    match kind {
        EntryKind::Turn {
            what: TurnEntry::Started { who },
        } => who.first().copied(),
        _ => target,
    }
}

/// What happened to the order of turns (see Turns and Encounters in docs/engine/turns.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TurnEntry {
    /// Someone asked for something, e.g. to end a turn.
    Asked {
        command: crate::world::TurnCommand,
    },
    /// The order, by who rolled each slot, first to last.
    Order {
        slots: Vec<EntityId>,
    },
    /// What ordered `who`'s slot, worked out from its roll: the turns'
    /// `rank`, first to last, and why it is there if they say.
    Ranked {
        who: EntityId,
        rank: Vec<Decimal>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        says: Option<String>,
    },
    /// A slot came up, and who may fill it.
    Started {
        who: Vec<EntityId>,
    },
    /// A slot was done with, and who filled it, and whether the rules took
    /// the turn (see What the rules did, said in docs/engine/gm.md).
    Ended {
        #[serde(skip_serializing_if = "Option::is_none")]
        who: Option<EntityId>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_rules: bool,
    },
    /// Nobody could use a slot.
    Skipped {
        rolled_by: EntityId,
    },
    RoundOver,
    Finished,
    /// Someone joined part way through, into this slot, counted from 0.
    Joined {
        who: EntityId,
        slot: usize,
    },
    /// Someone left, and their slot went.
    Left {
        who: EntityId,
    },
    /// The slot rolled by `who` delayed, to later in the round.
    Delayed {
        who: EntityId,
    },
    /// The GM gave `who` an action, whoever's turn it is.
    Given {
        who: EntityId,
    },
    /// The GM took back an action given to `who`, which was not taken.
    TakenBack {
        who: EntityId,
    },
    /// `who` took an action the GM allowed, out of turn.
    Allowed {
        who: EntityId,
    },
    /// The GM refused `who`'s action, asked out of turn.
    Refused {
        who: EntityId,
        action: String,
    },
    /// `who` holds an action, for a `ready` block's trigger (see Readied actions in docs/engine/turns.md).
    Readied {
        who: EntityId,
        action: String,
        ready: String,
    },
    /// `who`'s held action is taken now, and what it does is caused by this.
    Fired {
        who: EntityId,
        action: String,
    },
    /// `who`'s held action was never taken: their turn came, they left, or
    /// the Encounter ended.
    HoldEnded {
        who: EntityId,
        action: String,
    },
}

/// How a status ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusEnd {
    /// By `end_status`.
    Effect,
    /// The same status started again.
    Replaced,
    /// Another in its group started.
    Group,
    /// Its `lasts` ran out.
    Lasts,
    /// The entity it was on was removed.
    Removed,
    /// The GM ended it.
    Gm,
    /// Its character went back to a library.
    Library,
    /// A new chapter does not have it.
    Chapter,
    /// The world's Content Layers changed, and its definitions do not have
    /// it (see Content Layers in docs/dsl/content-layers.md).
    Layers,
    /// Its `charges` were used (see A status's own roll modifiers and charges in docs/dsl/statuses.md).
    Used,
    /// Its `until` came true.
    Until,
    /// An event in its `ends_on` happened.
    EndsOn,
    /// Its use was sustained, and that ended.
    Sustain,
    /// A zone gave it, and its target left the zone, or the zone ended
    /// (see Zones in docs/dsl/maps.md).
    Left,
    /// A definition's `grant` gave it, and gives it no longer: its item
    /// was put down or moved, or its `when` turned false (see What a
    /// definition gives in docs/dsl/abilities.md).
    Ungiven,
}

impl StatusEnd {
    /// How the Timeline says a status, or a play, ended.
    pub fn text(self) -> &'static str {
        match self {
            StatusEnd::Effect => "ended",
            StatusEnd::Replaced => "started again",
            StatusEnd::Group => "replaced in its group",
            StatusEnd::Lasts => "ran out",
            StatusEnd::Gm => "ended by the GM",
            StatusEnd::Library => "left for a library",
            StatusEnd::Chapter => "not in the new chapter",
            StatusEnd::Layers => "not in the house rules now",
            StatusEnd::Removed => "removed with its entity",
            StatusEnd::Used => "used up",
            StatusEnd::Until => "its `until` came true",
            StatusEnd::EndsOn => "reached its `ends_on`",
            StatusEnd::Sustain => "no longer sustained",
            StatusEnd::Left => "left its zone",
            StatusEnd::Ungiven => "no longer given",
        }
    }
}

/// Why a sustained use ended (see Sustaining in docs/dsl/statuses.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SustainEnd {
    /// By `end_sustain`.
    Effect,
    /// A new one went over the limit, and this was the oldest.
    Full,
    /// A new one went over the limit, and its source chose this.
    Chosen,
    /// Its `while` was false.
    While,
    /// Its limit fell below the uses kept up.
    Limit,
    /// Its source was removed.
    Removed,
    /// The GM ended it.
    Gm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntryKind {
    Turn {
        what: TurnEntry,
    },
    /// The GM put the world back as it was before tick `from`, undoing it
    /// and every tick after it, to `to`: the entries numbered `first` to
    /// `last` (see Undo in docs/engine/gm.md). Nothing is removed from the Timeline.
    Undone {
        from: u64,
        to: u64,
        first: u64,
        last: u64,
    },
    /// The GM changed the world (see GM edits in docs/engine/gm.md). What changed is caused by it.
    Edited {
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// Whether it is for the GM alone, as an edit of a trigger is.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
        /// The character whose player wrote it, for what its player may
        /// write, e.g. notes; the GM, if none (see Notes in docs/engine/sheets.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<EntityId>,
        /// The edit asked for, so a replay can make it again. None for one
        /// recorded before this was kept, and for a character's edit,
        /// which records its change on the character (see Editing a
        /// character in play in docs/engine/characters.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edit: Option<Box<crate::world::Edit>>,
    },
    EntityCreated {
        name: String,
        /// What it was made from, and what it was given (see Decks and making entities in docs/engine/decks.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(target_arch = "wasm32", serde(skip))]
        definition: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        #[cfg_attr(target_arch = "wasm32", serde(skip))]
        values: BTreeMap<String, Value>,
    },
    /// An entity took another name, e.g. from a library character.
    Renamed {
        before: String,
        after: String,
    },
    /// A roll an edit of a character made, as the edit's log says it: its
    /// dice and result (see Rolls in an edit in docs/engine/characters.md).
    EditRolled {
        line: String,
    },
    /// The GM sent back a player's edit of a character, saying why.
    EditSentBack {
        reason: String,
    },
    /// Its name is kept here, as the entity is not there to ask, with what
    /// held it, if anything did, so a message naming it says its name to
    /// those who see that (see Log messages in docs/dsl/text-templates.md).
    EntityRemoved {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held_by: Option<EntityId>,
    },
    Lifecycle {
        what: Lifecycle,
    },
    Action {
        action: String,
        inputs: Inputs,
    },
    RejectedAction {
        action: String,
        inputs: Inputs,
        reason: Message,
        /// Refused only for being out of turn, so the GM can allow it (see
        /// Accommodating players in docs/engine/gm.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        out_of_turn: bool,
    },
    /// The GM ran a command on these entities, with these values (see
    /// Commands in docs/engine/gm.md). What each run did is caused by it.
    Command {
        command: String,
        on: Vec<EntityId>,
        values: BTreeMap<String, Value>,
        /// Whether the GM ran it secretly (see Secret rolls in docs/engine/visibility.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    /// A command's requirement failed for its target, so it was skipped.
    CommandSkipped {
        command: String,
        reason: Message,
    },
    /// The GM asked these entities, with these values (see Asks in docs/dsl/asks.md). Each
    /// part of it, and what it did, is caused by it.
    Asked {
        ask: String,
        on: Vec<EntityId>,
        values: BTreeMap<String, Value>,
        /// Whether the GM asked it secretly, so it was answered at once.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    /// Its target is asked this, and waits for an answer.
    AskOpened {
        ask: String,
        question: Message,
    },
    /// An ask's requirement failed for its target, or it had nothing to
    /// choose, so it was not asked.
    AskSkipped {
        ask: String,
        reason: Message,
    },
    /// Its target's part of the asking at `asked` was answered, with these
    /// choices. What the ask did is caused by it.
    AskAnswered {
        ask: String,
        asked: u64,
        by: Answerer,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        inputs: Inputs,
    },
    /// The GM withdrew its target's part of the asking at `asked`.
    AskWithdrawn {
        ask: String,
        asked: u64,
    },
    /// A player asked the GM to ask their character (the entry's target)
    /// for this, choosing these values (see Asks a player may ask for in
    /// DSL.md).
    AskRequested {
        ask: String,
        values: BTreeMap<String, Value>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    },
    /// The GM answered the request at `requested`: approved, and asked with
    /// these values, which the ask is caused by, or refused, saying why.
    AskRequestAnswered {
        ask: String,
        requested: u64,
        approved: bool,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        values: BTreeMap<String, Value>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        reason: String,
    },
    /// Everyone asked at `asked` has answered, and `together` runs.
    Together {
        ask: String,
        asked: u64,
    },
    /// The GM gives the treasure of a prepared encounter (see Encounters in
    /// DSL.md). What its effects give is caused by this.
    TreasureAsked {
        encounter: String,
    },
    /// The GM ends the scenario, with one of its endings or none (see
    /// Endings in docs/dsl/scenarios.md). The ending's rewards are caused by this.
    EndAsked {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ending: Option<String>,
    },
    /// The GM rolls on a random table: the roll, and what it chose, are
    /// caused by this (see Random tables in docs/dsl/tables.md). The module rolls on
    /// none, so reads none.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    TableAsked {
        table: String,
        /// Whether the GM rolled it secretly, so only the GM sees it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    /// A new scenario began in this world (see Chapters in docs/engine/worlds.md). What it changed is
    /// caused by this, and the versions say what was in effect from here.
    /// The Content Layers a world's definitions are made with, as it is
    /// made or as the GM changes them: each layer's id, name, version, its
    /// files' hash, and whether it is over the scenario (see Content Layers
    /// in docs/dsl/content-layers.md).
    LayersChanged {
        layers: Vec<LayerUsed>,
    },
    ChapterStarted {
        chapter: u64,
        scenario: String,
        name: String,
        scenario_version: String,
        system: String,
        system_version: String,
        /// The ending it follows from, read as `previous_ending()`: the
        /// one reached, or the GM's choice (see Endings in docs/dsl/scenarios.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        follows: Option<String>,
        /// The ending the last chapter reached, where it ended with one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reached: Option<String>,
    },
    /// A scheduled event cancelled, with `unschedule`, before it was due.
    Unscheduled {
        event: String,
        due: u64,
    },
    /// A scheduled event whose event a new chapter no longer has, or for
    /// something which went (see Keeping up what was made in docs/dsl/statuses.md).
    ScheduledDropped {
        event: String,
        due: u64,
    },
    /// `engine.chapter_started` was sent, which starts its rules running.
    ChapterEvent {
        chapter: u64,
    },
    /// The GM started a session, sending `engine.session_started` to each
    /// character in a seat (see Sessions in docs/engine/seats.md).
    SessionStarted {
        session: u64,
        /// Who is here, as the GM said (see Attendance in docs/engine/seats.md).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attendance: Vec<crate::world::Attending>,
        /// The GMs who ran it, by the server's id for them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ran: Vec<String>,
    },
    /// The GM ended a session, counting it for each of `played`, and
    /// sending each `engine.session_ended`.
    SessionEnded {
        session: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        played: Vec<EntityId>,
    },
    /// An action, event or end of scenario message, shown in the Event Log.
    Message {
        message: Message,
    },
    Event {
        event: String,
        /// Its arguments, in words, e.g. `by = Uugh`.
        args: Vec<String>,
        /// The entry of the act it was done for, where it has one (see
        /// Origins in docs/dsl/rules.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<u64>,
    },
    RuleRun {
        rule: String,
        /// The entry of the act it was done for, where it has one (see
        /// Origins in docs/dsl/rules.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<u64>,
    },
    /// A call to a procedure (see Procedures and Functions in docs/dsl/procedures.md), the cause of everything the
    /// procedure works out and does. `skipped` is the reason, if a
    /// requirement failed and the call was not made.
    Call {
        procedure: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        args: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        skipped: Option<Message>,
    },
    /// A `becomes` condition changed from false to true.
    BecameTrue {
        rule: String,
    },
    /// A clock's segments filled changed (see Clocks in MVP36.md).
    ClockChanged {
        clock: String,
        before: Decimal,
        after: Decimal,
    },
    AttributeChanged {
        attribute: String,
        before: Value,
        after: Value,
        logged: bool,
        /// What was asked for, where `after` is held to the attribute's
        /// `max` or `min` in its place (see An attribute's `max` and `min`
        /// in MVP36.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held_from: Option<Decimal>,
    },
    /// A status started on its entity, as an instance, holding these values
    /// (see Statuses in docs/dsl/statuses.md).
    StatusStarted {
        status: String,
        instance: EntityId,
        stored: BTreeMap<String, Value>,
        /// When it ends, in Game Time, if it does by itself.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        due: Option<u64>,
    },
    /// An entity has an ability, from its definition, as an entity of its
    /// own on it (see Abilities in docs/dsl/abilities.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    AbilityGained {
        ability: String,
        instance: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<EntityId>,
        /// What it came from, by name, where that is not in the world: a
        /// library character's (see Abilities chosen as a character is made in docs/engine/characters.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_name: Option<String>,
        ready: bool,
        /// Uses spent already, as a library character brings it.
        #[serde(default, skip_serializing_if = "no_uses")]
        used: u64,
    },
    /// It has it no longer.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    AbilityLost {
        ability: String,
        instance: EntityId,
    },
    /// An ability made ready, or not.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    AbilityReadied {
        ability: String,
        instance: EntityId,
        ready: bool,
    },
    /// An action used an ability with uses, leaving these.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    AbilityUsed {
        ability: String,
        instance: EntityId,
        left: u64,
    },
    /// One use of an ability given back, by `recover` with `ability`,
    /// leaving these.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    UseRecovered {
        ability: String,
        instance: EntityId,
        left: u64,
    },
    /// The target recovered (see Recovery in docs/engine/abilities.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    Recovered {
        recovery: String,
    },
    /// The same status landed again with `repeat = "longest"`, and its
    /// instance now lasts longer (see Several at once in docs/dsl/statuses.md).
    StatusLonger {
        status: String,
        instance: EntityId,
        /// When it was to end, and now ends, in Game Time; none if it lasts
        /// until ended.
        #[serde(skip_serializing_if = "Option::is_none")]
        before: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        due: Option<u64>,
    },
    /// A seat started playing something else, or nothing (see Swap and possession in docs/engine/seats.md).
    PlayStarted {
        seat: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        entity: Option<EntityId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        due: Option<u64>,
    },
    /// That ended.
    PlayEnded {
        seat: EntityId,
        #[serde(skip_serializing_if = "Option::is_none")]
        entity: Option<EntityId>,
        how: StatusEnd,
    },
    /// Statuses are about to end, as a character or a scenario is leaving.
    StatusesLeaving {
        how: StatusEnd,
    },
    /// A source stopped keeping up a use. Its instances end, caused by this.
    SustainEnded {
        sustain: String,
        source: EntityId,
        #[serde(rename = "use")]
        use_id: u64,
        how: SustainEnd,
    },
    /// A use's last instance ended, so the use has (see Uses in docs/engine/statuses.md).
    /// It is caused by that instance's end.
    UseEnded {
        #[serde(rename = "use")]
        use_id: u64,
        /// The status of its instances, or empty for a use of what `create`
        /// made (see Keeping up what was made in docs/dsl/statuses.md).
        status: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<EntityId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sustain: Option<String>,
    },
    /// A status's instance ended, with what it held then.
    StatusEnded {
        status: String,
        instance: EntityId,
        how: StatusEnd,
        stored: BTreeMap<String, Value>,
    },
    Moved {
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<EntityId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        from_holder: Option<String>,
        /// Where it went, or nothing for the Off Map.
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<EntityId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        to_holder: Option<String>,
        /// Where on the map it stood.
        #[serde(skip_serializing_if = "Option::is_none")]
        from_at: Option<Point>,
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        to_at: Option<Point>,
        /// What a step of a walk cost.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        cost: Option<Decimal>,
        /// A free move, by the player, which used no rules (see Free move in
        /// docs/engine/maps.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        free: bool,
        /// A GM's edit which moved it past a status which held it in place,
        /// and what that said (see Held in place in docs/dsl/statuses.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        forced: Option<String>,
    },
    /// The GM changed a map's settings, land or regions.
    MapChanged {
        map: EntityId,
        what: String,
        /// Of a layer no player can see, so for the GM alone.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    WallAdded {
        map: EntityId,
        wall: u64,
    },
    WallRemoved {
        map: EntityId,
        wall: u64,
    },
    /// The GM chose whether free move is on, or left it to the rules.
    FreeMoveSet {
        #[serde(skip_serializing_if = "Option::is_none")]
        on: Option<bool>,
    },
    /// The tick waiting at the Prompt which caused this was abandoned, by a
    /// restart or an undo, before it was done: what started it, which is
    /// recorded only as a tick completes (see How a stopped tick is kept:
    /// replay in docs/engine/rolls.md).
    Abandoned {
        start: Box<crate::world::TickStart>,
        /// Whether what started it was run secretly, so it is the GM's alone.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
    },
    /// A status could not start on the target, which is immune to it, or
    /// whose `require` failed, with why (see Immunity in docs/dsl/statuses.md).
    StatusRefused {
        status: String,
        reason: String,
    },
    /// A seat, the target, rolls its own dice, or stops.
    OwnDiceSet {
        on: bool,
    },
    /// A seat of the world, the target, added, set aside or brought back
    /// (see Seats in docs/engine/seats.md).
    SeatChanged {
        change: crate::world::SeatChange,
    },
    /// The GM shows a picture of the world's to these seats, or to everyone
    /// (see Assets in a world in docs/server/api-server.md).
    Shown {
        asset: u64,
        label: String,
        to: crate::world::ShownTo,
    },
    /// The GM takes a picture back from these seats, or from everyone.
    Hidden {
        asset: u64,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<Vec<EntityId>>,
    },
    /// A hidden grant of the target, an item, is told to its bearer's
    /// player before it is given (see Hidden until it is given in docs/dsl/abilities.md).
    GrantRevealed {
        grant: String,
    },
    /// The target's portrait is one of the world's pictures, or none (see
    /// Assets in a world in docs/server/api-server.md).
    PortraitSet {
        #[serde(skip_serializing_if = "Option::is_none")]
        asset: Option<u64>,
        label: String,
    },
    /// The GM accepts each throw a player enters, or stops.
    AcceptDiceSet {
        on: bool,
    },
    /// The GM decided how a roll comes out, for when it is made again (see
    /// Deciding a roll in docs/engine/gm.md). The target is the roller.
    RollDecided {
        roll: String,
        succeeded: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grade: Option<String>,
    },
    /// Time runs while exploring, or waits for the GM.
    TimeRunsSet {
        on: bool,
    },
    /// The GM switched their mode (see The GM's hands free in docs/engine/gm.md).
    GmSet {
        mode: charming_rpg_dsl::model::GmMode,
    },
    /// The rules play the target, or no longer do.
    RulesPlaySet {
        on: bool,
    },
    /// A note for the GM, on the Timeline for them alone.
    Reminded {
        note: String,
    },
    /// A trigger went off, for the entry's target (see Triggers in docs/engine/maps.md).
    /// What it did is caused by what set it off, and this is for the GM alone.
    TriggerFired {
        map: EntityId,
        trigger: u64,
        name: String,
    },
    /// A zone's trigger went off, for the entry's target (see Zones in docs/dsl/maps.md),
    /// named by the type with the zone and the trigger, e.g.
    /// `moonbeam.burn`. As for a map's, it is for the GM alone.
    ZoneFired {
        bearer: EntityId,
        name: String,
    },
    /// The GM changed a trigger, which only they may know of.
    TriggerEdited {
        map: EntityId,
        trigger: u64,
        what: String,
    },
    /// A walk began: the cause of its steps (see The `walk` effect in
    /// docs/engine/maps.md).
    Walk {
        path: Vec<Point>,
        forced: bool,
        /// Those who step with it, from its `with`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        with: Vec<EntityId>,
        /// Those its `with` named who did not stand on its cell, so stayed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<EntityId>,
    },
    /// Characters went into `site` of `map`, to the map `to`: the first is
    /// the entry's target, and `with` the rest (see Sites in docs/dsl/maps.md).
    SiteEntered {
        map: EntityId,
        site: String,
        to: EntityId,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        with: Vec<EntityId>,
    },
    /// Characters came out of the map `from` by `site` of `map`.
    SiteLeft {
        map: EntityId,
        site: String,
        from: EntityId,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        with: Vec<EntityId>,
    },
    /// A fog group found `site` of `map` by sight, its cell first seen.
    SiteFound {
        map: EntityId,
        site: String,
        group: String,
    },
    /// A walk stopped, after `steps` steps. `stopped` says why it did not
    /// reach the end of its route, if it did not.
    WalkEnded {
        steps: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        stopped: Option<String>,
    },
    /// An ordered container was shuffled, into this order, top first, with
    /// the generator's state before and after (see Decks and making entities in docs/engine/decks.md).
    Shuffled {
        holder: String,
        order: Vec<EntityId>,
        rng_before: u64,
        rng_after: u64,
    },
    /// A `draw` finished. Each card has its own `Moved`.
    Drawn {
        holder: String,
        to: EntityId,
        to_holder: String,
        /// How many were asked for, or `None` for as many as `until` wanted.
        #[serde(skip_serializing_if = "Option::is_none")]
        asked: Option<u64>,
        drawn: u64,
        /// Why it stopped short, if it did.
        #[serde(skip_serializing_if = "Option::is_none")]
        stopped: Option<String>,
    },
    /// The random number generator's seed, when a world is created.
    Seed {
        seed: u64,
    },
    /// Dice were rolled, with the generator's state before and after.
    Roll {
        name: String,
        /// Boxed, as it is much the largest of an entry's kinds.
        record: Box<RollRecord>,
        rng_before: u64,
        rng_after: u64,
        /// What the roll block's `succeeds` read, e.g. `this.total = 36` and
        /// `chance = 40`, so the outcome can be explained.
        #[serde(default)]
        outcome_reads: Vec<String>,
        /// What the margin, each grade's condition and each extra read, in
        /// that order, by name, e.g. `grade.partial` (see Outcomes in docs/dsl/rolls.md).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        graded_reads: Vec<(String, Vec<String>)>,
        /// The entry of the act it was done for, where it has one (see
        /// Origins in docs/dsl/rules.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<u64>,
    },
    /// A rule or reaction stopped an act as it began, which gave back what
    /// it had paid on these attributes of its actor (see An action's start
    /// in docs/engine/rolls.md). `act` is the act's entry.
    ActStopped {
        act: u64,
        refunded: Vec<String>,
    },
    /// A `let` value an action worked out, with the values it read, so every
    /// check can be explained from the Timeline alone.
    Value {
        name: String,
        value: Value,
        reads: Vec<String>,
    },
    /// The `when` condition of an effect, including effects it skipped.
    Condition {
        effect: String,
        value: bool,
    },
    /// A tick was halted and rolled back, by an error or the Pass limit.
    Halted {
        reason: String,
    },
    /// An error which did not halt a tick, e.g. in a Derived Attribute, or
    /// in a part of a message, which it follows.
    Error {
        message: String,
    },
    /// An action or rule asked the GM for Game Time to pass (see Time in docs/engine/time.md).
    TimeRequested {
        amount: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<Message>,
    },
    /// The GM's answer to a request for time, or the GM moving time on
    /// without one. The actor is `GM` or `auto GM`.
    TimeAnswered {
        answer: TimeAnswer,
        amount: u64,
    },
    /// One unit of Game Time passed, starting its own tick; `now` is the new
    /// Game Time.
    TimePassed {
        now: u64,
    },
    /// A rule or reaction changed a roll being made (see Rolls in docs/engine/rolls.md). `total`
    /// is the roll's total after the change.
    RollChanged {
        roll: String,
        step: RollStep,
        total: Decimal,
    },
    /// A tick stopped at a Prompt, waiting for the target's answer.
    Prompted {
        reaction: String,
        question: Message,
    },
    /// A Prompt was answered, for the target, by the player or the GM.
    Answered {
        reaction: String,
        yes: bool,
        by: Answerer,
        /// What a yes chose (see A choice in a reaction in docs/engine/rolls.md).
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        inputs: Inputs,
        /// For a throw, the faces entered (see Real dice in docs/engine/randomness.md).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        faces: Vec<u32>,
        /// For a throw, rolled by the generator instead.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        generator: bool,
    },
    /// A reaction offered in a tick, with its answer; the cause of its costs
    /// and effects.
    Reaction {
        reaction: String,
        yes: bool,
        by: Answerer,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        inputs: Inputs,
    },
    /// An event was put on the Queue, to be emitted when Game Time is `due`.
    Scheduled {
        event: String,
        args: Vec<String>,
        due: u64,
    },
}

/// Who answered a Prompt (see Acting for a player in docs/features/visibility.md). Deputies
/// come with Users.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answerer {
    Player,
    Gm,
    /// The rules, for a creature nobody plays, by a reaction's `unplayed`
    /// (see Reactions for creatures nobody plays in docs/engine/turns.md).
    Rules,
}

impl Answerer {
    /// How the Timeline says who answered.
    pub fn text(self) -> &'static str {
        match self {
            Answerer::Player => "the player",
            Answerer::Gm => "the GM",
            Answerer::Rules => "the rules",
        }
    }
}

/// What the GM did with a request for time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeAnswer {
    /// The requested time passes.
    Approved,
    /// Time passes by the GM's choice, with or without a request.
    Advanced,
    /// The request is refused; no time passes.
    Held,
    /// What asked for it was cancelled, with `unschedule`, so it goes.
    Withdrawn,
}

/// A roll, with everything which made its result (see Rolls as records in
/// DSL.md). MVP 2 only rolls dice; re-rolls and additions come later, and
/// will add steps without changing this format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollRecord {
    pub notation: String,
    pub tags: Vec<String>,
    pub dice: Vec<DieRecord>,
    pub steps: Vec<RollStep>,
    /// The kept dice, before anything was added.
    pub natural: Decimal,
    pub total: Decimal,
    /// How many active roll modifiers set each flag.
    pub flags: BTreeMap<String, u32>,
    /// The outcome, if the roll block says what success means.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub succeeded: Option<bool>,
    /// How far the roll went over or under what it needed, if the roll
    /// block gives a `margin` (see Outcomes in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<Decimal>,
    /// The grade, for a roll with an outcome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<RollGrade>,
    /// Each of the outcome's extras: true or false, or a number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extras: BTreeMap<String, Value>,
    /// How many of each declared symbol the kept dice show (see Dice in docs/dsl/dice.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub symbols: BTreeMap<String, u32>,
    /// A roll's named terms, each with its notation, in the order thrown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<(String, String)>,
    /// An outcome decided by `set_outcome`, which working the outcome out
    /// again keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided: Option<bool>,
    /// The grade the GM decided for it (see Deciding a roll in docs/engine/gm.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_grade: Option<String>,
    /// Each part of its total, in order: its terms, then what was added to
    /// it (see A roll's parts in docs/dsl/rolls.md).
    #[serde(default)]
    pub parts: Vec<RollPart>,
    /// The roll it was made against, by whoever opposed it (see Opposed
    /// rolls in MVP36.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opposed: Option<Box<RollRecord>>,
    /// What scales the total, or holds it to a floor, after every addition,
    /// in order, each with the part which is the difference it makes, so the
    /// parts still sum to the total (see A roll scaled in docs/dsl/rolls.md). Worked
    /// out again whenever the total changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjusts: Vec<Adjust>,
    /// For a roll on a random table, the row its total chose (see Random
    /// tables in docs/dsl/tables.md). The module makes no rolls, so reads none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub table: Option<TableRolled>,
}

/// The row a roll on a random table chose: the table, the row's key as
/// written, e.g. "96+", the row as content reads it, and how it is said.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableRolled {
    pub table: String,
    pub key: String,
    pub row: Value,
    pub said: String,
    /// For the roll a row made on another table, the total it came to: the
    /// first roll's is its record's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<Decimal>,
    /// The roll its row made on another table, a roll of its own on the
    /// Timeline, caused by the first (see Random tables in docs/dsl/tables.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<Box<TableRolled>>,
}

impl TableRolled {
    /// The row it rolled on another table, as `roll.<name>.then`: `table`,
    /// `key`, `row`, `said`, its `total`, and its own `then`, or `null`.
    pub fn then_value(&self) -> Value {
        Value::Object(BTreeMap::from([
            ("table".to_string(), Value::String(self.table.clone())),
            ("key".to_string(), Value::String(self.key.clone())),
            ("row".to_string(), self.row.clone()),
            ("said".to_string(), Value::String(self.said.clone())),
            (
                "total".to_string(),
                self.total.map_or(Value::Null, Value::Number),
            ),
            (
                "then".to_string(),
                self.then.as_ref().map_or(Value::Null, |t| t.then_value()),
            ),
        ]))
    }

    /// This row, then each row it rolled on another table, in order.
    pub fn chain(&self) -> Vec<&TableRolled> {
        let mut out = vec![self];
        while let Some(next) = out.last().and_then(|t| t.then.as_deref()) {
            out.push(next);
        }
        out
    }
}

/// A scale or a floor on a roll's total: the part it is, and what it does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adjust {
    pub part: usize,
    pub how: AdjustHow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AdjustHow {
    /// Multiplied by `by`, then rounded to a whole number.
    Scale {
        by: Decimal,
        round: charming_rpg_dsl::model::RoundTo,
    },
    /// At least `at`.
    Floor { at: Decimal },
}

impl AdjustHow {
    /// What it makes of `total`.
    pub fn apply(&self, total: Decimal) -> Option<Decimal> {
        match self {
            AdjustHow::Scale { by, round } => total.checked_mul(*by)?.round_whole(round.rounding()),
            AdjustHow::Floor { at } => Some(std::cmp::max(total, *at)),
        }
    }
}

/// A part of a roll's total: one of its terms, or something added to it,
/// with its own tags and where it came from (see A roll's parts in docs/dsl/rolls.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollPart {
    /// The term's name, the modifier's, or the rule's or reaction's which
    /// added it.
    pub name: String,
    /// Its notation, or its number, as text.
    pub dice: String,
    pub total: Decimal,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Whoever added it: a modifier's holder, or `add_to_roll`'s `source`.
    /// A term has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<EntityId>,
    /// A number it adds beside its dice: all of a term or an addition which
    /// is a number.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub fixed: Decimal,
    /// Its dice are the roll's own, which `natural` counts.
    #[serde(default, skip_serializing_if = "is_false")]
    pub own: bool,
}

fn is_nothing(n: &Decimal) -> bool {
    *n == Decimal::ZERO
}

impl RollPart {
    /// As expressions see it, as one of `parts`.
    fn to_value(&self) -> Value {
        Value::Object(BTreeMap::from([
            ("name".to_string(), Value::String(self.name.clone())),
            ("dice".to_string(), Value::String(self.dice.clone())),
            ("total".to_string(), Value::Number(self.total)),
            (
                "tags".to_string(),
                Value::List(
                    self.tags
                        .iter()
                        .map(|t| Value::block(BlockKind::RollTag, t))
                        .collect(),
                ),
            ),
            (
                "source".to_string(),
                self.source.map_or(Value::Null, Value::Entity),
            ),
        ]))
    }
}

/// A roll's grade: which outcome, and which of its grades (see Outcomes in docs/dsl/rolls.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollGrade {
    pub outcome: String,
    pub grade: String,
}

impl RollGrade {
    /// As expressions see it, e.g. `outcome.move.partial`.
    pub fn to_value(&self) -> Value {
        Value::block(
            BlockKind::Grade,
            &format!("{}.{}", self.outcome, self.grade),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DieRecord {
    /// How many faces it has.
    pub sides: u32,
    /// The number it shows: 0 for a face with no number, and for a die
    /// which compounds, the sum of its parts.
    pub face: i64,
    pub kept: bool,
    /// Earlier faces, if the die was re-rolled.
    pub rerolls: Vec<i64>,
    /// For dice added by a roll modifier, the modifier and its entity.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Whether the die is subtracted from the total, e.g. from `-1d20`.
    #[serde(default)]
    pub negative: bool,
    /// The declared die it is, or none for `NdM` (see Dice in docs/dsl/dice.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub die: Option<String>,
    /// The symbols its face shows, and for a die which compounds, those of
    /// each part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
    /// Its face has no number, only symbols, or none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_number: bool,
    /// For a die which compounded, each face it showed, e.g. `[8, 8, 2]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<i64>,
    /// For a die an explosion added, the place of the die it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exploded_from: Option<usize>,
    /// The roll's term it belongs to, for a roll with `terms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<String>,
    /// Which term of the roll's notation it was thrown for, so which dice
    /// are kept can be worked out again.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub group: u32,
    /// No longer part of the roll: an explosion of a die which was
    /// re-rolled. It stays in the record, as an earlier face does.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dropped: bool,
    /// The roll's part it belongs to, by its place in `parts`.
    #[serde(default, skip_serializing_if = "is_first")]
    pub part: usize,
    /// Who entered its face from their own dice, if someone did, so the
    /// generator was not drawn for it (see Real dice in docs/engine/randomness.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entered: Option<Answerer>,
    /// The face it was thrown as, if a modifier's `maximise` counted it at
    /// its highest face instead (see A roll's dice maximised in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximised_from: Option<i64>,
}

fn is_first(n: &usize) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !b
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl DieRecord {
    /// A die showing `face`, kept, of no term, not yet re-rolled.
    pub fn new(sides: u32, face: &charming_rpg_dsl::dice::Face, die: Option<&str>) -> DieRecord {
        DieRecord {
            sides,
            face: face.value.unwrap_or(0),
            kept: true,
            rerolls: Vec::new(),
            source: None,
            negative: false,
            die: die.map(str::to_string),
            symbols: face.symbols.clone(),
            no_number: face.value.is_none(),
            parts: Vec::new(),
            exploded_from: None,
            term: None,
            group: 0,
            dropped: false,
            part: 0,
            entered: None,
            maximised_from: None,
        }
    }

    /// The die as expressions see it: one of `rolled_dice`, and `each` in a
    /// `reroll`'s condition. `place` is where it is in `rolled`, from 0.
    pub fn to_value(&self, place: usize) -> Value {
        let whole = |n: &i64| Value::whole(*n);
        let symbols = self.symbols.iter().map(|s| Value::String(s.clone()));
        Value::Object(BTreeMap::from([
            (
                "place".to_string(),
                Value::whole(i64::try_from(place).unwrap_or(i64::MAX)),
            ),
            (
                "die".to_string(),
                self.die.clone().map_or(Value::Null, Value::String),
            ),
            ("symbols".to_string(), Value::List(symbols.collect())),
            (
                "parts".to_string(),
                Value::List(self.parts.iter().map(whole).collect()),
            ),
            ("face".to_string(), Value::whole(self.face)),
            ("sides".to_string(), Value::whole(i64::from(self.sides))),
            ("kept".to_string(), Value::Bool(self.kept)),
            (
                "rerolls".to_string(),
                Value::List(self.rerolls.iter().map(whole).collect()),
            ),
        ]))
    }

    /// One of the roll's own dice, not added by a modifier, and still part
    /// of it.
    pub fn own(&self) -> bool {
        self.source.is_none() && !self.dropped
    }

    /// What it showed, as the Timeline says it: its number, or its parts,
    /// e.g. `8+8+2`, then its symbols; `blank` for a face with neither. A
    /// die an explosion added starts with `!`.
    pub fn text(&self) -> String {
        let mut said = Vec::new();
        if !self.parts.is_empty() {
            let parts: Vec<String> = self.parts.iter().map(i64::to_string).collect();
            said.push(format!("{}={}", parts.join("+"), self.face));
        } else if !self.no_number {
            said.push(match self.maximised_from {
                Some(was) => format!("{} (rolled {was})", self.face),
                None => self.face.to_string(),
            });
        }
        said.extend(self.symbols.iter().cloned());
        let text = if said.is_empty() {
            "blank".to_string()
        } else {
            said.join(" ")
        };
        if self.exploded_from.is_some() {
            format!("!{text}")
        } else {
            text
        }
    }
}

/// What a step of a roll did, as the words stored on the Timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollStepKind {
    Flag,
    Rolled,
    Kept,
    Added,
    /// Its total multiplied by a modifier's `scale`, and rounded.
    Scaled,
    /// Its total raised to a modifier's `at_least`.
    Floored,
    /// Its dice counted at their highest faces, by a modifier's `maximise`.
    Maximised,
    Outcome,
    Rerolled,
    Replaced,
    /// Its outcome decided, whatever its dice (`set_outcome`).
    Decided,
}

impl std::fmt::Display for RollStepKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RollStepKind::Flag => "flag",
            RollStepKind::Rolled => "rolled",
            RollStepKind::Kept => "kept",
            RollStepKind::Added => "added",
            RollStepKind::Scaled => "scaled",
            RollStepKind::Floored => "floored",
            RollStepKind::Maximised => "maximised",
            RollStepKind::Outcome => "outcome",
            RollStepKind::Rerolled => "rerolled",
            RollStepKind::Replaced => "replaced",
            RollStepKind::Decided => "decided",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollStep {
    pub kind: RollStepKind,
    /// What made the step, e.g. `action throw`.
    pub source: String,
    /// What the step did, e.g. `2d100kl1: 61, 23` or `-1d20 = -7`.
    #[serde(default)]
    pub detail: String,
}

impl RollRecord {
    /// Works out `natural` again from the kept dice, keeping what was added
    /// to the total, and counts the symbols again (see Dice in docs/dsl/dice.md).
    pub fn recount(&mut self) -> Option<()> {
        let added = self.total.checked_sub(self.natural)?;
        let natural = self
            .dice
            .iter()
            .filter(|d| d.own() && d.kept)
            .try_fold(0i64, |sum, d| sum.checked_add(d.face))?;
        self.natural = Decimal::from_int(natural)?;
        self.total = self.natural.checked_add(added)?;
        self.count_symbols();
        self.count_parts()?;
        self.adjust()
    }

    /// Works its scales and floors out again, on its total without them:
    /// each part's difference, and the total it gives (see A roll scaled in
    /// DSL.md).
    pub fn adjust(&mut self) -> Option<()> {
        if self.adjusts.is_empty() {
            return Some(());
        }
        let mut base = self.total;
        for a in &self.adjusts {
            base = base.checked_sub(self.parts.get(a.part)?.total)?;
        }
        for a in &self.adjusts {
            let next = a.how.apply(base)?;
            let part = self.parts.get_mut(a.part)?;
            part.total = next.checked_sub(base)?;
            part.fixed = part.total;
            base = next;
        }
        self.total = base;
        Some(())
    }

    /// Works out each part with dice again from its dice, kept and not
    /// dropped, and what it adds beside them.
    pub fn count_parts(&mut self) -> Option<()> {
        for (i, part) in self.parts.iter_mut().enumerate() {
            let mut dice = self.dice.iter().filter(|d| d.part == i).peekable();
            if dice.peek().is_none() {
                continue;
            }
            let sum = dice
                .filter(|d| d.kept && !d.dropped)
                .try_fold(0i64, |sum, d| {
                    sum.checked_add(if d.negative { -d.face } else { d.face })
                })?;
            part.total = Decimal::from_int(sum)?.checked_add(part.fixed)?;
        }
        Some(())
    }

    /// The roll's own dice replaced by a number: the first part with dice
    /// of its own reads it, and any other reads nothing of its dice (see
    /// Changing a roll in docs/dsl/rolls.md).
    pub fn replace_own(&mut self, value: Decimal) -> Option<()> {
        let mut first = true;
        for part in self.parts.iter_mut().filter(|p| p.own) {
            let dice = if first { value } else { Decimal::ZERO };
            first = false;
            part.total = dice.checked_add(part.fixed)?;
        }
        Some(())
    }

    /// How many of each declared symbol the kept dice show, those added by
    /// modifiers too. A `-` before dice subtracts no symbols.
    pub fn count_symbols(&mut self) {
        let counted = symbol_counts(self.dice.iter(), &self.symbols);
        self.symbols = counted;
    }

    /// The roll as expressions see it, as `roll.<name>`.
    pub fn to_value(&self) -> Value {
        // Each of the dice `rolled` reads, its place there with it.
        let rolled_dice = self
            .dice
            .iter()
            .filter(|d| d.own())
            .enumerate()
            .map(|(place, d)| d.to_value(place))
            .collect();
        // The roll's own kept dice; dice added by modifiers are not faces.
        let faces = self
            .dice
            .iter()
            .filter(|d| d.kept && d.own())
            .map(|d| Value::whole(d.face))
            .collect();
        let flags = self
            .flags
            .iter()
            .map(|(k, v)| (k.clone(), Value::whole(i64::from(*v))))
            .collect();
        Value::Object(BTreeMap::from([
            ("total".to_string(), Value::Number(self.total)),
            ("natural".to_string(), Value::Number(self.natural)),
            ("faces".to_string(), Value::List(faces)),
            (
                "tags".to_string(),
                Value::List(
                    self.tags
                        .iter()
                        .map(|t| Value::block(BlockKind::RollTag, t))
                        .collect(),
                ),
            ),
            ("dice".to_string(), Value::String(self.notation.clone())),
            // Every one of the roll's own dice, kept or not, e.g. both dice
            // of a roll with advantage.
            (
                "rolled".to_string(),
                Value::List(
                    self.dice
                        .iter()
                        .filter(|d| d.own())
                        .map(|d| Value::whole(d.face))
                        .collect(),
                ),
            ),
            ("rolled_dice".to_string(), Value::List(rolled_dice)),
            ("symbols".to_string(), symbols_value(&self.symbols)),
            (
                "parts".to_string(),
                Value::List(self.parts.iter().map(RollPart::to_value).collect()),
            ),
            (
                "terms".to_string(),
                Value::Object(
                    self.terms
                        .iter()
                        .enumerate()
                        .map(|(i, (name, notation))| {
                            (name.clone(), self.term_value(i, name, notation))
                        })
                        .collect(),
                ),
            ),
            ("flags".to_string(), Value::Object(flags)),
            (
                "succeeded".to_string(),
                self.succeeded.map_or(Value::Null, Value::Bool),
            ),
            (
                "margin".to_string(),
                self.margin.map_or(Value::Null, Value::Number),
            ),
            (
                "grade".to_string(),
                self.grade.as_ref().map_or(Value::Null, RollGrade::to_value),
            ),
            ("extra".to_string(), Value::Object(self.extras.clone())),
            ("made".to_string(), Value::Bool(true)),
            (
                "opposed".to_string(),
                self.opposed.as_ref().map_or(Value::Null, |o| o.to_value()),
            ),
            (
                "row".to_string(),
                self.table.as_ref().map_or(Value::Null, |t| t.row.clone()),
            ),
            (
                "then".to_string(),
                self.table
                    .as_ref()
                    .and_then(|t| t.then.as_ref())
                    .map_or(Value::Null, |t| t.then_value()),
            ),
        ]))
    }

    /// What a roll whose `when` is false reads as: nothing thrown, a total
    /// of 0, and `made` false (see Dice in docs/dsl/dice.md).
    pub fn not_made(tags: Vec<String>) -> Value {
        let nothing = RollRecord {
            notation: String::new(),
            tags,
            dice: Vec::new(),
            steps: Vec::new(),
            natural: Decimal::ZERO,
            total: Decimal::ZERO,
            flags: BTreeMap::new(),
            succeeded: None,
            margin: None,
            grade: None,
            extras: BTreeMap::new(),
            symbols: BTreeMap::new(),
            terms: Vec::new(),
            decided: None,
            decided_grade: None,
            parts: Vec::new(),
            opposed: None,
            adjusts: Vec::new(),
            table: None,
        };
        let mut value = nothing.to_value();
        if let Value::Object(fields) = &mut value {
            fields.insert("made".to_string(), Value::Bool(false));
        }
        value
    }

    /// One of a roll's terms, as `this.terms.<name>`: its own dice, without
    /// what modifiers add. Its total and tags are its part's, the term's
    /// place among them, so a term which is a number gives it.
    fn term_value(&self, place: usize, name: &str, notation: &str) -> Value {
        let part = self.parts.get(place);
        let dice: Vec<&DieRecord> = self
            .dice
            .iter()
            .filter(|d| d.own() && d.term.as_deref() == Some(name))
            .collect();
        let faces: Vec<i64> = dice.iter().filter(|d| d.kept).map(|d| d.face).collect();
        let natural = Value::whole(faces.iter().sum());
        let total = part.map_or(natural.clone(), |p| Value::Number(p.total));
        let tags = part.map_or(Value::List(Vec::new()), |p| {
            Value::List(
                p.tags
                    .iter()
                    .map(|t| Value::block(BlockKind::RollTag, t))
                    .collect(),
            )
        });
        Value::Object(BTreeMap::from([
            ("total".to_string(), total),
            ("natural".to_string(), natural),
            ("tags".to_string(), tags),
            (
                "faces".to_string(),
                Value::List(faces.into_iter().map(Value::whole).collect()),
            ),
            (
                "rolled".to_string(),
                Value::List(dice.iter().map(|d| Value::whole(d.face)).collect()),
            ),
            ("dice".to_string(), Value::String(notation.to_string())),
            (
                "symbols".to_string(),
                symbols_value(&symbol_counts(dice.iter().copied(), &self.symbols)),
            ),
        ]))
    }
}

/// How many of each symbol `dice` show, kept and not dropped, for the
/// symbols in `declared`.
fn symbol_counts<'a>(
    dice: impl Iterator<Item = &'a DieRecord>,
    declared: &BTreeMap<String, u32>,
) -> BTreeMap<String, u32> {
    let mut counted: BTreeMap<String, u32> = declared.keys().map(|k| (k.clone(), 0)).collect();
    for d in dice.filter(|d| d.kept && !d.dropped) {
        for s in &d.symbols {
            if let Some(n) = counted.get_mut(s) {
                *n += 1;
            }
        }
    }
    counted
}

fn symbols_value(symbols: &BTreeMap<String, u32>) -> Value {
    Value::Object(
        symbols
            .iter()
            .map(|(k, v)| (k.clone(), Value::whole(i64::from(*v))))
            .collect(),
    )
}

/// A Content Layer a world was made with, as the Timeline records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerUsed {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// A SHA-256 of its files as written.
    pub hash: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
}

impl LayerUsed {
    /// Each layer a game was loaded with, in its order.
    pub fn of(game: &charming_rpg_dsl::model::GameDefinition) -> Vec<LayerUsed> {
        game.layers
            .iter()
            .map(|l| LayerUsed {
                id: l.id.clone(),
                name: l.name.clone(),
                version: l.version.clone(),
                hash: l.hash.clone(),
                over: l.over,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lifecycle {
    WorldCreated,
    GameResumed,
    ScenarioEnded,
    Restarted,
}

impl EntryKind {
    /// Whether only the GM may know this was recorded. A client is told its
    /// place on the Timeline as if such entries were not there (see
    /// `Secrets`), or how far an id rises would say something happened.
    pub fn for_gm_alone(&self) -> bool {
        matches!(
            self,
            EntryKind::Reminded { .. }
                | EntryKind::TriggerFired { .. }
                | EntryKind::ZoneFired { .. }
                | EntryKind::TriggerEdited { .. }
                | EntryKind::Edited { secret: true, .. }
                | EntryKind::MapChanged { secret: true, .. }
                | EntryKind::Abandoned { secret: true, .. }
                | EntryKind::EditSentBack { .. }
                | EntryKind::SiteFound { .. }
                // Told to those shown by the Log, and to whoever sees what
                // a portrait is of by its views (see Assets in a world in docs/server/api-server.md)
                | EntryKind::Shown {
                    to: crate::world::ShownTo::Seats(_),
                    ..
                }
                | EntryKind::Hidden { from: Some(_), .. }
                | EntryKind::PortraitSet { .. }
        )
    }

    /// Whether it starts something the GM runs secretly: a command or an
    /// ask (see Secret rolls in docs/engine/visibility.md).
    pub fn secret_start(&self) -> bool {
        matches!(
            self,
            EntryKind::Command { secret: true, .. }
                | EntryKind::Asked { secret: true, .. }
                | EntryKind::TableAsked { secret: true, .. }
        )
    }

    /// Whether it is kept from players when what caused it is run
    /// secretly: what was worked out, such as rolls, values, messages and
    /// reactions, and not what changed, which views show as Visibility says
    /// (see Secret rolls in docs/engine/visibility.md).
    pub fn secret_with_cause(&self) -> bool {
        matches!(
            self,
            EntryKind::CommandSkipped { .. }
                | EntryKind::AskOpened { .. }
                | EntryKind::AskSkipped { .. }
                | EntryKind::AskAnswered { .. }
                | EntryKind::Together { .. }
                | EntryKind::Message { .. }
                | EntryKind::Event { .. }
                | EntryKind::RuleRun { .. }
                | EntryKind::Call { .. }
                | EntryKind::BecameTrue { .. }
                | EntryKind::Roll { .. }
                | EntryKind::RollChanged { .. }
                | EntryKind::Value { .. }
                | EntryKind::Condition { .. }
                | EntryKind::Reaction { .. }
                | EntryKind::Halted { .. }
                | EntryKind::Error { .. }
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            EntryKind::Lifecycle { .. } => "lifecycle",
            EntryKind::Turn { .. } => "turn",
            EntryKind::Edited { .. } => "edited",
            EntryKind::Undone { .. } => "undone",
            EntryKind::ChapterStarted { .. } => "chapter started",
            EntryKind::LayersChanged { .. } => "layers changed",
            EntryKind::EndAsked { .. } => "end asked",
            EntryKind::TreasureAsked { .. } => "treasure asked",
            EntryKind::TableAsked { .. } => "table asked",
            EntryKind::ScheduledDropped { .. } => "scheduled dropped",
            EntryKind::Unscheduled { .. } => "unscheduled",
            EntryKind::ChapterEvent { .. } => "chapter event",
            EntryKind::SessionStarted { .. } => "session started",
            EntryKind::SessionEnded { .. } => "session ended",
            EntryKind::EntityCreated { .. } => "entity created",
            EntryKind::Renamed { .. } => "renamed",
            EntryKind::EditRolled { .. } => "edit rolled",
            EntryKind::EditSentBack { .. } => "edit sent back",
            EntryKind::EntityRemoved { .. } => "entity removed",
            EntryKind::Action { .. } => "action",
            EntryKind::RejectedAction { .. } => "rejected action",
            EntryKind::Command { .. } => "command",
            EntryKind::CommandSkipped { .. } => "command skipped",
            EntryKind::Message { .. } => "message",
            EntryKind::Event { .. } => "event",
            EntryKind::RuleRun { .. } => "rule",
            EntryKind::Call { .. } => "call",
            EntryKind::BecameTrue { .. } => "became true",
            EntryKind::ClockChanged { .. } => "clock changed",
            EntryKind::AttributeChanged { .. } => "attribute changed",
            EntryKind::StatusStarted { .. } => "status started",
            // The module knows no abilities (see What the module carries in docs/page/module.md).
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityGained { .. } => "ability gained",
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityLost { .. } => "ability lost",
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityReadied { .. } => "ability readied",
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::AbilityUsed { .. } => "ability used",
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::UseRecovered { .. } => "use recovered",
            #[cfg(not(target_arch = "wasm32"))]
            EntryKind::Recovered { .. } => "recovered",
            #[cfg(target_arch = "wasm32")]
            EntryKind::AbilityGained { .. }
            | EntryKind::AbilityLost { .. }
            | EntryKind::AbilityReadied { .. }
            | EntryKind::AbilityUsed { .. }
            | EntryKind::UseRecovered { .. }
            | EntryKind::Recovered { .. } => "",
            EntryKind::StatusLonger { .. } => "status longer",
            EntryKind::PlayStarted { .. } => "play started",
            EntryKind::PlayEnded { .. } => "play ended",
            EntryKind::StatusesLeaving { .. } => "statuses leaving",
            EntryKind::StatusEnded { .. } => "status ended",
            EntryKind::SustainEnded { .. } => "sustain ended",
            EntryKind::UseEnded { .. } => "use ended",
            EntryKind::Moved { .. } => "moved",
            EntryKind::Shuffled { .. } => "shuffled",
            EntryKind::Drawn { .. } => "drawn",
            EntryKind::MapChanged { .. } => "map changed",
            EntryKind::WallAdded { .. } => "wall added",
            EntryKind::WallRemoved { .. } => "wall removed",
            EntryKind::FreeMoveSet { .. } => "free move set",
            EntryKind::OwnDiceSet { .. } => "own dice set",
            EntryKind::SeatChanged { .. } => "seat changed",
            EntryKind::Shown { .. } => "shown",
            EntryKind::Hidden { .. } => "hidden",
            EntryKind::PortraitSet { .. } => "portrait set",
            EntryKind::GrantRevealed { .. } => "grant revealed",
            EntryKind::Abandoned { .. } => "abandoned",
            EntryKind::StatusRefused { .. } => "status refused",
            EntryKind::AcceptDiceSet { .. } => "accept dice set",
            EntryKind::RollDecided { .. } => "roll decided",
            EntryKind::TimeRunsSet { .. } => "time runs set",
            EntryKind::GmSet { .. } => "gm set",
            EntryKind::RulesPlaySet { .. } => "rules play set",
            EntryKind::Reminded { .. } => "reminded",
            EntryKind::TriggerFired { .. } => "trigger fired",
            EntryKind::ZoneFired { .. } => "zone fired",
            EntryKind::TriggerEdited { .. } => "trigger edited",
            EntryKind::Walk { .. } => "walk",
            EntryKind::SiteEntered { .. } => "site entered",
            EntryKind::SiteLeft { .. } => "site left",
            EntryKind::SiteFound { .. } => "site found",
            EntryKind::WalkEnded { .. } => "walk ended",
            EntryKind::Seed { .. } => "seed",
            EntryKind::Roll { .. } => "roll",
            EntryKind::Value { .. } => "value",
            EntryKind::Condition { .. } => "condition",
            EntryKind::ActStopped { .. } => "act stopped",
            EntryKind::Halted { .. } => "halted",
            EntryKind::Error { .. } => "error",
            EntryKind::TimeRequested { .. } => "time requested",
            EntryKind::TimeAnswered { .. } => "time answered",
            EntryKind::TimePassed { .. } => "time passed",
            EntryKind::Scheduled { .. } => "scheduled",
            EntryKind::RollChanged { .. } => "roll changed",
            EntryKind::Prompted { .. } => "prompted",
            EntryKind::Answered { .. } => "answered",
            EntryKind::Reaction { .. } => "reaction",
            EntryKind::Asked { .. } => "asked",
            EntryKind::AskOpened { .. } => "ask opened",
            EntryKind::AskRequested { .. } => "ask requested",
            EntryKind::AskRequestAnswered { .. } => "ask request answered",
            EntryKind::AskSkipped { .. } => "ask skipped",
            EntryKind::AskAnswered { .. } => "ask answered",
            EntryKind::AskWithdrawn { .. } => "ask withdrawn",
            EntryKind::Together { .. } => "together",
        }
    }
}

/// Which entries and ticks only the GM may know of, so that everyone else is
/// told numbers which those do not raise. It is worked out from the Timeline,
/// read as far as it has grown, and never stored.
#[derive(Debug, Default)]
pub struct Secrets {
    /// The last entry read.
    read: u64,
    /// The ids of entries for the GM alone, in order.
    entries: Vec<u64>,
    /// Those of them which are secret as part of something the GM ran
    /// secretly, in order, which is what makes what they cause secret.
    run: Vec<u64>,
    /// The ticks with nothing else in them, in order.
    ticks: Vec<u64>,
    /// The tick being read, and whether all of it so far is secret.
    open: Option<(u64, bool)>,
}

impl Secrets {
    /// Reads what has been added to the Timeline since it last read, from
    /// the entries held, which are the newest.
    pub fn catch_up(&mut self, held: &[Entry]) {
        let start = held.partition_point(|e| e.id <= self.read);
        for entry in held.get(start..).unwrap_or_default() {
            self.read_entry(entry);
        }
    }

    /// Reads the next entry.
    pub fn read_entry(&mut self, entry: &Entry) {
        let caused = entry
            .cause
            .is_some_and(|c| self.run.binary_search(&c).is_ok());
        let run = secret_in_run(&entry.kind, caused);
        if run {
            self.run.push(entry.id);
        }
        let secret = run || entry.kind.for_gm_alone() || self.undoes_secrets(&entry.kind);
        if secret {
            self.entries.push(entry.id);
        }
        self.read = entry.id;
        if matches!(
            entry.kind,
            EntryKind::Lifecycle {
                what: Lifecycle::Restarted
            }
        ) {
            // The world went back, and its ticks are counted again.
            self.ticks.retain(|t| *t <= entry.tick);
            self.open = None;
            return;
        }
        match &mut self.open {
            Some((tick, all)) if *tick == entry.tick => *all = *all && secret,
            _ => {
                self.close();
                self.open = Some((entry.tick, secret));
            }
        }
    }

    /// Forgets what it read after entry `last`, as those entries were taken
    /// back, never stored. `held` are the entries held, which hold the
    /// tick `last` was in.
    pub fn forget_after(&mut self, last: u64, held: &[Entry]) {
        if self.read <= last {
            return;
        }
        self.entries.retain(|id| *id <= last);
        self.run.retain(|id| *id <= last);
        self.read = last;
        let end = held.partition_point(|e| e.id <= last);
        let Some(tick) = end.checked_sub(1).map(|at| held[at].tick) else {
            self.open = None;
            return;
        };
        self.ticks.retain(|t| *t < tick);
        let all = held[..end]
            .iter()
            .rev()
            .take_while(|e| e.tick == tick)
            .all(|e| self.secret(e.id));
        self.open = Some((tick, all));
    }

    /// Whether `kind` undoes only what the GM alone may know of, so an undo
    /// of a secret ask is as unseen as the ask. Entries count up by one, so
    /// those it undid are each from its first to its last.
    fn undoes_secrets(&self, kind: &EntryKind) -> bool {
        let EntryKind::Undone { first, last, .. } = kind else {
            return false;
        };
        if last < first {
            return false;
        }
        let secret = self.entries.partition_point(|e| e <= last)
            - self.entries.partition_point(|e| e < first);
        secret as u64 == last - first + 1
    }

    /// Whether only the GM may know of the entry `id`.
    pub fn secret(&self, id: u64) -> bool {
        self.entries.binary_search(&id).is_ok()
    }

    fn close(&mut self) {
        if let Some((tick, true)) = self.open.take() {
            self.ticks.push(tick);
        }
    }

    /// An entry's number, to someone who may not know of the secret ones.
    pub fn entry(&self, id: u64) -> u64 {
        id - self.entries.partition_point(|e| *e <= id) as u64
    }

    /// The last entry with that number, which is the real one to read on from.
    pub fn real_entry(&self, number: u64) -> u64 {
        let mut id = number;
        for secret in &self.entries {
            if *secret > id + 1 {
                break;
            }
            id += 1;
        }
        id
    }

    /// A tick's number, to someone who may not know of the secret ones.
    pub fn tick(&self, tick: u64) -> u64 {
        let open = matches!(self.open, Some((t, true)) if t <= tick);
        tick - self.ticks.partition_point(|t| *t <= tick) as u64 - u64::from(open)
    }
}

/// Whether an entry is secret as part of something the GM ran secretly:
/// it starts it, or was worked out by what did, which `caused` says.
pub fn secret_in_run(kind: &EntryKind, caused: bool) -> bool {
    kind.secret_start() || (caused && kind.secret_with_cause())
}

// The module skips the entry which uses it (see AbilityGained).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn no_uses(n: &u64) -> bool {
    *n == 0
}
