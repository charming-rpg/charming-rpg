//! The shapes the API sends of a map.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::{Area, Grid, Orientation, Point, Token};
use charming_rpg_dsl::model::{
    Coverage, GroundDef, RegionDef, SpaceUnitDef, SpaceWords, TerrainDef, TriggerOn,
};
use charming_rpg_dsl::paths::KnownMap;
use serde::{Deserialize, Serialize};

use crate::maps::{self, Known};
use crate::previews::measure_on;
use crate::sight::{Board, CellSet, Runs};
use crate::world::{EntityId, pair};
pub use charming_rpg_dsl::geometry::api::Edge;

use super::{barrier_line, wall_def};

/// A point, as the API writes one: `{"x": "3", "y": "4"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct At(#[serde(with = "pair")] pub Point);

/// A whole number written as text, as a game's values are (see Numbers in
/// docs/API.md), which reads text or a number.
mod as_text {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(n: &i64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&n.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either {
            Number(i64),
            Text(String),
        }
        match Either::deserialize(deserializer)? {
            Either::Number(n) => Ok(n),
            Either::Text(t) => t
                .parse()
                .map_err(|_| serde::de::Error::custom("a whole number, such as \"90\"")),
        }
    }
}

/// A map the viewer knows of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapListing {
    pub id: EntityId,
    pub name: String,
    /// `square`, `hex`, `measured` or `none`.
    pub grid: String,
    /// Whether their character is on it.
    pub here: bool,
    /// Where their character stands, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<At>,
}

/// A map's geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GridModel {
    None,
    Square {
        columns: u32,
        rows: u32,
        scale: Decimal,
    },
    Hex {
        columns: u32,
        rows: u32,
        scale: Decimal,
        /// `flat` or `pointy`.
        orientation: String,
    },
    Measured {
        width: Decimal,
        height: Decimal,
        step: Decimal,
    },
}

impl GridModel {
    pub(super) fn of(grid: &Grid) -> Self {
        match *grid {
            Grid::Square {
                columns,
                rows,
                scale,
            } => GridModel::Square {
                columns,
                rows,
                scale,
            },
            Grid::Hex {
                columns,
                rows,
                scale,
                orientation,
            } => GridModel::Hex {
                columns,
                rows,
                scale,
                orientation: match orientation {
                    Orientation::Flat => "flat",
                    Orientation::Pointy => "pointy",
                }
                .to_string(),
            },
            Grid::Measured {
                width,
                height,
                step,
            } => GridModel::Measured {
                width,
                height,
                step,
            },
        }
    }

    fn grid(&self) -> Option<Grid> {
        Some(match self {
            GridModel::None => return None,
            GridModel::Square {
                columns,
                rows,
                scale,
            } => Grid::Square {
                columns: *columns,
                rows: *rows,
                scale: *scale,
            },
            GridModel::Hex {
                columns,
                rows,
                scale,
                orientation,
            } => Grid::Hex {
                columns: *columns,
                rows: *rows,
                scale: *scale,
                orientation: if orientation == "flat" {
                    Orientation::Flat
                } else {
                    Orientation::Pointy
                },
            },
            GridModel::Measured {
                width,
                height,
                step,
            } => Grid::Measured {
                width: *width,
                height: *height,
                step: *step,
            },
        })
    }

    pub(super) fn kind(&self) -> &'static str {
        match self {
            GridModel::None => "none",
            GridModel::Square { .. } => "square",
            GridModel::Hex { .. } => "hex",
            GridModel::Measured { .. } => "measured",
        }
    }
}

/// A wall: through `points`, or along the `edges` of hex cells, each
/// `[q, r, side]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallModel {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<At>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Edge>,
    pub stops: Vec<String>,
    /// A wall of the map's tile sets it is drawn with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TokenBar {
    pub name: String,
    pub value: String,
    pub max: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TokenBadge {
    pub name: String,
    pub text: String,
}

fn on_the_ground(height: &Decimal) -> bool {
    *height == Decimal::ZERO
}

/// Something standing on a map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapToken {
    pub id: EntityId,
    pub name: String,
    pub label: String,
    /// In `#rrggbb`, if its `token` gives one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// `character`, `mob` or `scenery`.
    pub kind: String,
    /// Whether it is something which can be picked up and carried, not a
    /// creature: `scenery` of a kind some slot or container of the game
    /// holds, as an item lying there, so a client draws it as an item.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carriable: bool,
    /// Out of the fight, as its `token`'s `down` says, e.g. dead: drawn
    /// beneath the rest, and marked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub down: bool,
    pub size: Decimal,
    /// How far above the ground, as its `token`'s `height` says; left out
    /// when it is on the ground (see The `token` block in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "on_the_ground")]
    pub height: Decimal,
    pub at: At,
    /// Degrees, a game's value, so text, e.g. `"90"`.
    #[serde(with = "as_text")]
    pub facing: i64,
    /// The cells it covers, which on a measured map is only where it stands.
    pub cells: Vec<At>,
    /// Whether it is the viewer's own character.
    pub yours: bool,
    /// Whether a player has taken the seat it is the character of. Only
    /// the server knows, and tells the GM alone, so a seated character is
    /// told on the GM's map from the free seats (see Reading a map in
    /// docs/page/maps.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seated: bool,
    /// Whether the viewer's seat commands it, so may move it on its turn
    /// (see Commanded entities in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub commanded: bool,
    /// Whether a player with no character could not see it. Only the GM is
    /// sent anything for which this is true.
    pub hidden: bool,
    /// The senses which found it, where fog or layers are at work.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub found: Vec<String>,
    /// Its colour to those senses, where `appears` gives one.
    #[serde(skip_deserializing, skip_serializing_if = "BTreeMap::is_empty")]
    pub appears: BTreeMap<String, String>,
    #[serde(skip_deserializing)]
    pub bars: Vec<TokenBar>,
    #[serde(skip_deserializing)]
    pub badges: Vec<TokenBadge>,
    /// What it stops through its cells, if it says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<String>,
    /// By the character the viewer plays: whether that character cannot
    /// enter here, as worked out on the server, since it can read what is
    /// secret. Nothing for a viewer with no character.
    #[serde(default)]
    pub blocks: BTreeMap<EntityId, bool>,
    /// The same, for whether it cannot stop here.
    #[serde(default)]
    pub crowds: BTreeMap<EntityId, bool>,
}

/// Terrain, on cells or over an area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerrainModel {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A ground drawn on its cells where none is painted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
}

/// A ground of the map's tile sets, on the cells of it the viewer knows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroundModel {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
}

/// A zone the viewer is shown, on the cells of it they know: drawn under
/// tokens, and read by routes and reach in the browser (see Zones in docs/dsl/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneModel {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub cells: Vec<At>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terrain: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<String>,
}

/// A region the viewer may know of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionModel {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    pub visible: bool,
}

/// Something on a map which rules can change, drawn as a line with a circle
/// at its middle: through `points`, or along `edges` on a hex map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BarrierModel {
    pub id: EntityId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<At>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Edge>,
    pub stops: Vec<String>,
    /// Whether it is locked, as its `locked` says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Whether a player with no character could not see it.
    pub hidden: bool,
}

/// What waits in the GM's tray.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrayItem {
    pub id: EntityId,
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub kind: String,
    /// `map` for what is on this map with no position, and `off_map`.
    pub place: String,
    /// Whether it is a door or the like, drawn as a line.
    pub barrier: bool,
}

/// A note on a layer. Under fog an `area` becomes the known `cells` of it, so
/// that its shape says nothing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MarkModel {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<At>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// A layer the viewer may see. One they may not is not sent, or named.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayerModel {
    pub name: String,
    pub label: String,
    /// It shows in cells found by this sense. With none, in all known cells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<String>,
    /// As text, as numbers are. Only the page makes it a float, for drawing.
    pub opacity: Decimal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// Over tokens, instead of under them.
    pub above: bool,
    pub marks: Vec<MarkModel>,
    /// For the GM: whether a player with no character could see it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// For the GM: the picture it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Its picture, as far as this viewer may have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<LayerPicture>,
}

/// A layer's picture for a viewer: the tiles they may be sent, and if they
/// may have all of it, the whole thing (see Pictures on layers in docs/server/api-server.md).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayerPicture {
    /// What the world calls it, which is not for clients.
    #[serde(skip)]
    pub source: String,
    /// Its number in the world's pictures, once the server has found it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<u64>,
    pub across: u32,
    pub down: u32,
    /// The tiles they may be sent, as runs of their numbers.
    pub tiles: Runs,
    /// Whether every tile is theirs, so the whole picture can be fetched.
    pub whole: bool,
}

/// A sense a viewer has, and so may be told of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SenseModel {
    pub name: String,
    pub label: String,
}

/// What a viewer knows of a map's cells, where fog limits it. Cells are runs
/// of their numbers in `y`, then `x`, order: each a start and a length.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SightModel {
    /// Found now, by sense.
    pub visible: BTreeMap<String, Runs>,
    /// Found before and not now, by sense.
    pub remembered: BTreeMap<String, Runs>,
    /// Under their own characters, which are known whatever else is so.
    pub own: Runs,
    /// The senses named above, and only those.
    pub senses: Vec<SenseModel>,
}

/// A site, as a viewer is told of it. A player is told only of those found
/// and shown, and not where they lead, which going in tells them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteModel {
    pub name: String,
    pub at: At,
    pub icon: String,
    /// Its label, or the name of the map it leads to.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// For the GM: the map it leads to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<EntityId>,
    /// For the GM: whether the players know of it from the start, or the
    /// GM has said they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<bool>,
    /// For the GM: whether any of the players know of it now, found or
    /// told, for a client to draw one not yet found faint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known: Option<bool>,
    /// For the GM: whether players may see it once found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
}

/// A map as a viewer may see it. The module reads this, and what it has no
/// use for is not read, as it is held to a size (see Map previews in docs/page/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapModel {
    pub id: EntityId,
    pub name: String,
    pub version: u64,
    pub grid: GridModel,
    pub unit: String,
    pub units: String,
    /// The game's larger units of distance, smallest first, for saying one in
    /// words (see Larger units in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub larger: Vec<SpaceUnitDef>,
    /// `off`, `manual` or `sight`.
    pub fog: String,
    /// What they know of its cells. `None` is all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sight: Option<SightModel>,
    /// The light where nothing else gives any. The GM's alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Decimal>,
    /// The cost of each diagonal step along a line, repeating.
    pub diagonals: Vec<u64>,
    pub walls: Vec<WallModel>,
    pub barriers: Vec<BarrierModel>,
    pub terrain: Vec<TerrainModel>,
    pub regions: Vec<RegionModel>,
    /// The tile sets its grounds and walls are drawn from, lowest first
    /// (see Tile sets in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tilesets: Vec<String>,
    /// The ground of every cell painted with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// The look of a wall which names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_look: Option<String>,
    /// The grounds painted on the cells they know.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grounds: Vec<GroundModel>,
    /// The zones they are shown (see Zones in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<ZoneModel>,
    /// The sites they know of: for the GM, all (see Sites in docs/dsl/maps.md).
    /// Not read by the module, which works out routes, not sites.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<SiteModel>,
    /// Where coming out of this map leads, by that map's name, if a site
    /// leads here.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub way_out: Option<String>,
    /// Where a player may come out from, with `way_out`: the cells of the
    /// map's entries, which a player's character must stand on.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub way_out_at: Vec<Point>,
    pub tokens: Vec<MapToken>,
    /// Those the viewer may see, in the order drawn, later over earlier.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerModel>,
    /// Table talk, as far as it is for this viewer.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub drawings: Vec<crate::maps::Drawing>,
    /// Only the GM's is ever filled.
    #[serde(skip_deserializing)]
    pub tray: Vec<TrayItem>,
    /// For the GM: what they should know of this map.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Why any token could not be worked out, as for a view.
    #[serde(skip_deserializing)]
    pub errors: Vec<String>,
}

impl MapModel {
    /// What this says of the map: all a browser ever knows of it.
    pub fn known(&self) -> Known {
        let points = |cells: &[At]| cells.iter().map(|a| a.0).collect();
        let covers = |cells: &[At], area: &Option<Area>| match area {
            Some(area) => Coverage::Area(*area),
            None => Coverage::Cells(points(cells)),
        };
        Known {
            map: self.id,
            grid: self.grid.grid().unwrap_or(Grid::Square {
                columns: 0,
                rows: 0,
                scale: Decimal::ZERO,
            }),
            diagonals: self.diagonals.clone(),
            walls: self.walls.iter().map(wall_def).collect(),
            terrain: self
                .terrain
                .iter()
                .map(|t| TerrainDef {
                    name: t.name.clone(),
                    label: Some(t.label.clone()),
                    color: t.color.clone(),
                    ground: t.ground.clone(),
                    covers: covers(&t.cells, &t.area),
                    span: None,
                })
                .collect(),
            regions: self
                .regions
                .iter()
                .map(|r| RegionDef {
                    name: r.name.clone(),
                    label: Some(r.label.clone()),
                    covers: covers(&r.cells, &r.area),
                    visible: r.visible,
                    span: None,
                })
                .collect(),
            grounds: self
                .grounds
                .iter()
                .map(|g| GroundDef {
                    name: g.name.clone(),
                    covers: covers(&g.cells, &g.area),
                    span: None,
                })
                .collect(),
            tokens: self
                .tokens
                .iter()
                .map(|t| {
                    let token = Token {
                        height: t.height,
                        ..Token::grounded(t.at.0, t.size)
                    };
                    (t.id, token)
                })
                .collect(),
            barriers: self
                .barriers
                .iter()
                .map(|b| {
                    let (line, stops) = (barrier_line(b), b.stops.clone());
                    let entity = b.id;
                    maps::Barrier {
                        entity,
                        line,
                        stops,
                        locked: b.locked,
                        seen_as: None,
                    }
                })
                .collect(),
            token_stops: self
                .tokens
                .iter()
                .filter(|t| !t.stops.is_empty())
                .map(|t| (t.id, t.stops.clone()))
                .collect(),
            cells: self.known_cells(),
            unseen: BTreeSet::new(),
            zones: self
                .zones
                .iter()
                .map(|z| maps::KnownZone {
                    label: z.label.clone(),
                    color: z.color.clone(),
                    cells: z.cells.iter().map(|a| a.0).collect(),
                    terrain: z.terrain.clone(),
                    stops: z.stops.clone(),
                })
                .collect(),
        }
    }

    /// The cells this says are known, if it limits them.
    fn known_cells(&self) -> Option<BTreeSet<Point>> {
        let sight = self.sight.as_ref()?;
        let board = Board::of(self.grid.grid()?);
        let mut all = CellSet::from_runs(board.size(), &sight.own);
        for runs in sight.visible.values().chain(sight.remembered.values()) {
            all.union(&CellSet::from_runs(board.size(), runs));
        }
        Some(board.points(&all))
    }

    /// The map as `mover` finds its way round it, by what this says of each
    /// token. `None` if `mover` is not on it, or the map has no grid.
    pub fn for_mover(&self, mover: EntityId) -> Option<KnownMap> {
        let token = self.tokens.iter().find(|t| t.id == mover)?;
        let grid = self.grid.grid()?;
        let known = self.known();
        let mut blocked = BTreeSet::new();
        let mut crowded = BTreeSet::new();
        for other in self.tokens.iter().filter(|t| t.id != mover) {
            let cells = grid.footprint(Token::grounded(other.at.0, other.size));
            if other.blocks.get(&mover) == Some(&true) {
                blocked.extend(cells);
            } else if other.crowds.get(&mover) == Some(&true) {
                crowded.extend(cells);
            }
        }
        Some(KnownMap {
            grid,
            diagonals: self.diagonals.clone(),
            walls: known.walls_stopping(charming_rpg_dsl::model::STOPS_MOVE),
            blocked,
            crowded,
            size: token.size,
            cells: if matches!(grid, Grid::Measured { .. }) {
                None
            } else {
                known.step_cells(Token::grounded(token.at.0, token.size))
            },
        })
    }

    /// `measure`, for points and tokens on this map. `None` if a place is
    /// not on it.
    pub fn measure(&self, places: &[Place]) -> Option<Measured> {
        let known = self.known();
        let tokens = tokens_of(&known, places)?;
        measure_on(&known, &self.words(), &tokens)
    }

    /// The words the map says a distance in.
    pub fn words(&self) -> SpaceWords {
        SpaceWords {
            unit: self.unit.clone(),
            units: self.units.clone(),
            larger: self.larger.clone(),
        }
    }
}

/// Places as tokens, if each is on the map: a point takes up nothing.
pub(super) fn tokens_of(known: &Known, places: &[Place]) -> Option<Vec<Token>> {
    places
        .iter()
        .map(|place| match place {
            Place::Entity(id) => known.token(*id),
            Place::At(at) => known
                .grid
                .contains(at.0)
                .then_some(Token::grounded(at.0, Decimal::ZERO)),
        })
        .collect()
}

/// What stands on a map, on a `map` panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelToken {
    pub id: EntityId,
    pub name: String,
    pub at: At,
}

/// One cell of an answer to `reach`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReachCell {
    pub at: At,
    pub cost: Decimal,
    pub steps: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<At>,
    pub can_stop: bool,
    /// The whole route, only where following `previous` would give another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<Vec<At>>,
}

/// Where something can go by an action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReachModel {
    pub entity: EntityId,
    pub action: String,
    pub start: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Decimal>,
    /// On a measured map, which has no cells to give: the length of a step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Decimal>,
    pub cells: Vec<ReachCell>,
}

impl ReachModel {
    /// The route to a cell it can stop on, as a client works it out.
    pub fn route_to(&self, to: Point) -> Option<Vec<Point>> {
        let cell = |p: Point| self.cells.iter().find(|c| c.at.0 == p);
        let last = cell(to).filter(|c| c.can_stop)?;
        if let Some(route) = &last.route {
            return Some(route.iter().map(|a| a.0).collect());
        }
        let mut route = vec![to];
        let mut at = last;
        while let Some(previous) = at.previous {
            if previous.0 == self.start.0 {
                break;
            }
            route.push(previous.0);
            at = cell(previous.0)?;
        }
        route.reverse();
        last.previous.is_some().then_some(route)
    }
}

/// What the GM's overlay draws, which only the GM is sent (see The GM's overlay in docs/page/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayModel {
    /// What no player can see, by id.
    pub unseen: Vec<EntityId>,
    /// The cells the party knows, seen now, remembered, or under their own
    /// characters, as runs, for the GM's Fit. Left out where fog hides
    /// nothing, or no seat's character is on the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known: Option<Runs>,
    pub walls: Vec<WallModel>,
    pub barriers: Vec<BarrierModel>,
    pub regions: Vec<RegionModel>,
    pub terrain: Vec<TerrainModel>,
    /// Each cell's light, as runs for each level.
    pub light: BTreeMap<String, Runs>,
    /// Those who share sight, for resetting one.
    pub groups: Vec<String>,
    /// The game's senses, for a new layer.
    pub senses_known: Vec<SenseModel>,
    /// With `?senses=`, what each sense of that character finds now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub senses: Option<BTreeMap<String, Runs>>,
}

/// What a trigger watches for, as the page is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    Enter,
    Leave,
    Stop,
    Step,
    Turn,
    Sees,
    Action,
    TurnEnd,
    Appear,
}

impl From<TriggerOn> for TriggerKind {
    fn from(on: TriggerOn) -> Self {
        match on {
            TriggerOn::Enter => TriggerKind::Enter,
            TriggerOn::Leave => TriggerKind::Leave,
            TriggerOn::Stop => TriggerKind::Stop,
            TriggerOn::Step => TriggerKind::Step,
            TriggerOn::Turn => TriggerKind::Turn,
            TriggerOn::Sees => TriggerKind::Sees,
            TriggerOn::Action => TriggerKind::Action,
            TriggerOn::TurnEnd => TriggerKind::TurnEnd,
            TriggerOn::Appear => TriggerKind::Appear,
        }
    }
}

/// A trigger as the GM's list and overlay show it. Only the GM is sent these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerModel {
    pub id: u64,
    pub name: String,
    pub label: String,
    pub on: TriggerKind,
    /// What it watches, in words.
    pub place: String,
    /// The cells it reaches now, and where its pin goes.
    pub cells: Vec<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<At>,
    /// Who it is for, as Add a trigger says it: `Any character`, those in
    /// seats, `Any creature`, anyone of a type, the one it is for by name,
    /// or `Written`, a condition written in the text.
    pub who: String,
    /// `once`, `each` or `each_entity`.
    pub repeat: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub stop: bool,
    pub enabled: bool,
    pub spent: bool,
    /// Whether it does more than the page can write, so is only switched on
    /// and off there.
    pub written: bool,
    /// What it does beside its note and stop, in words, e.g. `A trap: A pit
    /// opens (DEX, DC 15, 2d6, bludgeoning, prone)`; none if it does
    /// nothing more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<String>,
    /// What Add a trigger chose, for Edit: for one the page could have made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<TriggerChosen>,
}

/// A trigger of a zone which would go off for someone walking onto its
/// cells, as the GM's drop asks about it (see Actions on the map in
/// docs/page/maps.md). Only the GM is sent these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneTriggerModel {
    /// What carries the zone.
    pub carrier: u64,
    /// `type.trigger`, as the Timeline names its firing.
    pub name: String,
    /// What the GM reads: the bearer's name.
    pub label: String,
    pub on: TriggerKind,
    /// The cells the zone covers now.
    pub cells: Vec<At>,
    pub stop: bool,
    /// What it does, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<String>,
}

/// A trigger's choices, as Add a trigger makes them (see Triggers in
/// docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerChosen {
    pub who: ChosenWho,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<ChosenDoes>,
}

/// Who sets a trigger off: `{"kind": "seats"}`, `{"kind": "entity",
/// "entity": 12}` or `{"kind": "entity_type", "entity_type": "creature"}`,
/// as a request sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChosenWho {
    Seats,
    Entity { entity: EntityId },
    EntityType { entity_type: String },
}

/// What a trigger does: `{"kind": "event", "event", "args"}`, `{"kind":
/// "move", "to": 12}`, `{"kind": "encounter", "encounter": name}` or
/// `{"kind": "end_scenario", "ending": name}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChosenDoes {
    Event {
        event: String,
        args: BTreeMap<String, crate::world::Value>,
    },
    Move {
        to: EntityId,
    },
    Encounter {
        encounter: String,
    },
    EndScenario {
        ending: String,
    },
}

/// One end of a measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Place {
    At(At),
    Entity(EntityId),
}

/// A distance by the game's rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measured {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<Decimal>,
    /// e.g. "35 feet"
    pub text: String,
}

/// Something an area takes in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub id: EntityId,
    pub name: String,
}

/// What an area would cover, of what the viewer can see.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AreaModel {
    /// Why that point cannot be chosen, if it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    pub cells: Vec<At>,
    pub entities: Vec<Seen>,
    /// What the game asks before it is taken, from the area's `ask` and who
    /// it catches, e.g. "Mira is in the blast. Cast anyway?". The server
    /// gives it; the browser's module does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

pub(super) fn at_all(points: &[Point]) -> Vec<At> {
    points.iter().copied().map(At).collect()
}
