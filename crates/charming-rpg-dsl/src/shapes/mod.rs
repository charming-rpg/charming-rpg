//! The shapes of the language's blocks, declared once: what each block
//! kind may hold, what each of its attributes is, and which are needed (see
//! the block editor study, docs/STUDY_BLOCK_EDITOR.md).
//!
//! The loader reads a block with a shape through `Reader::shaped`, which
//! takes what the block may hold from the shape, so a key the loader reads
//! and the shape does not declare is a mistake in the loader, caught in
//! tests. In a debug build the loader also records what each shaped block
//! asks for (`asked`), and `tests/shapes.rs` loads all the content and
//! checks every shape is met, and offers exactly what the loader takes
//! where it is. The workshop's blocks are drawn from the same shapes, so
//! the editor offers what the loader takes, and nothing is written twice.
//!
//! The shapes are in a file for each part of the language, as the loader
//! is. A block with no shape is shown by the editor as its text.

use serde::Serialize;

use Need::Optional;

mod behaviour;
mod effects;
mod layers;
mod maps;
#[cfg(not(target_arch = "wasm32"))]
mod recipes;
mod rolls;
mod scenario;
mod sheets;
mod statuses;
mod system;
mod themes;
mod tilesets;

pub use behaviour::{
    ABILITY, ABILITY_READY, ACTION, ACTION_MODIFIER, ASK, COMMAND, FUNCTION, INPUT_AREA,
    INPUT_PATH, INPUT_POINT, INPUT_SHAPE, LET, PROCEDURE, REACTION, READY, RECOVERY, RULE,
    TOGETHER, WATCHER,
};
pub use effects::{
    CHANGE, EMIT, END_SCENARIO, END_STATUS, MOVE, PARAM, REMOVE, RESET, SET, STATUS,
};
pub use layers::{
    LAYER as CONTENT_LAYER, PATCH, PATCH_ADD, PATCH_ADD_BLOCK, PATCH_REPLACE, PATCH_REPLACE_BLOCK,
    PATCH_SET, PATCH_TAKE,
};
pub use maps::GROUND as MAP_GROUND;
pub use maps::{
    APPEARS, BADGE, BAR, BARRIER, ENTRY, LAYER, LIGHT, MAP, MAP_TRIGGER, MARK, REGION, SEES, SENSE,
    SITE, SPACE, SPACE_LARGER, TERRAIN, TOKEN, WALL, ZONE, ZONE_TRIGGER,
};
#[cfg(not(target_arch = "wasm32"))]
pub use recipes::{ASK as RECIPE_ASK, MAKE as RECIPE_MAKE, RECIPE};
pub use rolls::{
    CLOCK, DIE, EXTRA, GRADE, GROUP, OUTCOME, PANEL_LIST, REQUIRE, ROLL, ROLL_FLAG, ROLL_MODIFIER,
    ROLL_TAG, SELECT, STATUS_ROLL_MODIFIER, SYMBOL, TERM,
};
pub use scenario::{
    CHARACTER_RULE, CHOICES, CHOICES_LEVEL, CHOICES_STEP, CREATURE, ENCOUNTER, ENDING, ENTITY,
    SCENARIO, SESSION_ANSWER, SESSION_QUESTION,
};
// A sheet's and a theme's own, named apart from the blocks of the same
// type elsewhere, e.g. a token's badge and a sheet's
pub use sheets::{
    BADGE as SHEET_BADGE, BUTTON_ACTION, BUTTON_ASK, BUTTON_COMMAND, CARD_FORM,
    COLUMN as PAGE_COLUMN, GROUP as SHEET_GROUP, LINE, LIST_COLUMN, LIST_FILTER, PAGE, PANEL,
    REPEAT, SHEET, SLOT as FIGURE_SLOT, VIEW,
};
pub use statuses::{
    BONUS, ENDS_ON, FINAL, ON_END, ON_START, STACKING, STATUS_DEF, STORES, SUSTAIN, VALUES,
};
pub use system::{
    ATTRIBUTE, BUDGET, CHOICE_PROCESS, COLUMN, CONTAINER, DEFINITION, DERIVED, ENTITY_TYPE, EVENT,
    FINISH, GRANT, GRANT_APART, HOLDS, ON_EDIT, OPTION, PARTY, PROGRESSION, RECHARGE, REFILL, SLOT,
    STEP, SYSTEM, TABLE, TIME, TIME_LARGER, TURNS, WORKSHOP, WORKSHOP_GROUP, WORKSHOP_KIND,
    WORKSHOP_WITHIN, WORTH,
};
pub use themes::{MARK as THEME_MARK, SHAPE as THEME_SHAPE, SOURCE as THEME_SOURCE, THEME};
pub use tilesets::{GROUND as TILESET_GROUND, TILESET, WALL as TILESET_WALL};

/// What an attribute's expression gives, for the socket it is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// An event, by its name, e.g. `engine.turn_started` or `event.bonked`
    Event,
    /// True or false, e.g. `self.LIF <= 0`
    Condition,
    Number,
    /// One entity, e.g. `trigger.target`
    Entity,
    /// A list of entities
    Entities,
    /// An attribute of an entity, in full, e.g. `self.LIF`
    Attribute,
    /// A status, by its name, e.g. `poisoned`
    Status,
    /// Text, in quotes, which may work values out, e.g. `"${self.name} falls"`
    Text,
    /// Text as `Text` is, but read out or kept as notes, often of several
    /// lines, e.g. an encounter's `read_aloud`, so the workshop shows it
    /// whole, not on one line. It has a few marks (see Prose in docs/dsl/text-templates.md),
    /// which `charming-rpg check` warns of where they are left open. The loader
    /// takes it as a template, as `Text`, worked out as it is shown (see Words
    /// read as they are shown in docs/dsl/text-templates.md)
    Prose,
    /// A list of names, e.g. `[READY, OUT]`
    Names,
    /// A sustain, by its name, e.g. `concentration`
    Sustain,
    /// One of the scenario's endings, e.g. `ending.escaped`
    Ending,
    /// A place on a map, e.g. `[3, 4]`
    Point,
    /// A definition, by its name, e.g. `definition.goblin`
    Definition,
    /// An entity type, by its name, e.g. `being` or `entity_type.being`
    EntityType,
    /// A roll in the game's notation, e.g. `"2d6+1"`
    Dice,
    /// One name of a few the language knows, e.g. `number` for an
    /// attribute's `type`; the field's `options` list them, where they are
    /// fixed
    Name,
    /// A list of anything, e.g. `[1, 2, 3]`
    List,
    /// Cells of a map: points, and `rect(from, to)` for each rectangle,
    /// e.g. `[point(6, 3), rect(point(0, 0), point(5, 7))]`, which the
    /// workshop says by how many and picks on the map. The loader takes it
    /// as a list of cells (see Maps in docs/dsl/maps.md)
    Cells,
    /// A wall's corners, in order, `[point(6, 0), point(6, 3)]`, or on a hex
    /// map the edges it stands on, `[[3, 4, 0], [3, 4, 1]]`, which the
    /// workshop says as where it goes and picks on the map. The loader takes
    /// it as a wall's `points` (see Walls in docs/dsl/maps.md)
    Corners,
    /// Anything the block takes, e.g. a value of the attribute it sets
    Any,
}

/// Whether a field must be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    Required,
    Optional,
}

/// Which blocks a field is in, by the block the shape is inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "parent", rename_all = "snake_case")]
pub enum Place {
    Anywhere,
    /// Only in a block of this shape inside one of these, e.g. `of` in a
    /// status's rule
    Only(&'static str),
    /// Never in a block of this shape inside one of these
    Not(&'static str),
}

/// An attribute a block may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Field {
    pub key: &'static str,
    pub value: Value,
    pub need: Need,
    pub place: Place,
    pub help: &'static str,
    /// The names it may be, where they are fixed, e.g. `["number", "text"]`;
    /// empty where it may be any. Each is written as `value` says, as the
    /// loader reads it: bare for `Value::Name`, in quotes for `Value::Text`.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub options: &'static [&'static str],
}

/// A block a block may have inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Child {
    pub ident: &'static str,
    /// The `id` of the shape it takes: `effect` for an effect, whose shape
    /// is by its kind; none for one with no shape, or which holds
    /// attributes of any name with no shape of its own, e.g. an `args`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<&'static str>,
    /// Whether there may be more than one.
    pub many: bool,
    pub help: &'static str,
}

/// Several fields or children, of which at least one is needed, and with
/// `at_most_one`, only one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub of: &'static [&'static str],
    pub at_most_one: bool,
}

/// The shape of one kind of block: its type, and for an effect its kind,
/// its first label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Shape {
    /// Unique among shapes: its type at the top of a file, e.g. `rule`;
    /// `effect.<kind>` for an effect; and for one inside another, the
    /// other's id and its type, e.g. `encounter.creature`.
    pub id: &'static str,
    /// Whether it may be at the top of a file.
    pub top: bool,
    pub ident: &'static str,
    /// The first label, for kinds told apart by it, e.g. `set` of `effect`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<&'static str>,
    /// What its labels name, e.g. `["name"]` for a rule; empty for an
    /// effect, whose one label is its kind.
    pub labels: &'static [&'static str],
    /// Its attributes, in the order they are best written.
    pub fields: &'static [Field],
    pub children: &'static [Child],
    pub choices: &'static [Choice],
    /// Whether it holds attributes of any name, as a `let` does.
    pub free: bool,
    /// What sort of thing it is, for the editor's colour, e.g. `trigger`.
    pub group: &'static str,
    pub help: &'static str,
    /// How the block reads as a sentence, for the editor's blocks: words,
    /// each field as `{key}` where its socket goes, and in `[...]` what is
    /// said only if a field in it is written; a line to each `\n`, e.g.
    /// `change {attribute} by {by}`. A field it does not name is a line of
    /// its own.
    pub say: &'static str,
}

impl Shape {
    /// The field or child of this name, if the shape has it anywhere.
    pub fn has(&self, key: &str) -> bool {
        self.free
            || self.fields.iter().any(|f| f.key == key)
            || self.children.iter().any(|c| c.ident == key)
    }

    /// The names it may hold inside a block of type `parent`, for "did you
    /// mean", in order.
    pub fn allowed<'a>(
        &'a self,
        parent: Option<&'a str>,
    ) -> impl Iterator<Item = &'static str> + 'a {
        let fields = self
            .fields
            .iter()
            .filter(move |f| match f.place {
                Place::Anywhere => true,
                Place::Only(p) => parent == Some(p),
                Place::Not(p) => parent != Some(p),
            })
            .map(|f| f.key);
        fields.chain(self.children.iter().map(|c| c.ident))
    }
}

/// A field of any value, needed or not, anywhere, with no fixed names.
pub(crate) const fn field(
    key: &'static str,
    value: Value,
    need: Need,
    help: &'static str,
) -> Field {
    Field {
        key,
        value,
        need,
        place: Place::Anywhere,
        help,
        options: &[],
    }
}

/// What every effect may have (see Effects in docs/dsl/effects.md).
pub(crate) const WHEN: Field = field("when", Value::Condition, Optional, "Only if this is true");
pub(crate) const FOR_EACH: Field = field(
    "for_each",
    Value::Entities,
    Optional,
    "Once for each of a list, named `each`",
);

/// The `let`s a block may have, worked out before the rest.
pub(crate) const LETS: Child = Child {
    ident: "let",
    shape: Some("let"),
    many: true,
    help: "Names for values worked out first, used by what follows",
};

/// The effects a block may have, in order, each by its kind.
pub(crate) const EFFECTS: Child = Child {
    ident: "effect",
    shape: Some("effect"),
    many: true,
    help: "What it does, in order",
};

/// Each part's shapes, in the order the editor offers them.
const PARTS: &[&[&Shape]] = &[
    behaviour::SHAPES,
    effects::SHAPES,
    layers::SHAPES,
    maps::SHAPES,
    #[cfg(not(target_arch = "wasm32"))]
    recipes::SHAPES,
    rolls::SHAPES,
    scenario::SHAPES,
    sheets::SHAPES,
    statuses::SHAPES,
    system::SHAPES,
    themes::SHAPES,
    tilesets::SHAPES,
];

/// Every shape, in the order the editor offers them.
pub fn all() -> impl Iterator<Item = &'static Shape> {
    PARTS.iter().flat_map(|part| part.iter().copied())
}

/// The shape of this id, e.g. `rule` or `encounter.creature`.
pub fn by_id(id: &str) -> Option<&'static Shape> {
    all().find(|s| s.id == id)
}

/// The shape of an effect of this kind, if it has one.
pub fn effect(kind: &str) -> Option<&'static Shape> {
    all().find(|s| s.ident == "effect" && s.kind == Some(kind))
}

#[cfg(debug_assertions)]
mod record {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    /// A shape's id, and the type of the block it was in, if any.
    pub type Where = (&'static str, Option<&'static str>);

    /// A shape's id and a key of it.
    pub type Key = (&'static str, &'static str);

    thread_local! {
        static ASKED: RefCell<BTreeMap<Where, BTreeSet<&'static str>>> =
            const { RefCell::new(BTreeMap::new()) };
        static WRITTEN: RefCell<BTreeMap<Key, Vec<crate::diag::Span>>> =
            const { RefCell::new(BTreeMap::new()) };
    }

    /// Notes where a shaped block's attribute's value was written, as the
    /// loader reads it (see `Reader::attribute`).
    pub fn note_value(at: Key, span: crate::diag::Span) {
        WRITTEN.with(|w| w.borrow_mut().entry(at).or_default().push(span));
    }

    /// Where the loader has read each shaped block's attributes, on this
    /// thread, since it was last taken, for the test which holds the names
    /// a field offers to the form the loader reads them in.
    pub fn written() -> BTreeMap<Key, Vec<crate::diag::Span>> {
        WRITTEN.with(|w| std::mem::take(&mut *w.borrow_mut()))
    }

    /// Notes the keys a shaped block was asked for (see `Reader::finish`).
    pub fn note(at: Where, keys: &[&'static str]) {
        ASKED.with(|a| {
            a.borrow_mut()
                .entry(at)
                .or_default()
                .extend(keys.iter().copied());
        });
    }

    /// What the loader has asked each shaped block for, on this thread,
    /// since it was last taken, for the tests which hold the shapes to the
    /// loader.
    pub fn asked() -> BTreeMap<Where, BTreeSet<&'static str>> {
        ASKED.with(|a| std::mem::take(&mut *a.borrow_mut()))
    }
}

#[cfg(debug_assertions)]
pub use record::{Key, Where, asked, written};
#[cfg(debug_assertions)]
pub(crate) use record::{note, note_value};
