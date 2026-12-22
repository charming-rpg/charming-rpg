//! Lists of entities: `select`, its area, what a viewer knows of, and its order.

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::geometry::{Area, Grid, Measure, Token};
use charming_rpg_dsl::model::SelectDef;
use charming_rpg_dsl::paths::clear_between;

use crate::maps;
use crate::world::{EntityId, Location, Value};

use super::{ABILITIES, Eval, EvalError, Result, Scope};

impl<'a> Eval<'a> {
    /// An expression giving a list of entities, a single entity, or null.
    pub(super) fn entities(&self, e: &Expr, scope: &Scope) -> Result<Vec<EntityId>> {
        let items = match self.eval(e, scope)? {
            Value::Null => Vec::new(),
            Value::List(items) => items,
            single @ Value::Entity(_) => vec![single],
            other => {
                return Err(EvalError::new(
                    e.span,
                    format!("expected entities, but this is {}", other.type_name()),
                ));
            }
        };
        items
            .into_iter()
            .filter(|v| *v != Value::Null)
            .map(|v| match v {
                Value::Entity(id) => Ok(id),
                other => Err(EvalError::new(
                    e.span,
                    format!(
                        "expected entities, but the list contains {}",
                        other.type_name()
                    ),
                )),
            })
            .collect()
    }

    pub fn select(&self, s: &SelectDef, scope: &Scope) -> Result<Vec<EntityId>> {
        // In an entity, or among a list, as a container reads (see A
        // selector `in` a container in MVP36.md)
        let mut among: Option<std::collections::BTreeSet<EntityId>> = None;
        let within = match &s.inside {
            Some(e) => match self.eval(e, scope)? {
                Value::Entity(id) => Some(Some(id)),
                Value::Null => Some(None),
                Value::List(items) => {
                    let mut ids = std::collections::BTreeSet::new();
                    for item in items {
                        match item {
                            Value::Entity(id) => {
                                ids.insert(id);
                            }
                            other => {
                                return Err(EvalError::new(
                                    e.span,
                                    format!(
                                        "`in` a list needs entities, not {}",
                                        other.type_name()
                                    ),
                                ));
                            }
                        }
                    }
                    among = Some(ids);
                    None
                }
                other => {
                    return Err(EvalError::new(
                        e.span,
                        format!(
                            "`in` needs an entity, or a container's list, not {}",
                            other.type_name()
                        ),
                    ));
                }
            },
            None => None,
        };
        let inside_area = s
            .area
            .as_ref()
            .map(|e| self.area_clause(e, s, scope))
            .transpose()?;
        let seer = match &s.visible_to {
            Some(e) => Some(self.eval(e, scope)?),
            None => None,
        };
        let seer_map = match &seer {
            Some(Value::Entity(id)) => self.world.map_of(self.game, *id),
            _ => None,
        };
        let field = seer_map
            .map(|m| crate::sight::Field::new(self, m))
            .transpose()?
            .flatten();
        let mut chosen = Vec::new();
        // Instances are met by asking for a status (see Instances in docs/engine/statuses.md).
        let asks_for_statuses = s.from.as_ref().is_some_and(|t| {
            self.game.entity_type(t).is_some_and(|t| t.status)
                || (ABILITIES && self.game.ability_of(t).is_some())
        });
        for entity in &self.world.entities {
            if entity.is_instance() && !asks_for_statuses {
                continue;
            }
            if self.unseen(entity.id) {
                continue;
            }
            if let Some(from) = &s.from
                && !self.game.is_a(&entity.entity_type, from)
            {
                continue;
            }
            if let Some(within) = within {
                let parent = entity.location.as_ref().map(Location::parent);
                if within.is_none() || parent != within {
                    continue;
                }
            }
            if among.as_ref().is_some_and(|ids| !ids.contains(&entity.id)) {
                continue;
            }
            if let Some(clause) = &inside_area
                && !self.in_area(clause.as_ref(), entity.id)?
            {
                continue;
            }
            if let Some(seer) = &seer
                && !self.finds(seer, field.as_ref(), entity.id)?
            {
                continue;
            }
            let inner = scope.clone().with("each", Value::Entity(entity.id));
            if let Some(f) = &s.filter
                && !self.condition(f, &inner)?
            {
                continue;
            }
            if let Some(x) = &s.exclude
                && self.entities(x, &inner)?.contains(&entity.id)
            {
                continue;
            }
            chosen.push(entity.id);
        }
        self.ordered(chosen, s, scope)
    }

    /// `within` of a selector, worked out once for all its candidates. An
    /// area of `null`, or on no map, takes in nothing.
    fn area_clause(&self, e: &Expr, s: &SelectDef, scope: &Scope) -> Result<Option<AreaClause>> {
        let area = match self.eval(e, scope)? {
            Value::Area(area) => area,
            Value::Null => return Ok(None),
            other => {
                return Err(EvalError::new(
                    e.span,
                    format!("`within` needs an area, not {}", other.type_name()),
                ));
            }
        };
        let map = self.map_in_scope(scope);
        let Some(on) = map.and_then(|m| Some((m, self.world.maps.get(&m)?))) else {
            return Ok(None);
        };
        let walls = match &s.blocked_by {
            Some(what) => Some(self.walls_of(on.0, what)?),
            None => None,
        };
        Ok(Some(AreaClause {
            area,
            map: on.0,
            grid: on.1.def.grid,
            walls,
        }))
    }

    /// Whether an entity is inside a `within`, and not cut off from its
    /// origin by `blocked_by`.
    pub(super) fn in_area(&self, clause: Option<&AreaClause>, id: EntityId) -> Result<bool> {
        let Some(clause) = clause else {
            return Ok(false);
        };
        if self.world.map_of(self.game, id) != Some(clause.map) {
            return Ok(false);
        }
        let Some(at) = self.world.position(id) else {
            return Ok(false);
        };
        let token = Token::grounded(at, maps::token_size(self, id)?);
        let measure = Measure {
            grid: clause.grid,
            diagonals: self.game.diagonals(),
        };
        let cells = clause.grid.footprint(token);
        if !cells
            .iter()
            .any(|c| measure.covers(&clause.area, *c) == Some(true))
        {
            return Ok(false);
        }
        let Some(walls) = &clause.walls else {
            return Ok(true);
        };
        let origin = Token::grounded(clause.area.origin(), Decimal::ZERO);
        Ok(clear_between(&clause.grid, walls, origin, token))
    }

    /// `visible_to`: whether `seer` finds an entity by any of its senses. A
    /// map with no positions has no lines, so being on it is enough.
    fn finds(
        &self,
        seer: &Value,
        field: Option<&crate::sight::Field>,
        id: EntityId,
    ) -> Result<bool> {
        let Value::Entity(seer) = *seer else {
            return Ok(false);
        };
        let map = self.world.map_of(self.game, seer);
        let unseen = self.asking_after(seer);
        if unseen || map.is_none() || map != self.world.map_of(self.game, id) {
            return Ok(false);
        }
        match field {
            Some(field) => self.known_finds(map, id, field, seer, None),
            None => Ok(true),
        }
    }

    /// Whether `seer` finds `id`, as far as what is taken as known says.
    pub(super) fn known_finds(
        &self,
        map: Option<EntityId>,
        id: EntityId,
        field: &crate::sight::Field,
        seer: EntityId,
        sense: Option<&str>,
    ) -> Result<bool> {
        if let Some(known) = map.and_then(|m| self.known_of(m))
            && known.token(id).is_none()
        {
            return Ok(false);
        }
        field.perceives(seer, id, sense)
    }

    /// `perceives(a, b)`, and by one sense with a third argument.
    /// Whether one entity finds another, by any sense.
    pub(crate) fn seer_finds(&self, seer: EntityId, target: EntityId) -> Result<bool> {
        let values = [Value::Entity(seer), Value::Entity(target)];
        Ok(self.perceives(None, &values)? == Value::Bool(true))
    }

    /// Each item of a list with what `key` gives for it, as `each`, for
    /// `sort_by`, `min_by` and `max_by`, which order as a selector's
    /// `order_by` does (see `sort_by`, `min_by` and `max_by` in MVP36.md).
    pub(crate) fn keyed(
        &self,
        name: &str,
        items: &[Value],
        key: &Expr,
        scope: &Scope,
    ) -> Result<Vec<(OrderKey, Value)>> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let inner = scope.clone().with("each", item.clone());
            let k = match self.eval(key, &inner)? {
                Value::Null => OrderKey::Nothing,
                Value::Number(n) => OrderKey::Number(n),
                Value::String(text) => OrderKey::Text(text),
                other => {
                    return Err(EvalError::new(
                        key.span,
                        format!(
                            "`{name}` orders by a number or text, not {}",
                            other.type_name()
                        ),
                    ));
                }
            };
            out.push((k, item.clone()));
        }
        Ok(out)
    }

    /// `order_by`, `descending` and `limit`. Ties stay in creation order,
    /// and what gives `null` goes last.
    pub(super) fn ordered(
        &self,
        mut chosen: Vec<EntityId>,
        s: &SelectDef,
        scope: &Scope,
    ) -> Result<Vec<EntityId>> {
        if let Some(e) = &s.order_by {
            let descending = match &s.descending {
                Some(d) => self.condition(d, scope)?,
                None => false,
            };
            let mut keyed = Vec::with_capacity(chosen.len());
            for id in chosen {
                let inner = scope.clone().with("each", Value::Entity(id));
                let key = match self.eval(e, &inner)? {
                    Value::Null => OrderKey::Nothing,
                    Value::Number(n) => OrderKey::Number(n),
                    Value::String(text) => OrderKey::Text(text),
                    other => {
                        return Err(EvalError::new(
                            e.span,
                            format!(
                                "`order_by` needs a number or text, not {}",
                                other.type_name()
                            ),
                        ));
                    }
                };
                keyed.push((key, id));
            }
            keyed.sort_by(|(a, _), (b, _)| match (a, b) {
                (OrderKey::Nothing, OrderKey::Nothing) => std::cmp::Ordering::Equal,
                (OrderKey::Nothing, _) => std::cmp::Ordering::Greater,
                (_, OrderKey::Nothing) => std::cmp::Ordering::Less,
                _ if descending => b.cmp(a),
                _ => a.cmp(b),
            });
            chosen = keyed.into_iter().map(|(_, id)| id).collect();
        }
        if let Some(e) = &s.limit {
            let most = match self.eval(e, scope)? {
                Value::Number(n) => n.to_int().and_then(|n| usize::try_from(n).ok()),
                _ => None,
            };
            let most = most
                .ok_or_else(|| EvalError::new(e.span, "`limit` needs a whole number, 0 or more"))?;
            chosen.truncate(most);
        }
        Ok(chosen)
    }
}

/// `within` of a selector, as worked out.
pub(super) struct AreaClause {
    pub(super) area: Area,
    pub(super) map: EntityId,
    pub(super) grid: Grid,
    /// What cuts things off from the area's origin, if anything can.
    pub(super) walls: Option<Vec<charming_rpg_dsl::geometry::Segment>>,
}

/// What a selector's `order_by` gave. Numbers come before text, and
/// nothing after both.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OrderKey {
    Number(Decimal),
    Text(String),
    Nothing,
}
