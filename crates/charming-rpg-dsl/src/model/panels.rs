//! Panels and views of what a game system shows the GM (see Panels in docs/dsl/views.md).

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelKind {
    /// A map, in the middle of the page (see Maps in docs/engine/maps.md).
    Map,
    Attributes,
    Summary,
    EntityList,
    Actions,
    Log,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelDef {
    pub name: String,
    pub kind: PanelKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Expr>,
    pub lists: Vec<PanelListDef>,
    /// Who can see it (see Visibility in docs/engine/visibility.md). Everyone, if it does not say.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actor: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
    /// Shown over a map, where a client has one.
    pub above_map: bool,
    /// The map a `map` panel shows.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelListDef {
    pub label: String,
    pub source: EntitySource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewDef {
    pub name: String,
    /// Its name as the game says it where views are offered; its name
    /// spoken if there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject_type: Option<String>,
    /// Who can see it (see Visibility in docs/engine/visibility.md). Everyone, if it does not say.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    pub panels: Vec<String>,
    /// The sheet it shows, in place of panels (see Sheets in docs/dsl/sheets.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
