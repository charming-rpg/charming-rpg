//! What a container holds, counted by size against its `capacity` (see
//! Sizes in docs/dsl/containers.md).

use super::{Eval, EvalError, Result, Scope};
use crate::world::{EntityId, Value};

/// A size or a capacity: a whole number, 0 or more.
fn whole(value: &Value, what: &str, span: Option<charming_rpg_dsl::diag::Span>) -> Result<u64> {
    let n = match value {
        Value::Number(n) => n.to_int().and_then(|n| u64::try_from(n).ok()),
        _ => None,
    };
    n.ok_or_else(|| {
        let said = match value {
            Value::Number(n) => n.to_string(),
            other => other.type_name().to_string(),
        };
        EvalError::new(
            span,
            format!("{what} must be a whole number, 0 or more, but is {said}"),
        )
    })
}

impl Eval<'_> {
    /// An entity's name for a message, which cannot itself fail.
    fn entity_name(&self, id: EntityId) -> String {
        self.name(id).unwrap_or_else(|_| "something".to_string())
    }

    /// How much of `holder`'s capacity `item` takes there: its `size`, or 1
    /// where the container says none.
    pub(crate) fn size_in(&self, parent: EntityId, holder: &str, item: EntityId) -> Result<u64> {
        let Some(entity) = self.world.entity(parent) else {
            return Ok(1);
        };
        let Some(size) = self
            .game
            .container_of(&entity.entity_type, holder)
            .and_then(|c| c.size.as_ref())
        else {
            return Ok(1);
        };
        let scope = Scope::new()
            .with("self", Value::Entity(parent))
            .with("each", Value::Entity(item));
        let value = self.eval(size, &scope)?;
        whole(
            &value,
            &format!("the `size` of {} in `{holder}`", self.entity_name(item)),
            size.span,
        )
    }

    /// The sum of the sizes of what a container holds.
    pub(crate) fn used_in(&self, parent: EntityId, holder: &str) -> Result<u64> {
        let mut total: u64 = 0;
        for e in self.world.held(parent, holder) {
            total = total.saturating_add(self.size_in(parent, holder, e.id)?);
        }
        Ok(total)
    }

    /// A container's `capacity`, if it says.
    pub(crate) fn capacity_in(&self, parent: EntityId, holder: &str) -> Result<Option<u64>> {
        let Some(entity) = self.world.entity(parent) else {
            return Ok(None);
        };
        let Some(capacity) = self
            .game
            .container_of(&entity.entity_type, holder)
            .and_then(|c| c.capacity.as_ref())
        else {
            return Ok(None);
        };
        let scope = Scope::new().with("self", Value::Entity(parent));
        let value = self.eval(capacity, &scope)?;
        whole(&value, "`capacity`", capacity.span).map(Some)
    }

    /// The other slots of `parent` which `item` fills as well as `holder`,
    /// where the slot says (see Filling several slots in docs/dsl/containers.md).
    pub(crate) fn spans_for(
        &self,
        parent: EntityId,
        holder: &str,
        item: EntityId,
    ) -> Result<Vec<String>> {
        let Some(entity) = self.world.entity(parent) else {
            return Ok(Vec::new());
        };
        let Some(spans) = self
            .game
            .slot_of(&entity.entity_type, holder)
            .and_then(|s| s.spans.as_ref())
        else {
            return Ok(Vec::new());
        };
        let scope = Scope::new()
            .with("self", Value::Entity(parent))
            .with("each", Value::Entity(item));
        let Value::List(items) = self.eval(spans, &scope)? else {
            return Err(EvalError::new(
                spans.span,
                format!("`spans` of `{holder}` must be a list of slot names"),
            ));
        };
        let mut also: Vec<String> = Vec::new();
        for i in items {
            let Value::String(name) = i else {
                return Err(EvalError::new(
                    spans.span,
                    format!("`spans` of `{holder}` must be a list of slot names, in quotes"),
                ));
            };
            if self.game.slot_of(&entity.entity_type, &name).is_none() {
                return Err(EvalError::new(
                    spans.span,
                    format!(
                        "`spans` of `{holder}` names `{name}`, and {} has no slot of that name",
                        self.entity_name(parent)
                    ),
                ));
            }
            if name != holder && !also.contains(&name) {
                also.push(name);
            }
        }
        Ok(also)
    }

    /// The labels of every slot `item` fills, the one it is located in first,
    /// when it fills more than one.
    pub(crate) fn fills_of(&self, item: EntityId) -> Vec<String> {
        let Some(here) = self.world.entity(item).and_then(|e| e.location.as_ref()) else {
            return Vec::new();
        };
        let (parent, Some(holder)) = (here.parent(), here.holder()) else {
            return Vec::new();
        };
        let Some(spread) = self
            .world
            .spans
            .get(&item)
            .filter(|s| s.parent == parent && s.holder == holder)
        else {
            return Vec::new();
        };
        let Some(parent) = self.world.entity(parent) else {
            return Vec::new();
        };
        std::iter::once(holder)
            .chain(spread.also.iter().map(String::as_str))
            .map(|slot| self.game.holder_label(&parent.entity_type, slot))
            .collect()
    }

    /// `used`, `capacity_of` and `over`, which read a container named by
    /// text (see Sizes in docs/dsl/containers.md).
    pub(super) fn size_call(
        &self,
        span: Option<charming_rpg_dsl::diag::Span>,
        builtin: charming_rpg_dsl::builtins::Builtin,
        values: &[Value],
    ) -> Result<Value> {
        use charming_rpg_dsl::builtins::Builtin as B;
        let name = builtin.name();
        let parent = match &values[0] {
            Value::Entity(id) => *id,
            Value::Null => return Ok(Value::Null),
            other => {
                return Err(EvalError::new(
                    span,
                    format!("`{name}` needs an entity, not {}", other.type_name()),
                ));
            }
        };
        let Value::String(holder) = &values[1] else {
            return Err(EvalError::new(
                span,
                format!(
                    "`{name}` needs the name of a container in quotes, e.g. `{name}(self, \"pack\")`"
                ),
            ));
        };
        let is_container = self
            .world
            .entity(parent)
            .is_some_and(|e| self.game.container_of(&e.entity_type, holder).is_some());
        if !is_container {
            return Err(EvalError::new(
                span,
                format!(
                    "{} has no container `{holder}`, so `{name}` cannot read it",
                    self.entity_name(parent)
                ),
            ));
        }
        let whole = |n: u64| i64::try_from(n).map_or(Value::Null, Value::whole);
        let used = self.used_in(parent, holder)?;
        let capacity = self.capacity_in(parent, holder)?;
        Ok(match builtin {
            B::Used => whole(used),
            B::CapacityOf => capacity.map_or(Value::Null, whole),
            _ => Value::Bool(capacity.is_some_and(|c| used > c)),
        })
    }
}
