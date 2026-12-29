//! The shapes of the built-in effects (see Effects in docs/dsl/effects.md). An effect is
//! told apart by its first label, its `kind`; a call to a procedure has no
//! shape of its own here, as its fields are the procedure's parameters.

use super::Need::{Optional, Required};
use super::{Child, Choice, Field, Place, Shape, Value, field};
use super::{FOR_EACH, WHEN};

/// A block of values by name, given to an effect, e.g. an `emit`'s `args`.
const FREE_VALUES: Child = Child {
    ident: "values",
    shape: None,
    many: false,
    help: "Several attributes of one entity, each by its name",
};
const ARGS: Child = Child {
    ident: "args",
    shape: None,
    many: false,
    help: "Values the event gives, each by its name",
};

const STATUS_PARAMS: Child = Child {
    ident: "params",
    shape: None,
    many: false,
    help: "Values for the params its status declares, each by its name",
};

const CREATE_VALUES: Child = Child {
    ident: "values",
    shape: None,
    many: false,
    help: "Values which replace what the definition says, each by its name",
};
const ARGS_FOR_THEN: Child = Child {
    ident: "args",
    shape: None,
    many: false,
    help: "With `then`: the values the event gives, each by its name",
};

pub const SET: Shape = Shape {
    id: "effect.set",
    top: false,
    ident: "effect",
    kind: Some("set"),
    labels: &[],
    fields: &[
        field(
            "attribute",
            Value::Attribute,
            Optional,
            "The attribute, in full, e.g. `self.READY`",
        ),
        field("value", Value::Any, Optional, "Its new value"),
        field(
            "entity",
            Value::Entity,
            Optional,
            "With `values`: whose attributes they are, if not `self`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[FREE_VALUES],
    choices: &[Choice {
        of: &["attribute", "values"],
        at_most_one: true,
    }],
    free: false,
    group: "change",
    help: "Sets an attribute to a value",
    say: "set[ {attribute} to {value}][ the values of {entity}]",
};

pub const CHANGE: Shape = Shape {
    id: "effect.change",
    top: false,
    ident: "effect",
    kind: Some("change"),
    labels: &[],
    fields: &[
        field(
            "attribute",
            Value::Attribute,
            Optional,
            "The attribute, in full, e.g. `self.LIF`",
        ),
        field("by", Value::Number, Optional, "How much, e.g. `-1`"),
        field(
            "entity",
            Value::Entity,
            Optional,
            "With `values`: whose attributes they are, if not `self`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[FREE_VALUES],
    choices: &[Choice {
        of: &["attribute", "values"],
        at_most_one: true,
    }],
    free: false,
    group: "change",
    help: "Adds to a number, or takes from it",
    say: "change[ {attribute} by {by}][ the values of {entity}]",
};

pub const RESET: Shape = Shape {
    id: "effect.reset",
    top: false,
    ident: "effect",
    kind: Some("reset"),
    labels: &[],
    fields: &[
        field(
            "entity",
            Value::Entity,
            Optional,
            "Whose attributes, if not `self`",
        ),
        field(
            "attributes",
            Value::Names,
            Required,
            "Which, e.g. `[READY, OUT]`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Puts attributes back to their starting values",
    say: "reset {attributes}[ of {entity}]",
};

pub const MOVE: Shape = Shape {
    id: "effect.move",
    top: false,
    ident: "effect",
    kind: Some("move"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "Who or what moves"),
        field(
            "to",
            Value::Entity,
            Optional,
            "Where to: a place, or what holds it",
        ),
        field(
            "at",
            Value::Point,
            Optional,
            "Where on the map, e.g. `[3, 4]`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[Choice {
        of: &["to", "at"],
        at_most_one: false,
    }],
    free: false,
    group: "map",
    help: "Moves an entity to a place, or to a point on a map",
    say: "move {entity}[ to {to}][ to {at}]",
};

pub const EMIT: Shape = Shape {
    id: "effect.emit",
    top: false,
    ident: "effect",
    kind: Some("emit"),
    labels: &[],
    fields: &[
        field(
            "event",
            Value::Event,
            Required,
            "The event, e.g. `event.bonked`",
        ),
        field("target", Value::Entity, Optional, "Who it is sent to"),
        field(
            "targets",
            Value::Entities,
            Optional,
            "Instead of `target`: each of a list",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[ARGS],
    choices: &[Choice {
        of: &["target", "targets"],
        at_most_one: true,
    }],
    free: false,
    group: "event",
    help: "Sends an event, for rules to hear",
    say: "send {event}[ to {target}][ to each of {targets}]",
};

pub const REMOVE: Shape = Shape {
    id: "effect.remove",
    top: false,
    ident: "effect",
    kind: Some("remove"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "What is taken out"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Takes an entity out of the world",
    say: "remove {entity}",
};

pub const END_SCENARIO: Shape = Shape {
    id: "effect.end_scenario",
    top: false,
    ident: "effect",
    kind: Some("end_scenario"),
    labels: &[],
    fields: &[
        field(
            "message",
            Value::Text,
            Optional,
            "What the players are told",
        ),
        field(
            "ending",
            Value::Ending,
            Optional,
            "One of the scenario's endings, e.g. `ending.escaped`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[Choice {
        of: &["message", "ending"],
        at_most_one: false,
    }],
    free: false,
    group: "flow",
    help: "Ends the scenario",
    say: "end the scenario[ saying {message}][ as {ending}]",
};

pub const STATUS: Shape = Shape {
    id: "effect.status",
    top: false,
    ident: "effect",
    kind: Some("status"),
    labels: &[],
    fields: &[
        field(
            "status",
            Value::Status,
            Required,
            "Which status, e.g. `poisoned`",
        ),
        field("target", Value::Entity, Optional, "Who it is on"),
        field(
            "targets",
            Value::Entities,
            Optional,
            "Instead of `target`: each of a list",
        ),
        field("source", Value::Entity, Optional, "Who it comes from"),
        field("lasts", Value::Any, Optional, "How long, e.g. `rounds(3)`"),
        field(
            "sustain",
            Value::Sustain,
            Optional,
            "What the source keeps up to keep it on, e.g. `concentration`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[STATUS_PARAMS],
    choices: &[Choice {
        of: &["target", "targets"],
        at_most_one: true,
    }],
    free: false,
    group: "status",
    help: "Starts a status on an entity",
    say: "give {status}[ to {target}][ to each of {targets}][ from {source}][ for {lasts}][ kept up by {sustain}]",
};

pub const END_STATUS: Shape = Shape {
    id: "effect.end_status",
    top: false,
    ident: "effect",
    kind: Some("end_status"),
    labels: &[],
    fields: &[
        field(
            "status",
            Value::Status,
            Optional,
            "Which status, e.g. `poisoned`",
        ),
        field("target", Value::Entity, Optional, "Who it is on"),
        field(
            "source",
            Value::Entity,
            Optional,
            "Only those from this source",
        ),
        field(
            "stacks",
            Value::Number,
            Optional,
            "How many stacks to end, if not all",
        ),
        field(
            "use",
            Value::Any,
            Optional,
            "Instead: every instance of one use, e.g. `instance.use`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[Choice {
        of: &["status", "use"],
        at_most_one: true,
    }],
    free: false,
    group: "status",
    help: "Ends a status",
    say: "end[ {status}][ every instance of {use}][ on {target}][ from {source}][, {stacks} stacks]",
};

pub const START_ENCOUNTER: Shape = Shape {
    id: "effect.start_encounter",
    top: false,
    ident: "effect",
    kind: Some("start_encounter"),
    labels: &[],
    fields: &[
        field(
            "with",
            Value::Entities,
            Optional,
            "Who takes part; without it, those of the same place or map",
        ),
        field(
            "encounter",
            Value::Any,
            Optional,
            "A prepared encounter, e.g. `encounter.hall_of_bones`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Starts an Encounter",
    say: "start the encounter[ with {with}][ {encounter}]",
};

pub const END_ENCOUNTER: Shape = Shape {
    id: "effect.end_encounter",
    top: false,
    ident: "effect",
    kind: Some("end_encounter"),
    labels: &[],
    fields: &[WHEN, FOR_EACH],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Ends the Encounter",
    say: "end the encounter",
};

pub const JOIN_ENCOUNTER: Shape = Shape {
    id: "effect.join_encounter",
    top: false,
    ident: "effect",
    kind: Some("join_encounter"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "Who joins"),
        field(
            "after",
            Value::Entity,
            Optional,
            "Takes the slot straight after this entity's, with no roll",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Someone joins the Encounter part way through",
    say: "{entity} joins the encounter[ after {after}]",
};

pub const LEAVE_ENCOUNTER: Shape = Shape {
    id: "effect.leave_encounter",
    top: false,
    ident: "effect",
    kind: Some("leave_encounter"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "Who leaves"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Someone leaves the Encounter",
    say: "{entity} leaves the encounter",
};

pub const REROLL: Shape = Shape {
    id: "effect.reroll",
    top: false,
    ident: "effect",
    kind: Some("reroll"),
    labels: &[],
    fields: &[
        field(
            "roll",
            Value::Any,
            Required,
            "The roll, e.g. `trigger.roll`",
        ),
        field(
            "dice",
            Value::Dice,
            Optional,
            "Which dice, if not all, e.g. `each.face == 1`, or `contains(input.dice, each.place)`",
        ),
        Field {
            options: &["new", "higher", "lower"],
            ..field("keep", Value::Text, Optional, "Which result stands")
        },
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "roll",
    help: "Rolls a roll's dice again",
    say: "reroll {roll}[ dice {dice}][, keeping {keep}]",
};

pub const ADD_TO_ROLL: Shape = Shape {
    id: "effect.add_to_roll",
    top: false,
    ident: "effect",
    kind: Some("add_to_roll"),
    labels: &[],
    fields: &[
        field(
            "roll",
            Value::Any,
            Required,
            "The roll, e.g. `trigger.roll`",
        ),
        field(
            "add",
            Value::Dice,
            Required,
            "Dice or a number, negative to subtract, e.g. `\"1d6\"`",
        ),
        field("source", Value::Entity, Optional, "Where it came from"),
        field(
            "tags",
            Value::Names,
            Optional,
            "The part's own tags, e.g. `[radiant]`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "roll",
    help: "Adds dice or a number to a roll",
    say: "add {add} to {roll}[ from {source}][ tagged {tags}]",
};

pub const REPLACE_ROLL: Shape = Shape {
    id: "effect.replace_roll",
    top: false,
    ident: "effect",
    kind: Some("replace_roll"),
    labels: &[],
    fields: &[
        field(
            "roll",
            Value::Any,
            Required,
            "The roll, e.g. `trigger.roll`",
        ),
        field(
            "value",
            Value::Number,
            Required,
            "The number it gives instead",
        ),
        field("source", Value::Entity, Optional, "Where it came from"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "roll",
    help: "Replaces a roll's result with a number",
    say: "make {roll} {value}[ from {source}]",
};

pub const SET_OUTCOME: Shape = Shape {
    id: "effect.set_outcome",
    top: false,
    ident: "effect",
    kind: Some("set_outcome"),
    labels: &[],
    fields: &[
        field(
            "roll",
            Value::Any,
            Required,
            "The roll, e.g. `trigger.roll`",
        ),
        field(
            "succeeded",
            Value::Condition,
            Required,
            "Whether it succeeded, whatever was rolled",
        ),
        field("source", Value::Entity, Optional, "Where it came from"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "roll",
    help: "Decides a roll's outcome whatever its dice",
    say: "decide {roll} succeeds when {succeeded}[ from {source}]",
};

pub const WALK: Shape = Shape {
    id: "effect.walk",
    top: false,
    ident: "effect",
    kind: Some("walk"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "Who walks"),
        field("path", Value::List, Required, "The route, a list of points"),
        field(
            "forced",
            Value::Condition,
            Optional,
            "A push or pull, which pays nothing",
        ),
        field(
            "spends",
            Value::Attribute,
            Optional,
            "A stored attribute, paid at each step",
        ),
        field(
            "cost",
            Value::Number,
            Optional,
            "What a step costs, its distance if not said",
        ),
        field(
            "then",
            Value::Event,
            Optional,
            "An event sent when it stops, however it stops",
        ),
        field(
            "with",
            Value::Entities,
            Optional,
            "Those who step with it, onto its cell, a list of entities",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Moves an entity along a route, a step at a time",
    say: "{entity} walks {path}[ forced {forced}][ spending {spends}][ at {cost} a step][ with {with}][, then {then}]",
};

pub const STOP_WALK: Shape = Shape {
    id: "effect.stop_walk",
    top: false,
    ident: "effect",
    kind: Some("stop_walk"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "Who stops"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Ends an entity's walk",
    say: "stop {entity} walking",
};

pub const STOP_ACT: Shape = Shape {
    id: "effect.stop_act",
    top: false,
    ident: "effect",
    kind: Some("stop_act"),
    labels: &[],
    fields: &[
        field(
            "act",
            Value::Any,
            Required,
            "The act to stop: `trigger.origin`, or what carries it on",
        ),
        field(
            "refund",
            Value::Names,
            Optional,
            "Attributes of its actor given back to what they were before it paid, e.g. `[SLOTS]`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Stops the act which is beginning, so it does nothing more",
    say: "stop {act}[, giving back {refund}]",
};

pub const FACE: Shape = Shape {
    id: "effect.face",
    top: false,
    ident: "effect",
    kind: Some("face"),
    labels: &[],
    fields: &[
        field("entity", Value::Entity, Required, "What turns"),
        field(
            "degrees",
            Value::Number,
            Required,
            "Whole degrees clockwise from north",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Turns something standing on a map",
    say: "turn {entity} to {degrees} degrees",
};

pub const END_SUSTAIN: Shape = Shape {
    id: "effect.end_sustain",
    top: false,
    ident: "effect",
    kind: Some("end_sustain"),
    labels: &[],
    fields: &[
        field(
            "sustain",
            Value::Sustain,
            Optional,
            "Every use of it the source keeps up, e.g. `concentration`",
        ),
        field(
            "source",
            Value::Entity,
            Optional,
            "With `sustain`: whose, if not the one acting",
        ),
        field(
            "use",
            Value::Any,
            Optional,
            "Alone: one use, e.g. `instance.use`",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[Choice {
        of: &["sustain", "use"],
        at_most_one: true,
    }],
    free: false,
    group: "status",
    help: "Its source stops keeping up a use",
    say: "end[ {sustain}][ kept up by {source}][ the use {use}]",
};

pub const PLAY: Shape = Shape {
    id: "effect.play",
    top: false,
    ident: "effect",
    kind: Some("play"),
    labels: &[],
    fields: &[
        field("seat", Value::Any, Required, "The seat which plays"),
        field(
            "as",
            Value::Any,
            Required,
            "What it plays, or `null` for nothing",
        ),
        field("lasts", Value::Number, Optional, "Units of Game Time"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "A seat plays an entity",
    say: "{seat} plays {as}[ for {lasts}]",
};

pub const END_PLAY: Shape = Shape {
    id: "effect.end_play",
    top: false,
    ident: "effect",
    kind: Some("end_play"),
    labels: &[],
    fields: &[
        field("seat", Value::Any, Required, "The seat"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "The seat's latest play ends",
    say: "end {seat}'s play",
};

pub const SHUFFLE: Shape = Shape {
    id: "effect.shuffle",
    top: false,
    ident: "effect",
    kind: Some("shuffle"),
    labels: &[],
    fields: &[
        field("container", Value::Any, Required, "The ordered container"),
        field(
            "gather",
            Value::List,
            Optional,
            "Slots or containers whose contents move in first",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Puts an ordered container in a random order",
    say: "shuffle {container}[ gathering {gather}]",
};

pub const DRAW: Shape = Shape {
    id: "effect.draw",
    top: false,
    ident: "effect",
    kind: Some("draw"),
    labels: &[],
    fields: &[
        field("from", Value::Any, Required, "The container drawn from"),
        field("to", Value::Any, Required, "Where they go"),
        field("count", Value::Number, Optional, "How many, one by default"),
        field(
            "until",
            Value::Number,
            Optional,
            "Instead of `count`: until `to` holds this many",
        ),
        field(
            "refill",
            Value::Any,
            Optional,
            "Moved in and shuffled when `from` runs out",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Moves entities from the top of an ordered container",
    say: "draw from {from} to {to}[ {count} times][ until {until}][, refilling from {refill}]",
};

pub const CREATE: Shape = Shape {
    id: "effect.create",
    top: false,
    ident: "effect",
    kind: Some("create"),
    labels: &[],
    fields: &[
        field(
            "definition",
            Value::Definition,
            Required,
            "What it is made from, e.g. `definition.leap`",
        ),
        field(
            "to",
            Value::Any,
            Required,
            "Where it goes: a place, slot or container",
        ),
        field(
            "at",
            Value::Point,
            Optional,
            "A point on the map it goes to",
        ),
        field(
            "then",
            Value::Event,
            Optional,
            "An event sent to the new entity, with `args`",
        ),
        field(
            "sustain",
            Value::Sustain,
            Optional,
            "What the source keeps up to keep it",
        ),
        field(
            "lasts",
            Value::Number,
            Optional,
            "Units of Game Time before it goes",
        ),
        field(
            "source",
            Value::Entity,
            Optional,
            "Who keeps it up, if not the one acting",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[CREATE_VALUES, ARGS_FOR_THEN],
    choices: &[],
    free: false,
    group: "change",
    help: "Makes a new entity from a definition",
    say: "create {definition} in {to}[ at {at}][, then {then}][ kept up by {sustain}][ for {lasts}][ from {source}]",
};

pub const LEARN: Shape = Shape {
    id: "effect.learn",
    top: false,
    ident: "effect",
    kind: Some("learn"),
    labels: &[],
    fields: &[
        field(
            "ability",
            Value::Definition,
            Required,
            "The ability, e.g. `definition.fire_bolt`",
        ),
        field(
            "target",
            Value::Entity,
            Optional,
            "Who learns it, the one acting if not said",
        ),
        field("source", Value::Any, Optional, "What it came from"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Gives an entity an ability",
    say: "teach {ability}[ to {target}][ from {source}]",
};

pub const FORGET: Shape = Shape {
    id: "effect.forget",
    top: false,
    ident: "effect",
    kind: Some("forget"),
    labels: &[],
    fields: &[
        field("ability", Value::Any, Required, "The ability"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Takes an ability away",
    say: "forget {ability}",
};

pub const USE: Shape = Shape {
    id: "effect.use",
    top: false,
    ident: "effect",
    kind: Some("use"),
    labels: &[],
    fields: &[
        field("ability", Value::Any, Required, "The ability"),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Spends one use of an ability",
    say: "use {ability}",
};

pub const PREPARE: Shape = Shape {
    id: "effect.prepare",
    top: false,
    ident: "effect",
    kind: Some("prepare"),
    labels: &[],
    fields: &[
        field("ability", Value::Any, Required, "The ability"),
        field(
            "ready",
            Value::Condition,
            Optional,
            "Whether it is ready, `true` if not said",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "change",
    help: "Makes an ability ready, or not",
    say: "prepare {ability}[ ready {ready}]",
};

pub const RECOVER: Shape = Shape {
    id: "effect.recover",
    top: false,
    ident: "effect",
    kind: Some("recover"),
    labels: &[],
    fields: &[
        field(
            "recovery",
            Value::Any,
            Optional,
            "A recovery, e.g. `long_rest`",
        ),
        field(
            "targets",
            Value::Entities,
            Optional,
            "With `recovery`: who, `[self]` if not said",
        ),
        field(
            "ability",
            Value::Any,
            Optional,
            "Alone: one use of this ability back",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[Choice {
        of: &["recovery", "ability"],
        at_most_one: true,
    }],
    free: false,
    group: "change",
    help: "Recovers uses, or gives one back",
    say: "recover[ {recovery}][ for {targets}][ one use of {ability}]",
};

pub const REQUEST_TIME: Shape = Shape {
    id: "effect.request_time",
    top: false,
    ident: "effect",
    kind: Some("request_time"),
    labels: &[],
    fields: &[
        field("amount", Value::Number, Required, "Units of Game Time"),
        field("reason", Value::Text, Optional, "Why"),
        field(
            "long",
            Value::Condition,
            Optional,
            "True for time asked for at length on purpose, such as a rest, which an automatic GM passes however long",
        ),
        field(
            "key",
            Value::Any,
            Optional,
            "A name for what asks, which `unschedule` of the same key withdraws the request by, while it waits",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Asks the GM for time to pass",
    say: "ask for {amount} of time[ because {reason}]",
};

pub const REMIND: Shape = Shape {
    id: "effect.remind",
    top: false,
    ident: "effect",
    kind: Some("remind"),
    labels: &[],
    fields: &[
        field(
            "note",
            Value::Text,
            Required,
            "What the GM is reminded of, for the GM alone",
        ),
        field(
            "title",
            Value::Text,
            Optional,
            "The note's heading, e.g. `\"An encounter occurs.\"`",
        ),
        field("entity", Value::Entity, Optional, "Who it is about"),
        field(
            "command",
            Value::Text,
            Optional,
            "A command the GM may run from the note, by name",
        ),
        field(
            "label",
            Value::Text,
            Optional,
            "The words of the button which runs `command`; the command's own if it does not say",
        ),
        field(
            "on",
            Value::Entities,
            Optional,
            "Who `command` runs on; the entity if it does not say",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Leaves a note for the GM, and changes nothing else",
    say: "remind the GM: {note}\n[running {command}]",
};

pub const SCHEDULE: Shape = Shape {
    id: "effect.schedule",
    top: false,
    ident: "effect",
    kind: Some("schedule"),
    labels: &[],
    fields: &[
        field("event", Value::Event, Required, "The event to send"),
        field("target", Value::Entity, Optional, "Who it goes to"),
        field(
            "after",
            Value::Number,
            Required,
            "Units of Game Time from now, 1 or more",
        ),
        field(
            "key",
            Value::Any,
            Optional,
            "A name for it, which `unschedule` cancels it by while it waits",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[ARGS],
    choices: &[],
    free: false,
    group: "flow",
    help: "Sends an event later",
    say: "send {event}[ to {target}] after {after}",
};

pub const UNSCHEDULE: Shape = Shape {
    id: "effect.unschedule",
    top: false,
    ident: "effect",
    kind: Some("unschedule"),
    labels: &[],
    fields: &[
        field(
            "key",
            Value::Any,
            Required,
            "The key of the events to cancel, and the request for time to withdraw",
        ),
        WHEN,
        FOR_EACH,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "Cancels what was scheduled with a key",
    say: "cancel what was scheduled as {key}",
};

pub const PARAM: Shape = Shape {
    id: "param",
    top: false,
    ident: "param",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "type",
            Value::Any,
            Optional,
            "What it holds, e.g. `number`, `entity` or `attribute(HP)`",
        ),
        field("default", Value::Any, Optional, "What it is if not given"),
        // What the GM is asked, in a command or an ask, whose parameters
        // are read as a command's, and in an event, for a trigger to send, and in a procedure, for an ending to give
        Field {
            place: Place::Only("command"),
            ..field("label", Value::Text, Optional, "What the GM is asked")
        },
        Field {
            place: Place::Only("command"),
            ..field(
                "options",
                Value::List,
                Optional,
                "What the GM may choose from; of a definition, the ones it may be",
            )
        },
        Field {
            place: Place::Only("command"),
            ..field(
                "option_label",
                Value::Text,
                Optional,
                "How each option is named to the GM, `each` being the option, e.g. \"d4 damage\" for `damage_d4`",
            )
        },
        Field {
            place: Place::Only("command"),
            ..field(
                "share",
                Value::Condition,
                Optional,
                "Whether a number is shared between those the command runs on",
            )
        },
        Field {
            place: Place::Only("function"),
            ..field(
                "label",
                Value::Text,
                Optional,
                "What the workshop asks for, for a condition on an item",
            )
        },
        Field {
            place: Place::Only("function"),
            ..field(
                "options",
                Value::List,
                Optional,
                "What may be chosen, for a condition on an item",
            )
        },
        Field {
            place: Place::Only("procedure"),
            ..field(
                "label",
                Value::Text,
                Optional,
                "What the GM is asked, for it to be offered as a reward",
            )
        },
        Field {
            place: Place::Only("procedure"),
            ..field(
                "options",
                Value::List,
                Optional,
                "What the GM may choose from, for it to be offered as a reward",
            )
        },
        Field {
            place: Place::Only("event"),
            ..field(
                "label",
                Value::Text,
                Optional,
                "What the GM is asked, for a trigger to send it",
            )
        },
        Field {
            place: Place::Only("event"),
            ..field(
                "options",
                Value::List,
                Optional,
                "What the GM may choose from, for a trigger to send it",
            )
        },
        Field {
            place: Place::Only("event"),
            ..field(
                "option_label",
                Value::Text,
                Optional,
                "How each option is named to the GM, `each` being the option",
            )
        },
        Field {
            place: Place::Only("procedure"),
            ..field(
                "option_label",
                Value::Text,
                Optional,
                "How each option is named to the GM, `each` being the option",
            )
        },
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "procedure",
    help: "A value a procedure, action, command or event is given",
    say: "take {type}[, {default} if not given][ asking {label}][ from {options}][ named {option_label}]",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &SET,
    &CHANGE,
    &RESET,
    &MOVE,
    &EMIT,
    &REMOVE,
    &END_SCENARIO,
    &STATUS,
    &END_STATUS,
    &START_ENCOUNTER,
    &END_ENCOUNTER,
    &JOIN_ENCOUNTER,
    &LEAVE_ENCOUNTER,
    &REROLL,
    &ADD_TO_ROLL,
    &REPLACE_ROLL,
    &SET_OUTCOME,
    &WALK,
    &STOP_WALK,
    &STOP_ACT,
    &FACE,
    &END_SUSTAIN,
    &PLAY,
    &END_PLAY,
    &SHUFFLE,
    &DRAW,
    &CREATE,
    &LEARN,
    &FORGET,
    &USE,
    &PREPARE,
    &RECOVER,
    &REQUEST_TIME,
    &REMIND,
    &SCHEDULE,
    &UNSCHEDULE,
    &PARAM,
];
