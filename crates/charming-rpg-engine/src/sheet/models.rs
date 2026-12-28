//! What a sheet is once worked out, for one viewer: its pages, groups, parts
//! and cells, as clients are sent them (see Sheets in docs/dsl/sheets.md).

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::{
    ColumnWidth, FigureSide, FormKind, GroupLayout, PlaceName, TrackStyle,
};
use serde::{Deserialize, Serialize};

use crate::game::{AbilityView, ActionOption};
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
