//! The shapes of rolls and what they are read with: their terms, roll
//! modifiers, tags, flags, outcomes and dice, and the blocks which select
//! entities and require conditions (see Roll Modifiers, Reactions and Held
//! Actions in docs/dsl/rolls.md, Selectors in docs/dsl/selectors.md and Clocks in docs/dsl/clocks.md).

use super::Need::{Optional, Required};
use super::{Child, Choice, Field, Shape, Value, field};

/// A block's own `label`, which the page shows instead of its name.
const LABEL: Field = field(
    "label",
    Value::Text,
    Optional,
    "What the page calls it, if not its name",
);
const DESCRIPTION: Field = field(
    "description",
    Value::Text,
    Optional,
    "What players read of it",
);

pub const SELECT: Shape = Shape {
    id: "select",
    top: false,
    ident: "select",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "from",
            Value::EntityType,
            Optional,
            "A type, or list of types, with those which extend them; without it, all entities",
        ),
        field(
            "in",
            Value::Entity,
            Optional,
            "Only those located in this entity, or in a container's list, e.g. `self.hand`",
        ),
        field(
            "within",
            Value::Any,
            Optional,
            "Only those inside an area on a map, e.g. `circle(point, 30)`",
        ),
        field(
            "blocked_by",
            Value::Text,
            Optional,
            "With `within`: leaves out what is cut off from the area's origin, `\"move\"` or a sense",
        ),
        field(
            "visible_to",
            Value::Entity,
            Optional,
            "Only those this entity can perceive",
        ),
        field(
            "where",
            Value::Condition,
            Optional,
            "Each candidate is named `each`",
        ),
        field(
            "exclude",
            Value::Entities,
            Optional,
            "Entities never selected, e.g. `[self]`",
        ),
        field(
            "order_by",
            Value::Any,
            Optional,
            "A number or text to order by, e.g. `distance(each, input.point)`",
        ),
        field(
            "descending",
            Value::Condition,
            Optional,
            "Order from the highest down",
        ),
        field(
            "limit",
            Value::Number,
            Optional,
            "At most this many, after ordering",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "value",
    help: "Chooses a set of entities by rules, each clause narrowing the last",
    say: "select[ {from}][ in {in}][ within {within}][ blocked by {blocked_by}][ seen by {visible_to}]\n[where {where}]\n[leaving out {exclude}]\n[ordered by {order_by}][ descending {descending}]\n[at most {limit}]",
};

/// A panel's `list`: its items by `items`, or a `select` block.
pub const PANEL_LIST: Shape = Shape {
    id: "panel.list",
    top: false,
    ident: "list",
    kind: None,
    labels: &["name"],
    fields: &[field(
        "items",
        Value::Entities,
        Optional,
        "Entities, e.g. `self.hand`",
    )],
    children: &[Child {
        ident: "select",
        shape: Some("select"),
        many: false,
        help: "Instead of `items`: the entities, chosen by rules",
    }],
    choices: &[Choice {
        of: &["items", "select"],
        at_most_one: true,
    }],
    free: false,
    group: "sheet",
    help: "A list of entities the panel shows",
    say: "list of {items}",
};

pub const REQUIRE: Shape = Shape {
    id: "require",
    top: false,
    ident: "require",
    kind: None,
    labels: &[],
    fields: &[
        field("condition", Value::Condition, Required, "What must be true"),
        field(
            "reason",
            Value::Text,
            Required,
            "What the player is told when it is not",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "ask",
    help: "A condition which must hold, and the reason given when it does not",
    say: "only if {condition}, else say {reason}",
};

pub const ROLL: Shape = Shape {
    id: "roll",
    top: false,
    ident: "roll",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "What a player reads it as, e.g. `\"your attack\"`, in \"Roll 1d20 for your attack\", if not its name",
        ),
        field(
            "dice",
            Value::Dice,
            Optional,
            "Notation, e.g. `\"1d20\"`, if it has no `term` blocks",
        ),
        field(
            "table",
            Value::Any,
            Optional,
            "A random table, e.g. `table.trinkets`, to roll its dice and choose its row, read as `roll.<name>.row`",
        ),
        field(
            "tags",
            Value::Names,
            Optional,
            "Declared roll tags, e.g. `[d20_test, attack]`",
        ),
        field("against", Value::Entity, Optional, "Who it is made against"),
        field(
            "opposed_by",
            Value::Entity,
            Optional,
            "Who rolls against it, so the higher total wins",
        ),
        field(
            "opposed_dice",
            Value::Dice,
            Optional,
            "With `opposed_by`: what they roll, if not the same",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Made only if this is true; if not, nothing is thrown",
        ),
        field(
            "succeeds",
            Value::Condition,
            Optional,
            "Passes or fails, if it has no `outcome`",
        ),
        field(
            "margin",
            Value::Number,
            Optional,
            "Worked out first, read as `this.margin`",
        ),
        field(
            "outcome",
            Value::Any,
            Optional,
            "A declared outcome, e.g. `outcome = move`, which `grades` and `extras` are of",
        ),
    ],
    children: &[
        Child {
            ident: "term",
            shape: Some("roll.term"),
            many: true,
            help: "A part of the total with its own name, in place of `dice`",
        },
        Child {
            ident: "terms",
            shape: None,
            many: false,
            help: "The old form of `term` blocks, which is refused",
        },
        Child {
            ident: "grades",
            shape: Some("let"),
            many: false,
            help: "A condition for each grade but the default",
        },
        Child {
            ident: "extras",
            shape: Some("let"),
            many: false,
            help: "A value for each extra",
        },
    ],
    choices: &[Choice {
        of: &["dice", "term", "table"],
        at_most_one: true,
    }],
    free: false,
    group: "roll",
    help: "Dice thrown, with what they are against and what comes of them",
    say: "roll[ {dice}][ on {table}][ tagged {tags}]\n[against {against}]\n[opposed by {opposed_by}][ rolling {opposed_dice}]\n[only if {when}]\n[succeeds if {succeeds}]\n[margin {margin}]\n[outcome {outcome}]",
};

pub const TERM: Shape = Shape {
    id: "roll.term",
    top: false,
    ident: "term",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "dice",
            Value::Dice,
            Required,
            "Notation, or a number which throws no dice, e.g. `\"1d8\"`",
        ),
        field(
            "tags",
            Value::Names,
            Optional,
            "The tags of the part it is, e.g. `[fire]`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "roll",
    help: "A part of a roll's total, read apart as `this.terms.<name>`",
    say: "term {dice}[ tagged {tags}]",
};

pub const ROLL_MODIFIER: Shape = Shape {
    id: "roll_modifier",
    top: true,
    ident: "roll_modifier",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "applies_to",
            Value::EntityType,
            Required,
            "The type it belongs to, e.g. a magic sword",
        ),
        Field {
            options: &["rolling", "rolled_against"],
            ..field(
                "holder",
                Value::Text,
                Optional,
                "Whose rolls: of whoever has it (the default), or rolls against it",
            )
        },
        field(
            "rolls",
            Value::Names,
            Required,
            "It applies to rolls with any of these tags, e.g. `[attack]`",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only while this is true",
        ),
        field(
            "stacking",
            Value::Any,
            Optional,
            "A declared stacking: how it combines with others of the same",
        ),
        field(
            "flag",
            Value::Any,
            Optional,
            "A declared flag the roll reads, e.g. `advantage`",
        ),
        field(
            "add",
            Value::Dice,
            Optional,
            "Dice or a number added to the result, e.g. `\"1d4\"`, negative to subtract",
        ),
        field(
            "tags",
            Value::Names,
            Optional,
            "With `add`: the tags of the part it adds",
        ),
        field(
            "scale",
            Value::Number,
            Optional,
            "What the total is multiplied by, after every add, e.g. `0.5` to halve it",
        ),
        Field {
            options: &["down", "up", "nearest"],
            ..field(
                "round",
                Value::Text,
                Optional,
                "With `scale`: how it is rounded to a whole number",
            )
        },
        field(
            "at_least",
            Value::Number,
            Optional,
            "The least the total may be, after every scale, e.g. `0`",
        ),
        field(
            "maximise",
            Value::Condition,
            Optional,
            "`true`: every die of the roll counts at its highest face, e.g. for the most healing",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["flag", "add", "scale", "at_least", "maximise"],
        at_most_one: false,
    }],
    free: false,
    group: "roll",
    help: "Changes rolls before they are made, while what holds it is active",
    say: "for {applies_to}[ held by {holder}], rolls tagged {rolls}[ when {when}]\n[with {flag}][ adding {add}][ tagged {tags}][ scaled by {scale}][ rounded {round}][ at least {at_least}][ maximised {maximise}]\n[stacking {stacking}]",
};

/// A status's own `roll_modifier`: with no name or `applies_to`, it counts
/// while the status lasts, for its target.
pub const STATUS_ROLL_MODIFIER: Shape = Shape {
    id: "status.roll_modifier",
    top: false,
    ident: "roll_modifier",
    kind: None,
    labels: &[],
    fields: &[
        Field {
            options: &["rolling", "rolled_against"],
            ..field(
                "holder",
                Value::Text,
                Optional,
                "Whose rolls: its target's (the default), or rolls against it",
            )
        },
        field(
            "rolls",
            Value::Names,
            Required,
            "It applies to rolls with any of these tags, e.g. `[attack]`",
        ),
        Field {
            options: &["source"],
            ..field(
                "rolls_by",
                Value::Name,
                Optional,
                "Only rolls its source makes: `source`",
            )
        },
        field(
            "stacking",
            Value::Any,
            Optional,
            "A declared stacking: how it combines with others of the same",
        ),
        field(
            "flag",
            Value::Any,
            Optional,
            "A declared flag the roll reads, e.g. `advantage`",
        ),
        field(
            "add",
            Value::Dice,
            Optional,
            "Dice or a number added, which may read `instance`, e.g. `-2 * instance.stacks`",
        ),
        field(
            "tags",
            Value::Names,
            Optional,
            "With `add`: the tags of the part it adds",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Read at each roll, e.g. `perceives(self, instance.source)`",
        ),
        field(
            "scale",
            Value::Number,
            Optional,
            "What the total is multiplied by, after every add, e.g. `0.5` to halve it",
        ),
        Field {
            options: &["down", "up", "nearest"],
            ..field(
                "round",
                Value::Text,
                Optional,
                "With `scale`: how it is rounded to a whole number",
            )
        },
        field(
            "at_least",
            Value::Number,
            Optional,
            "The least the total may be, after every scale, e.g. `0`",
        ),
        field(
            "maximise",
            Value::Condition,
            Optional,
            "`true`: every die of the roll counts at its highest face, e.g. for the most healing",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["flag", "add", "scale", "at_least", "maximise"],
        at_most_one: false,
    }],
    free: false,
    group: "roll",
    help: "Changes rolls while the status lasts, for its target",
    say: "rolls tagged {rolls}[ held by {holder}][ made by {rolls_by}][ when {when}]\n[with {flag}][ adding {add}][ tagged {tags}][ scaled by {scale}][ rounded {round}][ at least {at_least}][ maximised {maximise}]\n[stacking {stacking}]",
};

/// What a game declares so a misspelt name is an error: a roll tag, a roll
/// flag, a status group and a die's symbol, each with an optional label.
const fn name_def(
    ident: &'static str,
    group: &'static str,
    help: &'static str,
    say: &'static str,
) -> Shape {
    Shape {
        id: ident,
        top: true,
        ident,
        kind: None,
        labels: &["name"],
        fields: &[LABEL],
        children: &[],
        choices: &[],
        free: false,
        group,
        help,
        say,
    }
}

pub const ROLL_TAG: Shape = name_def(
    "roll_tag",
    "roll",
    "A tag rolls may have, which rules and modifiers find them by",
    "roll tag[ called {label}]",
);
pub const ROLL_FLAG: Shape = name_def(
    "roll_flag",
    "roll",
    "A flag roll modifiers may give, which a roll reads as `this.flags.<name>`",
    "roll flag[ called {label}]",
);
pub const GROUP: Shape = name_def(
    "group",
    "status",
    "A group of statuses, where a new one ends the last",
    "status group[ called {label}]",
);
pub const SYMBOL: Shape = name_def(
    "symbol",
    "roll",
    "A name a die's face can show, with no value of its own",
    "symbol[ called {label}]",
);

pub const OUTCOME: Shape = Shape {
    id: "outcome",
    top: true,
    ident: "outcome",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        DESCRIPTION,
        field(
            "default",
            Value::Any,
            Required,
            "The grade when no other grade's condition holds",
        ),
        field(
            "succeeds_from",
            Value::Any,
            Required,
            "This grade and those above it count as success",
        ),
    ],
    children: &[
        Child {
            ident: "grade",
            shape: Some("outcome.grade"),
            many: true,
            help: "Two or more, lowest first",
        },
        Child {
            ident: "extra",
            shape: Some("outcome.extra"),
            many: true,
            help: "Something else a roll can show, beside its grade",
        },
    ],
    choices: &[Choice {
        of: &["grade"],
        at_most_one: false,
    }],
    free: false,
    group: "outcome",
    help: "How a kind of roll can come out: grades, lowest first, and extras",
    say: "outcome[ {label}]\n[{description}]\nelse {default}\nsuccess from {succeeds_from}",
};

pub const GRADE: Shape = Shape {
    id: "outcome.grade",
    top: false,
    ident: "grade",
    kind: None,
    labels: &["name"],
    fields: &[LABEL, DESCRIPTION],
    children: &[],
    choices: &[],
    free: false,
    group: "outcome",
    help: "One way a roll can come out, in order from the lowest",
    say: "grade[ {label}][, {description}]",
};

pub const EXTRA: Shape = Shape {
    id: "outcome.extra",
    top: false,
    ident: "extra",
    kind: None,
    labels: &["name"],
    fields: &[
        Field {
            options: &["bool", "number"],
            ..field("type", Value::Name, Optional, "`bool` unless it says")
        },
        LABEL,
        DESCRIPTION,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "outcome",
    help: "Something else a roll can show, beside its grade",
    say: "extra[ {label}][ as {type}][, {description}]",
};

pub const DIE: Shape = Shape {
    id: "die",
    top: true,
    ident: "die",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        DESCRIPTION,
        field(
            "faces",
            Value::List,
            Required,
            "Each face a number, a list of symbols, or both, e.g. `[-1, 0, 1]` or `[[], [success]]`",
        ),
        field(
            "tray",
            Value::Condition,
            Optional,
            "Whether the dice tray offers it: `false` for a die only the rules throw",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "roll",
    help: "A die the game declares, with its own faces",
    say: "die[ {label}] with faces {faces}\n[{description}]",
};

pub const CLOCK: Shape = Shape {
    id: "clock",
    top: true,
    ident: "clock",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Required, "What the page calls it"),
        field(
            "segments",
            Value::Number,
            Required,
            "A whole number above 0",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "Who sees it besides the GM, with `viewer`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "value",
    help: "The GM's progress track for the scene, which belongs to no character",
    say: "clock {label} of {segments} segments[, seen if {visible}]",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &ROLL,
    &TERM,
    &ROLL_MODIFIER,
    &STATUS_ROLL_MODIFIER,
    &ROLL_TAG,
    &ROLL_FLAG,
    &GROUP,
    &SYMBOL,
    &OUTCOME,
    &GRADE,
    &EXTRA,
    &DIE,
    &CLOCK,
    &SELECT,
    &PANEL_LIST,
    &REQUIRE,
];
