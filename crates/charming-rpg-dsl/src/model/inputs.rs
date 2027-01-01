//! What an effect asks for, and how it selects: inputs, paths, points, areas,
//! selects and requirements (see Actions and Selectors in DSL.md).

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputDef {
    pub name: String,
    /// Where entities to choose from come from. `None` for an input the
    /// client gives, which `wants` says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<EntitySource>,
    /// A path, point or area, from the client (see Inputs from a client in docs/dsl/actions.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wants: Option<Wants>,
    /// What the player is asked.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    /// How each option is named, with `each` as the option.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option_label: Option<Expr>,
    /// A few words beside each option, with `each` as the option, e.g.
    /// "Neutral"; none where it gives "" or `null` (see Several inputs in
    /// DSL.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option_note: Option<Expr>,
    /// A question asked before an option is taken, with `each` as the
    /// option; none where it gives "" or `null` (see Several inputs in
    /// DSL.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option_ask: Option<Expr>,
    /// Exactly this many options, as a list (see Several inputs in
    /// DSL.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<Expr>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<Expr>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<Expr>,
    /// One option can be chosen more than once.
    #[serde(default)]
    pub repeat: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl InputDef {
    /// Whether it chooses a list of options, not one.
    pub fn several(&self) -> bool {
        self.count.is_some() || self.min.is_some() || self.max.is_some()
    }

    /// Whether it chooses one option from a list, so it can list an action.
    pub fn chooses_one(&self) -> bool {
        self.source.is_some() && self.wants.is_none() && !self.several()
    }

    /// The expressions it works out its options with, but for a `wants`:
    /// how many, its labels, and where the options come from.
    pub fn exprs(&self) -> Vec<&Expr> {
        let mut exprs: Vec<&Expr> = [
            &self.count,
            &self.min,
            &self.max,
            &self.label,
            &self.option_label,
            &self.option_note,
            &self.option_ask,
        ]
        .into_iter()
        .flatten()
        .collect();
        match &self.source {
            Some(EntitySource::Items(e)) => exprs.push(e),
            Some(EntitySource::Select(s)) => exprs.extend(s.exprs()),
            None => {}
        }
        exprs
    }
}

impl InputDef {
    /// Every expression it is worked out with, its `wants` too, to change.
    pub(crate) fn exprs_mut(&mut self) -> Vec<&mut Expr> {
        let mut out: Vec<&mut Expr> = [
            &mut self.count,
            &mut self.min,
            &mut self.max,
            &mut self.label,
            &mut self.option_label,
            &mut self.option_note,
            &mut self.option_ask,
        ]
        .into_iter()
        .flatten()
        .collect();
        match &mut self.source {
            Some(EntitySource::Items(e)) => out.push(e),
            Some(EntitySource::Select(s)) => out.extend(
                [
                    &mut s.inside,
                    &mut s.area,
                    &mut s.visible_to,
                    &mut s.filter,
                    &mut s.exclude,
                    &mut s.order_by,
                    &mut s.descending,
                    &mut s.limit,
                ]
                .into_iter()
                .flatten(),
            ),
            None => {}
        }
        match &mut self.wants {
            Some(Wants::Path(p)) => out.extend(
                [&mut p.limit, &mut p.cost, &mut p.through]
                    .into_iter()
                    .flatten(),
            ),
            Some(Wants::Point(p)) => out.extend(
                [&mut p.from, &mut p.range, &mut p.filter]
                    .into_iter()
                    .flatten(),
            ),
            Some(Wants::Area(a)) => {
                out.push(&mut a.shape);
                out.extend(
                    [&mut a.from, &mut a.range, &mut a.ask]
                        .into_iter()
                        .flatten(),
                );
            }
            None => {}
        }
        out
    }
}

/// What an action asks of a client, other than an entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Wants {
    Path(PathDef),
    Point(PointDef),
    Area(AreaDef),
}

impl Wants {
    /// Its name, as a client is told.
    pub fn kind(&self) -> &'static str {
        match self {
            Wants::Path(_) => "path",
            Wants::Point(_) => "point",
            Wants::Area(_) => "area",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathDef {
    /// The most it can cost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Expr>,
    /// What one step costs, with `each` as the step. Its distance, if it
    /// does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<Expr>,
    /// False refuses a route past what is known to block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through: Option<Expr>,
    /// What its cost counts: `"time"`, in the game's units of time, for a
    /// client to say a route's cost as time; a distance, as the map's units
    /// say it, if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counts: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PointDef {
    /// Where `range` counts from. The actor, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Expr>,
    /// A condition on `each`, what stands there, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AreaDef {
    /// The area, with `each` as the point chosen.
    pub shape: Expr,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Expr>,
    /// `"sight"` or `"move"`: what must be clear from `from` to the point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// What cuts a place off from where the area starts, which it then does
    /// not cover: `"move"` or senses, where every one of them is stopped.
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
    /// A question asked before the area is taken, with `caught` as the
    /// creatures it catches, as the viewer knows of them; none where it
    /// gives "" or `null` (see Inputs from a client in docs/dsl/actions.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Where a list of entities comes from: an expression giving a list (or a
/// single entity, or null), or a selector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntitySource {
    Items(Expr),
    Select(Box<SelectDef>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectDef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// `in`: only what is located in this entity. Stored as `within`, the name
    /// it had before `within` meant an area.
    #[serde(rename = "within")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside: Option<Expr>,
    /// `within`: only what is inside this area on a map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Expr>,
    /// What leaves out anything cut off from the area's origin: `"move"`, or
    /// a sense.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_by: Option<String>,
    /// Only what this entity can perceive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_to: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_by: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descending: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl SelectDef {
    /// Its expressions, for what they read.
    pub fn exprs(&self) -> Vec<&Expr> {
        [
            &self.inside,
            &self.area,
            &self.visible_to,
            &self.filter,
            &self.exclude,
            &self.order_by,
            &self.descending,
            &self.limit,
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl Wants {
    /// Its expressions, for what they read.
    pub fn exprs(&self) -> Vec<&Expr> {
        match self {
            Wants::Path(p) => [&p.limit, &p.cost, &p.through]
                .into_iter()
                .flatten()
                .collect(),
            Wants::Point(p) => [&p.from, &p.range, &p.filter]
                .into_iter()
                .flatten()
                .collect(),
            Wants::Area(a) => {
                let mut out = vec![&a.shape];
                out.extend([&a.from, &a.range, &a.ask].into_iter().flatten());
                out
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequireDef {
    pub condition: Expr,
    pub reason: Expr,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
