//! The life of a status: starting, stacking and sustaining it, its bonuses, and
//! ending it (see Statuses in docs/dsl/statuses.md).

use super::*;
use crate::actor::Actor;
use crate::eval::Immunity;
use charming_rpg_dsl::model::{ParamType, StatusRef};

impl<'g> TickRun<'g> {
    fn repeat_plan(&self, def: &StatusDef, entity: EntityId, sharing: &Sharing) -> Landing {
        landing(self.game, &self.world, def, entity, sharing.source)
    }

    /// Starts a status as an effect: by its `repeat`, what it replaces ends
    /// first, with its `on_end`, then this starts, and runs its `on_start`;
    /// or the instance already there lasts longer or gains a stack. Gives
    /// the entry which started an instance, if one did.
    pub(in crate::game) fn begin_status(
        &mut self,
        status: &str,
        entity: EntityId,
        sharing: &Sharing,
        actor: &Actor,
        cause: u64,
        span: Option<Span>,
    ) -> Result<Option<u64>, Halt> {
        if !STATUSES_RUN {
            return Ok(None);
        }
        let game = self.game;
        let Some(def) = game.status(status) else {
            return Ok(None);
        };
        // Its target may be immune, or its `require` fail (see Immunity in
        // DSL.md): nothing starts, and the effect goes on.
        if let Some(reason) = self
            .refusal(def, entity, sharing.source)
            .map_err(|e| e.or_at(span))?
        {
            let kind = EntryKind::StatusRefused {
                status: status.to_string(),
                reason,
            };
            self.push(actor, Some(cause), Some(entity), kind);
            return Ok(None);
        }
        // Made as an item, which gives it (see Carried as an item in docs/dsl/statuses.md)
        if self
            .carry_status(def, entity, sharing, actor, cause)
            .map_err(|e| e.or_at(span))?
        {
            self.check_status_grants()?;
            return Ok(None);
        }
        let ending = match self.repeat_plan(def, entity, sharing) {
            Landing::Start(ending) => ending,
            other => {
                self.land_again(def, other, sharing, actor, cause)
                    .map_err(|e| e.or_at(span))?;
                return Ok(None);
            }
        };
        for (old, how) in ending {
            self.finish_instance(old, how, actor, cause)?;
        }
        // Its zone is one more on its target's map (see Zones in docs/dsl/maps.md).
        if def.zone.is_some()
            && let Some(map) = self.world.map_of(game, entity)
        {
            crate::zones::room_on(game, &self.world, map).map_err(|e| e.or_at(span))?;
        }
        let (instance, entry) = self
            .start_status(status, entity, sharing, actor, cause)
            .map_err(|e| e.or_at(span))?;
        let reads = instance_reads(&def.on_start);
        let form = Eval::new(game, &self.world).form_of(entity, instance, reads.as_ref())?;
        self.status_hook(status, &def.on_start, entity, form, sharing.source, entry)?;
        // Its zone, if it has one, appears (see Zones in docs/dsl/maps.md).
        if def.zone.is_some() {
            self.zone_appeared(instance, entry)?;
        }
        Ok(Some(entry))
    }

    /// Whether a status which is `carried_by` an item is carried as one now:
    /// the item is made in its target's `carried_in`, unless the target has
    /// no such slot or container, or carries it already, and the item gives
    /// the status as its grant does. A start by that grant is the status
    /// itself, and goes on (see Carried as an item in docs/dsl/statuses.md).
    pub(in crate::game) fn carry_status(
        &mut self,
        def: &StatusDef,
        entity: EntityId,
        sharing: &Sharing,
        actor: &Actor,
        cause: u64,
    ) -> Result<bool, EvalError> {
        let (Some(by), Some(holder)) = (&def.carried_by, &def.carried_in) else {
            return Ok(false);
        };
        let from_card = sharing.source.is_some_and(|s| {
            self.world
                .entity(s)
                .is_some_and(|e| e.definition.as_deref() == Some(by.as_str()))
        });
        let Some(ty) = self.world.entity(entity).map(|e| e.entity_type.clone()) else {
            return Ok(false);
        };
        let game = self.game;
        let has_holder =
            game.slot_of(&ty, holder).is_some() || game.container_of(&ty, holder).is_some();
        if from_card || !has_holder {
            return Ok(false);
        }
        // Carried already: nothing more is made
        let carried = self
            .world
            .held(entity, holder)
            .any(|e| e.definition.as_deref() == Some(by.as_str()));
        if carried {
            return Ok(true);
        }
        let create = PlannedCreate::near(by.clone(), Ref::Holder(entity, holder.clone()), None);
        Ok(self.make(create, actor, cause)?.is_some())
    }

    /// Why `def` cannot start on `entity`, if it cannot: its target is immune
    /// to it, by its type's `immune_to` or another status's `refuses`, or a
    /// `require` fails (see Immunity in docs/dsl/statuses.md).
    pub(in crate::game) fn refusal(
        &self,
        def: &StatusDef,
        entity: EntityId,
        source: Option<EntityId>,
    ) -> Result<Option<String>, EvalError> {
        let eval = Eval::new(self.game, &self.world);
        let label = |name: &str| -> Result<String, EvalError> {
            match self.game.status(name) {
                Some(d) => eval.text(&d.label, &Scope::of_self(Some(entity))),
                None => Ok(name.to_string()),
            }
        };
        let who = self.name_of(entity);
        match eval.immunity(entity, &def.name)? {
            Some(Immunity::Immune { to }) => {
                return Ok(Some(format!("{who} is immune to {}.", label(&to)?)));
            }
            Some(Immunity::KeptOff { by, refused }) => {
                return Ok(Some(format!(
                    "{who} is {}, which keeps off {}.",
                    label(&by)?,
                    label(&refused)?
                )));
            }
            None => {}
        }
        let scope =
            Scope::of_self(Some(entity)).with("source", source.map_or(Value::Null, Value::Entity));
        for r in &def.require {
            if !eval.condition(&r.condition, &scope)? {
                return Ok(Some(eval.text(&r.reason, &scope)?));
            }
        }
        Ok(None)
    }

    /// Starts a status with nothing set off, as a GM's edit or the module
    /// does: by its `repeat`, as an effect would, with no `on_end` or
    /// `on_start`.
    pub(in crate::game) fn start_quietly(
        &mut self,
        status: &str,
        entity: EntityId,
        sharing: &Sharing,
        actor: &Actor,
        cause: u64,
    ) -> Result<Option<u64>, EvalError> {
        let game = self.game;
        let Some(def) = game.status(status) else {
            return Err(format!("there is no status `{status}`").into());
        };
        if self.carry_status(def, entity, sharing, actor, cause)? {
            self.check_status_grants().map_err(|h| match h {
                Halt::Error(e) => e,
                _ => EvalError::from("the item could not be made".to_string()),
            })?;
            return Ok(None);
        }
        match self.repeat_plan(def, entity, sharing) {
            Landing::Start(ending) => {
                for (old, how) in ending {
                    self.end_instance(old, how, actor, cause);
                }
                let (_, entry) = self.start_status(status, entity, sharing, actor, cause)?;
                Ok(Some(entry))
            }
            other => {
                self.land_again(def, other, sharing, actor, cause)?;
                Ok(None)
            }
        }
    }

    /// The same status landing where it is already, with `"keep"`,
    /// `"longest"` or `"stack"`.
    fn land_again(
        &mut self,
        def: &StatusDef,
        landing: Landing,
        sharing: &Sharing,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        match landing {
            Landing::Longer(id) => {
                let due = match sharing.lasts {
                    Some(l) => Some(self.world.time.now.checked_add(l).ok_or(TOO_LARGE)?),
                    None => None,
                };
                let Some(instance) = self.world.instances.iter_mut().find(|l| l.id == id) else {
                    return Ok(());
                };
                let before = instance.due;
                // No end counts as the longest.
                let longer = match (before, due) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    _ => None,
                };
                if longer == before {
                    return Ok(());
                }
                instance.due = longer;
                let target = instance.target;
                self.push(
                    actor,
                    Some(cause),
                    Some(target),
                    EntryKind::StatusLonger {
                        status: def.name.clone(),
                        instance: id,
                        before,
                        due: longer,
                    },
                );
                Ok(())
            }
            Landing::Stack(id) => {
                let stacks = self.stacks_of(id);
                let max = def.max.unwrap_or(u64::MAX);
                let more = stacks.saturating_add(1).min(max);
                if more == stacks {
                    // Already at `max`: nothing changes, so nothing is recorded.
                    return Ok(());
                }
                self.set_stacks(id, more, actor, cause)
            }
            Landing::Keep | Landing::Start(_) => Ok(()),
        }
    }

    /// How many stacks an instance has.
    pub(in crate::game) fn stacks_of(&self, id: EntityId) -> u64 {
        match self.world.entity(id).and_then(|e| e.stored.get(STACKS)) {
            Some(Value::Number(n)) => n.to_int().and_then(|n| u64::try_from(n).ok()).unwrap_or(1),
            _ => 1,
        }
    }

    /// Changes an instance's stacks, and works its bonuses out again, as they
    /// may read them.
    pub(in crate::game) fn set_stacks(
        &mut self,
        id: EntityId,
        stacks: u64,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let value = i64::try_from(stacks)
            .ok()
            .and_then(Decimal::from_int)
            .ok_or(TOO_LARGE)?;
        let Some(target) = self
            .world
            .instances
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.target)
        else {
            return Ok(());
        };
        self.change_attribute(target, STACKS, Some(id), Value::Number(value), actor, cause);
        self.rework_bonuses(id)
    }

    /// Works an instance's bonuses out again, after something it holds
    /// changed, as they may read it (see Bonuses and final values in docs/dsl/statuses.md). Anything
    /// else is left alone.
    pub(in crate::game) fn rework_bonuses(&mut self, id: EntityId) -> Result<(), EvalError> {
        if !self.world.instances.iter().any(|l| l.id == id) {
            return Ok(());
        }
        let bonuses = self.work_out_bonuses(id)?;
        if let Some(instance) = self.world.instances.iter_mut().find(|l| l.id == id) {
            instance.bonuses = bonuses;
        }
        Ok(())
    }

    /// An instance's bonuses, worked out now, with `self` its target and
    /// `instance` the instance (see Bonuses and final values in docs/dsl/statuses.md).
    fn work_out_bonuses(&self, id: EntityId) -> Result<Vec<Bonus>, EvalError> {
        let game = self.game;
        let Some(instance) = self.world.instance(id) else {
            return Ok(Vec::new());
        };
        let Some(def) = game.status(&instance.status) else {
            return Ok(Vec::new());
        };
        let status = &def.name;
        let eval = Eval::new(game, &self.world);
        let scope = Scope::of_self(Some(instance.target))
            .with("instance", Value::Entity(id))
            .with("source", instance.source.map_or(Value::Null, Value::Entity));
        let mut bonuses = Vec::new();
        for b in def.bonuses.iter().filter(|b| !b.live) {
            for (name, value) in &b.values {
                let by = eval.eval(value, &scope).map_err(|e| {
                    EvalError::new(None, format!("status `{status}`: {}", e.message))
                })?;
                let Value::Number(by) = by else {
                    return Err(
                        format!("status `{status}`: a bonus to `{name}` must be a number").into(),
                    );
                };
                bonuses.push(Bonus {
                    attribute: name.clone(),
                    stacking: b.stacking.clone(),
                    by,
                });
            }
        }
        Ok(bonuses)
    }

    /// The instances of a status on an entity, oldest first.
    pub(in crate::game) fn instances_of(&self, status: &str, entity: EntityId) -> Vec<EntityId> {
        self.world
            .instances
            .iter()
            .filter(|l| l.status == status && l.target == entity)
            .map(|l| l.id)
            .collect()
    }

    /// Ends every instance of a status on an entity as an effect.
    pub(in crate::game) fn finish_status(
        &mut self,
        status: &str,
        entity: EntityId,
        how: StatusEnd,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        let ids = if how == StatusEnd::Effect {
            self.endable(status, entity, actor, cause)
        } else {
            self.instances_of(status, entity)
        };
        for id in ids {
            self.finish_instance(id, how, actor, cause)?;
        }
        Ok(())
    }

    /// The instances of a status on an entity which an effect may end: all
    /// but those a grant gives, which last while it gives them, each of
    /// which is said on the Timeline (see What a definition gives in
    /// DSL.md).
    pub(in crate::game) fn endable(
        &mut self,
        status: &str,
        entity: EntityId,
        actor: &Actor,
        cause: u64,
    ) -> Vec<EntityId> {
        let mut out = Vec::new();
        for id in self.instances_of(status, entity) {
            match self.given_by(id) {
                Some(reason) => {
                    let kind = EntryKind::StatusRefused {
                        status: status.to_string(),
                        reason,
                    };
                    self.push(actor, Some(cause), Some(entity), kind);
                }
                None => out.push(id),
            }
        }
        out
    }

    /// Loses `lose` stacks of a status on an entity as an effect, newest
    /// first: an instance with none left ends.
    pub(in crate::game) fn lose_stacks(
        &mut self,
        status: &str,
        entity: EntityId,
        mut lose: u64,
        actor: &Actor,
        cause: u64,
        span: Option<Span>,
    ) -> Result<(), Halt> {
        for id in self.endable(status, entity, actor, cause).into_iter().rev() {
            if lose == 0 {
                break;
            }
            let has = self.stacks_of(id);
            if has > lose {
                self.set_stacks(id, has - lose, actor, cause)
                    .map_err(|e| e.or_at(span))?;
                break;
            }
            lose -= has;
            self.finish_instance(id, StatusEnd::Effect, actor, cause)?;
        }
        Ok(())
    }

    /// Ends an instance as an effect, then runs its status's `on_end`:
    /// `instance` reads the instance as it was, and what it changes lands on
    /// what is underneath.
    pub(in crate::game) fn finish_instance(
        &mut self,
        id: EntityId,
        how: StatusEnd,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        if !STATUSES_RUN {
            return Ok(());
        }
        let game = self.game;
        let Some(instance) = self.world.instance(id).cloned() else {
            return Ok(());
        };
        let def = game.status(&instance.status);
        let reads = def.map_or(Some(BTreeSet::new()), |d| instance_reads(&d.on_end));
        let form = Eval::new(game, &self.world).form_of(instance.target, id, reads.as_ref())?;
        let ended = self.end_instance(id, how, actor, cause);
        match (ended, def) {
            (Some(entry), Some(def)) => self.status_hook(
                &instance.status,
                &def.on_end,
                instance.target,
                form,
                instance.source,
                entry,
            ),
            _ => Ok(()),
        }
    }

    /// Ends these statuses, as what they are on or come from leaves.
    pub(in crate::game) fn end_all(
        &mut self,
        statuses: &[(String, EntityId)],
        how: StatusEnd,
        cause: u64,
    ) -> Result<(), Halt> {
        for (status, entity) in statuses {
            self.finish_status(status, *entity, how, &Actor::Engine, cause)?;
        }
        Ok(())
    }

    fn status_hook(
        &mut self,
        status: &str,
        hook: &'g StatusHookDef,
        entity: EntityId,
        form: Value,
        source: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        if hook.effects.is_empty() && hook.message.is_none() {
            return Ok(());
        }
        if self.nested.depth >= MAX_STATUS_DEPTH {
            return Err(Halt::Error(EvalError {
                message: format!(
                    "statuses' `on_start` and `on_end` set each other off more than {MAX_STATUS_DEPTH} deep, the last being `{status}`"
                ),
                span: self.game.status(status).and_then(|d| d.span),
            }));
        }
        let scope = Scope::of_self(Some(entity))
            .with("instance", form)
            .with("source", source.map_or(Value::Null, Value::Entity));
        let actor = Actor::Status(status.to_string());
        self.nested.depth += 1;
        let done = self.run_body(&hook.effects, hook.message.as_ref(), &scope, &actor, cause);
        self.nested.depth -= 1;
        done
    }

    /// Starts a status, as an instance on the entity, and gives the instance
    /// and the entry which says so. What it replaces has ended already. What
    /// it stores is worked out from the instances it goes over.
    fn start_status(
        &mut self,
        status: &str,
        entity: EntityId,
        sharing: &Sharing,
        actor: &Actor,
        cause: u64,
    ) -> Result<(EntityId, u64), EvalError> {
        if !STATUSES_RUN {
            return Err("the module holds no statuses".into());
        }
        let game = self.game;
        let Some(def) = game.status(status) else {
            return Err(format!("there is no status `{status}`").into());
        };
        let Some(entity_type) = self.world.entity(entity).map(|e| e.entity_type.clone()) else {
            return Err("the entity for this status no longer exists".into());
        };
        if !game.is_a(&entity_type, &def.applies_to) {
            return Err(format!(
                "status `{status}` applies to `{}`, but {} is a {entity_type}",
                def.applies_to,
                self.name_of(entity)
            )
            .into());
        }
        let due = match sharing.lasts {
            Some(l) => Some(self.world.time.now.checked_add(l).ok_or(TOO_LARGE)?),
            None => None,
        };
        let eval = Eval::new(game, &self.world);
        let mut stored = eval
            .status_start(entity, def)
            .map_err(|e| EvalError::new(None, format!("status `{status}`: {}", e.message)))?;
        for (name, value) in &stored {
            if let Some(a) = game.attribute(&entity_type, name)
                && let Some(problem) = value_problem(game, &self.world, value, &a.ty)
            {
                return Err(format!(
                    "status `{status}`: `{name}` is {}, but {problem}",
                    a.ty.describe()
                )
                .into());
            }
        }
        self.status_params(def, entity, sharing, &mut stored)?;
        // Only a status which stacks counts them; any other has one.
        if def.repeat == Repeat::Stack {
            stored.insert(STACKS.to_string(), Value::whole(1));
        }
        if let Some(charges) = def.charges {
            let charges = i64::try_from(charges).map_err(|_| TOO_LARGE)?;
            stored.insert(CHARGES.to_string(), Value::whole(charges));
        }
        let instance = self.world.new_entity_id();
        let entry = self.push(
            actor,
            Some(cause),
            Some(entity),
            EntryKind::StatusStarted {
                status: status.to_string(),
                instance,
                stored: stored.clone(),
                due,
            },
        );
        if let Some(origin) = self.origin_of(entry) {
            self.world.origins.insert(instance, origin);
        }
        self.world.entities.insert(Entity {
            id: instance,
            key: None,
            entity_type: status.to_string(),
            definition: None,
            location: Some(Location::On { target: entity }),
            stored,
            name: Some(def.label.clone()),
            description: None,
            number: None,
            sessions: 0,
        });
        let waits = self
            .waits(def, &sharing.ends, entity, sharing.source)
            .map_err(|e| crate::game::error_text(game, &e))?;
        let source_name = sharing.source.map(|s| self.name_of(s)).unwrap_or_default();
        self.world.instances.push(Instance {
            id: instance,
            status: status.to_string(),
            target: entity,
            source: sharing.source,
            source_name,
            use_id: sharing.use_id.unwrap_or(entry),
            started: *self.world.time.now,
            due,
            bonuses: Vec::new(),
            sustain: sharing.sustain.clone(),
            waits,
            ends: sharing.ends.clone(),
        });
        // A bonus is worked out once, as it starts, and kept (see Bonuses and final values in
        // DSL.md).
        let bonuses = self.work_out_bonuses(instance)?;
        if let Some(i) = self.world.instances.iter_mut().find(|l| l.id == instance) {
            i.bonuses = bonuses;
        }
        self.last_change.insert(entity, entry);
        Ok((instance, entry))
    }

    /// What an instance keeps of the params its status declares, as it
    /// starts (see A status's own params in docs/dsl/statuses.md): what its effect gave
    /// each, or its default. A param which an effect left out, and which has
    /// no default, stops the tick, as a name the status does not declare
    /// does; a status no effect started, as the GM's edit starts one, has
    /// each param's default, or nothing.
    fn status_params(
        &self,
        def: &StatusDef,
        entity: EntityId,
        sharing: &Sharing,
        stored: &mut BTreeMap<String, Value>,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let given = sharing.params.as_deref();
        for (name, _) in given.unwrap_or_default() {
            if !def.params.iter().any(|p| &p.name == name) {
                return Err(format!(
                    "status `{}` declares no param `{name}`, so an effect cannot give it one",
                    def.name
                )
                .into());
            }
        }
        let eval = Eval::new(game, &self.world);
        for p in &def.params {
            let value = match given.and_then(|g| g.iter().find(|(n, _)| n == &p.name)) {
                Some((_, v)) => v.clone(),
                None => match &p.default {
                    Some(d) => eval.eval(d, &Scope::of_self(Some(entity)))?,
                    None if given.is_some() => {
                        return Err(format!(
                            "status `{}` needs its param `{}`, and this effect did not give it",
                            def.name, p.name
                        )
                        .into());
                    }
                    None => Value::Null,
                },
            };
            if let Some(ParamType::Value(ty)) = &p.ty
                && value != Value::Null
                && let Some(problem) = value_problem(game, &self.world, &value, ty)
            {
                return Err(format!(
                    "param `{}` of status `{}` is {}, but {problem}",
                    p.name,
                    def.name,
                    ty.describe()
                )
                .into());
            }
            stored.insert(p.name.clone(), value);
        }
        Ok(())
    }

    /// The `ends_on` blocks of a new instance which wait for a second
    /// event: with `next`, the end of a turn already going does not end it.
    fn waits(
        &self,
        def: &StatusDef,
        own: &[EndsOnDef],
        target: EntityId,
        source: Option<EntityId>,
    ) -> Result<Vec<usize>, EvalError> {
        let all = || def.ends_on.iter().chain(own);
        let turn_of = match &*self.world.time.turns {
            Some(t) if all().any(|e| e.next) => eligible(self.game, &self.world, t)?,
            _ => Vec::new(),
        };
        let going = |id: Option<EntityId>| {
            id.is_some_and(|id| self.nested.ending_turn != Some(id) && turn_of.contains(&id))
        };
        Ok(all()
            .enumerate()
            .filter(|(_, e)| {
                e.next
                    && going(match e.of {
                        Whose::Target => Some(target),
                        Whose::Source => source,
                    })
            })
            .map(|(index, _)| index)
            .collect())
    }

    /// Ends every instance of a status on an entity, with nothing set off,
    /// and gives the last entry which says so, if there was one.
    pub(in crate::game) fn end_status(
        &mut self,
        status: &str,
        entity: EntityId,
        how: StatusEnd,
        actor: &Actor,
        cause: u64,
    ) -> Option<u64> {
        let mut last = None;
        for id in self.instances_of(status, entity) {
            // The GM ends what a grant gives by what gives it.
            if how == StatusEnd::Gm && self.given_by(id).is_some() {
                continue;
            }
            last = self.end_instance(id, how, actor, cause).or(last);
        }
        last
    }

    /// The instances of a use still going, in the order they started.
    pub(in crate::game) fn instances_of_use(&self, use_id: u64) -> Vec<EntityId> {
        self.world
            .instances
            .iter()
            .filter(|i| i.use_id == use_id)
            .map(|i| i.id)
            .collect()
    }

    /// Ends an instance, with nothing set off, and gives the entry which says
    /// so.
    pub(in crate::game) fn end_instance(
        &mut self,
        id: EntityId,
        how: StatusEnd,
        actor: &Actor,
        cause: u64,
    ) -> Option<u64> {
        if !STATUSES_RUN {
            return None;
        }
        let at = self.world.instances.iter().position(|l| l.id == id)?;
        // An item which carried it goes too, unless it is the item which
        // stopped giving it, or the status ends as its target goes
        let card = match how {
            StatusEnd::Ungiven
            | StatusEnd::Removed
            | StatusEnd::Replaced
            | StatusEnd::Library
            | StatusEnd::Chapter
            | StatusEnd::Layers => None,
            _ => self.card_of(id),
        };
        let instance = self.world.instances.remove(at);
        // Its zone goes with it (see Zones in docs/dsl/maps.md).
        self.world.zone_spent.retain(|z| z.carrier != id);
        let stored = match self.world.entities.remove(instance.id) {
            Some(e) => e.stored,
            None => BTreeMap::new(),
        };
        let entity = instance.target;
        let entry = self.push(
            actor,
            Some(cause),
            Some(entity),
            EntryKind::StatusEnded {
                status: instance.status.clone(),
                instance: instance.id,
                how,
                stored,
            },
        );
        self.last_change.insert(entity, entry);
        if let Some(card) = card {
            // What it holds is its own to say: a card which cannot go stays
            let _ = self.remove_entity(card, actor, entry);
        }
        // Its `on_end` acts as its rules do (rule 4 of Origins in docs/engine/timeline.md).
        let made_by = self.world.origins.remove(&instance.id);
        let woken_by = self.origin_of(cause);
        let acts_for = self.lasting_acts_for(entity, made_by, woken_by);
        self.pin(entry, acts_for);
        // An instance replaced by one of its own use, as when a target is
        // named twice, is followed at once by the one replacing it.
        if how != StatusEnd::Replaced || !self.nested.making_uses.contains(&instance.use_id) {
            self.use_ended_if_empty(&instance, actor, entry);
        }
        Some(entry)
    }

    /// A `status` effect has started all it will, so its use, if it made
    /// one, is no longer being made.
    pub(in crate::game) fn use_made(&mut self, use_id: Option<u64>) {
        if let Some(at) = use_id.and_then(|u| self.nested.making_uses.iter().rposition(|m| *m == u))
        {
            self.nested.making_uses.remove(at);
        }
    }

    /// Records that a use has ended, once the instance `last` was its last.
    fn use_ended_if_empty(&mut self, last: &Instance, actor: &Actor, cause: u64) {
        if self.world.instances.iter().any(|i| i.use_id == last.use_id)
            || self.world.made.iter().any(|m| m.use_id == last.use_id)
        {
            return;
        }
        self.push(
            actor,
            Some(cause),
            Some(last.target),
            EntryKind::UseEnded {
                use_id: last.use_id,
                status: last.status.clone(),
                source: last.source,
                sustain: last.sustain.clone(),
            },
        );
    }
}

/// What a status's `on_start` or `on_end` reads of `instance`: the names it
/// reads as `instance.<name>`, or `None` if it reads it whole, e.g. to pass
/// on to a procedure. Only these are worked out for it, so a value which
/// fails is a mistake only where it is read.
fn instance_reads(hook: &StatusHookDef) -> Option<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    let (mut whole, mut through) = (0, 0);
    let exprs = hook
        .message
        .iter()
        .chain(hook.effects.iter().flat_map(EffectDef::exprs));
    for e in exprs {
        e.walk(&mut |x| match &x.kind {
            ExprKind::Var(v) if v == "instance" => whole += 1,
            ExprKind::GetAttr(inner, name)
                if matches!(&inner.kind, ExprKind::Var(v) if v == "instance") =>
            {
                through += 1;
                names.insert(name.clone());
            }
            _ => {}
        });
    }
    (whole == through).then_some(names)
}

/// What a status landing on an entity does, by its `repeat` (see Several at once in docs/dsl/statuses.md).
pub(super) fn landing(
    game: &GameDefinition,
    world: &World,
    def: &StatusDef,
    entity: EntityId,
    source: Option<EntityId>,
) -> Landing {
    let same: Vec<&Instance> = world
        .instances_on(entity)
        .filter(|l| l.status == def.name)
        .collect();
    let grouped = || -> Vec<(EntityId, StatusEnd)> {
        let Some(group) = &def.group else {
            return Vec::new();
        };
        world
            .instances_on(entity)
            .filter(|l| l.status != def.name)
            .filter(|l| game.status(&l.status).and_then(|d| d.group.as_ref()) == Some(group))
            .map(|l| (l.id, StatusEnd::Group))
            .collect()
    };
    let Some(first) = same.first() else {
        return Landing::Start(grouped());
    };
    match def.repeat {
        Repeat::Keep => Landing::Keep,
        Repeat::Longest => Landing::Longer(first.id),
        Repeat::Stack => Landing::Stack(first.id),
        Repeat::Restart => {
            let mut ending: Vec<_> = same.iter().map(|l| (l.id, StatusEnd::Replaced)).collect();
            ending.extend(grouped());
            Landing::Start(ending)
        }
        Repeat::Separate => {
            let mut ending = Vec::new();
            if let Some(per) = def.per_source {
                let mine: Vec<_> = same.iter().filter(|l| l.source == source).collect();
                let over =
                    (mine.len() + 1).saturating_sub(usize::try_from(per).unwrap_or(usize::MAX));
                ending.extend(mine.iter().take(over).map(|l| (l.id, StatusEnd::Replaced)));
            }
            let left: Vec<_> = same
                .iter()
                .filter(|l| !ending.iter().any(|(e, _)| *e == l.id))
                .collect();
            let max = def
                .max
                .and_then(|m| usize::try_from(m).ok())
                .unwrap_or(usize::MAX);
            let over = (left.len() + 1).saturating_sub(max);
            ending.extend(left.iter().take(over).map(|l| (l.id, StatusEnd::Replaced)));
            ending.extend(grouped());
            Landing::Start(ending)
        }
    }
}

/// Whether a status landing on an entity would start a new instance, rather
/// than keep, stack on or lengthen the one there.
pub(in crate::game) fn would_start(
    game: &GameDefinition,
    world: &World,
    status: &str,
    entity: EntityId,
    source: Option<EntityId>,
) -> bool {
    game.status(status)
        .is_some_and(|def| matches!(landing(game, world, def, entity, source), Landing::Start(_)))
}

/// The status a `status` or `end_status` effect names: by name, or as an
/// expression gives it (see Statuses as values in docs/dsl/statuses.md). Anything but a
/// status is an error, saying what it was.
pub(super) fn status_named(
    eval: &Eval,
    status: &StatusRef,
    scope: &Scope,
) -> Result<String, EvalError> {
    let e = match status {
        StatusRef::Named(name) => return Ok(name.clone()),
        StatusRef::Given(e) => e,
    };
    match eval.eval(e, scope)? {
        Value::Block {
            kind: BlockKind::Status,
            name,
        } => Ok(name),
        other => Err(EvalError {
            message: format!(
                "`status` must give a status, e.g. `status.poisoned`, but this is {}",
                other.type_name()
            ),
            span: e.span,
        }),
    }
}
