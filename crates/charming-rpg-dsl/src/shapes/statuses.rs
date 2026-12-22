//! The shapes of statuses and what they are made of, and of stackings and
//! sustains (see Statuses, Stacking and Sustaining in docs/dsl/statuses.md). A status's
//! own rules take the shape of any rule, and its own roll modifiers are in
//! `rolls.rs`.

use super::EFFECTS;
use super::Need::{Optional, Required};
use super::{Child, Choice, Field, Shape, Value, field};

pub const STATUS_DEF: Shape = Shape {
    id: "status",
    top: true,
    ident: "status",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "applies_to",
            Value::EntityType,
            Required,
            "What it can be on, e.g. `character`",
        ),
        field("label", Value::Text, Required, "What the page calls it"),
        field(
            "description",
            Value::Prose,
            Optional,
            "What players read of it, on pointing at it",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "Who is told it is there",
        ),
        field(
            "condition",
            Value::Condition,
            Optional,
            "One the GM starts by hand often, which the GM's list puts first",
        ),
        field(
            "stops_acting",
            Value::Condition,
            Optional,
            "True if its target cannot act while it lasts, and the reason says it",
        ),
        field(
            "group",
            Value::Any,
            Optional,
            "A declared group: a new status in it ends the last",
        ),
        Field {
            options: &["restart", "keep", "longest", "stack", "separate"],
            ..field(
                "repeat",
                Value::Text,
                Optional,
                "What a second one does: `restart` (the default), `keep`, `longest`, `stack` or `separate`",
            )
        },
        field(
            "max",
            Value::Number,
            Optional,
            "At most this many stacks, or with `separate`, instances; a whole number, 1 or more",
        ),
        field(
            "per_source",
            Value::Number,
            Optional,
            "Only with `separate`: at most this many from one source",
        ),
        field(
            "counts_as",
            Value::Names,
            Optional,
            "Statuses it includes, which `has_status` then finds it as, e.g. `[enchanted]`",
        ),
        field(
            "refuses",
            Value::Names,
            Optional,
            "Statuses its target cannot have while it lasts",
        ),
        field(
            "charges",
            Value::Number,
            Optional,
            "It ends after it has been used this many times",
        ),
        field(
            "until",
            Value::Condition,
            Optional,
            "It ends when this is true, with `self` its target",
        ),
        field(
            "closes",
            Value::Names,
            Optional,
            "Slots and containers which read as empty, e.g. `[hand]`",
        ),
        field(
            "pins",
            Value::Text,
            Optional,
            "Holds its target where it is, as a curse holds an item: no move takes it away, and this says why",
        ),
        field(
            "carried_by",
            Value::Definition,
            Optional,
            "The definition of the item which carries it, e.g. `definition.frightened_card`: starting it by hand or by an effect makes the item, and ending it takes the item away",
        ),
        field(
            "carried_in",
            Value::Any,
            Optional,
            "With `carried_by`: the slot or container of its target the item goes in, e.g. `conditions`",
        ),
        field("removes", Value::Names, Optional, "Actions it takes away"),
        field("adds", Value::Names, Optional, "Actions it gives"),
    ],
    children: &[
        Child {
            ident: "require",
            shape: Some("require"),
            many: true,
            help: "A condition for starting it on a target, and what is said if not",
        },
        Child {
            ident: "values",
            shape: Some("status.values"),
            many: false,
            help: "Replaces its target's values: a form",
        },
        Child {
            ident: "stores",
            shape: Some("status.stores"),
            many: false,
            help: "What the instance holds for itself, which starts with these",
        },
        Child {
            ident: "param",
            shape: Some("param"),
            many: true,
            help: "A value the effect which starts it gives, read as `instance.<name>`",
        },
        Child {
            ident: "bonus",
            shape: Some("status.bonus"),
            many: true,
            help: "Adds to numbers of its target",
        },
        Child {
            ident: "final",
            shape: Some("status.final"),
            many: false,
            help: "Sets numbers of its target after every bonus",
        },
        Child {
            ident: "roll_modifier",
            shape: Some("status.roll_modifier"),
            many: true,
            help: "Changes rolls while it lasts",
        },
        Child {
            ident: "ends_on",
            shape: Some("status.ends_on"),
            many: true,
            help: "An event which ends it, the first to happen counting",
        },
        Child {
            ident: "on_start",
            shape: Some("status.on_start"),
            many: false,
            help: "A message and effects, as it starts",
        },
        Child {
            ident: "on_end",
            shape: Some("status.on_end"),
            many: false,
            help: "A message and effects, as it ends",
        },
        Child {
            ident: "rule",
            shape: Some("rule"),
            many: true,
            help: "What it does as play goes on, e.g. a poison stinging each turn",
        },
        Child {
            ident: "zone",
            shape: Some("zone"),
            many: false,
            help: "An area around its target while it lasts",
        },
    ],
    choices: &[],
    free: false,
    group: "status",
    help: "Something lasting on an entity, e.g. a character cursed into a sheep",
    say: "status {label} on {applies_to}[ in group {group}]\n[repeats by {repeat}][, at most {max}]\n[ends when {until}]\n[ends after {charges} uses]\n[{description}]",
};

/// `values`, `stores` and `final` of a status: each attribute is a name for
/// what it reads as, or is given, or ends as.
const fn status_values(
    id: &'static str,
    ident: &'static str,
    help: &'static str,
    say: &'static str,
) -> Shape {
    Shape {
        id,
        top: false,
        ident,
        kind: None,
        labels: &[],
        fields: &[],
        children: &[],
        choices: &[],
        free: true,
        group: "value",
        help,
        say,
    }
}

pub const VALUES: Shape = status_values(
    "status.values",
    "values",
    "What its target's attributes read as while it lasts, worked out when read",
    "reads as",
);
pub const STORES: Shape = status_values(
    "status.stores",
    "stores",
    "What the instance holds for itself, which starts with these",
    "holds",
);
pub const FINAL: Shape = status_values(
    "status.final",
    "final",
    "Numbers set after every bonus, which nothing raises",
    "ends as",
);

pub const BONUS: Shape = Shape {
    id: "status.bonus",
    top: false,
    ident: "bonus",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "stacking",
            Value::Any,
            Optional,
            "A declared stacking; without one, it always adds",
        ),
        field(
            "live",
            Value::Condition,
            Optional,
            "True to work it out when read, not as it starts",
        ),
    ],
    children: &[],
    choices: &[],
    free: true,
    group: "status",
    help: "Adds to numbers of its target: each attribute, and what it adds",
    say: "adds[ under {stacking}][ live {live}]",
};

pub const ENDS_ON: Shape = Shape {
    id: "status.ends_on",
    top: false,
    ident: "ends_on",
    kind: None,
    labels: &[],
    fields: &[
        Field {
            options: &["target", "source"],
            ..field(
                "turn_start",
                Value::Name,
                Optional,
                "Ends as the turn of its source or target starts",
            )
        },
        Field {
            options: &["target", "source"],
            ..field(
                "turn_end",
                Value::Name,
                Optional,
                "Ends as the turn of its source or target ends, e.g. `source`",
            )
        },
        field(
            "event",
            Value::Event,
            Optional,
            "Ends as this event is heard",
        ),
        Field {
            options: &["target", "source"],
            ..field(
                "of",
                Value::Name,
                Optional,
                "With `event`: whose event, `target` (the default) or `source`",
            )
        },
        field(
            "next",
            Value::Condition,
            Optional,
            "With `turn_end`: not the end of a turn already going",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["turn_start", "turn_end", "event"],
        at_most_one: true,
    }],
    free: false,
    group: "status",
    help: "An event which ends it, sent to its target or its source",
    say: "ends at[ the start of the turn of {turn_start}][ the end of the turn of {turn_end}][ {event}][ of {of}][, not the one going if {next}]",
};

/// A status's `on_start` and `on_end`: a message, and effects.
const MESSAGE: Field = field("message", Value::Text, Optional, "What the table is told");

const fn status_hook(
    id: &'static str,
    ident: &'static str,
    help: &'static str,
    say: &'static str,
) -> Shape {
    Shape {
        id,
        top: false,
        ident,
        kind: None,
        labels: &[],
        fields: &[MESSAGE],
        children: &[EFFECTS],
        choices: &[],
        free: false,
        group: "change",
        help,
        say,
    }
}

pub const ON_START: Shape = status_hook(
    "status.on_start",
    "on_start",
    "Effects as it starts, once it is on",
    "as it starts[, say {message}]",
);
pub const ON_END: Shape = status_hook(
    "status.on_end",
    "on_end",
    "Effects as it ends, once it is off",
    "as it ends[, say {message}]",
);

pub const STACKING: Shape = Shape {
    id: "stacking",
    top: true,
    ident: "stacking",
    kind: None,
    labels: &["name"],
    fields: &[
        Field {
            options: &["highest", "sum", "first"],
            ..field(
                "combine",
                Value::Text,
                Required,
                "`highest` counts the best bonus and worst penalty once, `sum` adds all, `first` the first",
            )
        },
        field(
            "cap",
            Value::Number,
            Optional,
            "Only for `sum`: the most it adds, 0 or more, read on the entity whose number it is",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "status",
    help: "How numbers from different sources combine, where they do not just add",
    say: "stacking: {combine}[ up to {cap}]",
};

pub const SUSTAIN: Shape = Shape {
    id: "sustain",
    top: true,
    ident: "sustain",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "applies_to",
            Value::EntityType,
            Required,
            "What can keep it up, e.g. `being`",
        ),
        field("label", Value::Text, Required, "What the page calls it"),
        field(
            "limit",
            Value::Number,
            Optional,
            "How many uses at once, read on the source; without it, no limit",
        ),
        Field {
            options: &["end_oldest", "choose", "refuse"],
            ..field(
                "when_full",
                Value::Text,
                Optional,
                "Going over the limit: `end_oldest` (the default), `choose` or `refuse`",
            )
        },
        field(
            "while",
            Value::Condition,
            Optional,
            "Read on the source: when false, all its uses of it end",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "status",
    help: "A kind of effort a source keeps up, e.g. concentration",
    say: "sustain {label} kept up by {applies_to}[, at most {limit}][, when full {when_full}][, while {while}]",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &STATUS_DEF,
    &VALUES,
    &STORES,
    &FINAL,
    &BONUS,
    &ENDS_ON,
    &ON_START,
    &ON_END,
    &STACKING,
    &SUSTAIN,
];
