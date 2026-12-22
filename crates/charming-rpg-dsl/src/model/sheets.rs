//! Sheets: a game system's declared form of an entity, in pages, groups and
//! components (see Sheets in docs/dsl/sheets.md).

use super::*;

/// A `sheet` block: a game system's declared form of an entity, in pages.
/// The engine works it out into a sheet model for a viewer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetDef {
    pub name: String,
    /// The type of entity it shows.
    pub subject_type: String,
    /// How it looks, if not the page's plain look (see Themes in docs/dsl/sheets.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// One line saying who or what the subject is, for a list of them, such
    /// as a library: "High elf · Rogue 1 · Criminal".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Expr>,
    pub pages: Vec<SheetPage>,
    /// How its subject is drawn where many are shown, at most one of each
    /// kind (see Forms in docs/dsl/sheets.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<SheetForm>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl SheetDef {
    /// Its form of a kind, if it has one.
    pub fn form(&self, kind: FormKind) -> Option<&SheetForm> {
        self.forms.iter().find(|f| f.kind == kind)
    }
}

/// A small drawing of a sheet's subject, for where many are shown: the
/// turn order, a list, a token (see Forms in docs/dsl/sheets.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetForm {
    pub kind: FormKind,
    pub parts: Vec<SheetPart>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Where the page draws an entity, each with the form it uses (see Forms
/// in docs/dsl/sheets.md). Only the page's: content cannot add one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceName {
    /// A slot in the turn order.
    Turns,
    /// The GM's world list, a `list` or an `entity_list`.
    List,
    /// The heading of the GM's chosen entity.
    Chosen,
    /// Who takes part, as an Encounter starts.
    Encounter,
    /// The party panel: a seated character.
    Party,
    /// Pointing at a token.
    Hover,
    /// Choosing a target for an action, command or reaction.
    Target,
    /// On a token.
    Token,
    /// An option of a step in the character maker, a definition.
    Option,
}

impl PlaceName {
    pub const ALL: [PlaceName; 9] = [
        PlaceName::Turns,
        PlaceName::List,
        PlaceName::Chosen,
        PlaceName::Encounter,
        PlaceName::Party,
        PlaceName::Hover,
        PlaceName::Target,
        PlaceName::Token,
        PlaceName::Option,
    ];

    /// Its name, as `place.name` gives it.
    pub fn noun(self) -> &'static str {
        match self {
            PlaceName::Turns => "turns",
            PlaceName::List => "list",
            PlaceName::Chosen => "chosen",
            PlaceName::Encounter => "encounter",
            PlaceName::Party => "party",
            PlaceName::Hover => "hover",
            PlaceName::Target => "target",
            PlaceName::Token => "token",
            PlaceName::Option => "option",
        }
    }

    pub fn named(name: &str) -> Option<PlaceName> {
        PlaceName::ALL.into_iter().find(|p| p.noun() == name)
    }

    /// The form it draws.
    pub fn form(self) -> FormKind {
        match self {
            PlaceName::Turns | PlaceName::List | PlaceName::Chosen | PlaceName::Encounter => {
                FormKind::Line
            }
            PlaceName::Party | PlaceName::Hover | PlaceName::Target | PlaceName::Option => {
                FormKind::Card
            }
            PlaceName::Token => FormKind::Badge,
        }
    }
}

/// The three sizes of form, each used by several places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormKind {
    /// One row, left to right.
    Line,
    /// A small box, top to bottom.
    Card,
    /// Over or under a token: a bar and a few marks, no text.
    Badge,
}

impl FormKind {
    pub const ALL: [FormKind; 3] = [FormKind::Line, FormKind::Card, FormKind::Badge];

    /// Its block's name, and the first segment of its values' paths.
    pub fn noun(self) -> &'static str {
        match self {
            FormKind::Line => "line",
            FormKind::Card => "card",
            FormKind::Badge => "badge",
        }
    }

    pub fn named(name: &str) -> Option<FormKind> {
        FormKind::ALL.into_iter().find(|k| k.noun() == name)
    }

    /// What it is drawn as when a sheet has none of it: a card as the
    /// line, a line as the summary, a badge as nothing.
    pub fn fallback(self) -> Option<FormKind> {
        match self {
            FormKind::Card => Some(FormKind::Line),
            FormKind::Line | FormKind::Badge => None,
        }
    }
}

/// A page of a sheet, shown as a tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetPage {
    pub name: String,
    pub label: String,
    /// Left out while this is false, e.g. a page of spells for one who has
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    pub columns: Vec<SheetColumn>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A column of groups. A client places columns side by side, and on a phone
/// stacks them in the order written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetColumn {
    pub width: ColumnWidth,
    pub groups: Vec<SheetGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnWidth {
    Narrow,
    Medium,
    Wide,
}

/// A box on a page, with a heading, holding components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetGroup {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    pub layout: GroupLayout,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    /// It keeps its size, and what does not fit scrolls.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scroll: bool,
    /// A player can switch it to one line an entry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compact: bool,
    pub parts: Vec<SheetPart>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupLayout {
    Rows,
    Cards,
    Badges,
    Grid,
    /// Each row a paragraph, its label run in, as a book's stat block.
    Prose,
}

/// What a group or a card holds, in the order written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SheetPart {
    Component(Box<Component>),
    /// The parts inside, once for each entry of a list, a table or a
    /// selector, with `each` the entry.
    Repeat {
        /// A list or a table, read as an expression; or `null` with `select`.
        for_each: Expr,
        /// A selector, in place of `for_each`, as a panel's list has.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        select: Option<Box<SelectDef>>,
        parts: Vec<SheetPart>,
        #[serde(skip_serializing_if = "crate::wire::no_span")]
        span: Option<Span>,
    },
}

/// One of the fixed set of parts of a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// Its name in the sheet's paths, if the block has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    pub kind: ComponentKind,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    /// Parts in a box of their own, e.g. an ability with its skills.
    Card { parts: Vec<SheetPart> },
    /// One value, large, with an optional smaller one.
    Stat {
        value: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        small: Option<Expr>,
        format: ValueFormat,
        #[serde(skip_serializing_if = "Option::is_none")]
        shape: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
        /// A page of the same sheet which pressing the value shows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opens: Option<String>,
    },
    /// A label and a value, on one line.
    Row {
        value: Expr,
        format: ValueFormat,
        #[serde(skip_serializing_if = "Option::is_none")]
        mark: Option<Expr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
        /// A page of the same sheet which pressing the value shows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opens: Option<String>,
    },
    /// A value of a most.
    Track {
        value: Expr,
        /// Its most; the `max` of the attribute `value` reads, if it does
        /// not say (see An attribute's `max` and `min` in MVP36.md).
        #[serde(skip_serializing_if = "Option::is_none")]
        max: Option<Expr>,
        style: TrackStyle,
        #[serde(skip_serializing_if = "Option::is_none")]
        back: Option<Expr>,
        /// The GM's forms draw it as a traffic light, by how much is left
        /// (see Tracks in docs/dsl/sheets.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bands: bool,
    },
    /// A set or a list, each entry a chip.
    Chips {
        items: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        mark: Option<Expr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        empty: Option<Expr>,
    },
    /// Text, which its player can write if it is one attribute with
    /// `written_by = "player"`.
    Text { value: Expr },
    /// Entities, one entry each, in a table.
    List(Box<SheetList>),
    /// An entity's abilities, of one kind or all (see Abilities in docs/dsl/abilities.md).
    Abilities {
        #[serde(skip_serializing_if = "Option::is_none")]
        of: Option<Expr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        /// What an empty list says, e.g. how to get some.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        empty: Option<Expr>,
    },
    /// Slots on a picture.
    Figure(Box<FigureDef>),
    /// Buttons for actions.
    Actions { buttons: Vec<SheetButton> },
    /// The Timeline, about an entity, as the viewer may see it.
    Journal { about: Expr, limit: Option<u64> },
    /// Who plays which character in the world, and the GM.
    Seats,
    /// What a command would do, not done.
    Preview { command: String, rows: Vec<Expr> },
    /// Another sheet, one page of it, or one form of it, for an entity
    /// (see Sheets in docs/dsl/sheets.md).
    Sheet(Box<EmbedDef>),
}

/// A `sheet` component: another sheet shown inside this one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbedDef {
    pub sheet: String,
    /// The entity it shows: the subject, if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Expr>,
    /// One page of it; every page the viewer may open, if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// One form of it, in place of its pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<FormKind>,
}

impl ComponentKind {
    /// Its block's name, e.g. `stat`.
    pub fn noun(&self) -> &'static str {
        match self {
            ComponentKind::Card { .. } => "card",
            ComponentKind::Stat { .. } => "stat",
            ComponentKind::Row { .. } => "row",
            ComponentKind::Track { .. } => "track",
            ComponentKind::Chips { .. } => "chips",
            ComponentKind::Text { .. } => "text",
            ComponentKind::List(_) => "list",
            ComponentKind::Abilities { .. } => "abilities",
            ComponentKind::Figure(_) => "figure",
            ComponentKind::Actions { .. } => "actions",
            ComponentKind::Journal { .. } => "journal",
            ComponentKind::Seats => "seats",
            ComponentKind::Preview { .. } => "preview",
            ComponentKind::Sheet(_) => "sheet",
        }
    }
}

/// How a number is written. Numbers stay exact; a format only writes them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueFormat {
    #[default]
    Plain,
    /// `+3`, `−1`.
    Signed,
    /// Text of dice as it is, or a number as a flat amount.
    Dice,
    /// With the game system's unit, e.g. `30 feet`.
    Distance,
    /// A list of two numbers, as `2 of 4`.
    Count,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackStyle {
    #[default]
    Bar,
    Pips,
    Boxes,
    Dial,
}

/// A `list` component: entities in a table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetList {
    pub items: Expr,
    /// Each entry's heading, e.g. a spell's level. Entries keep their order
    /// within a heading, and headings come in the order first met.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<Expr>,
    pub columns: Vec<ListColumn>,
    pub filters: Vec<ListFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Expr>,
    /// The action each entry's button takes, with the entry as its first
    /// input, or the ability it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// A sheet of the entry chosen, shown beside the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListColumn {
    pub name: String,
    pub label: String,
    pub value: Expr,
    pub format: ValueFormat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListFilter {
    pub name: String,
    pub label: String,
    pub when: Expr,
}

/// A `figure`: a picture of the theme, with places for slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureDef {
    /// An SVG file of the theme.
    pub image: String,
    pub slots: Vec<FigureSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureSlot {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    /// What is in it: `subject.<name>`, if it does not say.
    pub holds: Expr,
    /// The `id` of an element of the picture its line points to.
    pub anchor: String,
    pub side: FigureSide,
    /// A picture of the theme drawn over the figure while it holds
    /// something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worn: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FigureSide {
    Left,
    Right,
}

/// A button of an `actions` component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetButton {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    /// What it does: the subject's action, or the GM's command on it.
    pub does: ButtonDoes,
    /// Inputs given, by name: an action's inputs, or a command's params,
    /// which the GM can change before it runs.
    pub inputs: Vec<(String, Expr)>,
}

/// What a button of an `actions` component does (see Sheets in
/// DSL.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonDoes {
    /// An action its subject takes, as its player.
    Action(String),
    /// A command the GM runs on its subject alone.
    Command(String),
    /// An ask the GM puts to its subject alone (see Asks in docs/dsl/asks.md).
    Ask(String),
}
