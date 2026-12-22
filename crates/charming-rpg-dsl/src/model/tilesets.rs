//! Tile sets: grounds and walls to draw a map with (see Tile sets in
//! DSL.md). A world keeps only the names a map gives; a set is read from the
//! content folder when it is asked for, as a theme's files are.

use super::*;

/// A `tileset` block, from `tilesets/<name>/tileset.charmrpg`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TilesetDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// An SPDX identifier, e.g. `CC0-1.0`; or each ground's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// In `order`, lowest first.
    pub grounds: Vec<TileGroundDef>,
    pub walls: Vec<TileWallDef>,
    /// The folder it was read from, for its pictures; empty when read from
    /// memory.
    #[serde(skip)]
    pub dir: String,
    #[serde(skip)]
    pub span: Option<Span>,
}

/// A ground: a seamless picture drawn as a fill across the cells it is on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileGroundDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Files of the set's folder, the variants; the first is drawn.
    pub images: Vec<String>,
    /// How many cells one picture covers.
    pub span_cells: u32,
    /// Whether it may be turned and mirrored.
    pub turn: bool,
    /// `#rrggbb`, where pictures are not drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit: Option<String>,
}

/// A picture a wall can be drawn with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileWallDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub image: String,
    /// A fraction of a cell, above 0 and at most 1.
    pub width: Decimal,
    /// How many cells one picture covers.
    pub span_cells: u32,
}

impl TilesetDef {
    pub fn ground(&self, name: &str) -> Option<&TileGroundDef> {
        self.grounds.iter().find(|g| g.name == name)
    }

    pub fn wall(&self, name: &str) -> Option<&TileWallDef> {
        self.walls.iter().find(|w| w.name == name)
    }
}
