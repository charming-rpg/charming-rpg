//! The shapes of panels, views and sheets, and of everything inside a
//! sheet (see Panels and views in docs/dsl/views.md and Sheets in docs/dsl/sheets.md).

use super::Need::{Optional, Required};
use super::{Child, Choice, Field, Shape, Value, field};

const LABEL: Field = field(
    "label",
    Value::Text,
    Optional,
    "Its heading; with none, an attribute it shows says its own",
);
const HELP: Field = field("help", Value::Text, Optional, "A line of help beside it");
const WHEN: Field = field(
    "when",
    Value::Condition,
    Optional,
    "Only while this is true",
);
const VISIBLE: Field = field(
    "visible",
    Value::Condition,
    Optional,
    "Who may see it, besides the GM, e.g. `viewer == subject`",
);
const FORMAT: Field = Field {
    options: &["plain", "signed", "dice", "distance", "count"],
    ..field(
        "format",
        Value::Text,
        Optional,
        "How a number is written: `\"signed\"` is `+3`",
    )
};
const MARK: Field = field(
    "mark",
    Value::Text,
    Optional,
    "The name of one of the theme's marks, or `null`",
);
const SOURCE: Field = field(
    "source",
    Value::Entity,
    Optional,
    "The entity it came from, which the theme colours by its type",
);
const OPENS: Field = field(
    "opens",
    Value::Text,
    Optional,
    "The name of a page of this sheet, which pressing the value shows",
);
const INPUTS: Field = field(
    "inputs",
    Value::Any,
    Optional,
    "What fills in its parameters, e.g. `{ item = subject.pack }`",
);
const BUTTON_LABEL: Field = field("label", Value::Text, Optional, "What the button says");

const fn part(ident: &'static str, shape: &'static str, help: &'static str) -> Child {
    Child {
        ident,
        shape: Some(shape),
        many: true,
        help,
    }
}

/// What a group, a card, a repeat or a form holds, in any order, after any
/// children of its own.
macro_rules! parts {
    ($($own:expr),*) => {
        &[
            $($own,)*
            part("card", "card", "Its parts in a box of their own"),
            part("repeat", "repeat", "Its parts once for each of a list"),
            part("stat", "stat", "One value, large"),
            part("row", "row", "A label and a value, on one line"),
            part("track", "track", "A value of a most"),
            part("chips", "chips", "A set or a list, an entry each"),
            part("text", "text", "Text, which its player may write"),
            part("list", "list", "Entities in a table"),
            part("abilities", "abilities", "An entity's abilities"),
            part("figure", "figure", "Slots on a picture of the theme"),
            part("actions", "actions", "Buttons for actions, commands and asks"),
            part("journal", "journal", "The Event Log about an entity"),
            part("seats", "seats", "Who plays which character"),
            part("preview", "preview", "What a command would do, not done"),
            part("sheet", "embed", "Another sheet, inside this one"),
        ]
    };
}

pub const PANEL: Shape = Shape {
    id: "panel",
    top: true,
    ident: "panel",
    kind: None,
    labels: &["name"],
    fields: &[
        Field {
            options: &[
                "attributes",
                "summary",
                "entity_list",
                "actions",
                "log",
                "map",
            ],
            ..field("kind", Value::Text, Required, "What it shows")
        },
        field("title", Value::Text, Optional, "A heading"),
        field("text", Value::Text, Optional, "Some text"),
        field(
            "actor",
            Value::Entity,
            Optional,
            "Whose actions an `actions` panel shows",
        ),
        field(
            "limit",
            Value::Number,
            Optional,
            "How many entries a `log` shows",
        ),
        field(
            "map",
            Value::Entity,
            Optional,
            "The map a `map` panel shows, or `null` for none",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "Who may see it, besides the GM",
        ),
        field(
            "above_map",
            Value::Condition,
            Optional,
            "Whether a `summary` is shown over the map",
        ),
    ],
    children: &[Child {
        ident: "list",
        shape: Some("panel.list"),
        many: true,
        help: "A labelled list of entities, from `items` or a `select`",
    }],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A part of a view, of one kind the page knows how to show",
    say: "panel showing {kind}[ titled {title}]\n[text {text}]\n[of actor {actor}][ the latest {limit}][ of map {map}]\n[shown over the map: {above_map}]\n[seen by {visible}]",
};

pub const VIEW: Shape = Shape {
    id: "view",
    top: true,
    ident: "view",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "Its name where views are offered, e.g. `\"Character sheet\"`; its name spoken if none",
        ),
        field(
            "subject",
            Value::Entity,
            Optional,
            "The entity it shows, e.g. `player`",
        ),
        field(
            "subject_type",
            Value::EntityType,
            Optional,
            "Instead: the page chooses the subject, of this type",
        ),
        field(
            "panels",
            Value::Names,
            Optional,
            "The panels it shows, e.g. `[panel.summary]`",
        ),
        field(
            "sheet",
            Value::Any,
            Optional,
            "Instead of panels: the sheet it shows",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "Who may see it, besides the GM",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["panels", "sheet"],
        at_most_one: true,
    }],
    free: false,
    group: "sheet",
    help: "The panels, or the sheet, shown of one entity",
    say: "view of {subject}[ of type {subject_type}]\n[showing {panels}][ showing sheet {sheet}]\n[seen by {visible}]",
};

pub const SHEET: Shape = Shape {
    id: "sheet",
    top: true,
    ident: "sheet",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "subject_type",
            Value::EntityType,
            Required,
            "The type of entity it shows",
        ),
        field(
            "theme",
            Value::Text,
            Optional,
            "A shared theme, or the game system's own",
        ),
        field(
            "summary",
            Value::Text,
            Optional,
            "One line about the subject, for lists of them",
        ),
    ],
    children: &[
        Child {
            ident: "page",
            shape: Some("sheet.page"),
            many: true,
            help: "A tab, in order",
        },
        Child {
            ident: "line",
            shape: Some("sheet.line"),
            many: false,
            help: "One row, where many are shown",
        },
        Child {
            ident: "card",
            shape: Some("sheet.card"),
            many: false,
            help: "A small box, where many are shown",
        },
        Child {
            ident: "badge",
            shape: Some("sheet.badge"),
            many: false,
            help: "A bar and a few marks, on a token",
        },
    ],
    choices: &[Choice {
        of: &["page"],
        at_most_one: false,
    }],
    free: false,
    group: "sheet",
    help: "A game system's declared form of an entity, in pages",
    say: "sheet of {subject_type}[ in theme {theme}]\n[summary {summary}]",
};

pub const PAGE: Shape = Shape {
    id: "sheet.page",
    top: false,
    ident: "page",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Required, "The name on its tab"),
        field(
            "when",
            Value::Condition,
            Optional,
            "The page comes and goes with this",
        ),
        field(
            "visible",
            Value::Condition,
            Optional,
            "Who may open it, besides the GM",
        ),
    ],
    children: &[
        Child {
            ident: "column",
            shape: Some("sheet.page.column"),
            many: true,
            help: "A column of groups; or write groups straight in the page, for one",
        },
        Child {
            ident: "group",
            shape: Some("sheet.group"),
            many: true,
            help: "A group, in the page's one column",
        },
    ],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A tab of a sheet",
    say: "page {label}[ when {when}]\n[seen by {visible}]",
};

pub const COLUMN: Shape = Shape {
    id: "sheet.page.column",
    top: false,
    ident: "column",
    kind: None,
    labels: &[],
    fields: &[Field {
        options: &["narrow", "medium", "wide"],
        ..field(
            "width",
            Value::Text,
            Optional,
            "How wide it is; a phone stacks columns in order",
        )
    }],
    children: &[Child {
        ident: "group",
        shape: Some("sheet.group"),
        many: true,
        help: "A group, in order",
    }],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A column of a page",
    say: "column[ {width}]",
};

pub const GROUP: Shape = Shape {
    id: "sheet.group",
    top: false,
    ident: "group",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        Field {
            options: &["rows", "cards", "badges", "grid", "prose"],
            ..field(
                "layout",
                Value::Text,
                Optional,
                "How its parts sit: `\"cards\"` side by side",
            )
        },
        Field {
            options: &["line", "card", "badge"],
            ..field(
                "form",
                Value::Text,
                Optional,
                "One of the sheet's own forms, whose parts it shows before any of its own",
            )
        },
        WHEN,
        VISIBLE,
        field(
            "scroll",
            Value::Condition,
            Optional,
            "Whether it keeps its size and scrolls",
        ),
        field(
            "compact",
            Value::Condition,
            Optional,
            "Whether a player can switch it to one line an entry",
        ),
    ],
    children: parts!(),
    choices: &[],
    free: false,
    group: "sheet",
    help: "A labelled group of parts on a page",
    say: "group[ {label}][ as {layout}][ showing the sheet's {form}]\n[when {when}]\n[help {help}]\n[seen by {visible}]\n[scrolls: {scroll}][ compact: {compact}]",
};

/// A form: only parts, in a block of no name.
macro_rules! form {
    ($id:expr, $ident:expr, $help:expr) => {
        Shape {
            id: $id,
            top: false,
            ident: $ident,
            kind: None,
            labels: &[],
            fields: &[],
            children: parts!(),
            choices: &[],
            free: false,
            group: "sheet",
            help: $help,
            say: $ident,
        }
    };
}

pub const LINE: Shape = form!(
    "sheet.line",
    "line",
    "One row, where many are shown, left to right"
);
pub const CARD_FORM: Shape = form!(
    "sheet.card",
    "card",
    "A small box, where many are shown, top to bottom"
);
pub const BADGE: Shape = form!(
    "sheet.badge",
    "badge",
    "A bar and a few marks, over or under a token"
);

pub const CARD: Shape = Shape {
    id: "card",
    top: false,
    ident: "card",
    kind: None,
    labels: &["name"],
    fields: &[LABEL, HELP, WHEN, VISIBLE],
    children: parts!(),
    choices: &[],
    free: false,
    group: "sheet",
    help: "Its parts in a box of their own",
    say: "card[ {label}][ when {when}]",
};

pub const REPEAT: Shape = Shape {
    id: "repeat",
    top: false,
    ident: "repeat",
    kind: None,
    labels: &[],
    fields: &[field(
        "for_each",
        Value::Entities,
        Optional,
        "What it goes over, a list or a table; each entry is `each`",
    )],
    children: parts!(Child {
        ident: "select",
        shape: Some("select"),
        many: false,
        help: "Instead: what a selector finds",
    }),
    choices: &[Choice {
        of: &["for_each", "select"],
        at_most_one: true,
    }],
    free: false,
    group: "sheet",
    help: "Its parts once for each of a list, a table or what a selector finds",
    say: "repeat for each {for_each}",
};

pub const STAT: Shape = Shape {
    id: "stat",
    top: false,
    ident: "stat",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field("value", Value::Any, Required, "The value, large"),
        field("small", Value::Any, Optional, "A smaller one beside it"),
        FORMAT,
        field("shape", Value::Text, Optional, "A shape of the theme"),
        SOURCE,
        OPENS,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "One value, large, with an optional smaller one",
    say: "stat[ {label}] {value}[ small {small}][ as {format}]\n[when {when}]\n[shape {shape}]\n[help {help}]\n[seen by {visible}]\n[from {source}]\n[opens {opens}]",
};

pub const ROW: Shape = Shape {
    id: "row",
    top: false,
    ident: "row",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field("value", Value::Any, Required, "The value"),
        FORMAT,
        MARK,
        SOURCE,
        OPENS,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A label and a value, on one line",
    say: "row[ {label}] {value}[ as {format}]\n[marked {mark}]\n[when {when}]\n[help {help}]\n[seen by {visible}]\n[from {source}]\n[opens {opens}]",
};

pub const TRACK: Shape = Shape {
    id: "track",
    top: false,
    ident: "track",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "value",
            Value::Any,
            Required,
            "The value, e.g. `subject.LIF`",
        ),
        field(
            "max",
            Value::Number,
            Optional,
            "The most; optional where the value is an attribute with a maximum",
        ),
        Field {
            options: &["bar", "pips", "boxes", "dial"],
            ..field("style", Value::Text, Optional, "How it is drawn")
        },
        field(
            "back",
            Value::Text,
            Optional,
            "When it refills, as text, e.g. `\"a long rest\"`",
        ),
        field(
            "bands",
            Value::Condition,
            Optional,
            "`true`: the GM's forms draw it as a traffic light, by how much is left, e.g. a creature's HP",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A value of a most",
    say: "track[ {label}] {value}[ of {max}][ as {style}]\n[refills {back}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const CHIPS: Shape = Shape {
    id: "chips",
    top: false,
    ident: "chips",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field("items", Value::List, Required, "The entries, a chip each"),
        field(
            "source",
            Value::Entity,
            Optional,
            "The entity each came from, of `each`",
        ),
        field(
            "mark",
            Value::Text,
            Optional,
            "The name of one of the theme's marks, of `each`",
        ),
        field(
            "empty",
            Value::Text,
            Optional,
            "What it says with no entries",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A set or a list, an entry each",
    say: "chips[ {label}] {items}\n[none: {empty}]\n[from {source}][ marked {mark}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const TEXT: Shape = Shape {
    id: "text",
    top: false,
    ident: "text",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "value",
            Value::Any,
            Required,
            "The text, which its player can write if it is one attribute they write",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "Text, which its player can write if it is one attribute they write",
    say: "text[ {label}] {value}\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const LIST: Shape = Shape {
    id: "list",
    top: false,
    ident: "list",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "items",
            Value::Entities,
            Required,
            "The entities, a row each",
        ),
        field(
            "group_by",
            Value::Any,
            Optional,
            "Headings, in the order first met",
        ),
        MARK,
        SOURCE,
        field(
            "action",
            Value::Any,
            Optional,
            "An action each entry has a button for, taking the entry first",
        ),
        field(
            "detail",
            Value::Any,
            Optional,
            "A sheet of one entry, shown beside the list when one is chosen",
        ),
    ],
    children: &[
        Child {
            ident: "column",
            shape: Some("list.column"),
            many: true,
            help: "A column of the table",
        },
        Child {
            ident: "filter",
            shape: Some("list.filter"),
            many: true,
            help: "A switch which narrows the list",
        },
    ],
    choices: &[],
    free: false,
    group: "sheet",
    help: "Entities in a table",
    say: "list[ {label}] of {items}\n[grouped by {group_by}]\n[button {action}][ detail {detail}]\n[marked {mark}][ from {source}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const LIST_COLUMN: Shape = Shape {
    id: "list.column",
    top: false,
    ident: "column",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "Its heading; its name if none",
        ),
        field("value", Value::Any, Required, "What it shows of `each`"),
        FORMAT,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A column of a list",
    say: "column[ {label}] {value}[ as {format}]",
};

pub const LIST_FILTER: Shape = Shape {
    id: "list.filter",
    top: false,
    ident: "filter",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Text, Optional, "Its name on the switch"),
        field(
            "when",
            Value::Condition,
            Required,
            "Which entries it keeps, of `each`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A switch of a list which keeps some entries",
    say: "filter[ {label}] keeps {when}",
};

pub const ABILITIES: Shape = Shape {
    id: "abilities",
    top: false,
    ident: "abilities",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "of",
            Value::Entity,
            Optional,
            "Whose abilities; the subject if it does not say",
        ),
        field(
            "kind",
            Value::EntityType,
            Optional,
            "Only abilities of this kind",
        ),
        field(
            "empty",
            Value::Text,
            Optional,
            "What it says with none, e.g. how to get some",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "An entity's abilities, with ready and uses",
    say: "abilities[ {label}][ of {of}][ of kind {kind}]\n[none: {empty}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const FIGURE: Shape = Shape {
    id: "figure",
    top: false,
    ident: "figure",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "image",
            Value::Text,
            Required,
            "An SVG file of the sheet's theme",
        ),
    ],
    children: &[Child {
        ident: "slot",
        shape: Some("figure.slot"),
        many: true,
        help: "A place on the picture",
    }],
    choices: &[],
    free: false,
    group: "sheet",
    help: "Slots on a picture of the theme",
    say: "figure[ {label}] {image}\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const SLOT: Shape = Shape {
    id: "figure.slot",
    top: false,
    ident: "slot",
    kind: None,
    labels: &["name"],
    fields: &[
        field("label", Value::Any, Optional, "Its name in the callout"),
        field(
            "holds",
            Value::Any,
            Optional,
            "What it shows; `subject.<slot>` if it does not say",
        ),
        field(
            "anchor",
            Value::Text,
            Required,
            "The id of an element of the picture",
        ),
        Field {
            options: &["left", "right"],
            ..field(
                "side",
                Value::Text,
                Optional,
                "Which side its callout is on",
            )
        },
        field(
            "worn",
            Value::Text,
            Optional,
            "A picture drawn over the figure while it holds something",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A place on a figure",
    say: "slot[ {label}] at {anchor}[ holding {holds}][ on the {side}][ worn as {worn}]",
};

pub const ACTIONS: Shape = Shape {
    id: "actions",
    top: false,
    ident: "actions",
    kind: None,
    labels: &["name"],
    fields: &[LABEL, HELP, WHEN, VISIBLE],
    children: &[
        Child {
            ident: "action",
            shape: Some("actions.action"),
            many: true,
            help: "A button for one of the subject's actions",
        },
        Child {
            ident: "command",
            shape: Some("actions.command"),
            many: true,
            help: "A button for one of the GM's commands on the subject",
        },
        Child {
            ident: "ask",
            shape: Some("actions.ask"),
            many: true,
            help: "A button for one of the GM's asks of the subject",
        },
    ],
    choices: &[],
    free: false,
    group: "sheet",
    help: "Buttons for actions, and the GM's commands and asks",
    say: "buttons[ {label}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const BUTTON_ACTION: Shape = Shape {
    id: "actions.action",
    top: false,
    ident: "action",
    kind: None,
    labels: &["name"],
    fields: &[
        BUTTON_LABEL,
        field("action", Value::Any, Required, "The action it takes"),
        INPUTS,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A button for one of the subject's actions",
    say: "button {action}[ called {label}]\n[with {inputs}]",
};

pub const BUTTON_COMMAND: Shape = Shape {
    id: "actions.command",
    top: false,
    ident: "command",
    kind: None,
    labels: &["name"],
    fields: &[
        BUTTON_LABEL,
        field(
            "command",
            Value::Any,
            Optional,
            "The command; the one its name says if it does not say",
        ),
        INPUTS,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A button for one of the GM's commands on the subject",
    say: "command button[ {command}][ called {label}]\n[with {inputs}]",
};

pub const BUTTON_ASK: Shape = Shape {
    id: "actions.ask",
    top: false,
    ident: "ask",
    kind: None,
    labels: &["name"],
    fields: &[
        BUTTON_LABEL,
        field(
            "ask",
            Value::Any,
            Optional,
            "The ask; the one its name says if it does not say",
        ),
        INPUTS,
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "A button for one of the GM's asks of the subject",
    say: "ask button[ {ask}][ called {label}]\n[with {inputs}]",
};

pub const JOURNAL: Shape = Shape {
    id: "journal",
    top: false,
    ident: "journal",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "about",
            Value::Entity,
            Required,
            "Whom the entries are about",
        ),
        field(
            "limit",
            Value::Number,
            Optional,
            "How many entries, a whole number of 1 or more",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "The Event Log about an entity, as the viewer may read it",
    say: "journal of {about}[, the latest {limit}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const SEATS: Shape = Shape {
    id: "seats",
    top: false,
    ident: "seats",
    kind: None,
    labels: &["name"],
    fields: &[LABEL, HELP, WHEN, VISIBLE],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "Who plays which character, and the GM",
    say: "seats[ {label}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const PREVIEW: Shape = Shape {
    id: "preview",
    top: false,
    ident: "preview",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field(
            "command",
            Value::Any,
            Required,
            "The command it runs, on a copy of the world kept nowhere",
        ),
        field(
            "rows",
            Value::List,
            Required,
            "The values to show before and after, e.g. `[subject.LIFE_MAX]`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "What a command would do, not done",
    say: "preview of {command} showing {rows}\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

pub const EMBED: Shape = Shape {
    id: "embed",
    top: false,
    ident: "sheet",
    kind: None,
    labels: &["name"],
    fields: &[
        LABEL,
        HELP,
        WHEN,
        VISIBLE,
        field("sheet", Value::Any, Required, "The sheet it shows"),
        field(
            "of",
            Value::Entity,
            Optional,
            "Whose; the subject if it does not say",
        ),
        field("page", Value::Text, Optional, "Only this page of it"),
        Field {
            options: &["line", "card"],
            ..field(
                "form",
                Value::Text,
                Optional,
                "Instead: only this form of it",
            )
        },
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "sheet",
    help: "Another sheet, one page of it, or one form of it, for an entity",
    say: "show sheet {sheet}[ of {of}][ page {page}][ as {form}]\n[when {when}]\n[help {help}]\n[seen by {visible}]",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &PANEL,
    &VIEW,
    &SHEET,
    &PAGE,
    &COLUMN,
    &GROUP,
    &LINE,
    &CARD_FORM,
    &BADGE,
    &CARD,
    &REPEAT,
    &STAT,
    &ROW,
    &TRACK,
    &CHIPS,
    &TEXT,
    &LIST,
    &LIST_COLUMN,
    &LIST_FILTER,
    &ABILITIES,
    &FIGURE,
    &SLOT,
    &ACTIONS,
    &BUTTON_ACTION,
    &BUTTON_COMMAND,
    &BUTTON_ASK,
    &JOURNAL,
    &SEATS,
    &PREVIEW,
    &EMBED,
];
