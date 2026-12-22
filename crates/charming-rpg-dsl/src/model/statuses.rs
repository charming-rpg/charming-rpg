//! Statuses: what they stack with, how they are sustained and when they end (see
//! Statuses in docs/dsl/statuses.md).

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StackingDef {
    pub name: String,
    pub combine: Combine,
    /// Read on the entity whose number it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A kind of effort a source keeps up, e.g. concentration (see Sustaining in
/// DSL.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SustainDef {
    pub name: String,
    /// What can sustain it.
    pub applies_to: String,
    /// What the page calls it.
    pub label: Expr,
    /// How many uses at once, read on the source. None is no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Expr>,
    pub when_full: WhenFull,
    /// Read on the source at the end of a Pass: when false, all of its uses
    /// of this kind end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub while_true: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What one more use than a sustain's limit does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhenFull {
    EndOldest,
    /// The source chooses which to end, through a Prompt.
    Choose,
    /// The action is refused.
    Refuse,
}

/// An event which ends an instance of a status (see How one ends in
/// DSL.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndsOnDef {
    pub event: String,
    /// Whose event: sent to the instance's target or its source.
    pub of: Whose,
    /// Lets the end of a turn already going pass first.
    #[serde(default)]
    pub next: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// One end of an instance of a status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whose {
    Target,
    Source,
}

/// A status on an entity, which may change what its values read as, for a
/// while (see Statuses in docs/engine/statuses.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusDef {
    pub name: String,
    /// What the page calls it.
    pub label: Expr,
    pub applies_to: String,
    /// A new status in a group ends the one already there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The statuses it includes, so `has_status` asking for one of them is
    /// true of it, e.g. paralyzed counts as incapacitated (see Lists of
    /// statuses, and `counts_as` in MVP36.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counts_as: Vec<String>,
    /// Statuses which cannot start on its target while it lasts (see
    /// Immunity in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refuses: Vec<String>,
    /// What must hold for it to start, asked of each start in order (see
    /// Immunity in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub require: Vec<RequireDef>,
    /// What the same status does when it lands again on the same target.
    #[serde(default)]
    pub repeat: Repeat,
    /// The most `stacks`, or instances, `repeat` allows.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u64>,
    /// With `"separate"`, how many each source may have.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_source: Option<u64>,
    /// How many times it can be used, in rolls, before it ends.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charges: Option<u64>,
    /// Ends it when true, checked at the end of each Pass, as a `becomes`
    /// is (see How one ends in docs/dsl/statuses.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<Expr>,
    /// Events which end it, the first to happen.
    #[serde(default)]
    pub ends_on: Vec<EndsOnDef>,
    /// What players read of it, on pointing at it.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Expr>,
    /// One the GM starts by hand often, as a game's conditions are, which
    /// the GM's list puts first (see Statuses in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub condition: bool,
    /// One whose target cannot act while it lasts (see Who cannot act in
    /// docs/dsl/entity-types.md), whatever its type's `acts` says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stops_acting: bool,
    /// Its own roll modifiers, active while it lasts, for its target.
    #[serde(default)]
    pub roll_modifiers: Vec<RollModifierDef>,
    /// Who is told it is there. Everyone, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    /// Attributes replaced, each worked out when read.
    pub values: Vec<(String, Expr)>,
    /// What it adds to numbers of its target (see Bonuses and final values in docs/dsl/statuses.md).
    #[serde(default)]
    pub bonuses: Vec<BonusDef>,
    /// Numbers set after every bonus, which nothing raises (see Bonuses and final values
    /// in docs/dsl/statuses.md).
    #[serde(default)]
    pub finals: Vec<(String, Expr)>,
    /// Attributes the status holds for itself, with what they start as.
    pub stores: Vec<(String, Expr)>,
    /// What the effect which starts it gives it, each by its name, kept by
    /// its instance and read as `instance.<name>` (see A status's own
    /// params in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<ParamDef>,
    /// Slots and containers which read as empty.
    pub closes: Vec<String>,
    /// Holds its target where it is: no move takes it away, and this text,
    /// read on the target, is why (see Held in place in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<Expr>,
    /// The definition of the item which carries it, made when it is started
    /// by hand or by an effect, and removed as it ends (see Carried as an
    /// item in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_by: Option<String>,
    /// The slot or container of its target which the item goes in. A
    /// target with none takes the bare status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried_in: Option<String>,
    /// Actions it takes away.
    pub removes: Vec<String>,
    /// Actions it gives.
    pub adds: Vec<String>,
    pub on_start: StatusHookDef,
    pub on_end: StatusHookDef,
    /// An area around its target, while it lasts (see Zones in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<ZoneDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl StatusDef {
    /// Whether the status holds `name` for itself, in its `stores`. What it
    /// counts for itself, its `stacks` and `charges`, it keeps beside them,
    /// and they are not its target's.
    pub fn keeps(&self, name: &str) -> bool {
        self.stores.iter().any(|(n, _)| n == name)
    }
}

/// What happens as a status starts or ends.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatusHookDef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
}
