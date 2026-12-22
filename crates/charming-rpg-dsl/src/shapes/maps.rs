//! The shapes of maps, and of what a game system says of space: the `map`
//! block with all it holds, `space`, and an entity type's `token`,
//! `barrier` and `zone` (see Maps in docs/dsl/maps.md and ENGINE.md).

use super::Need::{Optional, Required};
use super::{Child, Choice, EFFECTS, Field, Shape, Value, field};

const TRIGGER_MOMENTS: &[&str] = &[
    "enter", "leave", "stop", "step", "turn", "turn_end", "sees", "action",
];
const REPEATS: &[&str] = &["once", "each", "each_entity", "each_turn"];

const COLOUR: &str = "A colour, e.g. `\"#6b5a3a\"`";
const VISIBLE: &str = "Who can see it, besides the GM";

pub const MAP: Shape = Shape {
    id: "map",
    top: true,
    ident: "map",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "type",
            Value::EntityType,
            Optional,
            "Its entity type, which has `is_map`",
        ),
        field(
            "definition",
            Value::Definition,
            Optional,
            "Instead: the definition it is made from",
        ),
        field("name", Value::Text, Optional, "Its name, as shown"),
        field("description", Value::Prose, Optional, "What it is"),
        field(
            "location",
            Value::Entity,
            Optional,
            "What it is in, if it is not a map of its own",
        ),
        field(
            "holder",
            Value::Text,
            Optional,
            "The slot or container it is in",
        ),
        field(
            "at",
            Value::Point,
            Optional,
            "Where it is, e.g. `point(2, 7)`",
        ),
        field(
            "facing",
            Value::Number,
            Optional,
            "Degrees clockwise from north",
        ),
        field("abilities", Value::Names, Optional, "The abilities it has"),
        field(
            "abilities_learnt",
            Value::Names,
            Optional,
            "The abilities it knows and has not made ready",
        ),
        Field {
            options: &["square", "hex", "measured", "none"],
            ..field(
                "grid",
                Value::Text,
                Optional,
                "Its kind; `none` (the default) is a place with no positions",
            )
        },
        field(
            "columns",
            Value::Number,
            Optional,
            "Square and hex: how many across",
        ),
        field(
            "rows",
            Value::Number,
            Optional,
            "Square and hex: how many down",
        ),
        field(
            "scale",
            Value::Number,
            Optional,
            "Square and hex: units to a cell",
        ),
        Field {
            options: &["flat", "pointy"],
            ..field(
                "orientation",
                Value::Text,
                Optional,
                "Hex: which way up the cells are",
            )
        },
        field(
            "width",
            Value::Number,
            Optional,
            "Measured: how wide, in units",
        ),
        field(
            "height",
            Value::Number,
            Optional,
            "Measured: how high, in units",
        ),
        field(
            "step",
            Value::Number,
            Optional,
            "Measured: the length of one step, and of a fog cell",
        ),
        field(
            "ambient",
            Value::Number,
            Optional,
            "The light where nothing else gives any, 2 by default",
        ),
        Field {
            options: &["off", "manual", "sight"],
            ..field("fog", Value::Text, Optional, "What is hidden until seen")
        },
        field(
            "free_move",
            Value::Condition,
            Optional,
            "`false` where a player's drag on this map should walk by the rules (its distances pass time), `true` for the reverse; the GM's switch overrides it",
        ),
        field(
            "image",
            Value::Text,
            Optional,
            "A picture, relative to the scenario: a first layer called `image`",
        ),
        field(
            "tilesets",
            Value::List,
            Optional,
            "The tile sets its grounds and walls are drawn from, lowest first, e.g. `[\"plains\"]`",
        ),
        field(
            "base",
            Value::Text,
            Optional,
            "The ground of every cell painted with none, e.g. `\"grass\"`",
        ),
        field(
            "wall_look",
            Value::Text,
            Optional,
            "How a wall which names no look is drawn, a wall of its tile sets",
        ),
    ],
    children: &[
        Child {
            ident: "layer",
            shape: Some("map.layer"),
            many: true,
            help: "A picture, or notes, drawn in order",
        },
        Child {
            ident: "entry",
            shape: Some("map.entry"),
            many: true,
            help: "Where those who arrive stand",
        },
        Child {
            ident: "wall",
            shape: Some("map.wall"),
            many: true,
            help: "A line which stops movement and sight",
        },
        Child {
            ident: "terrain",
            shape: Some("map.terrain"),
            many: true,
            help: "A name on cells, which has no meaning of its own",
        },
        Child {
            ident: "ground",
            shape: Some("map.ground"),
            many: true,
            help: "A ground of its tile sets, painted on cells",
        },
        Child {
            ident: "region",
            shape: Some("map.region"),
            many: true,
            help: "A named set of cells or an area",
        },
        Child {
            ident: "trigger",
            shape: Some("map.trigger"),
            many: true,
            help: "Watches for something on the map, then does something",
        },
        Child {
            ident: "site",
            shape: Some("map.site"),
            many: true,
            help: "A place drawn on it which leads to another map",
        },
    ],
    choices: &[Choice {
        of: &["type", "definition"],
        at_most_one: true,
    }],
    free: true,
    group: "map",
    help: "A map: a square grid, a hex grid, open ground, or a place with no positions",
    say: "map[ of type {type}][ made from {definition}][ with a {grid} grid][, {columns} by {rows}][, {width} by {height}][ in {orientation} cells][, a cell {scale} across][ in fog: {fog}]\n[ambient light {ambient}]\n[picture {image}]\n[drawn from {tilesets}][ on {base}][, walls of {wall_look}]",
};

pub const LAYER: Shape = Shape {
    id: "map.layer",
    top: false,
    ident: "layer",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "Its name, as shown, e.g. `\"Heat vision\"`",
        ),
        field(
            "image",
            Value::Text,
            Optional,
            "A picture, relative to the scenario",
        ),
        field(
            "from",
            Value::Text,
            Optional,
            "Instead: another layer's picture",
        ),
        field("sense", Value::Text, Optional, "The sense which shows it"),
        field(
            "visible",
            Value::Condition,
            Optional,
            "Who may see it, besides the GM; reads `viewer`",
        ),
        field("opacity", Value::Number, Optional, "From 0 to 1"),
        field(
            "tint",
            Value::Text,
            Optional,
            "A colour over it, e.g. `\"#ff5a1f\"`",
        ),
        Field {
            options: &["grey"],
            ..field("filter", Value::Text, Optional, "A change to the picture")
        },
        field("above", Value::Condition, Optional, "Drawn over tokens"),
    ],
    children: &[Child {
        ident: "mark",
        shape: Some("map.layer.mark"),
        many: true,
        help: "A note at a point or over an area",
    }],
    choices: &[],
    free: false,
    group: "map",
    help: "A picture or notes over the map, which changes what is shown, never what is so",
    say: "layer[ {label}][ with {image}][ from {from}][ for {sense}][ shown if {visible}][ at opacity {opacity}][ tinted {tint}][ filtered {filter}][ above tokens: {above}]",
};

pub const MARK: Shape = Shape {
    id: "map.layer.mark",
    top: false,
    ident: "mark",
    kind: None,
    labels: &[],
    fields: &[
        field("at", Value::Point, Optional, "Where, e.g. `point(12, 3)`"),
        field("area", Value::Any, Optional, "Instead: over an area"),
        field("text", Value::Text, Required, "What it says"),
        Field {
            options: &["pin", "note", "danger", "door", "stairs", "treasure"],
            ..field("icon", Value::Text, Optional, "Its picture")
        },
    ],
    children: &[],
    choices: &[Choice {
        of: &["at", "area"],
        at_most_one: true,
    }],
    free: false,
    group: "map",
    help: "A note on a layer",
    say: "note {text}[ at {at}][ over {area}][ with a {icon}]",
};

pub const ENTRY: Shape = Shape {
    id: "map.entry",
    top: false,
    ident: "entry",
    kind: None,
    labels: &[],
    fields: &[
        field("from", Value::Entity, Optional, "The map they come from"),
        field(
            "at",
            Value::Point,
            Required,
            "Where they stand, e.g. `point(2, 7)`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "Where those who arrive on the map stand",
    say: "enter at {at}[ from {from}]",
};

pub const WALL: Shape = Shape {
    id: "map.wall",
    top: false,
    ident: "wall",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "points",
            Value::Corners,
            Required,
            "Its corners; on a hex map edges, `[q, r, side]`",
        ),
        field(
            "stops",
            Value::Names,
            Optional,
            "What it stops: `move`, senses by name, `senses`; all by default",
        ),
        field(
            "look",
            Value::Text,
            Optional,
            "How it is drawn, a wall of the map's tile sets, e.g. `\"stone\"`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A line which stops movement and sight",
    say: "wall along {points}[ stopping {stops}][ drawn as {look}]",
};

pub const TERRAIN: Shape = Shape {
    id: "map.terrain",
    top: false,
    ident: "terrain",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field("color", Value::Text, Optional, COLOUR),
        field(
            "ground",
            Value::Text,
            Optional,
            "A ground of the map's tile sets, drawn on its cells where none is painted",
        ),
        field(
            "cells",
            Value::Cells,
            Optional,
            "The cells it is on: points, and `rect(from, to)` for each rectangle",
        ),
        field(
            "area",
            Value::Any,
            Optional,
            "Instead: an area; a measured map has only this",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["cells", "area"],
        at_most_one: true,
    }],
    free: false,
    group: "map",
    help: "A name on cells or shapes, with no meaning of its own",
    say: "terrain[ {label}][ on {cells}][ over {area}][ coloured {color}][ drawn as {ground}]",
};

pub const GROUND: Shape = Shape {
    id: "map.ground",
    top: false,
    ident: "ground",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "cells",
            Value::Cells,
            Optional,
            "The cells it is painted on: points, and `rect(from, to)` for each rectangle",
        ),
        field(
            "area",
            Value::Any,
            Optional,
            "Instead: an area; a measured map has only this",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["cells", "area"],
        at_most_one: true,
    }],
    free: false,
    group: "map",
    help: "A ground of the map's tile sets, painted on cells; for the eye alone",
    say: "ground[ on {cells}][ over {area}]",
};

pub const REGION: Shape = Shape {
    id: "map.region",
    top: false,
    ident: "region",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field(
            "cells",
            Value::Cells,
            Optional,
            "The cells it is on: points, and `rect(from, to)` for each rectangle",
        ),
        field("area", Value::Any, Optional, "Instead: an area"),
        field(
            "visible",
            Value::Condition,
            Optional,
            "`false` for the GM alone",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["cells", "area"],
        at_most_one: true,
    }],
    free: false,
    group: "map",
    help: "A named set of cells or an area, which entering and leaving can be heard on",
    say: "region[ {label}][ on {cells}][ over {area}][ shown if {visible}]",
};

pub const SITE: Shape = Shape {
    id: "map.site",
    top: false,
    ident: "site",
    kind: None,
    labels: &["name"],
    fields: &[
        field("at", Value::Point, Required, "Its cell, e.g. `point(4, 9)`"),
        field(
            "to",
            Value::Entity,
            Required,
            "The map going in takes them to, e.g. `entity.millford`",
        ),
        Field {
            options: crate::model::SITE_ICONS,
            ..field(
                "icon",
                Value::Text,
                Optional,
                "How it is drawn; `pin` if it does not say",
            )
        },
        field(
            "label",
            Value::Text,
            Optional,
            "Its name, as shown; the map's, if it does not say",
        ),
        field(
            "note",
            Value::Text,
            Optional,
            "A line under its name, e.g. `\"Demon City\"`",
        ),
        field(
            "found",
            Value::Condition,
            Optional,
            "Known to the players from the start",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "`false` for the GM alone, until shown",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A place drawn on a map, which leads to another map and back",
    say: "site at {at} leading to {to}[, drawn as a {icon}][ called {label}][, {note}][, found: {found}][, shown: {visible}]",
};

pub const MAP_TRIGGER: Shape = Shape {
    id: "map.trigger",
    top: false,
    ident: "trigger",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name for the GM"),
        Field {
            options: TRIGGER_MOMENTS,
            ..field("on", Value::Text, Required, "The moment it watches for")
        },
        field(
            "where",
            Value::Any,
            Optional,
            "A region, e.g. `region.crypt_stairs`, or an area; not for `action` or `sees`",
        ),
        field("action", Value::Any, Optional, "For `action`: which action"),
        field(
            "target",
            Value::Entity,
            Optional,
            "For `action` or `sees`: what it is taken on, or seen",
        ),
        field(
            "who",
            Value::Condition,
            Optional,
            "A condition on `each`; characters in a seat by default",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only if this is true then",
        ),
        Field {
            options: REPEATS,
            ..field(
                "repeat",
                Value::Text,
                Optional,
                "How often it fires; `once` by default",
            )
        },
        field(
            "enabled",
            Value::Condition,
            Optional,
            "Whether it is on; true by default",
        ),
        field("remind", Value::Text, Optional, "A note for the GM"),
        field(
            "stop",
            Value::Condition,
            Optional,
            "Ends a walk at this step",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What a player reads when it stops them",
        ),
    ],
    children: &[EFFECTS],
    choices: &[],
    free: false,
    group: "trigger",
    help: "Watches for something on the map, then reminds the GM, stops a walk or runs effects",
    say: "trigger on {on}[ in {where}][ for {action}][ on {target}][ for {who}]\n[only if {when}]\n[repeat {repeat}]\n[remind the GM: {remind}]\n[stop the walk: {stop}][ saying {message}]",
};

pub const SPACE: Shape = Shape {
    id: "system.space",
    top: false,
    ident: "space",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "unit",
            Value::Text,
            Optional,
            "One unit, e.g. `\"foot\"`; `unit` by default",
        ),
        field(
            "units",
            Value::Text,
            Optional,
            "Many units, e.g. `\"feet\"`; the unit with an s by default",
        ),
        field(
            "diagonals",
            Value::List,
            Optional,
            "The cost of each diagonal step, repeating, e.g. `[1, 2]`; `[1]` by default",
        ),
        field(
            "free_move",
            Value::Condition,
            Optional,
            "Players drag their own tokens, with no action",
        ),
        field(
            "fog_group",
            Value::Any,
            Optional,
            "Who shares what they have seen, e.g. `self.SIDE`",
        ),
    ],
    children: &[
        Child {
            ident: "sense",
            shape: Some("system.space.sense"),
            many: true,
            help: "A way to find things, at most 8; `sight` if none",
        },
        Child {
            ident: "larger",
            shape: Some("system.space.larger"),
            many: true,
            help: "A larger unit of distance, a whole number of the one below it, for saying distance in words",
        },
    ],
    choices: &[],
    free: false,
    group: "system",
    help: "How distance and senses work in the game",
    say: "space measured in {unit}[ ({units})][, diagonals cost {diagonals}][, free move: {free_move}][, fog shared by {fog_group}]",
};

pub const SPACE_LARGER: Shape = Shape {
    id: "system.space.larger",
    top: false,
    ident: "larger",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "of",
            Value::Number,
            Required,
            "How many of the unit below it make one, e.g. 5280 feet make a mile",
        ),
        field(
            "units",
            Value::Text,
            Optional,
            "Many of it, e.g. `\"feet\"`; the name with an s by default",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "system",
    help: "A larger unit of distance, such as a mile",
    say: "a larger unit of distance, {of} of the one below[ ({units})]",
};

pub const SENSE: Shape = Shape {
    id: "system.space.sense",
    top: false,
    ident: "sense",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field("light", Value::Condition, Optional, "Needs light above 0"),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "system",
    help: "A way to find things, e.g. sight or heat",
    say: "sense[ {label}][, needs light: {light}]",
};

pub const TOKEN: Shape = Shape {
    id: "entity_type.token",
    top: false,
    ident: "token",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "size",
            Value::Number,
            Optional,
            "Its footprint; 1 by default",
        ),
        field(
            "height",
            Value::Number,
            Optional,
            "How far above the ground, in the game's unit; 0 by default",
        ),
        field("color", Value::Text, Optional, COLOUR),
        field(
            "label",
            Value::Text,
            Optional,
            "Up to two letters; the first of its name by default",
        ),
        field("scenery", Value::Condition, Optional, "Drawn as scenery"),
        field(
            "down",
            Value::Condition,
            Optional,
            "Out of the fight, e.g. dead: drawn crossed, beneath the rest",
        ),
        field(
            "blocks",
            Value::Condition,
            Optional,
            "A mover cannot enter here; reads `mover`",
        ),
        field(
            "crowds",
            Value::Condition,
            Optional,
            "A mover cannot stop here; reads `mover`",
        ),
        field(
            "stops",
            Value::Names,
            Optional,
            "What it stops through its cells, e.g. `[\"senses\"]`",
        ),
    ],
    children: &[
        Child {
            ident: "bar",
            shape: Some("entity_type.token.bar"),
            many: true,
            help: "A bar of a value, e.g. life",
        },
        Child {
            ident: "badge",
            shape: Some("entity_type.token.badge"),
            many: true,
            help: "A short mark on the circle",
        },
        Child {
            ident: "light",
            shape: Some("entity_type.token.light"),
            many: true,
            help: "Light it gives, one for each level",
        },
        Child {
            ident: "sees",
            shape: Some("entity_type.token.sees"),
            many: true,
            help: "A sense it has, with its range",
        },
        Child {
            ident: "appears",
            shape: Some("entity_type.token.appears"),
            many: true,
            help: "How it looks to a sense",
        },
    ],
    choices: &[],
    free: false,
    group: "map",
    help: "How an entity of this type stands on a map",
    say: "token[ of size {size}][ at height {height}][ coloured {color}][ labelled {label}][ scenery: {scenery}][ down when {down}]\n[blocks movement when {blocks}]\n[crowds when {crowds}]\n[stops {stops}]",
};

pub const BAR: Shape = Shape {
    id: "entity_type.token.bar",
    top: false,
    ident: "bar",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "value",
            Value::Number,
            Required,
            "What it shows, e.g. `self.LIF`",
        ),
        field(
            "max",
            Value::Number,
            Optional,
            "Its full length; the attribute's maximum by default",
        ),
        field("visible", Value::Condition, Optional, VISIBLE),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A bar on the token, as a panel shows a value",
    say: "bar of {value}[ out of {max}][ shown if {visible}]",
};

pub const BADGE: Shape = Shape {
    id: "entity_type.token.badge",
    top: false,
    ident: "badge",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "text",
            Value::Text,
            Required,
            "What it says, e.g. `\"${self.HEIGHT}\"`",
        ),
        field("when", Value::Condition, Optional, "Only if this is true"),
        field("visible", Value::Condition, Optional, VISIBLE),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A short mark on the token's circle",
    say: "badge {text}[ when {when}][ shown if {visible}]",
};

pub const LIGHT: Shape = Shape {
    id: "entity_type.token.light",
    top: false,
    ident: "light",
    kind: None,
    labels: &[],
    fields: &[
        field("level", Value::Number, Required, "How bright"),
        field("radius", Value::Number, Required, "How far it reaches"),
        field(
            "stopped_by",
            Value::Text,
            Optional,
            "The sense whose walls stop it; `\"sight\"` by default",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "Light the token gives",
    say: "light at level {level} out to {radius}[, stopped by {stopped_by}]",
};

pub const SEES: Shape = Shape {
    id: "entity_type.token.sees",
    top: false,
    ident: "sees",
    kind: None,
    labels: &["sense"],
    fields: &[
        field(
            "range",
            Value::Number,
            Optional,
            "How far; `null` is no limit",
        ),
        field("when", Value::Condition, Optional, "Only if this is true"),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A sense the token has, with its range",
    say: "sees[ out to {range}][ when {when}]",
};

pub const APPEARS: Shape = Shape {
    id: "entity_type.token.appears",
    top: false,
    ident: "appears",
    kind: None,
    labels: &["sense"],
    fields: &[
        field(
            "when",
            Value::Condition,
            Optional,
            "`false` means that sense does not find it",
        ),
        field("color", Value::Text, Optional, COLOUR),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "How the token looks to a sense",
    say: "appears[ when {when}][ coloured {color}]",
};

pub const BARRIER: Shape = Shape {
    id: "entity_type.barrier",
    top: false,
    ident: "barrier",
    kind: None,
    labels: &[],
    fields: &[
        field(
            "stops",
            Value::Names,
            Optional,
            "What it stops, e.g. `self.OPEN ? [] : [\"move\", \"senses\"]`; all by default",
        ),
        field(
            "locked",
            Value::Condition,
            Optional,
            "Whether it is locked now, e.g. `self.LOCKED`: the page draws it with a lock mark; never, by default",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "map",
    help: "A wall which rules can change, such as a door",
    say: "barrier[ stopping {stops}][ locked {locked}]",
};

pub const ZONE: Shape = Shape {
    id: "zone",
    top: false,
    ident: "zone",
    kind: None,
    labels: &[],
    fields: &[
        field("label", Value::Text, Optional, "Its name, as shown"),
        field("color", Value::Text, Optional, COLOUR),
        field(
            "area",
            Value::Any,
            Required,
            "Where it is, e.g. `circle(self, 10)`, which follows the entity, or a region of its map, e.g. `region.pit`",
        ),
        field(
            "who",
            Value::Condition,
            Required,
            "A condition on `each`: who it reaches",
        ),
        field("visible", Value::Condition, Optional, VISIBLE),
        field(
            "status",
            Value::Status,
            Optional,
            "A status it gives those it reaches",
        ),
        field("terrain", Value::Any, Optional, "Terrain it makes"),
        field(
            "stops",
            Value::Names,
            Optional,
            "What it stops, e.g. `[\"senses\"]`",
        ),
    ],
    children: &[Child {
        ident: "trigger",
        shape: Some("zone.trigger"),
        many: true,
        help: "What it does to those it reaches",
    }],
    choices: &[],
    free: false,
    group: "map",
    help: "An area which moves with what makes it, and acts on who is in it",
    say: "zone over {area} reaching {who}[ called {label}][ coloured {color}][ shown if {visible}]\n[giving {status}][ making terrain {terrain}][ stopping {stops}]",
};

pub const ZONE_TRIGGER: Shape = Shape {
    id: "zone.trigger",
    top: false,
    ident: "trigger",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name for the GM"),
        field(
            "on",
            Value::Names,
            Required,
            "The moments it fires, e.g. `[\"enter\", \"turn_end\"]`",
        ),
        field(
            "when",
            Value::Condition,
            Optional,
            "Only if this is true then",
        ),
        Field {
            options: REPEATS,
            ..field(
                "repeat",
                Value::Text,
                Optional,
                "How often it fires; `each` by default",
            )
        },
        field("remind", Value::Text, Optional, "A note for the GM"),
        field(
            "stop",
            Value::Condition,
            Optional,
            "Ends a walk at this step",
        ),
        field(
            "message",
            Value::Text,
            Optional,
            "What a player reads when it stops them",
        ),
        // Read, and refused with a message: a zone's trigger takes them from its zone
        field(
            "where",
            Value::Any,
            Optional,
            "Not allowed: it is its zone's area",
        ),
        field(
            "who",
            Value::Condition,
            Optional,
            "Not allowed: it is its zone's",
        ),
    ],
    children: &[EFFECTS],
    choices: &[],
    free: false,
    group: "trigger",
    help: "What a zone does to those it reaches",
    say: "trigger on {on}[ only if {when}]\n[repeat {repeat}]\n[remind the GM: {remind}]\n[stop the walk: {stop}][ saying {message}]",
};

pub const SHAPES: &[&Shape] = &[
    &MAP,
    &LAYER,
    &MARK,
    &ENTRY,
    &WALL,
    &TERRAIN,
    &GROUND,
    &REGION,
    &SITE,
    &MAP_TRIGGER,
    &SPACE,
    &SPACE_LARGER,
    &SENSE,
    &TOKEN,
    &BAR,
    &BADGE,
    &LIGHT,
    &SEES,
    &APPEARS,
    &BARRIER,
    &ZONE,
    &ZONE_TRIGGER,
];
