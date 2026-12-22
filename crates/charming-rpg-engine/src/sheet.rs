//! Sheets: a game system's declared form of an entity, worked out into a
//! sheet model for one viewer (see Sheets in docs/dsl/sheets.md).
//!
//! The engine knows a fixed set of components, as it knows a fixed set of
//! panel kinds, and nothing of any game. Each value is worked out from an
//! expression, watching what it reads, so a value the viewer may not see is
//! kept from them, and one which cannot be worked out fails its own cell,
//! not the sheet. Every value has a path in the sheet, e.g.
//! `character/abilities/INT/Arcana`, by which it can be explained.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::model::{
    ButtonDoes, ColumnWidth, Component, ComponentKind, EmbedDef, FigureSide, FormKind,
    GameDefinition, GroupLayout, PlaceName, SheetButton, SheetDef, SheetGroup, SheetPage,
    SheetPart, SpaceDef, SpaceWords, ThemeDef, TrackStyle, ValueFormat,
};
use serde::{Deserialize, Serialize};

use crate::eval::{Eval, Scope, WatchedRead};
use crate::explain::{Explained, Explanation, Read, Sight, UNSEEN, explains, label_of};
use crate::game::{AbilityView, ActionOption};
use crate::view::format_value;
use crate::world::{EntityId, Value};

/// A page of a sheet, worked out for one viewer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetModel {
    pub sheet: String,
    /// The page shown.
    pub page: String,
    /// Every page the viewer may open, in order, as tabs.
    pub pages: Vec<PageTab>,
    /// What it shows, to ask why a value is what it is.
    pub subject: EntityId,
    pub title: String,
    /// The sheet's one line about its subject, if it has one, e.g. "High elf
    /// · Rogue 1 · Criminal".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeModel>,
    pub columns: Vec<ColumnModel>,
    /// The marks and sources this page uses, for its key.
    pub key: Key,
    /// Why a value shows "—", for the GM. Each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// The most marks a badge shows: its chips past these are left out.
pub const MAX_BADGE_MARKS: usize = 3;

/// What a value shows where it could not be worked out, or is not there yet.
pub const NO_VALUE: &str = "\u{2014}";

/// Where a form is drawn, and what the place knows of it, which the form
/// reads as `place` (see Forms in docs/dsl/sheets.md). What a place does not know
/// is null.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: PlaceName,
    /// Its slot in the turn order, from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<usize>,
    /// The slot whose turn it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub up: bool,
    /// The slot on deck, whose turn is next.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub next: bool,
    /// The Initiative its slot rolled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initiative: Option<Decimal>,
    /// Why its slot is where it is, where the turns say (`rank_says`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked: Option<String>,
    /// Who acts: who chooses a target, or who points at a token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<EntityId>,
    /// What is being done, by name, while a target is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

impl Place {
    /// A place which knows nothing more than its name.
    pub fn at(name: PlaceName) -> Self {
        Place {
            name,
            slot: None,
            up: false,
            next: false,
            initiative: None,
            ranked: None,
            actor: None,
            action: None,
        }
    }

    /// It as `place` reads it, every field there, null where not known.
    pub fn value(&self) -> Value {
        let turns = self.name == PlaceName::Turns;
        let fields = [
            ("name", Value::String(self.name.noun().to_string())),
            (
                "slot",
                self.slot
                    .and_then(|n| i64::try_from(n).ok())
                    .map_or(Value::Null, Value::whole),
            ),
            (
                "up",
                if turns {
                    Value::Bool(self.up)
                } else {
                    Value::Null
                },
            ),
            (
                "next",
                if turns {
                    Value::Bool(self.next)
                } else {
                    Value::Null
                },
            ),
            (
                "initiative",
                self.initiative.map_or(Value::Null, Value::Number),
            ),
            (
                "ranked",
                self.ranked.clone().map_or(Value::Null, Value::String),
            ),
            ("actor", self.actor.map_or(Value::Null, Value::Entity)),
            (
                "action",
                self.action.clone().map_or(Value::Null, Value::String),
            ),
        ];
        Value::Object(
            fields
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        )
    }
}

/// A form of an entity, worked out for one viewer, for where many are
/// shown (see Forms in docs/dsl/sheets.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormModel {
    /// The sheet it is drawn by, the nearest on its type's chain, to ask
    /// why a value is what it is. None if its type has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Where it is drawn, and so the form asked for. None for a form
    /// embedded in a sheet, which reads `place` as that sheet does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    pub form: FormKind,
    /// The form drawn: the one asked for, or a card's line where its sheet
    /// has no card. None where there is neither: a line or a card is then
    /// its name and its summary, and a badge nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<FormKind>,
    pub subject: EntityId,
    pub title: String,
    /// The sheet's one line about it, for a line or a card: drawn in place
    /// of the form where there is none, and beside its name where a client
    /// shows one, e.g. a GM's party card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeModel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartModel>,
    /// Why a value shows "—", for the GM. Each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// A page of an embedded sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddedPage {
    pub name: String,
    pub label: String,
    pub columns: Vec<ColumnModel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageTab {
    pub name: String,
    pub label: String,
}

/// How a sheet looks: its theme, and the stylesheets which apply, the
/// furthest it extends first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeModel {
    pub name: String,
    /// The theme and those it extends, each a name its stylesheet is kept
    /// to (see Themes in docs/dsl/sheets.md).
    pub themes: Vec<String>,
    pub styles: Vec<ThemeFile>,
}

/// A file of a theme, which a client fetches: a shared theme's from
/// `/api/v1/themes/{theme}/{file}`, a game system's own from
/// `/api/v1/systems/{system}/theme/{file}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeFile {
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub file: String,
    /// An element of it, for a symbol, e.g. `diamond-filled`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Key {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<KeyMark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<KeySource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyMark {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<ThemeFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeySource {
    pub name: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnModel {
    pub width: ColumnWidth,
    pub groups: Vec<GroupModel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupModel {
    pub name: String,
    pub path: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub layout: GroupLayout,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scroll: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compact: bool,
    pub parts: Vec<PartModel>,
    /// While a character is made: the steps which fill this group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
}

/// A value on a sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub path: String,
    pub text: String,
    /// The one attribute it shows, explained as that attribute is (see
    /// Explain in docs/engine/explain.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// It can be explained by its path: it reads something.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explains: bool,
    /// It reads what the viewer may not see, so it is not shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Why it could not be worked out, for the GM. It shows "—".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The number it is, if it is one, whole, e.g. for a track to draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    /// A picture of it, in its game system's `art` folder, where it is an
    /// entity whose definition has one (a class, a species, a background).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// While a character is made: the attributes of it this reads, so a
    /// step and the cells it fills find each other (see The sheet in character creation
    /// in docs/engine/sheets.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<String>,
    /// The step which gives what this needs, while it is still to choose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// What it was before, where a preview or finishing changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// Why it changes, e.g. "set when you finish, from High elf".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
}

/// Where something came from: an entity, and its type, which a theme
/// colours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceRef {
    pub entity: EntityId,
    pub name: String,
    pub entity_type: String,
    /// The theme's name for its colour, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chip {
    pub path: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListHead {
    pub name: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListEntry {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A picture of it, in its game system's `art` folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Its heading, from `group_by`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub cells: Vec<Cell>,
    /// The filters it passes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
    /// What its button does, with why not if it cannot be done now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ActionOption>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterModel {
    pub name: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureSlotModel {
    pub name: String,
    pub label: String,
    pub anchor: String,
    pub side: FigureSide,
    /// What is in it, as a cell; "—" for nothing.
    pub holds: Cell,
    /// It holds something.
    pub filled: bool,
    /// Every slot what it holds fills, by label, when it fills more than
    /// one (see Filling several slots in docs/dsl/containers.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worn: Option<ThemeFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetButtonModel {
    pub name: String,
    pub label: String,
    /// The action as it can be taken now, or why not. None if the viewer
    /// cannot take it at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<ActionOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    /// The GM's command on the subject alone, its params' defaults those
    /// the sheet gives (see Sheets in docs/dsl/sheets.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<crate::game::CommandOffer>,
    /// The GM's ask of the subject alone, likewise (see Asks in docs/dsl/asks.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<crate::game::AskOffer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeatModel {
    pub seat: EntityId,
    /// The seat's key in the scenario, by which a server knows who holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub seat_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<EntityId>,
    pub name: String,
    /// Who plays it, if the server knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewRow {
    pub label: String,
    pub before: String,
    pub after: String,
}

/// A part of a sheet, named in JSON by its `kind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PartModel {
    Card {
        path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        parts: Vec<PartModel>,
    },
    Stat {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        value: Cell,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        small: Option<Cell>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shape: Option<ThemeFile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<SourceRef>,
        /// A page of this sheet which pressing the value shows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opens: Option<String>,
    },
    Row {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        value: Cell,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<SourceRef>,
        /// A page of this sheet which pressing the value shows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opens: Option<String>,
    },
    Track {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        value: Cell,
        max: Cell,
        style: TrackStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        back: Option<String>,
        /// The GM's forms draw it as a traffic light.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bands: bool,
    },
    Chips {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        chips: Vec<Chip>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        empty: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    Text {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        value: Cell,
        /// The attribute the viewer can write here, if they can.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        writes: Option<String>,
        /// Who besides the GM sees it: `everyone`, or `some`, as its
        /// attribute's `visible` says.
        seen_by: String,
    },
    List {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        columns: Vec<ListHead>,
        entries: Vec<ListEntry>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        filters: Vec<FilterModel>,
        /// The sheet of the entry chosen, shown beside it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    Abilities {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        abilities: Vec<AbilityView>,
        /// What an empty list says, if the sheet says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        empty: Option<String>,
    },
    Figure {
        path: String,
        label: String,
        image: ThemeFile,
        /// The picture's `viewBox`, to draw its anchors over it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        view_box: Option<String>,
        slots: Vec<FigureSlotModel>,
    },
    Actions {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        buttons: Vec<SheetButtonModel>,
    },
    Journal {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        about: EntityId,
        lines: Vec<String>,
    },
    Seats {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        seats: Vec<SeatModel>,
    },
    Preview {
        path: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        rows: Vec<PreviewRow>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Another sheet, its pages or one form of it, for an entity.
    Sheet {
        path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        help: Option<String>,
        sheet: String,
        subject: EntityId,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        theme: Option<ThemeModel>,
        /// Its pages, each with its columns, where it shows pages.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pages: Vec<EmbeddedPage>,
        /// Its form, where it shows one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        form: Option<Box<FormModel>>,
    },
    /// A kind this build does not know, from a newer server.
    #[serde(other)]
    Unknown,
}

/// A value of a sheet explained: by its own formula, or as the one
/// attribute it shows.
pub(crate) enum CellExplained {
    Cell(Box<Explanation>),
    Attribute(EntityId, String),
}

/// What only a world in play has, which a draft leaves out: actions,
/// abilities, the Timeline, seats and previews of commands.
pub(crate) trait Play {
    /// The options of `action` for the viewer, whose first input or whose
    /// ability is `entry`.
    fn entry_actions(&self, action: &str, entry: EntityId) -> Vec<ActionOption>;
    /// One action with inputs given, as the viewer could take it now.
    fn button(&self, action: &str, inputs: &[(String, Value)]) -> Result<ActionOption, String>;
    fn abilities(&self, of: EntityId, kind: Option<&str>) -> Vec<AbilityView>;
    fn journal(&self, about: EntityId, limit: Option<u64>) -> Vec<String>;
    fn seats(&self) -> Vec<SeatModel>;
    /// A command as the GM is offered it, for the GM alone, its values
    /// which read `self` worked out for `on`.
    fn command(&self, name: &str, on: Option<EntityId>) -> Option<crate::game::CommandOffer>;
    /// An ask as the GM is offered it, for the GM alone.
    fn ask(&self, name: &str) -> Option<crate::game::AskOffer>;
    /// What a command would make of `rows`, read before and after, with
    /// `subject` the entity the command is for.
    fn preview(
        &self,
        command: &str,
        rows: &[Expr],
        scope: &Scope,
    ) -> Result<Vec<PreviewRow>, String>;
}

/// The expression of a cell and where it was, kept when asked for by its
/// path, to explain it.
struct Found {
    expr: Expr,
    scope: Scope,
    label: String,
    help: Option<String>,
    format: ValueFormat,
}

/// Who a sheet is worked out for: the GM is told why a value failed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Viewing {
    Player,
    Gm,
}

impl Viewing {
    pub(crate) fn of(gm: bool) -> Self {
        if gm { Viewing::Gm } else { Viewing::Player }
    }
}

/// Works out the pages of a sheet.
pub(crate) struct Builder<'a> {
    pub eval: &'a Eval<'a>,
    pub sight: &'a dyn Sight,
    pub play: Option<&'a dyn Play>,
    /// Whether the viewer is the GM, who is told why a value failed.
    pub gm: bool,
    pub theme: Option<&'a ThemeDef>,
    pub errors: Vec<String>,
    marks: Vec<String>,
    sources: Vec<String>,
    /// The path of a cell to keep, to explain it.
    target: Option<String>,
    found: Option<Found>,
    /// The entity whose reads each cell keeps, while it is being made.
    pub keep_reads: Option<EntityId>,
    /// The label of the card being worked out, for a part of it with none.
    card: Option<String>,
    /// The sheets being worked out, the outermost first, so an embedding
    /// never comes back to one.
    embedding: Vec<String>,
    /// An entity's name in a path in place of `e<id>`, so a preview's
    /// entities are named as those alike in the sheet it is compared with.
    pub segments: BTreeMap<EntityId, String>,
}

/// The name of a sheet and its subject's sheet, by its scope.
pub(crate) fn base_scope(
    subject: EntityId,
    viewer: Option<EntityId>,
    drafting: Option<Value>,
) -> Scope {
    let looking = viewer.map_or(Value::Null, Value::Entity);
    Scope::new()
        .with("subject", Value::Entity(subject))
        .with("viewer", looking)
        .with("drafting", Value::Bool(drafting.is_some()))
        .with("draft", drafting.unwrap_or(Value::Null))
        // A page is drawn in no place (see Forms in docs/dsl/sheets.md).
        .with("place", Value::Null)
}

/// What a component is shown with: the scope it is read in, where it is on
/// the sheet, its label, and its help.
struct Shown<'s> {
    scope: &'s Scope,
    path: String,
    label: Option<String>,
    help: Option<String>,
}

impl<'a> Builder<'a> {
    pub fn new(
        eval: &'a Eval<'a>,
        sight: &'a dyn Sight,
        play: Option<&'a dyn Play>,
        viewing: Viewing,
        sheet: &SheetDef,
    ) -> Self {
        Builder {
            eval,
            sight,
            play,
            gm: viewing == Viewing::Gm,
            theme: sheet.theme.as_deref().and_then(|t| eval.game.theme(t)),
            errors: Vec::new(),
            marks: Vec::new(),
            sources: Vec::new(),
            target: None,
            found: None,
            keep_reads: None,
            card: None,
            embedding: vec![sheet.name.clone()],
            segments: BTreeMap::new(),
        }
    }

    fn game(&self) -> &'a GameDefinition {
        self.eval.game
    }

    /// The pages the viewer may open.
    pub fn pages(&mut self, sheet: &'a SheetDef, scope: &Scope) -> Vec<&'a SheetPage> {
        let mut out = Vec::new();
        for p in &sheet.pages {
            if self.shows(p.when.as_ref(), scope, &p.name) && self.sees(p.visible.as_ref(), scope) {
                out.push(p);
            }
        }
        out
    }

    /// One page, worked out. `page` is the first the viewer may open, if it
    /// does not say.
    pub fn build(
        mut self,
        sheet: &'a SheetDef,
        page: Option<&str>,
        subject: EntityId,
        scope: &Scope,
    ) -> Result<SheetModel, String> {
        let pages = self.pages(sheet, scope);
        let shown = match page {
            Some(name) => pages.iter().find(|p| p.name == name).copied(),
            None => pages.first().copied(),
        };
        let Some(shown) = shown else {
            return Err(match page {
                Some(name) => format!("sheet `{}` has no page `{name}` to show", sheet.name),
                None => format!("sheet `{}` has no page to show", sheet.name),
            });
        };
        let columns = self.page(shown, scope);
        let summary = self.summary(sheet, scope);
        let tabs = pages
            .iter()
            .map(|p| PageTab {
                name: p.name.clone(),
                label: p.label.clone(),
            })
            .collect();
        let key = self.key();
        let mut errors = std::mem::take(&mut self.errors);
        errors.dedup();
        Ok(SheetModel {
            sheet: sheet.name.clone(),
            page: shown.name.clone(),
            pages: tabs,
            subject,
            title: self.eval.name_or_error(subject),
            summary,
            theme: self.theme.map(theme_model),
            columns,
            key,
            errors: if self.gm { errors } else { Vec::new() },
        })
    }

    /// A form of the subject: the one asked for, or what it falls back to
    /// (see Forms in docs/dsl/sheets.md).
    pub fn form(
        mut self,
        sheet: &'a SheetDef,
        place: Place,
        subject: EntityId,
        scope: &Scope,
    ) -> FormModel {
        let scope = &scope.clone().with("place", place.value());
        let mut model = self.form_model(sheet, place.name.form(), Some(place), subject, scope, "");
        let mut errors = std::mem::take(&mut self.errors);
        errors.dedup();
        model.errors = if self.gm { errors } else { Vec::new() };
        model
    }

    /// A form of a definition, as its sheet draws it where a game offers
    /// it: `subject` reads as the definition, whose attributes are those of
    /// `specimen`, an entity made from it, which the `eval` is given (see
    /// Forms in docs/dsl/sheets.md). The model's `subject` is the specimen.
    pub fn definition_form(
        self,
        sheet: &'a SheetDef,
        place: Place,
        definition: &str,
        specimen: EntityId,
        scope: &Scope,
    ) -> FormModel {
        let scope = scope.clone().with(
            "subject",
            Value::block(charming_rpg_dsl::model::BlockKind::Definition, definition),
        );
        self.form(sheet, place, specimen, &scope)
    }

    /// A form of the subject, or what it falls back to, its paths under
    /// `root`, if it is embedded.
    fn form_model(
        &mut self,
        sheet: &'a SheetDef,
        kind: FormKind,
        place: Option<Place>,
        subject: EntityId,
        scope: &Scope,
        root: &str,
    ) -> FormModel {
        let form = std::iter::successors(Some(kind), |k| k.fallback()).find_map(|k| sheet.form(k));
        let mut parts = match form {
            Some(f) if root.is_empty() => self.parts(&f.parts, scope, f.kind.noun()),
            Some(f) => self.parts(&f.parts, scope, &format!("{root}/{}", f.kind.noun())),
            None => Vec::new(),
        };
        if kind == FormKind::Badge {
            for p in &mut parts {
                if let PartModel::Chips { chips, .. } = p {
                    chips.truncate(MAX_BADGE_MARKS);
                }
            }
        }
        let summary = match kind {
            FormKind::Line | FormKind::Card => self.summary(sheet, scope),
            _ => None,
        };
        let theme = sheet.theme.as_deref().and_then(|t| self.eval.game.theme(t));
        FormModel {
            sheet: Some(sheet.name.clone()),
            place,
            form: kind,
            drawn: form.map(|f| f.kind),
            subject,
            title: self.eval.name_or_error(subject),
            summary,
            theme: form.and(theme).map(theme_model),
            parts,
            errors: Vec::new(),
        }
    }

    /// The sheet's one line about its subject, if it has one.
    pub fn summary(&mut self, sheet: &SheetDef, scope: &Scope) -> Option<String> {
        sheet
            .summary
            .as_ref()
            .map(|e| self.text(e, scope, "summary"))
    }

    /// The cell at `path`, explained, or the one attribute it shows, to be
    /// explained as that attribute is.
    pub fn explain(
        mut self,
        sheet: &'a SheetDef,
        path: &str,
        subject: EntityId,
        scope: &Scope,
    ) -> Option<CellExplained> {
        let first = path.split('/').next()?;
        self.target = Some(path.to_string());
        // A form's values are explained by its own paths, `line/stat-2`.
        if let Some(form) = FormKind::named(first).and_then(|k| sheet.form(k)) {
            self.parts(&form.parts, scope, first);
        } else {
            let page = self
                .pages(sheet, scope)
                .into_iter()
                .find(|p| p.name == first)?;
            self.page(page, scope);
        }
        let found = self.found.take()?;
        if let Some((id, attr)) = self.one_attribute(&found.expr, &found.scope) {
            return Some(CellExplained::Attribute(id, attr));
        }
        let eval = self.eval;
        let (out, reads) = eval.watching(|| eval.eval(&found.expr, &found.scope));
        let value = out.ok()?;
        if reads
            .iter()
            .any(|r| !self.sight.sees_value(r.entity, &r.attribute))
        {
            return None;
        }
        let terms = eval.terms(&found.expr, &found.scope, &value);
        let picks = if terms.is_empty() {
            eval.picks(&found.expr, &found.scope)
        } else {
            None
        };
        // A term's reads are among the value's, so the viewer sees them all.
        let shown_reads: Vec<Read> = reads.iter().map(|r| self.read(r)).collect();
        let text = self.write(&value, found.format);
        Some(CellExplained::Cell(Box::new(Explanation {
            entity: subject,
            attribute: path.to_string(),
            label: found.label,
            value: text.clone(),
            short: None,
            help: found.help,
            start: Explained::Derived {
                value: text,
                // The author's text is the GM's, as in a value's own explanation
                formula: self
                    .sight
                    .gm()
                    .then(|| crate::explain::formula_text(self.game(), &found.expr))
                    .flatten(),
                reads: shown_reads,
                terms: terms
                    .iter()
                    .map(|t| crate::explain::Term {
                        by: t.by.to_string(),
                        reads: t.reads.iter().map(|r| self.read(r)).collect(),
                    })
                    .collect(),
                pick: picks.as_ref().map(|p| crate::explain::pick_word(p.largest)),
                picks: picks
                    .iter()
                    .flat_map(|p| &p.among)
                    .map(|t| crate::explain::Term {
                        by: t.by.to_string(),
                        reads: t.reads.iter().map(|r| self.read(r)).collect(),
                    })
                    .collect(),
            },
            parts: Vec::new(),
            note: None,
            set_by: crate::explain::cell_set_by(eval.game, found.expr.span),
        })))
    }

    fn read(&self, r: &WatchedRead) -> Read {
        crate::explain::read(self.eval, self.sight, r)
    }

    fn page(&mut self, page: &SheetPage, scope: &Scope) -> Vec<ColumnModel> {
        self.page_at(page, scope, &page.name)
    }

    /// A page's columns, its paths under `root`: its own name, or under an
    /// embedding component's path.
    fn page_at(&mut self, page: &SheetPage, scope: &Scope, root: &str) -> Vec<ColumnModel> {
        page.columns
            .iter()
            .map(|c| ColumnModel {
                width: c.width,
                groups: c
                    .groups
                    .iter()
                    .filter_map(|g| self.group(root, g, scope))
                    .collect(),
            })
            .filter(|c| !c.groups.is_empty())
            .collect()
    }

    fn group(&mut self, page: &str, g: &SheetGroup, scope: &Scope) -> Option<GroupModel> {
        let path = format!("{page}/{}", g.name);
        if !self.shows(g.when.as_ref(), scope, &path) || !self.sees(g.visible.as_ref(), scope) {
            return None;
        }
        let label = match &g.label {
            Some(l) => self.text(l, scope, &path),
            None => g.name.clone(),
        };
        Some(GroupModel {
            name: g.name.clone(),
            label,
            help: self.help(g.help.as_ref(), scope, &path),
            layout: g.layout,
            scroll: g.scroll,
            compact: g.compact,
            parts: self.parts(&g.parts, scope, &path),
            steps: Vec::new(),
            path,
        })
    }

    fn parts(&mut self, parts: &[SheetPart], scope: &Scope, at: &str) -> Vec<PartModel> {
        let mut out = Vec::new();
        let mut counted: Vec<&str> = Vec::new();
        for part in parts {
            match part {
                SheetPart::Component(c) => {
                    let segment = match &c.name {
                        Some(n) => n.clone(),
                        None => {
                            let kind = c.kind.noun();
                            counted.push(kind);
                            let n = counted.iter().filter(|k| **k == kind).count();
                            if n == 1 {
                                kind.to_string()
                            } else {
                                format!("{kind}-{n}")
                            }
                        }
                    };
                    let path = format!("{at}/{segment}");
                    out.extend(self.component(c, scope, &path));
                }
                SheetPart::Repeat {
                    for_each,
                    select,
                    parts,
                    ..
                } => {
                    let found = match select {
                        // What a selector finds, held to what the viewer sees
                        Some(s) => self
                            .eval
                            .select(s, scope)
                            .map(|ids| {
                                ids.into_iter()
                                    .filter(|id| self.sight.sees_entity(*id))
                                    .map(Value::Entity)
                                    .collect()
                            })
                            .map_err(|e| e.message),
                        None => self.entries(for_each, scope),
                    };
                    let entries = match found {
                        Ok(entries) => entries,
                        Err(e) => {
                            self.failed(at, e);
                            continue;
                        }
                    };
                    let mut seen = Segments::default();
                    for entry in entries {
                        let segment = seen.name(&self.segment(&entry));
                        let inner = scope.clone().with("each", entry);
                        let path = format!("{at}/{segment}");
                        // One part, with no name, is named by its entry
                        // alone, e.g. `INT/Arcana` for a skill's row.
                        if let [SheetPart::Component(c)] = parts.as_slice()
                            && c.name.is_none()
                        {
                            out.extend(self.component(c, &inner, &path));
                        } else {
                            out.extend(self.parts(parts, &inner, &path));
                        }
                    }
                }
            }
        }
        out
    }

    /// What a `repeat` goes over: nothing where it reads what the viewer
    /// may not see, as its entries' own values may read only `each`.
    fn entries(&self, e: &Expr, scope: &Scope) -> Result<Vec<Value>, String> {
        Ok(self
            .watched(e, scope)?
            .map_or_else(Vec::new, |v| self.items_of(v)))
    }

    /// What a list, `repeat` or chips goes over: a list's items, `null` as
    /// none, and any other value as the one entry (see Sheets in docs/dsl/sheets.md).
    /// An entity the viewer cannot see is left out.
    fn items_of(&self, value: Value) -> Vec<Value> {
        let items = match value {
            Value::List(items) => items,
            Value::Null => Vec::new(),
            one => vec![one],
        };
        items
            .into_iter()
            .filter(|v| !matches!(v, Value::Entity(id) if !self.sight.sees_entity(*id)))
            .collect()
    }

    /// An entry's name in a path: a row's key, an entity's number, or the
    /// value itself.
    fn segment(&self, entry: &Value) -> String {
        let raw = match entry {
            Value::Object(fields) => fields
                .get("key")
                .map(|k| self.eval.value_text(k))
                .unwrap_or_default(),
            Value::Entity(id) => self
                .segments
                .get(id)
                .cloned()
                .unwrap_or_else(|| format!("e{}", id.0)),
            other => self.eval.value_text(other),
        };
        raw.chars()
            .map(|c| {
                if c == '/' || c.is_whitespace() {
                    '_'
                } else {
                    c
                }
            })
            .collect()
    }

    fn component(&mut self, c: &Component, scope: &Scope, path: &str) -> Option<PartModel> {
        if !self.shows(c.when.as_ref(), scope, path) || !self.sees(c.visible.as_ref(), scope) {
            return None;
        }
        let label = c.label.as_ref().map(|l| self.text(l, scope, path));
        let help = self.help(c.help.as_ref(), scope, path);
        let path = path.to_string();
        Some(match &c.kind {
            ComponentKind::Card { parts } => {
                let outer = std::mem::replace(&mut self.card, label.clone());
                let parts = self.parts(parts, scope, &path);
                self.card = outer;
                PartModel::Card {
                    parts,
                    label,
                    help,
                    path,
                }
            }
            ComponentKind::Stat {
                value,
                small,
                format,
                shape,
                source,
                opens,
            } => self.stat_part(
                value,
                small.as_ref(),
                *format,
                shape.as_ref(),
                source.as_ref(),
                opens.as_ref(),
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            ),
            ComponentKind::Row {
                value,
                format,
                mark,
                source,
                opens,
            } => self.row_part(
                value,
                *format,
                mark.as_ref(),
                source.as_ref(),
                opens.as_ref(),
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            ),
            ComponentKind::Track {
                value,
                max,
                style,
                back,
                bands,
            } => self.track_part(
                value,
                max.as_ref(),
                *style,
                back.as_ref(),
                *bands,
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            ),
            ComponentKind::Chips {
                items,
                source,
                mark,
                empty,
            } => self.chips_part(
                items,
                source.as_ref(),
                mark.as_ref(),
                empty.as_ref(),
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            ),
            ComponentKind::Text { value } => self.text_part(
                value,
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            ),
            ComponentKind::List(list) => self.list(list, scope, path, label, help),
            ComponentKind::Abilities { of, kind, empty } => {
                let (abilities, label) = self.abilities_of(of, kind, scope, &path, label)?;
                PartModel::Abilities {
                    empty: empty.as_ref().map(|e| self.text(e, scope, &path)),
                    abilities,
                    label,
                    help,
                    path,
                }
            }
            ComponentKind::Figure(figure) => self.figure(figure, scope, path, label)?,
            ComponentKind::Actions { buttons } => {
                self.actions(buttons, scope, path, label, help)?
            }
            ComponentKind::Journal { about, limit } => self.journal_part(
                about,
                *limit,
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            )?,
            ComponentKind::Seats => {
                let play = self.play?;
                PartModel::Seats {
                    seats: play.seats(),
                    label: label.unwrap_or_else(|| "At the table".into()),
                    help,
                    path,
                }
            }
            ComponentKind::Sheet(embed) => self.embedded(embed, scope, path, label, help)?,
            ComponentKind::Preview { command, rows } => self.preview_part(
                command,
                rows,
                Shown {
                    scope,
                    path,
                    label,
                    help,
                },
            )?,
        })
    }

    /// A stat, with its small value, shape and source.
    #[allow(clippy::too_many_arguments)] // one for each of a stat's fields
    fn stat_part(
        &mut self,
        value: &Expr,
        small: Option<&Expr>,
        format: ValueFormat,
        shape: Option<&String>,
        source: Option<&Expr>,
        opens: Option<&String>,
        shown: Shown,
    ) -> PartModel {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let label = label.unwrap_or_else(|| self.label_from(value, scope));
        // A stat with no label of its own, e.g. a modifier on its
        // ability's card, is explained by the card's name.
        let named = match (&self.card, label.is_empty()) {
            (Some(card), true) => card.clone(),
            _ => label.clone(),
        };
        let cell = self.cell(&path, value, scope, format, &named, help.as_ref());
        let help = help.or_else(|| self.help_from(value, scope));
        let small = small.map(|s| {
            self.cell(
                &format!("{path}/small"),
                s,
                scope,
                ValueFormat::Plain,
                &label,
                None,
            )
        });
        PartModel::Stat {
            value: cell,
            small,
            shape: shape.and_then(|s| self.shape(s)),
            source: self.source(source, scope, &path),
            opens: opens.cloned(),
            label,
            help,
            path,
        }
    }

    /// A row, with its mark and source.
    fn row_part(
        &mut self,
        value: &Expr,
        format: ValueFormat,
        mark: Option<&Expr>,
        source: Option<&Expr>,
        opens: Option<&String>,
        shown: Shown,
    ) -> PartModel {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let label = label.unwrap_or_else(|| self.label_from(value, scope));
        let cell = self.cell(&path, value, scope, format, &label, help.as_ref());
        PartModel::Row {
            help: help.or_else(|| self.help_from(value, scope)),
            value: cell,
            mark: self.mark(mark, scope, &path),
            source: self.source(source, scope, &path),
            opens: opens.cloned(),
            label,
            path,
        }
    }

    /// A track, with its most, which is its attribute's limit unless the sheet gives one.
    fn track_part(
        &mut self,
        value: &Expr,
        max: Option<&Expr>,
        style: TrackStyle,
        back: Option<&Expr>,
        bands: bool,
        shown: Shown,
    ) -> PartModel {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let label = label.unwrap_or_else(|| self.label_from(value, scope));
        let now = self.cell(
            &path,
            value,
            scope,
            ValueFormat::Plain,
            &label,
            help.as_ref(),
        );
        let most_label = format!("{label} (most)");
        let most_expr = match max {
            Some(m) => m.clone(),
            None => self.limit_of(value, scope),
        };
        let most = self.cell(
            &format!("{path}/max"),
            &most_expr,
            scope,
            ValueFormat::Plain,
            &most_label,
            None,
        );
        PartModel::Track {
            help: help.or_else(|| self.help_from(value, scope)),
            value: now,
            max: most,
            style,
            back: back.map(|b| self.text(b, scope, &path)),
            bands,
            label,
            path,
        }
    }

    /// Chips of what a list holds, or why they could not be worked out.
    fn chips_part(
        &mut self,
        items: &Expr,
        source: Option<&Expr>,
        mark: Option<&Expr>,
        empty: Option<&Expr>,
        shown: Shown,
    ) -> PartModel {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let label = label.unwrap_or_else(|| self.label_from(items, scope));
        let (chips, error) = match self.watched(items, scope) {
            Err(e) => (Vec::new(), Some(self.failed(&path, e))),
            Ok(None) => (Vec::new(), None),
            Ok(Some(value)) => (self.chips(value, source, mark, scope, &path), None),
        };
        PartModel::Chips {
            help: help.or_else(|| self.help_from(items, scope)),
            empty: empty.map(|e| self.text(e, scope, &path)),
            chips,
            error,
            label,
            path,
        }
    }

    /// A text the player writes.
    fn text_part(&mut self, value: &Expr, shown: Shown) -> PartModel {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let label = label.unwrap_or_else(|| self.label_from(value, scope));
        let cell = self.cell(
            &path,
            value,
            scope,
            ValueFormat::Plain,
            &label,
            help.as_ref(),
        );
        let (writes, seen_by) = self.writing(value, scope);
        PartModel::Text {
            help: help.or_else(|| self.help_from(value, scope)),
            value: cell,
            writes,
            seen_by,
            label,
            path,
        }
    }

    /// A journal about an entity the viewer sees.
    fn journal_part(
        &mut self,
        about: &Expr,
        limit: Option<u64>,
        shown: Shown,
    ) -> Option<PartModel> {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let play = self.play?;
        let about = match self.eval.eval(about, scope) {
            Ok(Value::Entity(id)) if self.sight.sees_entity(id) => id,
            Ok(_) => return None,
            Err(e) => {
                self.failed(&path, e.message);
                return None;
            }
        };
        Some(PartModel::Journal {
            lines: play.journal(about, limit),
            label: label.unwrap_or_else(|| "Journal".into()),
            about,
            help,
            path,
        })
    }

    /// A preview of what a command would do.
    fn preview_part(&mut self, command: &str, rows: &[Expr], shown: Shown) -> Option<PartModel> {
        let Shown {
            scope,
            path,
            label,
            help,
        } = shown;
        let play = self.play?;
        let (rows, error) = match play.preview(command, rows, scope) {
            Ok(rows) => (rows, None),
            Err(e) => (Vec::new(), Some(self.failed(&path, e))),
        };
        let label = label.unwrap_or_else(|| {
            self.game()
                .command(command)
                .map_or_else(|| command.to_string(), |c| c.label.clone())
        });
        Some(PartModel::Preview {
            rows,
            error,
            label,
            help,
            path,
        })
    }

    /// The abilities an `abilities` part shows, and its label: its own, or
    /// its kind's, or the first ability's kind.
    fn abilities_of(
        &mut self,
        of: &Option<Expr>,
        kind: &Option<String>,
        scope: &Scope,
        path: &str,
        label: Option<String>,
    ) -> Option<(Vec<AbilityView>, String)> {
        let of = match of {
            Some(e) => match self.eval.eval(e, scope) {
                Ok(Value::Entity(id)) => id,
                Ok(_) => return None,
                Err(e) => {
                    self.failed(path, e.message);
                    return None;
                }
            },
            None => match scope.get("subject") {
                Some(Value::Entity(id)) => *id,
                _ => return None,
            },
        };
        // A draft has no world in play, but has what it learnt
        // (see Abilities chosen as a character is made in docs/engine/characters.md).
        let abilities = match self.play {
            Some(play) => play.abilities(of, kind.as_deref()),
            None => {
                crate::game::draft_abilities(self.eval.game, self.eval.world, of, kind.as_deref())
            }
        };
        // Its kind's label, which an empty list has too.
        let kind_label = kind
            .as_deref()
            .and_then(|k| self.eval.game.ability_of(k))
            .and_then(|a| {
                let holder = Scope::new().with("holder", Value::Entity(of));
                self.eval.text(&a.label, &holder).ok()
            });
        let label = label.or(kind_label).unwrap_or_else(|| {
            abilities
                .first()
                .map_or_else(|| "Abilities".into(), |a| a.kind_label.clone())
        });
        Some((abilities, label))
    }

    /// An `actions` part: a button for each of its buttons the viewer is
    /// offered.
    fn actions(
        &mut self,
        buttons: &[SheetButton],
        scope: &Scope,
        path: String,
        label: Option<String>,
        help: Option<String>,
    ) -> Option<PartModel> {
        let play = self.play?;
        let mut out = Vec::new();
        for b in buttons {
            out.extend(self.sheet_button(play, b, scope, &path));
        }
        // A part of commands alone is nothing to one who is not
        // the GM.
        if out.is_empty() && !buttons.is_empty() {
            return None;
        }
        let buttons = out;
        Some(PartModel::Actions {
            label: label.unwrap_or_else(|| "Actions".into()),
            buttons,
            help,
            path,
        })
    }

    /// A button which is the GM's alone, for a command or an ask, with the
    /// sheet's own label or the one it is `offered` with.
    fn gms_button(
        &mut self,
        b: &SheetButton,
        offered: &str,
        broken: bool,
        scope: &Scope,
        path: &str,
    ) -> SheetButtonModel {
        SheetButtonModel {
            name: b.name.clone(),
            label: match &b.label {
                Some(l) => self.text(l, scope, path),
                None => offered.to_string(),
            },
            option: None,
            unavailable: broken.then(|| "This cannot be worked out.".into()),
            command: None,
            ask: None,
        }
    }

    /// One button of an `actions` part, or none where its command or ask is
    /// the GM's and the viewer is not.
    fn sheet_button(
        &mut self,
        play: &dyn Play,
        b: &SheetButton,
        scope: &Scope,
        path: &str,
    ) -> Option<SheetButtonModel> {
        let mut given = Vec::new();
        let mut broken = None;
        for (name, e) in &b.inputs {
            match self.eval.eval(e, scope) {
                Ok(v) => given.push((name.clone(), v)),
                Err(e) => broken = Some(self.failed(path, e.message)),
            }
        }
        let model = match &b.does {
            ButtonDoes::Action(action) => {
                let label = match &b.label {
                    Some(l) => self.text(l, scope, path),
                    None => self
                        .game()
                        .action(action)
                        .and_then(|a| {
                            self.eval
                                .text(&a.label, &Scope::of_self(scope_subject(scope)))
                                .ok()
                        })
                        .unwrap_or_else(|| b.name.clone()),
                };
                let (option, unavailable) = match broken {
                    Some(_) => (None, Some("This cannot be worked out.".into())),
                    None => match play.button(action, &given) {
                        Ok(o) => (Some(o), None),
                        Err(why) => (None, Some(why)),
                    },
                };
                SheetButtonModel {
                    name: b.name.clone(),
                    label,
                    option,
                    unavailable,
                    command: None,
                    ask: None,
                }
            }
            // The GM's alone: nobody else is offered it at all
            // (see Sheets in docs/dsl/sheets.md).
            ButtonDoes::Command(command) => {
                let mut offer = play.command(command, scope_subject(scope))?;
                fill_in(&mut offer.params, &given);
                let button = self.gms_button(b, &offer.label, broken.is_some(), scope, path);
                SheetButtonModel {
                    command: Some(offer),
                    ..button
                }
            }
            // Likewise the GM's alone (see Asks in docs/dsl/asks.md).
            ButtonDoes::Ask(name) => {
                let mut offer = play.ask(name)?;
                fill_in(&mut offer.params, &given);
                let button = self.gms_button(b, &offer.label, broken.is_some(), scope, path);
                SheetButtonModel {
                    ask: Some(offer),
                    ..button
                }
            }
        };
        Some(model)
    }

    /// A `sheet` part: another sheet, a page of it or a form of it, for an
    /// entity.
    fn embedded(
        &mut self,
        embed: &EmbedDef,
        scope: &Scope,
        path: String,
        label: Option<String>,
        help: Option<String>,
    ) -> Option<PartModel> {
        let def = self.game().sheet(&embed.sheet)?;
        // `charming-rpg check` refuses a loop; this keeps one from
        // running if it is there.
        if self.embedding.contains(&def.name) {
            return None;
        }
        let of = match &embed.of {
            Some(e) => match self.eval.eval(e, scope) {
                Ok(Value::Entity(id)) => id,
                Ok(_) => return None,
                Err(e) => {
                    self.failed(&path, e.message);
                    return None;
                }
            },
            None => scope_subject(scope)?,
        };
        let entity = self.eval.world.entity(of)?;
        if !self.sight.sees_entity(of) || !self.game().is_a(&entity.entity_type, &def.subject_type)
        {
            return None;
        }
        let inner = scope.clone().with("subject", Value::Entity(of));
        let theme = def.theme.as_deref().and_then(|t| self.eval.game.theme(t));
        let outer = std::mem::replace(&mut self.theme, theme);
        self.embedding.push(def.name.clone());
        let (pages, form) = match embed.form {
            Some(kind) => {
                let form = self.form_model(def, kind, None, of, &inner, &path);
                (Vec::new(), Some(Box::new(form)))
            }
            None => {
                let pages = self
                    .pages(def, &inner)
                    .into_iter()
                    .filter(|p| embed.page.as_ref().is_none_or(|n| *n == p.name))
                    .map(|p| EmbeddedPage {
                        name: p.name.clone(),
                        label: p.label.clone(),
                        columns: self.page_at(p, &inner, &format!("{path}/{}", p.name)),
                    })
                    .collect();
                (pages, None)
            }
        };
        self.embedding.pop();
        self.theme = outer;
        Some(PartModel::Sheet {
            sheet: def.name.clone(),
            subject: of,
            title: self.eval.name_or_error(of),
            theme: theme.map(theme_model),
            pages,
            form,
            label,
            help,
            path,
        })
    }

    fn list(
        &mut self,
        list: &charming_rpg_dsl::model::SheetList,
        scope: &Scope,
        path: String,
        label: Option<String>,
        help: Option<String>,
    ) -> PartModel {
        let label = label.unwrap_or_else(|| self.label_from(&list.items, scope));
        let columns = list
            .columns
            .iter()
            .map(|c| ListHead {
                name: c.name.clone(),
                label: c.label.clone(),
            })
            .collect();
        let filters = list
            .filters
            .iter()
            .map(|f| FilterModel {
                name: f.name.clone(),
                label: f.label.clone(),
            })
            .collect();
        let (items, error) = match self.watched(&list.items, scope) {
            Ok(Some(v)) => (self.items_of(v), None),
            Ok(None) => (Vec::new(), None),
            Err(e) => (Vec::new(), Some(self.failed(&path, e))),
        };
        let mut entries = Vec::new();
        let mut seen = Segments::default();
        for item in items {
            let segment = seen.name(&self.segment(&item));
            let at = format!("{path}/{segment}");
            let inner = scope.clone().with("each", item.clone());
            let entity = match item {
                Value::Entity(id) => Some(id),
                _ => None,
            };
            let cells = list
                .columns
                .iter()
                .map(|c| {
                    self.cell(
                        &format!("{at}/{}", c.name),
                        &c.value,
                        &inner,
                        c.format,
                        &c.label,
                        None,
                    )
                })
                .collect();
            let filters = list
                .filters
                .iter()
                .filter(|f| self.eval.condition(&f.when, &inner).unwrap_or(false))
                .map(|f| f.name.clone())
                .collect();
            let group = list.group_by.as_ref().map(|g| self.text(g, &inner, &at));
            let actions = match (list.action.as_deref(), entity, self.play) {
                (Some(action), Some(id), Some(play)) => play.entry_actions(action, id),
                _ => Vec::new(),
            };
            let (name, description, image) = match entity {
                Some(id) => (
                    self.eval.name_or_error(id),
                    self.eval.description(id).ok().filter(|d| !d.is_empty()),
                    self.eval
                        .world
                        .entity(id)
                        .and_then(|e| e.definition.as_deref())
                        .and_then(|d| self.game().definition(d))
                        .and_then(|d| d.image.clone()),
                ),
                None => (self.eval.value_text(&item), None, None),
            };
            entries.push(ListEntry {
                mark: self.mark(list.mark.as_ref(), &inner, &at),
                source: self.source(list.source.as_ref(), &inner, &at),
                path: at,
                entity,
                name,
                description,
                image,
                group,
                cells,
                filters,
                actions,
            });
        }
        PartModel::List {
            label,
            help,
            columns,
            entries,
            filters,
            detail: list.detail.clone(),
            error,
            path,
        }
    }

    fn figure(
        &mut self,
        figure: &charming_rpg_dsl::model::FigureDef,
        scope: &Scope,
        path: String,
        label: Option<String>,
    ) -> Option<PartModel> {
        let theme = self.theme?;
        let image = picture(theme, &figure.image)?;
        let slots = figure
            .slots
            .iter()
            .map(|s| {
                let at = format!("{path}/{}", s.name);
                let label = match &s.label {
                    Some(l) => self.text(l, scope, &at),
                    None => self.label_from(&s.holds, scope),
                };
                let mut holds = self.cell(&at, &s.holds, scope, ValueFormat::Plain, &label, None);
                // One entity, or a list of them, as a container's, e.g.
                // rings: what the viewer can see of it
                let held: Vec<EntityId> = match self.eval.eval(&s.holds, scope) {
                    Ok(Value::Entity(id)) => vec![id],
                    Ok(Value::List(items)) => items
                        .iter()
                        .filter_map(|v| match v {
                            Value::Entity(id) => Some(*id),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                }
                .into_iter()
                .filter(|id| self.sight.sees_entity(*id))
                .collect();
                if held.is_empty() && holds.error.is_none() && !holds.hidden {
                    holds.text = NO_VALUE.into();
                }
                // A tooltip of the one held; several have their names
                let one = match held.as_slice() {
                    [id] => Some(*id),
                    _ => None,
                };
                FigureSlotModel {
                    name: s.name.clone(),
                    anchor: s.anchor.clone(),
                    side: s.side,
                    filled: !held.is_empty(),
                    fills: one.map(|id| self.eval.fills_of(id)).unwrap_or_default(),
                    description: one
                        .and_then(|id| self.eval.description(id).ok())
                        .filter(|d| !d.is_empty()),
                    worn: (!held.is_empty())
                        .then_some(s.worn.as_ref())
                        .flatten()
                        .and_then(|w| picture(theme, w)),
                    holds,
                    label,
                }
            })
            .collect();
        let view_box = theme
            .pictures
            .iter()
            .find(|p| p.file == figure.image)
            .and_then(|p| p.view_box.clone());
        Some(PartModel::Figure {
            label: label.unwrap_or_default(),
            view_box,
            image,
            slots,
            path,
        })
    }

    fn chips(
        &mut self,
        value: Value,
        source: Option<&Expr>,
        mark: Option<&Expr>,
        scope: &Scope,
        path: &str,
    ) -> Vec<Chip> {
        let mut out = Vec::new();
        let mut seen = Segments::default();
        for item in self.items_of(value) {
            let segment = seen.name(&self.segment(&item));
            let at = format!("{path}/{segment}");
            let inner = scope.clone().with("each", item.clone());
            let entity = match item {
                Value::Entity(id) => Some(id),
                _ => None,
            };
            // A definition, such as a trait a species gives, reads as what is
            // made from it is called, with its description, as an entity does
            let (text, help) = match &item {
                Value::Block {
                    kind: charming_rpg_dsl::model::BlockKind::Definition,
                    name,
                } => {
                    let def = self.eval.game.definition(name);
                    let text = def
                        .and_then(|d| d.display_name.as_ref())
                        .and_then(|e| self.eval.text(e, &Scope::of_self(None)).ok())
                        .unwrap_or_else(|| name.clone());
                    let help = def
                        .and_then(|d| d.description.as_ref())
                        .and_then(|e| self.eval.prose(e, &Scope::of_self(None)).ok());
                    (text, help)
                }
                _ => (
                    self.eval.value_text(&item),
                    entity.and_then(|id| self.eval.description(id).ok()),
                ),
            };
            out.push(Chip {
                text,
                help: help.filter(|d| !d.is_empty()),
                mark: self.mark(mark, &inner, &at),
                source: self.source(source, &inner, &at),
                path: at,
                entity,
            });
        }
        out
    }

    /// A value worked out, watching what it reads: `None` if it reads what
    /// the viewer may not see.
    fn watched(&self, e: &Expr, scope: &Scope) -> Result<Option<Value>, String> {
        let eval = self.eval;
        let (out, reads) = eval.watching(|| eval.eval(e, scope));
        let value = out.map_err(|e| e.message)?;
        if reads
            .iter()
            .any(|r| !self.sight.sees_value(r.entity, &r.attribute))
        {
            return Ok(None);
        }
        Ok(Some(value))
    }

    /// One value, as a cell.
    /// The `max` of the attribute `value` reads, as an expression read
    /// where `value` is, with its `self` the owner `value` reads it of: a
    /// track's most where it gives none (see An attribute's `max` and
    /// `min` in MVP36.md). `null`, if it reads none.
    fn limit_of(&self, value: &Expr, scope: &Scope) -> Expr {
        let none = Expr::new(ExprKind::Null, value.span);
        let ExprKind::GetAttr(owner, attr) = &value.kind else {
            return none;
        };
        let Ok(Value::Entity(id)) = self.eval.eval(owner, scope) else {
            return none;
        };
        let Some(mut limit) = self
            .eval
            .world
            .entity(id)
            .and_then(|e| self.eval.game.attribute(&e.entity_type, attr))
            .and_then(|a| a.max.clone())
        else {
            return none;
        };
        limit.walk_mut(&mut |x| {
            if matches!(&x.kind, ExprKind::Var(v) if v == "self") {
                *x = (**owner).clone();
                return false;
            }
            true
        });
        limit
    }

    fn cell(
        &mut self,
        path: &str,
        e: &Expr,
        scope: &Scope,
        format: ValueFormat,
        label: &str,
        help: Option<&String>,
    ) -> Cell {
        if self.target.as_deref() == Some(path) {
            self.found = Some(Found {
                expr: e.clone(),
                scope: scope.clone(),
                label: label.to_string(),
                help: help.cloned(),
                format,
            });
        }
        let eval = self.eval;
        let (out, reads) = eval.watching(|| eval.eval(e, scope));
        let mut cell = Cell {
            path: path.to_string(),
            ..Cell::default()
        };
        if let Some(of) = self.keep_reads {
            for r in reads.iter().filter(|r| r.entity == of) {
                if !cell.reads.contains(&r.attribute) {
                    cell.reads.push(r.attribute.clone());
                }
            }
        }
        let value = match out {
            Ok(v) => v,
            Err(err) => {
                let why = self.failed(path, err.message);
                cell.text = NO_VALUE.into();
                cell.error = self.gm.then_some(why);
                return cell;
            }
        };
        if reads
            .iter()
            .any(|r| !self.sight.sees_value(r.entity, &r.attribute))
        {
            cell.text = "?".into();
            cell.hidden = true;
            return cell;
        }
        cell.number = match &value {
            Value::Number(n) => n.to_int(),
            _ => None,
        };
        cell.text = self.write(&value, format);
        if let Value::Entity(id) = &value {
            cell.image = self
                .eval
                .world
                .entity(*id)
                .and_then(|e| e.definition.as_deref())
                .and_then(|d| self.game().definition(d))
                .and_then(|d| d.image.clone());
        }
        if let Some((id, attr)) = self.one_attribute(e, scope) {
            cell.entity = Some(id);
            cell.attribute = Some(attr);
        } else {
            cell.explains = !reads.is_empty();
        }
        cell
    }

    /// A value as the sheet writes it.
    fn write(&self, v: &Value, format: ValueFormat) -> String {
        let eval = self.eval;
        match (format, v) {
            (_, Value::Entity(id)) if !self.sight.sees_entity(*id) => UNSEEN.into(),
            (ValueFormat::Signed, Value::Number(n)) => signed(eval, *n),
            (ValueFormat::Distance, Value::Number(n)) => {
                let words = eval
                    .game
                    .system
                    .space
                    .as_ref()
                    .map_or_else(SpaceWords::default, SpaceDef::words);
                words.said(*n)
            }
            (ValueFormat::Count, Value::List(pair)) if pair.len() == 2 => format!(
                "{} of {}",
                eval.value_text(&pair[0]),
                eval.value_text(&pair[1])
            ),
            (_, Value::List(items)) => {
                let shown: Vec<String> = items
                    .iter()
                    .filter(|i| !matches!(i, Value::Entity(id) if !self.sight.sees_entity(*id)))
                    .map(|i| format_value(eval, i))
                    .collect();
                if shown.is_empty() {
                    "none".into()
                } else {
                    shown.join(", ")
                }
            }
            (_, Value::Null) => NO_VALUE.into(),
            _ => format_value(eval, v),
        }
    }

    /// The entity and attribute an expression reads, if it reads just one,
    /// e.g. `subject.LIFE`, so it is explained as that attribute.
    fn one_attribute(&self, e: &Expr, scope: &Scope) -> Option<(EntityId, String)> {
        let ExprKind::GetAttr(inner, attr) = &e.kind else {
            return None;
        };
        let Ok(Value::Entity(id)) = self.eval.eval(inner, scope) else {
            return None;
        };
        let ty = &self.eval.world.entity(id)?.entity_type;
        explains(self.game(), ty, attr).then(|| (id, attr.clone()))
    }

    /// The label of the one attribute an expression reads, or nothing.
    fn label_from(&self, e: &Expr, scope: &Scope) -> String {
        match self.one_attribute(e, scope) {
            Some((id, attr)) => {
                let ty = self
                    .eval
                    .world
                    .entity(id)
                    .map(|e| e.entity_type.clone())
                    .unwrap_or_default();
                label_of(self.game(), &ty, &attr)
            }
            None => match &e.kind {
                ExprKind::GetAttr(_, attr) => attr.clone(),
                _ => String::new(),
            },
        }
    }

    /// The `short` and `help` of the one attribute an expression reads.
    fn help_from(&self, e: &Expr, scope: &Scope) -> Option<String> {
        let (id, attr) = self.one_attribute(e, scope)?;
        let ty = self.eval.world.entity(id)?.entity_type.clone();
        let game = self.game();
        let (short, help) = match (game.attribute(&ty, &attr), game.derived(&ty, &attr)) {
            (Some(a), _) => (a.short.as_ref(), a.help.as_ref()),
            (_, Some(d)) => (d.short.as_ref(), d.help.as_ref()),
            _ => return None,
        };
        let own = Scope::of_self(Some(id));
        let parts: Vec<String> = short
            .into_iter()
            .chain(help)
            .filter_map(|e| self.eval.text(e, &own).ok())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// Who may write a text, and who besides the GM sees it.
    fn writing(&self, e: &Expr, scope: &Scope) -> (Option<String>, String) {
        let Some((id, attr)) = self.one_attribute(e, scope) else {
            return (None, "everyone".into());
        };
        let Some(entity) = self.eval.world.entity(id) else {
            return (None, "everyone".into());
        };
        let def = self.game().attribute(&entity.entity_type, &attr);
        let some = def.is_some_and(|a| a.visible.is_some())
            || self
                .game()
                .attributes_visible_of(&entity.entity_type)
                .is_some();
        let seen_by = if some { "some" } else { "everyone" };
        let writes = def
            .filter(|a| a.written_by_player)
            .filter(|_| self.sight.writes(id))
            .map(|a| a.name.clone());
        (writes, seen_by.into())
    }

    fn mark(&mut self, mark: Option<&Expr>, scope: &Scope, path: &str) -> Option<String> {
        let name = match self.eval.eval(mark?, scope) {
            Ok(Value::String(s)) => s,
            Ok(_) => return None,
            Err(e) => {
                self.failed(path, e.message);
                return None;
            }
        };
        if !self.marks.contains(&name) {
            self.marks.push(name.clone());
        }
        Some(name)
    }

    fn source(&mut self, source: Option<&Expr>, scope: &Scope, path: &str) -> Option<SourceRef> {
        let id = match self.eval.eval(source?, scope) {
            Ok(Value::Entity(id)) if self.sight.sees_entity(id) => id,
            Ok(_) => return None,
            Err(e) => {
                self.failed(path, e.message);
                return None;
            }
        };
        let entity = self.eval.world.entity(id)?;
        let game = self.game();
        let class = self.theme.and_then(|t| {
            t.sources
                .iter()
                .find(|s| game.is_a(&entity.entity_type, &s.entity_type))
                .map(|s| s.name.clone())
        });
        if let Some(c) = &class
            && !self.sources.contains(c)
        {
            self.sources.push(c.clone());
        }
        Some(SourceRef {
            entity: id,
            name: self.eval.name_or_error(id),
            entity_type: entity.entity_type.clone(),
            class,
        })
    }

    fn shape(&self, name: &str) -> Option<ThemeFile> {
        let theme = self.theme?;
        let shape = theme.shapes.iter().find(|s| s.name == name)?;
        picture(theme, &shape.image)
    }

    /// The marks and sources used, with the theme's labels.
    fn key(&self) -> Key {
        let theme = self.theme;
        let marks = self
            .marks
            .iter()
            .map(|name| {
                let def = theme.and_then(|t| t.marks.iter().find(|m| m.name == *name));
                KeyMark {
                    name: name.clone(),
                    label: def.map_or_else(|| name.clone(), |m| m.label.clone()),
                    symbol: def
                        .and_then(|m| m.symbol.as_deref())
                        .and_then(|s| theme.and_then(|t| picture(t, s))),
                }
            })
            .collect();
        let sources = self
            .sources
            .iter()
            .filter_map(|name| {
                let def = theme?.sources.iter().find(|s| s.name == *name)?;
                Some(KeySource {
                    name: name.clone(),
                    label: def.label.clone(),
                })
            })
            .collect();
        Key { marks, sources }
    }

    fn text(&mut self, e: &Expr, scope: &Scope, path: &str) -> String {
        match self.eval.text(e, scope) {
            Ok(t) => t,
            Err(err) => {
                self.failed(path, err.message);
                NO_VALUE.into()
            }
        }
    }

    fn help(&mut self, e: Option<&Expr>, scope: &Scope, path: &str) -> Option<String> {
        e.map(|e| self.text(e, scope, path))
    }

    /// Whether a `when` holds. One which cannot be worked out is noted, and
    /// leaves the part out.
    fn shows(&mut self, when: Option<&Expr>, scope: &Scope, path: &str) -> bool {
        let Some(when) = when else {
            return true;
        };
        match self.eval.condition(when, scope) {
            Ok(b) => b,
            Err(e) => {
                self.failed(path, e.message);
                false
            }
        }
    }

    /// Whether a `visible` lets the viewer see a part. The GM sees all, and
    /// one which fails shows nothing, so a mistake keeps a secret.
    fn sees(&self, visible: Option<&Expr>, scope: &Scope) -> bool {
        let Some(visible) = visible.filter(|_| !self.sight.gm()) else {
            return true;
        };
        self.eval.condition(visible, scope).unwrap_or(false)
    }

    /// Notes why something on the sheet could not be worked out, and gives
    /// it, for the cell.
    fn failed(&mut self, path: &str, why: String) -> String {
        let line = format!("{path}: {why}");
        if !self.errors.contains(&line) {
            self.errors.push(line);
        }
        why
    }
}

/// The subject in a sheet's scope.
/// The values a sheet's button gives, as the defaults of what it asks.
fn fill_in(params: &mut [crate::game::ParamOffer], given: &[(String, Value)]) {
    for p in params {
        if let Some((_, v)) = given.iter().find(|(n, _)| *n == p.name) {
            p.default = Some(v.clone());
        }
    }
}

fn scope_subject(scope: &Scope) -> Option<EntityId> {
    match scope.get("subject") {
        Some(Value::Entity(id)) => Some(*id),
        _ => None,
    }
}

/// A number with its sign, `+3`, `+0` or `−1`.
fn signed(eval: &Eval, n: Decimal) -> String {
    let text = eval.value_text(&Value::Number(n));
    if n < Decimal::ZERO {
        format!("\u{2212}{}", text.trim_start_matches('-'))
    } else {
        format!("+{text}")
    }
}

fn theme_model(theme: &ThemeDef) -> ThemeModel {
    ThemeModel {
        name: theme.name.clone(),
        themes: theme.chain.iter().rev().map(|h| h.theme.clone()).collect(),
        styles: theme
            .chain
            .iter()
            .filter_map(|h| {
                Some(ThemeFile {
                    theme: h.theme.clone(),
                    system: h.system.clone(),
                    file: h.css.clone()?,
                    id: None,
                })
            })
            .collect(),
    }
}

/// A picture of a theme, as `file.svg` or `file.svg#id`.
fn picture(theme: &ThemeDef, name: &str) -> Option<ThemeFile> {
    let (file, id) = match name.split_once('#') {
        Some((f, id)) => (f, Some(id.to_string())),
        None => (name, None),
    };
    let p = theme.pictures.iter().find(|p| p.file == file)?;
    Some(ThemeFile {
        theme: p.theme.clone(),
        system: p.system.clone(),
        file: p.file.clone(),
        id,
    })
}

/// Every cell of a page, to mark them, e.g. while a character is made.
pub(crate) fn cells_mut(model: &mut SheetModel) -> Vec<&mut Cell> {
    model
        .columns
        .iter_mut()
        .flat_map(|c| &mut c.groups)
        .flat_map(group_cells_mut)
        .collect()
}

/// Every cell of one group.
pub(crate) fn group_cells_mut(group: &mut GroupModel) -> Vec<&mut Cell> {
    fn walk<'m>(parts: &'m mut [PartModel], out: &mut Vec<&'m mut Cell>) {
        for part in parts {
            match part {
                PartModel::Card { parts, .. } => walk(parts, out),
                PartModel::Stat { value, small, .. } => {
                    out.push(value);
                    out.extend(small.as_mut());
                }
                PartModel::Row { value, .. } | PartModel::Text { value, .. } => out.push(value),
                PartModel::Track { value, max, .. } => {
                    out.push(value);
                    out.push(max);
                }
                PartModel::List { entries, .. } => {
                    out.extend(entries.iter_mut().flat_map(|e| e.cells.iter_mut()));
                }
                PartModel::Figure { slots, .. } => {
                    out.extend(slots.iter_mut().map(|s| &mut s.holds))
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&mut group.parts, &mut out);
    out
}

/// Names the entries of a list apart in their paths: the second with the
/// same segment as another is `~2`, the third `~3`, and so on, past any
/// name an entry already has.
#[derive(Default)]
struct Segments(BTreeSet<String>);

impl Segments {
    fn name(&mut self, segment: &str) -> String {
        let mut name = segment.to_string();
        let mut n = 1;
        while self.0.contains(&name) {
            n += 1;
            name = format!("{segment}~{n}");
        }
        self.0.insert(name.clone());
        name
    }
}
