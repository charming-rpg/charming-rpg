//! The shapes of tile sets (see Tile sets in docs/dsl/maps.md).

use super::Need::{Optional, Required};
use super::{Child, Shape, Value, field};

const COLOUR: &str = "A colour, e.g. `\"#6b5a3a\"`";

pub const TILESET: Shape = Shape {
    id: "tileset",
    top: true,
    ident: "tileset",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field(
            "licence",
            Value::Text,
            Optional,
            "Its licence, an SPDX identifier, e.g. `\"CC0-1.0\"`; or each ground's own",
        ),
        field(
            "credit",
            Value::Text,
            Optional,
            "Who made it, as its licence asks",
        ),
        field(
            "source",
            Value::Text,
            Optional,
            "Where it came from, an address",
        ),
        field(
            "order",
            Value::List,
            Required,
            "Every ground once, lowest first, e.g. `[\"sea\", \"sand\", \"grass\"]`",
        ),
    ],
    children: &[
        Child {
            ident: "ground",
            shape: Some("tileset.ground"),
            many: true,
            help: "A picture drawn across the cells it is painted on",
        },
        Child {
            ident: "wall",
            shape: Some("tileset.wall"),
            many: true,
            help: "A picture walls are drawn with",
        },
    ],
    choices: &[],
    free: false,
    group: "map",
    help: "Grounds and walls to draw maps with, and their licence",
    say: "tile set[ {label}][ under {licence}][ by {credit}][ from {source}], drawn {order}",
};

pub const GROUND: Shape = Shape {
    id: "tileset.ground",
    top: false,
    ident: "ground",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field(
            "image",
            Value::List,
            Required,
            "Its pictures in the set's folder, each seamless, e.g. `[\"grass.webp\"]`",
        ),
        field(
            "span",
            Value::Number,
            Optional,
            "How many cells one picture covers, 4 by default",
        ),
        field(
            "turn",
            Value::Condition,
            Optional,
            "Whether it may be turned and mirrored",
        ),
        field("color", Value::Text, Optional, COLOUR),
        field(
            "licence",
            Value::Text,
            Optional,
            "Its own licence, if not the set's",
        ),
        field("credit", Value::Text, Optional, "Its own credit"),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A ground: a seamless picture drawn across cells",
    say: "ground[ {label}] of {image}[, a picture {span} cells across][, turned: {turn}][ coloured {color}][ under {licence}][ by {credit}]",
};

pub const WALL: Shape = Shape {
    id: "tileset.wall",
    top: false,
    ident: "wall",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field(
            "image",
            Value::Text,
            Required,
            "Its picture in the set's folder, seamless, e.g. `\"stone_wall.webp\"`",
        ),
        field(
            "width",
            Value::Number,
            Required,
            "How thick a wall is drawn, a fraction of a cell, e.g. `0.25`",
        ),
        field(
            "span",
            Value::Number,
            Optional,
            "How many cells one picture covers, 2 by default",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A picture walls are drawn with",
    say: "wall look[ {label}] of {image}, {width} of a cell thick[, a picture {span} cells across]",
};

pub const SHAPES: &[&Shape] = &[&TILESET, &GROUND, &WALL];
