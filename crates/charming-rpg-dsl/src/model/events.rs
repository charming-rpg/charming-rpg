//! The names of the events the engine raises, and of what they carry (see Events
//! in docs/dsl/events.md).

/// The engine's own events (see The engine's events in docs/dsl/naming.md), written in
/// full, e.g. `engine.roll_made`.
pub const ENGINE_EVENTS: &[&str] = &[
    "engine.roll_made",
    "engine.roll_resolved",
    ROLL_SETTLED,
    WORLD_STARTED,
    CHAPTER_STARTED,
    CLOCK_FILLED,
    ENGINE_MOVED,
    ENGINE_ENTERED,
    ENGINE_LEFT,
    TURN_STARTED,
    TURN_ENDED,
    ACTION_STARTED,
    ENCOUNTER_ENDED,
    CONTROL_CHANGED,
    RECOVERED,
    SESSION_STARTED,
    SESSION_ENDED,
    SITE_ENTERED,
    SITE_LEFT,
];

/// The engine's events about a roll, which give `trigger.roll` and can have
/// reactions.
pub const ROLL_EVENTS: &[&str] = &["engine.roll_made", "engine.roll_resolved", ROLL_SETTLED];

/// Sent once a roll's moment is over, with its final outcome; what hears it
/// cannot change the roll (see The roll's moment in docs/engine/rolls.md).
pub const ROLL_SETTLED: &str = "engine.roll_settled";

/// Sent once as a chapter after the first begins (see Chapters in docs/engine/worlds.md).
pub const CHAPTER_STARTED: &str = "engine.chapter_started";

/// Sent once as a world begins, with its first scenario, as
/// `engine.chapter_started` is as a later one does (see An event as a world
/// begins in MVP36.md).
pub const WORLD_STARTED: &str = "engine.world_started";

/// Sent to an entity for each step of a walk, and each placement by the rules
/// (see Events on a map in docs/engine/maps.md).
pub const ENGINE_MOVED: &str = "engine.moved";

/// Sent to an entity on crossing a region's edge, after `engine.moved`.
pub const ENGINE_ENTERED: &str = "engine.entered";

pub const ENGINE_LEFT: &str = "engine.left";

/// Sent to the character in a slot as its turn starts and ends, in a game with
/// turns.
pub const TURN_STARTED: &str = "engine.turn_started";

pub const TURN_ENDED: &str = "engine.turn_ended";

/// Sent to whoever takes an action which announces its start, once it has
/// paid and before it does anything, with `trigger.origin` its act, for
/// reactions to answer and to stop (see Stopping an act in docs/dsl/rolls.md).
pub const ACTION_STARTED: &str = "engine.action_started";

/// Sent to each who took part, as an Encounter ends, so what a turn refilled
/// is not left spent (see Encounters in docs/engine/turns.md).
pub const ENCOUNTER_ENDED: &str = "engine.encounter_ended";

/// The action the engine offers a source, for each use it keeps up, to stop
/// it, with no cost (see Sustaining in docs/dsl/statuses.md). A game's own action cannot
/// have this name.
pub const END_SUSTAIN: &str = "end_sustain";

/// Sent to a seat when what it plays changes (see Swap and possession in docs/engine/seats.md).
pub const CONTROL_CHANGED: &str = "engine.control_changed";

/// Sent to each who recovers, with the recovery's name (see Abilities in docs/dsl/abilities.md).
pub const RECOVERED: &str = "engine.recovered";

/// Sent to each character in a seat as the GM starts a session, with
/// `trigger.session`, its number (see Sessions in docs/engine/seats.md).
pub const SESSION_STARTED: &str = "engine.session_started";

/// Sent to each character the GM counts as having played, as a session
/// ends, after its count is added to, with `trigger.session`.
pub const SESSION_ENDED: &str = "engine.session_ended";

/// Sent to each who goes into a site, with `trigger.site`, its name, and
/// `trigger.from` and `trigger.to`, the maps (see Sites in docs/dsl/maps.md).
pub const SITE_ENTERED: &str = "engine.site_entered";

/// Sent to each who comes out of a site, as `engine.site_entered` is.
pub const SITE_LEFT: &str = "engine.site_left";

/// The name of an action's ability in its inputs, and in its expressions.
pub const SOURCE: &str = "source";

/// The modifiers an action is taken with, in its inputs (see Action
/// modifiers in docs/dsl/actions.md).
pub const WITH: &str = "with";

/// An action's settings in its expressions, `setting.<name>` (see Settings in
/// DSL.md).
pub const SETTING: &str = "setting";

/// The name of the way an action was paid for, in its expressions, `paid`: ""
/// for its `costs`, else the name of the `instead` which paid (see Costs in
/// DSL.md).
pub const PAID: &str = "paid";

/// What an event carries of the act it came from, as `trigger.origin`
/// (see Origins in docs/dsl/rules.md). An event's parameter cannot have this name.
pub const ORIGIN: &str = "origin";

/// The kinds of act an origin can be, `trigger.origin.kind`.
pub const ORIGIN_KINDS: &[&str] = &["action", "reaction", "command", "ask", "turn", "trigger"];

/// Sent once as a clock fills, to every entity, with `trigger.clock`, its
/// name (see Clocks in MVP36.md).
pub const CLOCK_FILLED: &str = "engine.clock_filled";
