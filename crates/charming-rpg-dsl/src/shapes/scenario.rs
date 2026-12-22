//! The shapes of a scenario's own blocks: prepared encounters (see The
//! `encounter` block in MVP44.md).

use super::Need::{Optional, Required};
use super::{Child, Choice, EFFECTS, Field, Shape, Value, field};

pub const ENCOUNTER: Shape = Shape {
    id: "encounter",
    top: true,
    ident: "encounter",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "Its name, as the GM's screen shows it",
        ),
        field(
            "place",
            Value::Entity,
            Required,
            "Where it happens, e.g. `entity.arena`",
        ),
        field("notes", Value::Prose, Optional, "For the GM alone"),
        field(
            "read_aloud",
            Value::Prose,
            Optional,
            "What the GM reads out as it starts",
        ),
        field(
            "treasure",
            Value::Prose,
            Optional,
            "What is to be found, in words",
        ),
        field(
            "rewards",
            Value::Text,
            Optional,
            "What its effects give, in words, e.g. `\"110 gp, a jade fish\"`; the GM's button says it",
        ),
    ],
    children: &[
        Child {
            ident: "creature",
            shape: Some("encounter.creature"),
            many: true,
            help: "Who takes part, each made from a definition or moved there; none starts nothing",
        },
        EFFECTS,
    ],
    choices: &[],
    free: false,
    group: "encounter",
    help: "A prepared fight, which the GM starts in one step",
    say: "encounter at {place}[ called {label}]\n[read out {read_aloud}]\n[notes {notes}]\n[treasure {treasure}]\n[rewards {rewards}]",
};

pub const CREATURE: Shape = Shape {
    id: "encounter.creature",
    top: false,
    ident: "creature",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Optional,
            "What it is called in play, in place of its definition's name; those alike are numbered",
        ),
        field(
            "definition",
            Value::Definition,
            Optional,
            "What it is made from, e.g. `definition.goblin`",
        ),
        field(
            "entity",
            Value::Entity,
            Optional,
            "Instead: one of the scenario's, moved there",
        ),
        field(
            "at",
            Value::Point,
            Optional,
            "Where on the map, e.g. `[3, 4]`",
        ),
        field(
            "count",
            Value::Dice,
            Optional,
            "How many, a number or dice rolled as it starts, e.g. `\"1d4\"`",
        ),
        field(
            "facing",
            Value::Number,
            Optional,
            "Which way it faces, in degrees",
        ),
        field(
            "group",
            Value::Condition,
            Optional,
            "Whether those alike take one turn together",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["definition", "entity"],
        at_most_one: true,
    }],
    free: false,
    group: "creature",
    help: "One who takes part",
    say: "creature[ called {label}][ made from {definition}][ {entity} moved there][, {count} of them][ at {at}][ facing {facing}][ in a group: {group}]",
};

pub const SCENARIO: Shape = Shape {
    id: "scenario",
    top: true,
    ident: "scenario",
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
            "What is going on, in a sentence or two, shown with its name where a GM chooses a scenario",
        ),
        field(
            "system",
            Value::Any,
            Required,
            "The game system it is played on, by its id",
        ),
        field(
            "min_system_version",
            Value::Text,
            Optional,
            "The least version of the game system it needs, e.g. `\"^0.1.0\"`",
        ),
        field(
            "content_notes",
            Value::List,
            Optional,
            "What it holds which a player may want to know first, e.g. `[\"horror\", \"spiders\"]`",
        ),
        field(
            "min_age",
            Value::Number,
            Optional,
            "The least age it suits, from 1 to 99, e.g. `16`",
        ),
        field(
            "starting_level",
            Value::Number,
            Optional,
            "The level its characters start at, 1 or more: one made for it has gained the levels to reach it, e.g. `3`",
        ),
        field(
            "player",
            Value::Entity,
            Optional,
            "The character played, e.g. `entity.uugh`",
        ),
        field(
            "players",
            Value::Entities,
            Optional,
            "Instead: the characters played, the first character first",
        ),
        Field {
            options: &["auto", "manual"],
            ..field(
                "gm",
                Value::Text,
                Optional,
                "Who answers requests for time at first: `\"auto\"` approves them",
            )
        },
        field(
            "free_move",
            Value::Condition,
            Optional,
            "Whether players can drag their own tokens with no action",
        ),
        field(
            "follows",
            Value::Any,
            Optional,
            "The scenario it is written to follow, and the endings of it it expects, e.g. `{ scenario = \"duel_night\", endings = [\"red_wins\", \"a_draw\"] }`",
        ),
        field(
            "extends",
            Value::Text,
            Optional,
            "A scenario in a folder beside this one, which this is built from",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["player", "players"],
        at_most_one: true,
    }],
    free: false,
    group: "system",
    help: "A story on a game system, and who plays it",
    say: "scenario[ called {name}] on {system}\n[with a seat for {player}][ with seats for {players}]\n[about {description}]\n[content notes: {content_notes}]\n[for {min_age} and older]\n[characters start at level {starting_level}]\n[version {version}]\n[GM is {gm}]\n[following {follows}]",
};

pub const ENTITY: Shape = Shape {
    id: "entity",
    top: true,
    ident: "entity",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "type",
            Value::EntityType,
            Optional,
            "What sort of thing it is, e.g. `being`",
        ),
        field(
            "definition",
            Value::Definition,
            Optional,
            "Instead: what it is made from, e.g. `definition.goblin`",
        ),
        field("name", Value::Text, Optional, "Its display name"),
        field("description", Value::Prose, Optional, "What it is like"),
        field(
            "location",
            Value::Entity,
            Optional,
            "Where it is, e.g. `entity.meadow`; not needed for places",
        ),
        field(
            "holder",
            Value::Text,
            Optional,
            "The slot or container of its location it starts in",
        ),
        field(
            "at",
            Value::Point,
            Optional,
            "Where it stands, on a map with positions, e.g. `point(2, 7)`",
        ),
        field(
            "facing",
            Value::Number,
            Optional,
            "Whole degrees clockwise from north, with `at`",
        ),
        field(
            "abilities",
            Value::Names,
            Optional,
            "Abilities it starts with, e.g. `[definition.bonk]`",
        ),
        field(
            "abilities_learnt",
            Value::Names,
            Optional,
            "Abilities it knows and has not made ready, as `learn` leaves one, e.g. `[definition.fire_bolt]`",
        ),
    ],
    children: &[Child {
        ident: "choices",
        shape: Some("entity.choices"),
        many: false,
        help: "The choices the game's character maker made it by, which work out the rest",
    }],
    choices: &[Choice {
        of: &["type", "definition", "choices"],
        at_most_one: true,
    }],
    free: true,
    group: "type",
    help: "One thing in the world at the start, with its attributes' values",
    say: "entity[ of type {type}][ made from {definition}][ called {name}]\n[in {location}][ at {at}][ facing {facing}]",
};

pub const ENDING: Shape = Shape {
    id: "ending",
    top: true,
    ident: "ending",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Required,
            "What the GM and the players call it, e.g. `\"The eggs returned\"`",
        ),
        field(
            "read_aloud",
            Value::Prose,
            Optional,
            "For the GM to read out as it ends",
        ),
        field("notes", Value::Prose, Optional, "For the GM alone"),
        field(
            "rewards",
            Value::Text,
            Optional,
            "What it gives, in words, e.g. `\"300 XP each\"`",
        ),
        field(
            "likely",
            Value::Condition,
            Optional,
            "Marks it for the GM when this is true, and decides nothing",
        ),
    ],
    children: &[EFFECTS],
    choices: &[],
    free: false,
    group: "flow",
    help: "A way the scenario can end, and its rewards",
    say: "ending {label}\n[read out {read_aloud}]\n[rewards {rewards}]\n[notes {notes}]\n[likely when {likely}]",
};

pub const CHOICES: Shape = Shape {
    id: "entity.choices",
    top: false,
    ident: "choices",
    kind: None,
    labels: &[],
    fields: &[field(
        "version",
        Value::Text,
        Required,
        "The game system's version they were made by, e.g. `\"0.1.0\"`",
    )],
    children: &[
        Child {
            ident: "step",
            shape: Some("entity.choices.step"),
            many: true,
            help: "What one step of making it was given, by the step's id",
        },
        Child {
            ident: "level",
            shape: Some("entity.choices.level"),
            many: true,
            help: "A level gained, in order, by the game's advancement",
        },
    ],
    choices: &[],
    free: false,
    group: "type",
    help: "The choices a character is made by, as the game's character maker makes them",
    say: "made by the character maker, under version {version}",
};

pub const CHOICES_STEP: Shape = Shape {
    id: "entity.choices.step",
    top: false,
    ident: "step",
    kind: None,
    labels: &["id"],
    fields: &[
        field(
            "text",
            Value::Text,
            Optional,
            "For a `text` step: what was written",
        ),
        field(
            "values",
            Value::Any,
            Optional,
            "For an `assign` step: a number to each option, e.g. `{ STR = 16 }`",
        ),
        field(
            "chosen",
            Value::List,
            Optional,
            "For a `choose` step: the options chosen, e.g. `[fighter]`",
        ),
        field(
            "rolled",
            Value::List,
            Optional,
            "For a `roll` step: each total, in the order thrown, e.g. `[16, 15]`",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["text", "values", "chosen", "rolled"],
        at_most_one: true,
    }],
    free: false,
    group: "type",
    help: "What one step was given",
    say: "[wrote {text}][gave {values}][chose {chosen}][rolled {rolled}]",
};

pub const CHOICES_LEVEL: Shape = Shape {
    id: "entity.choices.level",
    top: false,
    ident: "level",
    kind: None,
    labels: &[],
    fields: &[],
    children: &[Child {
        ident: "step",
        shape: Some("entity.choices.step"),
        many: true,
        help: "What one step of the level was given",
    }],
    choices: &[],
    free: false,
    group: "type",
    help: "A level gained",
    say: "a level gained",
};

pub const CHARACTER_RULE: Shape = Shape {
    id: "character_rule",
    top: true,
    ident: "character_rule",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "step",
            Value::Text,
            Required,
            "The step of the game's character maker it is about, by its id, a `choose` step, e.g. `\"species\"`",
        ),
        field(
            "require",
            Value::Condition,
            Optional,
            "What an option must meet to be chosen, as `this.option` and the character being made: the rest are refused, with the reason",
        ),
        field(
            "prefer",
            Value::Condition,
            Optional,
            "What the scenario suits: options which meet it are offered first, marked, and any may still be chosen",
        ),
        field(
            "reason",
            Value::Text,
            Required,
            "What the scenario says of it, as the player reads it, e.g. `\"This scenario suits humans and those close to them.\"`",
        ),
    ],
    children: &[],
    choices: &[Choice {
        of: &["require", "prefer"],
        at_most_one: true,
    }],
    free: false,
    group: "type",
    help: "What a scenario requires or prefers of the options of one step of making a character",
    say: "for {step}[, require {require}][, prefer {prefer}]: {reason}",
};

pub const SESSION_QUESTION: Shape = Shape {
    id: "session_question",
    top: true,
    ident: "session_question",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "question",
            Value::Text,
            Required,
            "What the GM is asked as a session starts, e.g. `\"Did the party rest since last time?\"`",
        ),
        field(
            "from_session",
            Value::Number,
            Optional,
            "The first session it is asked at, 1 or more; without it, every session. 2 leaves out the first, as \"since last time\" means nothing then",
        ),
    ],
    children: &[Child {
        ident: "answer",
        shape: Some("session_question.answer"),
        many: true,
        help: "One answer the GM may give, with the command it runs for the party; not answering runs nothing",
    }],
    choices: &[],
    free: false,
    group: "flow",
    help: "A question the GM is asked as a session starts, and the command each answer runs",
    say: "session question {question}[, from session {from_session}]",
};

pub const SESSION_ANSWER: Shape = Shape {
    id: "session_question.answer",
    top: false,
    ident: "answer",
    kind: None,
    labels: &["name"],
    fields: &[
        field(
            "label",
            Value::Text,
            Required,
            "What the GM reads, e.g. `\"Long Rest\"`",
        ),
        field(
            "command",
            Value::Any,
            Required,
            "The command run for each character ticked, one offered for the whole party (`party = true`) which asks the GM for no values, e.g. `long_rest`",
        ),
    ],
    children: &[],
    choices: &[],
    free: false,
    group: "flow",
    help: "One answer to a session question, and the command it runs for the party",
    say: "answer {label}: run {command}",
};

/// This area's shapes, in the order the editor offers them.
pub const SHAPES: &[&Shape] = &[
    &ENCOUNTER,
    &CREATURE,
    &SCENARIO,
    &ENTITY,
    &CHOICES,
    &CHOICES_STEP,
    &CHOICES_LEVEL,
    &ENDING,
    &CHARACTER_RULE,
    &SESSION_QUESTION,
    &SESSION_ANSWER,
];
