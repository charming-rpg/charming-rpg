//! Reading an attribute, in its stages: what is stored or derived, the forms,
//! the bonuses, then `final` (see Bonuses and final values in
//! docs/dsl/statuses.md).

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::model::{BlockKind, Combine, StackingDef};

use crate::world::{EntityId, Value};

use super::{
    BonusPart, DECKS, Eval, EvalError, Result, STATUSES_RUN, Scope, Watch, WatchedRead, functions,
    sum, too_large,
};

impl<'a> Eval<'a> {
    /// Reads an attribute of an entity: built in, stored, derived, or a slot
    /// or container, in a fixed order of named stages: what is stored or
    /// derived, then the forms (`values`), then the bonuses, then `final`
    /// (see Bonuses and final values in docs/dsl/statuses.md).
    pub fn attribute(&self, span: Option<Span>, id: EntityId, attr: &str) -> Result<Value> {
        let noted = self.note_read(id, attr);
        let out = self.read_attribute(span, id, attr);
        self.noted_read(noted, &out);
        out
    }

    /// Notes a read, if a value is being watched and this is one of its own
    /// reads, and goes a read deeper. Gives where it was noted.
    fn note_read(&self, id: EntityId, attr: &str) -> Option<usize> {
        let mut watch = self.watch.borrow_mut();
        let w = watch.as_mut()?;
        w.nested += 1;
        if w.nested > 1 {
            return None;
        }
        if let Some(at) = w
            .reads
            .iter()
            .position(|r| r.entity == id && r.attribute == attr)
        {
            return Some(at);
        }
        w.reads.push(WatchedRead {
            entity: id,
            attribute: attr.to_string(),
            value: None,
        });
        Some(w.reads.len() - 1)
    }

    /// Comes back up from a read, with what it gave.
    fn noted_read(&self, noted: Option<usize>, out: &Result<Value>) {
        let mut watch = self.watch.borrow_mut();
        let Some(w) = watch.as_mut() else {
            return;
        };
        w.nested = w.nested.saturating_sub(1);
        if let (Some(at), Ok(v)) = (noted, out)
            && let Some(r) = w.reads.get_mut(at)
        {
            r.value = Some(v.clone());
        }
    }

    /// Works something out, noting each attribute it reads itself.
    pub(crate) fn watching<T>(&self, f: impl FnOnce() -> T) -> (T, Vec<WatchedRead>) {
        let before = self.watch.replace(Some(Watch::default()));
        let out = f();
        let watched = self.watch.replace(before).unwrap_or_default();
        (out, watched.reads)
    }

    fn read_attribute(&self, span: Option<Span>, id: EntityId, attr: &str) -> Result<Value> {
        let value = self.formed(span, id, attr)?;
        match value {
            Value::Number(n) => {
                let n = if STATUSES_RUN && !self.no_instances(id) {
                    self.with_bonuses(span, id, attr, n)?
                } else {
                    n
                };
                // Held to its `max` and `min` last, after every bonus; `base`
                // reads what is stored, beneath them as beneath statuses
                let base = self
                    .ceilings
                    .borrow()
                    .iter()
                    .rev()
                    .find(|c| c.0 == id)
                    .is_some_and(|c| c.1 == 0);
                if base {
                    return Ok(Value::Number(n));
                }
                Ok(Value::Number(self.held(id, attr, n)?.0))
            }
            other => Ok(other),
        }
    }

    /// A number with the bonuses and `final` of the statuses which count on
    /// the entity now.
    fn with_bonuses(
        &self,
        span: Option<Span>,
        id: EntityId,
        attr: &str,
        base: Decimal,
    ) -> Result<Decimal> {
        Ok(self.bonus_parts(span, id, attr, base)?.0)
    }

    /// As `with_bonuses`, with each part: every bonus, whether it counted,
    /// and each `final`, in the order the instances started.
    pub(crate) fn bonus_parts(
        &self,
        span: Option<Span>,
        id: EntityId,
        attr: &str,
        base: Decimal,
    ) -> Result<(Decimal, Vec<BonusPart>)> {
        let instances = self.counting(id);
        let mut found: Vec<(Option<&str>, Decimal, EntityId)> = Vec::new();
        for (instance, def) in instances.iter() {
            for b in instance.bonuses.iter().filter(|b| b.attribute == attr) {
                found.push((b.stacking.as_deref(), b.by, instance.id));
            }
            for b in def.bonuses.iter().filter(|b| b.live) {
                for (name, value) in b.values.iter().filter(|(n, _)| n == attr) {
                    let scope = Scope::of_self(Some(id))
                        .with("instance", Value::Entity(instance.id))
                        .with("source", instance.source.map_or(Value::Null, Value::Entity));
                    let by = self.deeper(span, || self.eval(value, &scope))?;
                    let Value::Number(by) = by else {
                        return Err(EvalError::new(
                            value.span,
                            format!("a bonus to `{name}` must be a number"),
                        ));
                    };
                    found.push((b.stacking.as_deref(), by, instance.id));
                }
            }
        }
        let mut parts: Vec<BonusPart> = found
            .iter()
            .map(|(stacking, by, instance)| BonusPart {
                instance: *instance,
                by: *by,
                counted: false,
                fin: false,
                stacking: stacking.map(str::to_string),
            })
            .collect();
        let mut total = base;
        let mut done = std::collections::BTreeSet::new();
        for (stacking, _, _) in &found {
            if !done.insert(*stacking) {
                continue;
            }
            let at: Vec<usize> = (0..found.len())
                .filter(|i| found[*i].0 == *stacking)
                .collect();
            let all: Vec<Decimal> = at.iter().map(|i| found[*i].1).collect();
            let (counts, counted) = match stacking.and_then(|s| self.game.stacking(s)) {
                None => (sum(span, all.iter().copied())?, at),
                Some(s) => self.combine(span, id, s, &at, &all)?,
            };
            for i in counted {
                parts[i].counted = true;
            }
            total = total.checked_add(counts).ok_or_else(|| too_large(span))?;
        }
        for (instance, def) in instances.iter() {
            for (_, value) in def.finals.iter().filter(|(n, _)| n == attr) {
                let under = Value::Object([(attr.to_string(), Value::Number(total))].into());
                let scope = Scope::new().with("under", under);
                match self.deeper(span, || self.eval(value, &scope))? {
                    Value::Number(n) => {
                        total = n;
                        parts.push(BonusPart {
                            instance: instance.id,
                            by: n,
                            counted: true,
                            fin: true,
                            stacking: None,
                        });
                    }
                    _ => {
                        return Err(EvalError::new(
                            value.span,
                            format!("`final` of `{attr}` must be a number"),
                        ));
                    }
                }
            }
        }
        Ok((total, parts))
    }

    /// What the statuses on an entity did to a number it read, for the
    /// Timeline, e.g. "12 + 2 Heroism + 1 Blessed (not counted)" (see Statuses on the Timeline in docs/engine/statuses.md). Empty if no status touched it.
    pub fn bonus_text(&self, id: EntityId, attr: &str) -> Option<String> {
        if !STATUSES_RUN || self.no_instances(id) {
            return None;
        }
        let Ok(Value::Number(base)) = self.formed(None, id, attr) else {
            return None;
        };
        let (_, parts) = self.bonus_parts(None, id, attr, base).ok()?;
        if parts.is_empty() {
            return None;
        }
        let name = |instance: EntityId| {
            let i = self.world.instance(instance);
            let label = i.and_then(|i| {
                let def = self.game.status(&i.status)?;
                self.text(&def.label, &Scope::of_self(Some(i.target))).ok()
            });
            label.unwrap_or_else(|| "a status".to_string())
        };
        let mut text = base.to_string();
        for p in parts {
            let who = name(p.instance);
            if p.fin {
                text.push_str(&format!(", then {} by {who}", p.by));
                continue;
            }
            let sign = if p.by < Decimal::ZERO { "-" } else { "+" };
            let by = if p.by < Decimal::ZERO {
                Decimal::ZERO.checked_sub(p.by).unwrap_or(p.by)
            } else {
                p.by
            };
            let not = if p.counted { "" } else { " (not counted)" };
            text.push_str(&format!(" {sign} {by} {who}{not}"));
        }
        Some(text)
    }

    /// Combines the numbers under one `stacking`, and says which of them
    /// counted, by their place in `at`.
    pub(super) fn combine(
        &self,
        span: Option<Span>,
        id: EntityId,
        stacking: &StackingDef,
        at: &[usize],
        all: &[Decimal],
    ) -> Result<(Decimal, Vec<usize>)> {
        match stacking.combine {
            Combine::First => Ok((
                all.first().copied().unwrap_or(Decimal::ZERO),
                at.first().copied().into_iter().collect(),
            )),
            Combine::Highest => {
                // The first of the best, and the first of the worst.
                let mut best: Option<usize> = None;
                let mut worst: Option<usize> = None;
                for (i, b) in all.iter().enumerate() {
                    if *b > Decimal::ZERO && best.is_none_or(|x| *b > all[x]) {
                        best = Some(i);
                    }
                    if *b < Decimal::ZERO && worst.is_none_or(|x| *b < all[x]) {
                        worst = Some(i);
                    }
                }
                let counted: Vec<usize> = best.into_iter().chain(worst).collect();
                let total = sum(span, counted.iter().map(|i| all[*i]))?;
                Ok((total, counted.iter().map(|i| at[*i]).collect()))
            }
            Combine::Sum => {
                let total = sum(span, all.iter().copied())?;
                let Some(cap) = &stacking.cap else {
                    return Ok((total, at.to_vec()));
                };
                let cap = match self.eval(cap, &Scope::of_self(Some(id)))? {
                    // A cap limits the total both ways, to `cap` and `-cap`,
                    // so a negative one would turn a penalty into a bonus.
                    Value::Number(c) if c < Decimal::ZERO => {
                        return Err(EvalError::new(
                            cap.span,
                            format!("a `cap` is 0 or more, and this one is {c}"),
                        ));
                    }
                    Value::Number(c) => c,
                    _ => return Err(EvalError::new(cap.span, "`cap` must be a number")),
                };
                let low = Decimal::ZERO
                    .checked_sub(cap)
                    .ok_or_else(|| too_large(span))?;
                Ok((total.min(cap).max(low), at.to_vec()))
            }
        }
    }

    /// What is stored or derived, as the forms make it, before bonuses.
    pub(crate) fn formed(&self, span: Option<Span>, id: EntityId, attr: &str) -> Result<Value> {
        if self.asking_after(id) {
            return Ok(Value::Null);
        }
        let entity = self
            .world
            .entity(id)
            .ok_or_else(|| EvalError::new(span, "this entity no longer exists"))?;
        match attr {
            "name" => return Ok(Value::String(self.name(id).map_err(|e| e.or_at(span))?)),
            "description" => {
                return Ok(Value::String(
                    self.description(id).map_err(|e| e.or_at(span))?,
                ));
            }
            "location" => {
                return Ok(entity
                    .location
                    .as_ref()
                    .map_or(Value::Null, |l| Value::Entity(l.parent())));
            }
            "type" => return Ok(Value::block(BlockKind::EntityType, &entity.entity_type)),
            "definition" => {
                return Ok(entity
                    .definition
                    .as_deref()
                    .map_or(Value::Null, |d| Value::block(BlockKind::Definition, d)));
            }
            // What the engine keeps on an instance (see Expressions
            // in docs/dsl/expressions.md).
            "stacks" if entity.is_instance() && !entity.stored.contains_key(attr) => {
                return Ok(Value::whole(1));
            }
            // A status with no `charges` is not used up by rolls.
            "charges" if entity.is_instance() && !entity.stored.contains_key(attr) => {
                return Ok(Value::Null);
            }
            // Whether its status is one of the game's conditions (see
            // The GM's table on the page in docs/page/gm-screen.md)
            "condition" if entity.is_instance() && !entity.stored.contains_key(attr) => {
                return Ok(Value::Bool(
                    self.world
                        .instance(id)
                        .and_then(|l| self.game.status(&l.status))
                        .is_some_and(|s| s.condition),
                ));
            }
            // Whether its status stops its target acting (see Who cannot act
            // in docs/dsl/entity-types.md)
            "stops_acting" if entity.is_instance() && !entity.stored.contains_key(attr) => {
                return Ok(Value::Bool(
                    self.world
                        .instance(id)
                        .and_then(|l| self.game.status(&l.status))
                        .is_some_and(|s| s.stops_acting),
                ));
            }
            // Which status it is (see Statuses in docs/dsl/statuses.md)
            "status" if entity.is_instance() && !entity.stored.contains_key(attr) => {
                return Ok(self
                    .world
                    .instance(id)
                    .map_or(Value::Null, |l| Value::block(BlockKind::Status, &l.status)));
            }
            "origin" if entity.is_instance() => {
                return Ok(self
                    .world
                    .origins
                    .get(&id)
                    .map_or(Value::Null, |o| o.value(self.world)));
            }
            "target" | "source" | "use" | "left" if entity.is_instance() => {
                let Some(instance) = self.world.instance(id) else {
                    return Ok(Value::Null);
                };
                let whole = |n: u64| {
                    i64::try_from(n)
                        .ok()
                        .and_then(Decimal::from_int)
                        .map_or(Value::Null, Value::Number)
                };
                return Ok(match attr {
                    "target" => Value::Entity(instance.target),
                    "source" => instance.source.map_or(Value::Null, Value::Entity),
                    "use" => self
                        .world
                        .use_of(instance.use_id)
                        .map_or(Value::Null, |u| functions::use_value(&u)),
                    _ => instance.due.map_or(Value::Null, |d| {
                        crate::budget::note_time_read();
                        whole(d.saturating_sub(*self.world.time.now))
                    }),
                });
            }
            _ => {}
        }
        if let Some(v) = self.status_value(span, id, attr)? {
            return Ok(v);
        }
        if let Some(v) = entity.stored.get(attr) {
            return Ok(v.clone());
        }
        // A param some other status declares, which this instance has none
        // of, reads as nothing (see A status's own params in docs/dsl/statuses.md)
        if entity.is_instance()
            && self
                .game
                .statuses
                .iter()
                .any(|o| o.params.iter().any(|p| p.name == attr))
        {
            return Ok(Value::Null);
        }
        if let Some(d) = self.game.derived(&entity.entity_type, attr) {
            return self.deeper(span, || self.eval(&d.value, &Scope::of_self(Some(id))));
        }
        if self.game.slot_of(&entity.entity_type, attr).is_some() {
            if self.closed(id, attr) {
                return Ok(Value::Null);
            }
            return Ok(self
                .world
                .held(id, attr)
                .next()
                .map_or(Value::Null, |e| Value::Entity(e.id)));
        }
        if let Some(container) = self.game.container_of(&entity.entity_type, attr) {
            if self.closed(id, attr) {
                return Ok(Value::List(Vec::new()));
            }
            let held = if DECKS && container.ordered {
                self.world.pile(id, attr)
            } else {
                self.world.held(id, attr).collect()
            };
            return Ok(Value::List(
                held.into_iter()
                    .filter(|e| !self.unseen(e.id))
                    .map(|e| Value::Entity(e.id))
                    .collect(),
            ));
        }
        // Last, so that an attribute of the same name comes first.
        match attr {
            "position" => return Ok(self.world.position(id).map_or(Value::Null, Value::Point)),
            "map" => {
                let map = self.world.map_of(self.game, id);
                return Ok(map.map_or(Value::Null, Value::Entity));
            }
            "facing" => return Ok(self.world.facing(id).map_or(Value::Null, Value::whole)),
            _ => {}
        }
        Err(EvalError::new(
            span,
            format!(
                "{} has no attribute `{attr}`",
                self.name(id).unwrap_or_else(|_| "this entity".into())
            ),
        ))
    }

    /// The seat an entity stands for: the one playing it, or else the seat
    /// which is that entity (see Swap and possession in docs/engine/seats.md).
    pub fn seat_for(&self, id: EntityId) -> Option<EntityId> {
        let found = self.world.seat_playing(id);
        found.or_else(|| self.world.seats().contains(&id).then_some(id))
    }
}
