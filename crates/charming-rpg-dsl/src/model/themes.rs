//! Themes: the stylesheets and pictures which say how a sheet looks (see Themes
//! in docs/dsl/sheets.md).

use super::*;

/// A theme: a stylesheet and pictures which say how a sheet looks, with what
/// it extends folded in. Its files are served from the content folder, as
/// art is; only their names are kept here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeDef {
    pub name: String,
    /// The themes whose stylesheets apply, the furthest it extends first,
    /// itself last.
    pub chain: Vec<ThemeHome>,
    pub shapes: Vec<ThemeShape>,
    pub marks: Vec<ThemeMark>,
    pub sources: Vec<ThemeSource>,
    /// The SVG files it has, by name, each with the theme it is in, and the
    /// ids of its elements, for a figure's anchors.
    pub pictures: Vec<ThemePicture>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Where a theme's files are: a shared theme in `content/themes/<name>`, or
/// a game system's own, in its `theme` folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeHome {
    pub theme: String,
    /// The game system it is in, or none for a shared theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Its stylesheet, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeShape {
    pub name: String,
    pub image: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeMark {
    pub name: String,
    pub label: String,
    /// A picture, as `file.svg#id`, or none for the theme's CSS to draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}

/// A colour for where things came from, by the type of entity they came
/// from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeSource {
    pub name: String,
    pub entity_type: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemePicture {
    pub file: String,
    /// The theme it is in, and that theme's game system, if it has one.
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    /// Its `viewBox`, to draw over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_box: Option<String>,
}
