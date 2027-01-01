//! The shapes of rules, and of the blocks which hold effects and values
//! (see Rules and watchers in docs/dsl/rules.md, Actions in docs/dsl/actions.md and Procedures in docs/dsl/procedures.md).

use super::Need::{Optional, Required};
use super::{Child, Choice, Field, Place, Shape, Value, field};
use super::{EFFECTS, LETS};

pub const RULE: Shape = Shape {
    id: "rule",
    top: true,
    ident: "rule",
    kind: None,
    labels: &["name"],
    fields: &[
        Field {
            place: Place::Not("status"),
            ..field(
                "applies_to",
                Value::Any,
                Optional,
                "The type of entity it is on, named `self`, e.g. `entity_type.being`",
            )
        },
        field(
            "on",
            Value::Event,
            Optional,
            "The event it hears, e.g. `engine.turn_started`",
        ),
        Field {
            place: Place::Not("status"),
            ..field(
                "becomes",
                Value::Condition,
                Optional,
                "Instead of an event: it happens as this becomes true",
            )
        },
        Field {
            place: Place::Only("status"),
            ..field(
                "of",
                Value::Any,
                Optional,
                "Whose events it hears: `target`, who has the status, or `source`",
            )
        },
        field(
            "when",
            Value::Condition,
            Optional,
            "Only if this is true as it is heard",
        ),
        field(
            "rolls",
            Value::Names,
            Optional,
            "On a roll event, only rolls with any of these tags",
        ),
        field(
            "priority",
            Value::Number,
            Optional,
            "Rules on one event happen highest first",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What the table is told when it happens",
        ),
    ],
    children: &[LETS, EFFECTS],
    choices: &[Choice {
        of: &["on", "becomes"],
        at_most_one: true,
    }],
    free: false,
    group: "trigger",
    help: "Something which happens by itself, when an event is heard or a condition becomes true",
    say: "when[ {on} happens][ {becomes} becomes true][ to each {applies_to}][ to the {of}]\n[only if {when}]\n[only for rolls tagged {rolls}]\n[first by {priority}]\n[saying {message}]",
};

pub const LET: Shape = Shape {
    id: "let",
    top: false,
    ident: "let",
    kind: None,
    labels: &[],
    fields: &[],
    children: &[],
    choices: &[],
    free: true,
    group: "value",
    help: "Each attribute is a name for a value, worked out in order",
    say: "let",
};

/// A child block which has no shape of its own, or is shaped elsewhere.
const fn child(ident: &'static str, many: bool, help: &'static str) -> Child {
    Child {
        ident,
        shape: None,
        many,
        help,
    }
}

const PARAM: Child = Child {
    shape: Some("param"),
    ..child("param", true, "What it is given, each by name, with a type")
};
const REQUIRE: Child = Child {
    shape: Some("require"),
    ..child(
        "require",
        true,
        "A condition which must hold, or it is refused with a message",
    )
};
const ROLL: Child = Child {
    shape: Some("roll"),
    ..child("roll", true, "A roll made first, named for what follows")
};
const COSTS: Child = child("costs", false, "What taking it spends, by attribute");
const INSTEAD: Child = child(
    "instead",
    true,
    "Another way to pay, by a name, when its costs cannot be paid, read as `paid`",
);
const SETTINGS: Child = child(
    "settings",
    false,
    "Settings the player chooses, with defaults",
);
const RESULT: Child = child("result", false, "Values it gives back, by name");
const INPUT: Child = Child {
    ident: "input",
    shape: Some("input"),
    many: true,
    help: "What the player chooses as they take it, each by name",
};

pub const FUNCTION: Shape = Shape {
    id: "function",
    top: true,
    ident: "function",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "What the workshop offers it as, where it is a condition on an item, e.g. `\"While attuned\"`",
        ),
        field(
            "value",
            Value::Any,
            Required,
            "What it works out, from its parameters",
        ),
    ],
    children: &[PARAM, LETS],
    choices: &[],
    free: false,
    group: "function",
    help: "A value worked out from arguments, used in any expression",
    say: "[offered as {label}, ]gives {value}",
};

pub const PROCEDURE: Shape = Shape {
    id: "procedure",
    top: true,
    ident: "procedure",
    kind: None,
    labels: &["name"],
    fields: &[field(
        "label",
        Value::Text,
        Optional,
        "What a GM's ending offers it as, e.g. `\"Experience\"`",
    )],
    children: &[PARAM, REQUIRE, ROLL, LETS, RESULT, EFFECTS],
    choices: &[],
    free: false,
    group: "procedure",
    help: "Effects written once, used as an effect by name",
    say: "[offered as {label}, ]does",
};

pub const ACTION: Shape = Shape {
    id: "action",
    top: true,
    ident: "action",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Required,
            "What the player sees, e.g. `\"Bonk\"`",
        ),
        field(
            "actor",
            Value::EntityType,
            Required,
            "The type of entity which takes it, named `self`",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only offered if this is true",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What the table is told when it is taken",
        ),
        field(
            "takes",
            Value::Number,
            Optional,
            "The time it takes, in place of the system's",
        ),
        field(
            "free",
            Value::Condition,
            Optional,
            "True if it takes no part of the turn",
        ),
        field(
            "ends_turn",
            Value::Condition,
            Optional,
            "True if the turn ends after it",
        ),
        field(
            "after_end",
            Value::Condition,
            Optional,
            "True if it may be taken after the scenario has ended",
        ),
        field(
            "downtime",
            Value::Condition,
            Optional,
            "True if it is downtime, taken between sessions, e.g. training or shopping",
        ),
        field(
            "housekeeping",
            Value::Condition,
            Optional,
            "True if it is housekeeping, as wielding or sharing out treasure, which a client folds out of a fight's list",
        ),
        field(
            "in_sight",
            Value::Condition,
            Optional,
            "True if a client keeps it in sight, as travel or moving, above the fold of what costs no part of the turn, never in it",
        ),
        field(
            "unable",
            Value::Condition,
            Optional,
            "True if one who cannot act may still take it, e.g. a death save",
        ),
        field(
            "announces",
            Value::Condition,
            Optional,
            "True if it sends `engine.action_started` as it begins, for reactions to answer and stop",
        ),
        field(
            "ability",
            Value::Definition,
            Optional,
            "The kind of ability it is used with, as `source`",
        ),
    ],
    children: &[
        COSTS, INSTEAD, SETTINGS, INPUT, REQUIRE, ROLL, LETS, EFFECTS,
    ],
    choices: &[],
    free: false,
    group: "action",
    help: "Something a character can choose to do, with what it asks, costs, rolls and changes",
    say: "{actor} can {label}\n[only if {when}]\n[taking {takes}]\n[free of the turn if {free}]\n[ending the turn if {ends_turn}]\n[after the scenario has ended if {after_end}]\n[between sessions if {downtime}]\n[housekeeping, folded out of a fight, if {housekeeping}]\n[open to one who cannot act if {unable}]\n[announcing its start if {announces}]\n[using ability {ability}]\n[saying {message}]",
};

pub const ACTION_MODIFIER: Shape = Shape {
    id: "action_modifier",
    top: true,
    ident: "action_modifier",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Required,
            "What the player sees, e.g. `\"Heightened\"`",
        ),
        field(
            "actor",
            Value::EntityType,
            Required,
            "The type of entity which may use it",
        ),
        field(
            "ability",
            Value::Definition,
            Optional,
            "Only with this ability",
        ),
        field(
            "group",
            Value::Text,
            Optional,
            "Two modifiers of one group cannot be chosen together",
        ),
        field(
            "fits",
            Value::Condition,
            Optional,
            "Only on an action where this is true",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only offered if this is true",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What the table is told when it is used",
        ),
    ],
    children: &[REQUIRE, COSTS, SETTINGS, EFFECTS],
    choices: &[],
    free: false,
    group: "action",
    help: "A change a player may add to an action, with its own cost and effects",
    say: "{actor} may add {label}\n[to an action where {fits}]\n[only if {when}]\n[with ability {ability}]\n[in group {group}]\n[saying {message}]",
};

pub const COMMAND: Shape = Shape {
    id: "command",
    top: true,
    ident: "command",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Required, "What the GM sees"),
        field(
            "for",
            Value::EntityType,
            Required,
            "The type of entity it runs on, named `self`",
        ),
        field(
            "party",
            Value::Condition,
            Optional,
            "Whether the GM is offered it for the whole party at once",
        ),
        field(
            "fight",
            Value::Condition,
            Optional,
            "Whether the GM is offered it on a creature in a fight",
        ),
        field(
            "one",
            Value::Condition,
            Optional,
            "Whether it runs once, on the one entity the GM names",
        ),
        field(
            "help",
            Value::Text,
            Optional,
            "What it does and takes, shown in its dialog",
        ),
        field(
            "note",
            Value::Text,
            Optional,
            "A line for each it is run on, shown in its dialog",
        ),
        field(
            "party_at",
            Value::Any,
            Optional,
            "Where among the party's commands it comes first: party, time or fight",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Whether it is offered on an entity at all, read with `self` as that one",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What the table is told when it is run",
        ),
    ],
    children: &[PARAM, REQUIRE, ROLL, LETS, EFFECTS],
    choices: &[],
    free: false,
    group: "command",
    help: "Something the GM can make happen, with its parameters, rolls and effects",
    say: "GM may {label} on {for}\n[for the whole party if {party}]\n[on a creature in a fight if {fight}]\n[on the one the GM names if {one}]\n[explained as {help}]\n[with a line for each, {note}]\n[first in {party_at}]\n[offered only when {when}]\n[saying {message}]",
};

pub const ASK: Shape = Shape {
    id: "ask",
    top: true,
    ident: "ask",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Required, "What the GM sees"),
        field(
            "for",
            Value::EntityType,
            Required,
            "The type of entity it is asked of",
        ),
        field(
            "question",
            Value::Text,
            Required,
            "What the player is asked, without what the GM keeps to themselves",
        ),
        field(
            "secret",
            Value::Condition,
            Optional,
            "Where the GM's Secret box starts",
        ),
        field(
            "players_may_ask",
            Value::Any,
            Optional,
            "The parameters a player may choose, asking the GM for it",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What the table is told when it is answered",
        ),
    ],
    children: &[
        PARAM,
        INPUT,
        REQUIRE,
        ROLL,
        LETS,
        EFFECTS,
        RESULT,
        Child {
            ident: "together",
            shape: Some("ask.together"),
            many: false,
            help: "What follows once everyone asked has answered",
        },
    ],
    choices: &[],
    free: false,
    group: "ask",
    help: "What the GM may ask a player to roll or choose",
    say: "GM asks {for}: {question}\n[as {label}]\n[secretly if {secret}]\n[a player may ask for it, choosing {players_may_ask}]\n[saying {message}]",
};

pub const TOGETHER: Shape = Shape {
    id: "ask.together",
    top: false,
    ident: "together",
    kind: None,
    labels: &[],
    fields: &[field(
        "message",
        Value::Text,
        Optional,
        "What the table is told once all have answered",
    )],
    children: &[LETS, EFFECTS],
    choices: &[],
    free: false,
    group: "ask",
    help: "What follows once everyone asked has answered",
    say: "when all have answered\n[saying {message}]",
};

pub const INPUT_SHAPE: Shape = Shape {
    id: "input",
    top: false,
    ident: "input",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "options",
            Value::List,
            Optional,
            "What it chooses from, e.g. `entities(...)`",
        ),
        field("label", Value::Text, Optional, "What the player is asked"),
        field(
            "option_label",
            Value::Text,
            Optional,
            "How each option is named, `each` being the option",
        ),
        field(
            "option_note",
            Value::Text,
            Optional,
            "A few words beside each option, `each` being the option, e.g. \"Neutral\"",
        ),
        field(
            "option_ask",
            Value::Text,
            Optional,
            "A question asked before an option is taken, `each` being the option, none where it gives \"\"",
        ),
        field(
            "count",
            Value::Number,
            Optional,
            "Exactly this many are chosen",
        ),
        field("min", Value::Number, Optional, "At least this many"),
        field("max", Value::Number, Optional, "At most this many"),
        field(
            "repeat",
            Value::Condition,
            Optional,
            "True if one option may be chosen more than once",
        ),
    ],
    children: &[
        Child {
            shape: Some("select"),
            ..child("select", false, "Chooses from entities, as a `select` does")
        },
        Child {
            ident: "path",
            shape: Some("input.path"),
            many: false,
            help: "A path chosen on the map",
        },
        Child {
            ident: "point",
            shape: Some("input.point"),
            many: false,
            help: "A place chosen on the map",
        },
        Child {
            ident: "area",
            shape: Some("input.area"),
            many: false,
            help: "An area chosen on the map",
        },
    ],
    choices: &[Choice {
        of: &["options", "select", "path", "point", "area"],
        at_most_one: true,
    }],
    free: false,
    group: "action",
    help: "What a player chooses as they take an action, by name, read as `input.<name>`",
    say: "choose {label}\n[from {options}]\n[exactly {count}]\n[at least {min}]\n[at most {max}]\n[named {option_label}]\n[noted {option_note}]\n[asking {option_ask}]\n[the same twice if {repeat}]",
};

pub const INPUT_PATH: Shape = Shape {
    id: "input.path",
    top: false,
    ident: "path",
    kind: None,
    labels: &[],
    fields: &[
        field("limit", Value::Number, Optional, "The longest it may be"),
        field("cost", Value::Number, Optional, "What each step costs"),
        field(
            "through",
            Value::Condition,
            Optional,
            "Which places it may pass through",
        ),
        Field {
            options: &["distance", "time"],
            ..field(
                "counts",
                Value::Text,
                Optional,
                "What its cost counts: `\"time\"`, said as time, or a `\"distance\"`, the default",
            )
        },
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "action",
    help: "A path the player draws on the map",
    say: "draw a path[ up to {limit}][ costing {cost}][ through {through}][ counting {counts}]",
};

pub const INPUT_POINT: Shape = Shape {
    id: "input.point",
    top: false,
    ident: "point",
    kind: None,
    labels: &[],
    fields: &[
        field("from", Value::Point, Optional, "Where the range is from"),
        field("range", Value::Number, Optional, "How far away it may be"),
        field(
            "where",
            Value::Condition,
            Optional,
            "Which places may be chosen",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "action",
    help: "A place the player picks on the map",
    say: "pick a place[ from {from}][ within {range}][ where {where}]",
};

pub const INPUT_AREA: Shape = Shape {
    id: "input.area",
    top: false,
    ident: "area",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "shape",
            Value::Any,
            Required,
            "The shape of the area, e.g. `circle(2)`",
        ),
        field("from", Value::Point, Optional, "Where the range is from"),
        field(
            "range",
            Value::Number,
            Optional,
            "How far away it may be placed",
        ),
        Field {
            options: &["sight", "move"],
            ..field(
                "needs",
                Value::Text,
                Optional,
                "Which places it may be put: those in `\"sight\"` or in reach of a `\"move\"`",
            )
        },
        field(
            "blocked_by",
            Value::Any,
            Optional,
            "Leaves out what is cut off from where it starts: `\"move\"`, a sense, or a list, where all of them are stopped",
        ),
        field(
            "ask",
            Value::Text,
            Optional,
            "A question asked before it is taken, from `caught`, the creatures it catches",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "action",
    help: "An area the player places on the map",
    say: "place an area {shape}[ from {from}][ within {range}][ needing {needs}][ blocked by {blocked_by}][ asking {ask}]",
};

pub const REACTION: Shape = Shape {
    id: "reaction",
    top: true,
    ident: "reaction",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "actor",
            Value::EntityType,
            Required,
            "The type of entity which may react",
        ),
        Field {
            options: &["rolling", "rolled_against", "target"],
            ..field(
                "actor_is",
                Value::Text,
                Optional,
                "Who the actor is in it: the one rolling, the one rolled against, or the one it is sent to",
            )
        },
        field(
            "on",
            Value::Event,
            Required,
            "The event it reacts to, e.g. `engine.roll_made`",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only if this is true as it is heard",
        ),
        field(
            "rolls",
            Value::Names,
            Optional,
            "On a roll event, only rolls with any of these tags",
        ),
        field("label", Value::Text, Required, "What the player sees"),
        field(
            "message",
            Value::Text,
            Optional,
            "What the table is told when it is taken",
        ),
        field(
            "unseen",
            Value::Condition,
            Optional,
            "True if it is also offered for a mover the actor cannot find under fog",
        ),
        field(
            "unable",
            Value::Condition,
            Optional,
            "True if one who cannot act may still take it",
        ),
        field(
            "unplayed",
            Value::Condition,
            Optional,
            "When the rules take it for an actor no seat plays",
        ),
        field(
            "required",
            Value::Condition,
            Optional,
            "True if its Prompt cannot be answered no: it is made, and only what it chooses is the player's",
        ),
        field(
            "announces",
            Value::Condition,
            Optional,
            "True if it sends `engine.action_started` as it is taken, for reactions to answer and stop",
        ),
        field(
            "source",
            Value::Entity,
            Optional,
            "The ability it is taken with, read once its inputs are chosen",
        ),
    ],
    children: &[REQUIRE, COSTS, INPUT, EFFECTS],
    choices: &[],
    free: false,
    group: "reaction",
    help: "What a player may do in answer to an event, offered to them as it happens",
    say: "{actor} may {label} when {on} happens\n[only where they are {actor_is}]\n[only if {when}]\n[only for rolls tagged {rolls}]\n[for those unseen if {unseen}]\n[by the rules if {unplayed}]\n[always made, never answered no if {required}]\n[announcing its start if {announces}]\n[taken with {source}]\n[saying {message}]",
};

pub const READY: Shape = Shape {
    id: "ready",
    top: true,
    ident: "ready",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "actor",
            Value::EntityType,
            Required,
            "The type of entity which can hold an action for it",
        ),
        field(
            "on",
            Value::Event,
            Required,
            "The event it waits for, e.g. `engine.moved`",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only if this is true as it is heard",
        ),
        field("label", Value::Text, Required, "What the player sees"),
    ],
    children: &[COSTS],
    choices: &[],
    free: false,
    group: "action",
    help: "What a held action can wait for",
    say: "{actor} may hold an action until {on}, as {label}\n[only if {when}]",
};

pub const WATCHER: Shape = Shape {
    id: "watcher",
    top: true,
    ident: "watcher",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "applies_to",
            Value::EntityType,
            Optional,
            "The type of entity it watches, named `self`",
        ),
        field(
            "becomes",
            Value::Condition,
            Required,
            "It sends its events as this becomes true",
        ),
    ],
    children: &[EFFECTS],
    choices: &[],
    free: false,
    group: "watcher",
    help: "Watches a condition and only emits events when it becomes true",
    say: "when {becomes} becomes true[ for each {applies_to}]",
};

pub const ABILITY: Shape = Shape {
    id: "entity_type.ability",
    top: false,
    ident: "ability",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "holder",
            Value::EntityType,
            Required,
            "The entity type which can have them",
        ),
        field(
            "label",
            Value::Text,
            Required,
            "What an ability of this kind is called",
        ),
        field(
            "uses",
            Value::Number,
            Optional,
            "Its uses before a recovery, read on the ability",
        ),
        field(
            "recovers",
            Value::Names,
            Optional,
            "The recoveries which give uses back, e.g. `[long_rest]`",
        ),
        field(
            "announces",
            Value::Condition,
            Optional,
            "True if an action taken with one of them sends `engine.action_started` as it begins",
        ),
    ],
    children: &[Child {
        ident: "ready",
        shape: Some("entity_type.ability.ready"),
        many: false,
        help: "That abilities of this kind are readied, up to a limit",
    }],
    choices: &[],
    free: false,
    group: "type",
    help: "That an entity type is a kind of ability, which a holder may have",
    say: "{label} held by {holder}\n[with {uses} uses]\n[recovered by {recovers}]\n[announcing the start of its actions if {announces}]",
};

pub const ABILITY_READY: Shape = Shape {
    id: "entity_type.ability.ready",
    top: false,
    ident: "ready",
    kind: None,
    labels: &[],
    fields: &[
        field("label", Value::Text, Required, "What being ready is called"),
        field(
            "limit",
            Value::Number,
            Optional,
            "How many may be ready at once",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "type",
    help: "That abilities of this kind are readied, up to a limit",
    say: "{label}[ up to {limit}]",
};

pub const RECOVERY: Shape = Shape {
    id: "recovery",
    top: true,
    ident: "recovery",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Required, "What the page calls it"),
        field(
            "applies_to",
            Value::EntityType,
            Required,
            "The entity type which recovers",
        ),
    ],
    children: &[child("refill", false, "Attributes it sets back, by name")],
    choices: &[],
    free: false,
    group: "procedure",
    help: "A way of getting spent uses back, e.g. a long rest",
    say: "{applies_to} recovers by {label}",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &RULE,
    &LET,
    &ACTION,
    &ACTION_MODIFIER,
    &INPUT_SHAPE,
    &INPUT_PATH,
    &INPUT_POINT,
    &INPUT_AREA,
    &COMMAND,
    &ASK,
    &TOGETHER,
    &REACTION,
    &READY,
    &WATCHER,
    &FUNCTION,
    &PROCEDURE,
    &ABILITY,
    &ABILITY_READY,
    &RECOVERY,
];
