//! The shapes of themes (see Themes in docs/dsl/sheets.md).

use super::Need::{Optional, Required};
use super::{Child, Shape, Value, field};

pub const THEME: Shape = Shape {
    id: "theme",
    top: true,
    ident: "theme",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "extends",
            Value::Text,
            Optional,
            "Another theme, whose shapes, marks, sources and pictures come first",
        ),
        field(
            "css",
            Value::Text,
            Optional,
            "A stylesheet in the theme's folder, e.g. `\"mysystem.css\"`",
        ),
    ],
    children: &[
        Child {
            ident: "shape",
            shape: Some("theme.shape"),
            many: true,
            help: "A picture sheets can name",
        },
        Child {
            ident: "mark",
            shape: Some("theme.mark"),
            many: true,
            help: "A mark components can carry",
        },
        Child {
            ident: "source",
            shape: Some("theme.source"),
            many: true,
            help: "A colour for what came from an entity type",
        },
    ],
    choices: &[],
    free: false,
    group: "sheet",
    help: "How a sheet looks: a stylesheet, pictures, marks and colours",
    say: "theme[ extending {extends}][ styled by {css}]",
};

pub const SHAPE: Shape = Shape {
    id: "theme.shape",
    top: false,
    ident: "shape",
    kind: None,
    labels: &["name"],
    fields: &[field(
        "image",
        Value::Text,
        Required,
        "An SVG file of the theme, e.g. `\"shield.svg\"`",
    )],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A picture of the theme, which a component names",
    say: "shape drawn by {image}",
};

pub const MARK: Shape = Shape {
    id: "theme.mark",
    top: false,
    ident: "mark",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Required,
            "What it is called, in the key at the foot of each page",
        ),
        field(
            "symbol",
            Value::Text,
            Optional,
            "A picture of the theme, e.g. `\"marks.svg#diamond\"`; the stylesheet draws it if none",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A mark a component can carry, e.g. that a skill is trained",
    say: "mark called {label}[ drawn by {symbol}]",
};

pub const SOURCE: Shape = Shape {
    id: "theme.source",
    top: false,
    ident: "source",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "type",
            Value::EntityType,
            Required,
            "The entity type it colours, e.g. `race`",
        ),
        field(
            "label",
            Value::Text,
            Required,
            "What it is called, in the key at the foot of each page",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A colour for what came from an entity of one type",
    say: "source of type {type} called {label}",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[&THEME, &SHAPE, &MARK, &SOURCE];
