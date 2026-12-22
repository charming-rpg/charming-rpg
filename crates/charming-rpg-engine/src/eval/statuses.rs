//! What statuses do to a value as it is read: which instances count, what they
//! give and close, and who is immune.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::model::{ActionDef, BlockKind, StatusDef};

use crate::world::{Entity, EntityId, Instance, Value};

use super::{Eval, EvalError, Immunity, Instances, Result, STATUSES_RUN, Scope};

impl<'a> Eval<'a> {
    /// Whether `id` is immune to status `status`, and why: it, or a status it
    /// counts as, is in its type's `immune_to`, or in the `refuses` of a
    /// status it has (see Immunity in docs/dsl/statuses.md).
    pub fn immunity(&self, id: EntityId, status: &str) -> Result<Option<Immunity>> {
        let Some(entity) = self.world.entity(id) else {
            return Ok(None);
        };
        for given in self.game.immune_to_of(&entity.entity_type) {
            let items = match self.eval(given, &Scope::of_self(Some(id)))? {
                Value::List(items) => items,
                Value::Null => continue,
                other => {
                    return Err(EvalError::new(
                        given.span,
                        format!(
                            "`immune_to` must give statuses, but gave {}",
                            other.type_name()
                        ),
                    ));
                }
            };
            for item in items {
                if let Value::Block {
                    kind: BlockKind::Status,
                    name,
                } = item
                    && self.game.status_counts_as(status, &name)
                {
                    return Ok(Some(Immunity::Immune { to: name }));
                }
            }
        }
        for (instance, def) in self.instances(id) {
            if let Some(refused) = def
                .refuses
                .iter()
                .find(|r| self.game.status_counts_as(status, r))
            {
                return Ok(Some(Immunity::KeptOff {
                    by: instance.status.clone(),
                    refused: refused.clone(),
                }));
            }
        }
        Ok(None)
    }

    /// Whether no status is on anything, so none is on `id`, as `instances`
    /// reads it.
    pub(super) fn no_instances(&self, id: EntityId) -> bool {
        crate::reads::read_contents(id);
        self.world.instances.quietly().is_empty()
    }

    /// The instances over an entity, lowest first, in the order they started
    /// (see Statuses in docs/dsl/statuses.md). An instance whose block has gone counts for nothing.
    pub fn instances(&self, id: EntityId) -> Vec<(&'a Instance, &'a StatusDef)> {
        self.instance_list(id).to_vec()
    }

    /// The instances over an entity, as `instances`, shared rather than copied.
    fn instance_list(&self, id: EntityId) -> Instances<'a> {
        if !STATUSES_RUN {
            return Rc::from([]);
        }
        // Those on `id` alone are read, so a page which reads them is built
        // again only when they change (see `World::changes`)
        crate::reads::read_contents(id);
        let instances: &'a [Instance] = self.world.instances.quietly();
        let game = self.game;
        let cached = self.by_entity.get_or_init(|| {
            let mut by_target: BTreeMap<EntityId, Vec<(&'a Instance, &'a StatusDef)>> =
                BTreeMap::new();
            for l in instances {
                if let Some(def) = game.status(&l.status) {
                    by_target.entry(l.target).or_default().push((l, def));
                }
            }
            by_target
                .into_iter()
                .map(|(id, l)| (id, Rc::from(l)))
                .collect()
        });
        cached.get(&id).map_or_else(|| Rc::from([]), Rc::clone)
    }

    /// What the instances make of an attribute, or `None` if they all keep it.
    /// The top instance which mentions it decides, and `under` in its `values`
    /// reads only the instances below it.
    pub(crate) fn status_value(
        &self,
        span: Option<Span>,
        id: EntityId,
        attr: &str,
    ) -> Result<Option<Value>> {
        if !STATUSES_RUN || self.no_instances(id) {
            return Ok(None);
        }
        let instances = self.counting(id);
        for (at, (instance, def)) in instances.iter().enumerate().rev() {
            let stored = self.world.entity(instance.id).map(|e| &e.stored);
            if def.keeps(attr)
                && let Some(v) = stored.and_then(|s| s.get(attr))
            {
                return Ok(Some(v.clone()));
            }
            if let Some((_, value)) = def.values.iter().find(|(name, _)| name == attr) {
                let scope = Scope::new().with("under", Value::Entity(id));
                return self
                    .with_ceiling(id, at, || self.deeper(span, || self.eval(value, &scope)))
                    .map(Some);
            }
        }
        Ok(None)
    }

    /// The instances which count now, lowest first.
    pub(super) fn counting(&self, id: EntityId) -> Instances<'a> {
        let instances = self.instance_list(id);
        let ceilings = self.ceilings.borrow();
        match ceilings.iter().rev().find(|c| c.0 == id) {
            Some((_, ceiling)) if *ceiling < instances.len() => Rc::from(&instances[..*ceiling]),
            _ => instances,
        }
    }

    /// Whether an instance closes a slot or container of an entity.
    pub(crate) fn closed(&self, id: EntityId, holder: &str) -> bool {
        STATUSES_RUN
            && !self.no_instances(id)
            && self
                .counting(id)
                .iter()
                .any(|(_, def)| def.closes.iter().any(|c| c == holder))
    }

    /// Whether an entity is in something closed. It stays there, and counts
    /// for nothing until it opens.
    pub(crate) fn put_away(&self, entity: &Entity) -> bool {
        entity.location.as_ref().is_some_and(|l| {
            l.holder()
                .is_some_and(|holder| self.closed(l.parent(), holder))
        })
    }

    /// Whether an entity cannot act now: its type's `acts` is false (see Who
    /// cannot act in docs/dsl/entity-types.md). One whose type has none always can.
    pub(crate) fn cannot_act(&self, id: EntityId) -> Result<bool> {
        if !self.stopping(id).is_empty() {
            return Ok(true);
        }
        let Some(acts) = self
            .world
            .entity(id)
            .and_then(|e| self.game.acts_of(&e.entity_type))
        else {
            return Ok(false);
        };
        Ok(!self.condition(acts, &Scope::of_self(Some(id)))?)
    }

    /// The statuses on an entity which stop it acting, in the order they
    /// started (a status with `stops_acting`).
    pub(crate) fn stopping(&self, id: EntityId) -> Vec<(&'a Instance, &'a StatusDef)> {
        self.instance_list(id)
            .iter()
            .filter(|(_, def)| def.stops_acting)
            .copied()
            .collect()
    }

    /// Whether an entity can take an action. The top instance which mentions it
    /// decides. An action in any status's `adds` belongs to those statuses,
    /// so without one it is not there at all.
    pub(crate) fn can_take(&self, id: EntityId, action: &ActionDef) -> bool {
        let name = &action.name;
        let is_type = || {
            self.world
                .entity(id)
                .is_some_and(|e| self.game.is_a(&e.entity_type, &action.actor))
        };
        if !STATUSES_RUN {
            return is_type();
        }
        for (_, def) in self.instances(id).iter().rev() {
            if def.removes.contains(name) {
                return false;
            }
            if def.adds.contains(name) {
                return true;
            }
        }
        let added = self.game.statuses.iter().any(|o| o.adds.contains(name));
        !added && is_type()
    }

    /// `form`: an entity's values as they read at this instance, with those
    /// above it not counting, for `on_start` and `on_end`. Only those in
    /// `reads` are worked out, or all if it is `None`, and one which fails
    /// is a mistake, as reading it anywhere else would be.
    pub(crate) fn form_of(
        &self,
        id: EntityId,
        instance: EntityId,
        reads: Option<&BTreeSet<String>>,
    ) -> Result<Value> {
        if !STATUSES_RUN {
            return Ok(Value::Null);
        }
        let instances = self.instances(id);
        let at = instances.iter().position(|(l, _)| l.id == instance);
        let ceiling = at.map_or(instances.len(), |at| at + 1);
        let Some(entity) = self.world.entity(id) else {
            return Ok(Value::Null);
        };
        let ty = &entity.entity_type;
        let game = self.game;
        let attributes = game.attributes_of(ty).into_iter().map(|a| a.name.as_str());
        let derived = game.derived_of(ty).into_iter().map(|d| d.name.as_str());
        let chain = game.type_chain(ty);
        let holders = chain
            .iter()
            .flat_map(|t| t.slots.iter().chain(t.containers.iter()))
            .map(|h| h.name.as_str());
        let names = ["name", "description"]
            .into_iter()
            .chain(attributes)
            .chain(derived)
            .chain(holders);
        let fields = self.with_ceiling(id, ceiling, || {
            names
                .filter(|n| reads.is_none_or(|r| r.contains(*n)))
                .map(|n| Ok((n.to_string(), self.attribute(None, id, n)?)))
                .collect::<Result<BTreeMap<_, _>>>()
        })?;
        Ok(Value::Object(fields))
    }

    /// What a new instance of `def` on an entity starts by storing, worked out
    /// from the instances it goes over: those whose `order` is not above its.
    pub(crate) fn status_start(
        &self,
        id: EntityId,
        def: &StatusDef,
    ) -> Result<BTreeMap<String, Value>> {
        if !STATUSES_RUN {
            return Ok(BTreeMap::new());
        }
        let instances = self.instances(id);
        let at = instances.len();
        let scope = Scope::new().with("under", Value::Entity(id));
        self.with_ceiling(id, at, || {
            def.stores
                .iter()
                .map(|(name, value)| Ok((name.clone(), self.eval(value, &scope)?)))
                .collect()
        })
    }

    /// Works something out with only the first `ceiling` instances of an entity
    /// counting.
    pub(super) fn with_ceiling<T>(&self, id: EntityId, ceiling: usize, f: impl FnOnce() -> T) -> T {
        self.ceilings.borrow_mut().push((id, ceiling));
        let out = f();
        self.ceilings.borrow_mut().pop();
        out
    }
}
