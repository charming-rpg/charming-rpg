//! Content Layers: a layer's own block, and patches, which a layer or a
//! scenario holds (see Content Layers in docs/dsl/content-layers.md).

use super::{Child, Need::Optional, Need::Required, Shape, Value, field};

pub const LAYER: Shape = Shape {
    id: "layer",
    top: true,
    ident: "layer",
    kind: None,
    labels: &["id"],
    fields: &[
        field("name", Value::Text, Optional, "Its display name"),
        field(
            "version",
            Value::Text,
            Optional,
            "Shown when content is listed, e.g. `\"0.1.0\"`",
        ),
        field(
            "description",
            Value::Prose,
            Optional,
            "What it changes, in a sentence or two, shown where a GM chooses layers",
        ),
        field(
            "system",
            Value::Any,
            Required,
            "The game system it is written over, by its id",
        ),
        field(
            "min_system_version",
            Value::Text,
            Optional,
            "The least version of the game system it needs, e.g. `\"^0.1.0\"`",
        ),
        field(
            "scenario",
            Value::Any,
            Optional,
            "The one scenario it is for, which it goes over",
        ),
        field(
            "after",
            Value::List,
            Optional,
            "Layers it must come after, if both are used, e.g. `[\"basics\"]`",
        ),
        field(
            "not_with",
            Value::List,
            Optional,
            "Layers it cannot be used with",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "system",
    help: "House rules or homebrew, written over a game system or a scenario",
    say: "layer[ called {name}] over {system}[ for {scenario}]\n[about {description}]\n[version {version}]",
};

const SET: Child = Child {
    ident: "set",
    shape: Some("patch.set"),
    many: false,
    help: "Values it sets: arguments in lower case, attributes in capitals, or a row's cells",
};

pub const PATCH: Shape = Shape {
    id: "patch",
    top: true,
    ident: "patch",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "target",
            Value::Any,
            Required,
            "What it changes: a block, e.g. `definition.stone`, or a table's row, e.g. `table.items[\"stone\"]`",
        ),
        field(
            "remove",
            Value::Condition,
            Optional,
            "Whether it removes the block or the row",
        ),
        field(
            "remove_block",
            Value::List,
            Optional,
            "Blocks inside it it removes, by kind and name, e.g. `[\"require.too_far\"]`",
        ),
        field(
            "optional",
            Value::Condition,
            Optional,
            "Whether it does nothing, rather than fail, when its target is not there",
        ),
    ],
    children: &[
        SET,
        Child {
            ident: "add",
            shape: Some("patch.add"),
            many: false,
            help: "Items it adds to lists, keeping the rest",
        },
        Child {
            ident: "take",
            shape: Some("patch.take"),
            many: false,
            help: "Items it takes from lists, keeping the rest",
        },
        Child {
            ident: "add_block",
            shape: Some("patch.add_block"),
            many: true,
            help: "A block it adds inside, by its kind and name",
        },
        Child {
            ident: "replace_block",
            shape: Some("patch.replace_block"),
            many: true,
            help: "A block inside it replaces, by its kind and name",
        },
        Child {
            ident: "replace",
            shape: Some("patch.replace"),
            many: false,
            help: "All it holds, replaced",
        },
    ],
    choices: &[],
    free: false,
    group: "system",
    help: "A change to one block, or one table row, beneath it",
    say: "patch {target}[ removing it: {remove}][ removing {remove_block}][ if it is there: {optional}]",
};

/// A block of values by name, as a patch's `set`, `add` and `take` are.
const fn values(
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
        group: "system",
        help,
        say,
    }
}

pub const PATCH_SET: Shape = values(
    "patch.set",
    "set",
    "Values it sets: arguments in lower case, attributes in capitals, or a row's cells",
    "set",
);
pub const PATCH_ADD: Shape = values(
    "patch.add",
    "add",
    "Lists, each with the items it adds to it",
    "add to lists",
);
pub const PATCH_TAKE: Shape = values(
    "patch.take",
    "take",
    "Lists, each with the items it takes from it",
    "take from lists",
);

/// A block a patch writes inside its target, of the kind its first label
/// says, holding what that kind holds.
const fn inside(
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
        labels: &["kind", "name"],
        fields: &[],
        children: &[],
        choices: &[],
        // What it holds is its kind's own
        free: true,
        group: "system",
        help,
        say,
    }
}

pub const PATCH_ADD_BLOCK: Shape = inside(
    "patch.add_block",
    "add_block",
    "A block it adds inside its target, e.g. `add_block \"attribute\" \"ANGER\" { ... }`",
    "add a block",
);
pub const PATCH_REPLACE_BLOCK: Shape = inside(
    "patch.replace_block",
    "replace_block",
    "A block inside its target it replaces, e.g. `replace_block \"effect\" \"bonk\" { ... }`",
    "replace a block",
);

pub const PATCH_REPLACE: Shape = Shape {
    id: "patch.replace",
    top: false,
    ident: "replace",
    kind: None,
    labels: &[],
    fields: &[],
    children: &[],
    choices: &[],
    // What it holds is its target's own
    free: true,
    group: "system",
    help: "All its target holds, in place of what it held",
    say: "replace all it holds",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &LAYER,
    &PATCH,
    &PATCH_SET,
    &PATCH_ADD,
    &PATCH_TAKE,
    &PATCH_ADD_BLOCK,
    &PATCH_REPLACE_BLOCK,
    &PATCH_REPLACE,
];
