//! Maps and what is on them: layers, marks, walls, terrain, regions and triggers
//! (see Maps in docs/dsl/maps.md).

use super::*;

/// What a `map` block says of a map with positions (see Maps in docs/engine/maps.md). A world
/// copies this when it is made, and goes on from its copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapDef {
    pub grid: Grid,
    /// The light where nothing else gives any.
    pub ambient: Decimal,
    pub fog: FogMode,
    /// Whether a player may drag their own token on it with no action,
    /// where the scenario or the game system says otherwise: a map whose
    /// distances pass time, such as a day's travel, says `false` (see Free
    /// move in docs/engine/maps.md). The GM's own switch overrides it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_move: Option<bool>,
    /// In the order they are drawn, later over earlier.
    pub layers: Vec<LayerDef>,
    pub entries: Vec<MapEntryDef>,
    pub walls: Vec<WallDef>,
    pub terrain: Vec<TerrainDef>,
    pub regions: Vec<RegionDef>,
    pub triggers: Vec<TriggerDef>,
    /// The tile sets its grounds and walls' looks are from, lowest first
    /// (see Tile sets in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tilesets: Vec<String>,
    /// The ground of every cell painted with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// The look of a wall which names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_look: Option<String>,
    /// Grounds painted on its cells, presentation alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grounds: Vec<GroundDef>,
    /// Places drawn on it which lead to other maps, in the order written,
    /// then added (see Sites in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<SiteDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// The icons a site may be drawn with, `pin` the default.
pub const SITE_ICONS: &[&str] = &[
    "city", "town", "village", "keep", "tower", "cave", "dungeon", "ruin", "temple", "camp",
    "lair", "pin",
];

/// A place on a map, drawn by a marker and its name, which leads to another
/// map (see Sites in docs/dsl/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteDef {
    pub name: String,
    /// Its cell.
    pub at: Point,
    /// The map going in takes them to, by its key.
    pub to: String,
    /// The map by its id, chosen on the page, as a map made in play may
    /// have no key. It goes before `to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_entity: Option<u64>,
    /// One of `SITE_ICONS`.
    pub icon: String,
    /// Its name, as shown. The map's name, if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// A line shown under its name, e.g. "Demon City".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Known to the players from the start, or since the GM said so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub found: bool,
    /// `false` for the GM alone, until the GM shows it.
    pub visible: bool,
    #[serde(default, skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A ground of a map's tile sets, on some of its cells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroundDef {
    pub name: String,
    pub covers: Coverage,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What players of a map are sent (see Who sees what in docs/engine/maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FogMode {
    Off,
    Manual,
    Sight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// A picture, relative to the scenario.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Another layer whose picture this uses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sense: Option<String>,
    /// Who may see it, besides the GM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    /// For drawing alone, from 0 to 1.
    pub opacity: Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<LayerFilter>,
    /// Over tokens, instead of under them.
    pub above: bool,
    pub marks: Vec<MarkDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerFilter {
    Grey,
}

/// A note on a layer, at a point or over an area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkDef {
    /// Its number on this map, from 1, so an edit can name it.
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Where something arriving on a map stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapEntryDef {
    /// The map they arrive from. Any, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub at: Point,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallDef {
    /// Its number on this map, from 1, so an edit can name it.
    pub id: u64,
    pub line: WallLine,
    /// `"move"`, the names of senses, and `"senses"` for all of them.
    pub stops: Vec<String>,
    /// A wall of the map's tile sets it is drawn with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What part of a map something covers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Coverage {
    Cells(Vec<Point>),
    Area(Area),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerrainDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A ground drawn on its cells where none is painted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<String>,
    pub covers: Coverage,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub covers: Coverage,
    /// `false` for the GM alone.
    pub visible: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What a trigger watches for (see Triggers in docs/engine/maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerOn {
    Enter,
    Leave,
    Stop,
    Step,
    Turn,
    Sees,
    Action,
    /// A turn ends there (see Zones in docs/dsl/maps.md).
    TurnEnd,
    /// A zone starts, for each one already in it: a zone's only.
    Appear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerRepeat {
    Once,
    Each,
    EachEntity,
    /// Each one at most once a turn, in a running Encounter (see Zones in docs/dsl/maps.md).
    EachTurn,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerWhere {
    Region(String),
    /// An area around an entity follows it, so this stays an expression.
    Area(Expr),
    /// Cells chosen on the page, which writes no expressions.
    Cells(Vec<Point>),
    /// Around an entity, by its id, chosen on the page.
    Around {
        entity: u64,
        range: Decimal,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerDef {
    /// Its number on this map, from 1, so an edit can name it.
    pub id: u64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub on: TriggerOn,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<TriggerWhere>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// The entity acted on, or seen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub repeat: TriggerRepeat,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind: Option<Expr>,
    pub stop: bool,
    /// What the player reads when `stop` stops them, in place of "Uugh stops."
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    /// The one entity it is for, by its id, chosen on the page.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who_entity: Option<u64>,
    /// `target` by its id, chosen on the page, as not everything has a key.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_entity: Option<u64>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
