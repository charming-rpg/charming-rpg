//! The shapes of a game system's recipes (see Recipes in docs/dsl/recipes.md).

use super::Need::{Optional, Required};
use super::{Child, Shape, Value, field};

pub const RECIPE: Shape = Shape {
    id: "recipe",
    top: true,
    ident: "recipe",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Required,
            "What the GM sees it called, e.g. `\"A trap\"`",
        ),
        field("help", Value::Text, Optional, "What it makes, in a line"),
    ],
    children: &[
        Child {
            ident: "ask",
            shape: Some("recipe.ask"),
            many: true,
            help: "A question the GM answers, in order",
        },
        Child {
            ident: "make",
            shape: Some("recipe.make"),
            many: true,
            help: "A block it writes, with the answers in it",
        },
    ],
    choices: &[],
    free: false,
    group: "system",
    help: "A feature made in one step: a few questions, then the blocks they make",
    say: "recipe {label}\n[{help}]",
};

pub const ASK: Shape = Shape {
    id: "recipe.ask",
    top: false,
    ident: "ask",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "type",
            Value::Any,
            Required,
            "What is asked: `number`, `string`, `bool`, `definition(<type>)`, an entity type, `place`, `point`, `line` or `area`",
        ),
        field("label", Value::Text, Optional, "What the GM is asked"),
        field(
            "options",
            Value::List,
            Optional,
            "What the GM may choose from, written out",
        ),
        field(
            "default",
            Value::Any,
            Optional,
            "What it is if not changed, written out",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "For an `area`: whether the region it makes is seen by the players. Not by default",
        ),
        field(
            "dice",
            Value::Dice,
            Optional,
            "A number or text asked of the dice: rolled, if the GM gives no answer, e.g. `\"2d6kl1\"`",
        ),
        field(
            "table",
            Value::Any,
            Optional,
            "A random table, e.g. `table.governance`, rolled if the GM gives no answer",
        ),
        field(
            "column",
            Value::Text,
            Optional,
            "With `table`, the column of the row it chooses which answers; the way the row is said if none",
        ),
        field(
            "add",
            Value::Number,
            Optional,
            "With `dice` or `table`, what is added to the total, e.g. `ask.size`, a question before this one",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "ask",
    help: "A question a recipe asks, typed as a command's parameter is",
    say: "ask {label} of type {type}[ choosing from {options}][ at first {default}][ rolled as {dice}][ rolled on {table}]",
};

pub const MAKE: Shape = Shape {
    id: "recipe.make",
    top: false,
    ident: "make",
    kind: None,
    // The name is optional, for another `make` to name it by, `make.<name>`
    labels: &["kind", "name"],
    fields: &[field(
        "in",
        Value::Any,
        Optional,
        "For a block of a map, `ask.<name>.map`: the map of that ask, whose block it is written inside",
    )],
    children: &[],
    choices: &[],
    // What it holds is its kind's own, as any block of that kind
    free: true,
    group: "system",
    help: "A block it writes, of its kind, with `ask.<name>` where an answer goes, and named by a second label for another `make` to name it as `make.<name>`",
    say: "make a block[ inside {in}]",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[&RECIPE, &ASK, &MAKE];
