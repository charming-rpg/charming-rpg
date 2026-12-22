//! Abilities, how they become ready and how they recover (see Abilities in
//! docs/engine/abilities.md).

use super::*;

/// An entity type's `ability` block: what makes it an Ability Kind (see
/// Abilities in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityDef {
    /// Who can have its abilities.
    pub holder: String,
    /// What the page calls the list, e.g. "Spells".
    pub label: Expr,
    /// Read on the ability: how many uses it has before a recovery, or
    /// `null` for no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<Expr>,
    /// Recoveries which give its uses back.
    pub recovers: Vec<String>,
    /// An action taken with one of its abilities sends
    /// `engine.action_started` as it begins (see Stopping an act in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub announces: bool,
    /// Without it, every ability of the kind which is held is ready.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready: Option<AbilityReadyDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// An Ability Kind's `ready` block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityReadyDef {
    /// What being ready is called, e.g. "Prepared".
    pub label: Expr,
    /// Read with `holder`: how many can be ready at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A `recovery` block, e.g. a long rest (see Recovery in docs/engine/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryDef {
    pub name: String,
    pub label: Expr,
    pub applies_to: String,
    /// Attributes set on each who recovers, in written order.
    pub refill: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
