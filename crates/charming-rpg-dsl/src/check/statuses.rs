//! Statuses (see Statuses in docs/engine/statuses.md).

use std::collections::BTreeMap;

use super::shapes::{Kind, Scope, Shape, scope_with_self};
use super::{BUILTIN_ATTRIBUTES, Checker, holder_names};
use crate::diag::{Diagnostic, unknown_help};
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AttrType, EffectDef, EffectKind, GameDefinition, RuleDef, StatusDef, StatusHookDef, TURN_ENDED,
    TURN_STARTED,
};

/// Which block of a status an attribute is named in.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Values,
    Stores,
}

impl Checker<'_> {
    pub(super) fn check_statuses(&mut self) {
        let game = self.game;
        for o in &game.statuses {
            self.counts_as_cycle(o);
            let this = Shape::Entity(o.applies_to.clone());
            let label_scope = scope_with_self(this.clone());
            self.expr(&o.label, &label_scope);
            if let Some(v) = &o.visible {
                let mut seeing = scope_with_self(this.clone());
                seeing.insert("viewer".into(), Shape::Unknown);
                self.expr(v, &seeing);
            }
            let mut below = Scope::new();
            below.insert("under".into(), this.clone());
            self.status_attributes(o, &o.values, Block::Values, &below);
            self.status_attributes(o, &o.stores, Block::Stores, &below);
            self.status_both(o);
            self.declared_params(o);
            let mut bonus = scope_with_self(this.clone());
            bonus.insert("instance".into(), Shape::Instance(Some(o.name.clone())));
            bonus.insert("source".into(), Shape::Unknown);
            if let Some(u) = &o.until {
                self.condition(u, &bonus, "`until`");
            }
            if let Some(d) = &o.description {
                self.expr(d, &bonus);
            }
            if let Some(p) = &o.pins {
                self.expr(p, &bonus);
            }
            self.status_carried(o);
            for e in &o.ends_on {
                if (e.event == TURN_STARTED || e.event == TURN_ENDED) && game.system.turns.is_none()
                {
                    self.diags.push(
                        Diagnostic::new(e.span, "this game system has no turns, so this never ends it")
                            .with_help("add a `turns` block to the system, or end it some other way, e.g. with `lasts` or `until`"),
                    );
                }
            }
            self.numbers_of(o, &bonus);
            if let Some(zone) = &o.zone {
                self.check_zone(bonus.clone(), zone);
            }
            self.status_holders(o);
            self.status_actions(o, &o.removes, "removes");
            self.status_actions(o, &o.adds, "adds");
            // What must hold for it to start, asked before it has an
            // instance (see Immunity in docs/dsl/statuses.md).
            let mut asking = scope_with_self(this.clone());
            asking.insert("source".into(), Shape::Unknown);
            for r in &o.require {
                self.condition(&r.condition, &asking, "a `require` condition");
                self.expr(&r.reason, &asking);
            }
            if o.refuses.contains(&o.name) {
                self.diags.push(
                    Diagnostic::new(
                        o.span,
                        format!("status `{}` refuses itself, so it can never start", o.name),
                    )
                    .with_help("take it out of its own `refuses`"),
                );
            }
            let mut hook = scope_with_self(this.clone());
            hook.insert("instance".into(), this);
            hook.insert("source".into(), Shape::Unknown);
            self.status_hook(&o.on_start, &hook);
            self.status_hook(&o.on_end, &hook);
        }
    }

    /// A status's own `param`s (see A status's own params in docs/dsl/statuses.md): each
    /// has a name nothing else of an instance has, and a `default` which
    /// fits its type.
    fn declared_params(&mut self, o: &StatusDef) {
        let game = self.game;
        for p in &o.params {
            let taken = super::exprs::INSTANCE_FIELDS.contains(&p.name.as_str())
                || game.attribute(&o.name, &p.name).is_some()
                || o.stores.iter().any(|(n, _)| n == &p.name);
            if taken {
                self.error(
                    p.span,
                    format!(
                        "param `{}` of status `{}` is a name an instance already has: it reads as `instance.{}` already",
                        p.name, o.name, p.name
                    ),
                );
            }
            if let Some(d) = &p.default {
                let shape = self.expr(d, &Scope::new());
                if let Some(crate::model::ParamType::Value(ty)) = &p.ty
                    && !super::shapes::fits_parameter(game, &shape, ty)
                {
                    self.error(
                        d.span,
                        format!(
                            "param `{}` of status `{}` is {}, but its default is {}",
                            p.name,
                            o.name,
                            ty.describe(),
                            shape.describe()
                        ),
                    );
                }
            }
        }
    }

    /// A status cannot count as itself, directly or through others, as
    /// `has_status` would then never finish asking (see `counts_as` in
    /// MVP36.md).
    fn counts_as_cycle(&mut self, o: &StatusDef) {
        let game = self.game;
        let mut pending: Vec<Vec<&str>> = o.counts_as.iter().map(|c| vec![c.as_str()]).collect();
        while let Some(path) = pending.pop() {
            let Some(last) = path.last().copied() else {
                continue;
            };
            if last == o.name {
                self.error(
                    o.span,
                    format!(
                        "status `{}` counts as itself, through {}",
                        o.name,
                        path.iter()
                            .map(|s| format!("`{s}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
                return;
            }
            if path.len() > 16 || path[..path.len() - 1].contains(&last) {
                continue;
            }
            if let Some(next) = game.status(last) {
                for c in &next.counts_as {
                    let mut longer = path.clone();
                    longer.push(c);
                    pending.push(longer);
                }
            }
        }
    }

    /// A sustain's `label`, `limit` and `while` are read on the source.
    pub(super) fn check_sustains(&mut self) {
        let game = self.game;
        for s in &game.sustains {
            let scope = scope_with_self(Shape::Entity(s.applies_to.clone()));
            self.expr(&s.label, &scope);
            if let Some(l) = &s.limit {
                self.number(l, &scope, "`limit`");
            }
            if let Some(w) = &s.while_true {
                self.condition(w, &scope, "`while`");
            }
        }
    }

    /// A status's rule is about the instance's own life: it changes only its
    /// target and the instance, so a status does not become an object which
    /// runs the game (see Rules of a status in docs/dsl/statuses.md). A procedure it
    /// calls is held to the same, with its arguments put in.
    pub(super) fn status_rule_effects(&mut self, rule: &RuleDef) {
        for effect in &rule.effects {
            let problem = match &effect.kind {
                EffectKind::Call { procedure, .. } => {
                    status_effect_problem(self.game, effect, None, 0)
                        .map(|p| format!("calls `{procedure}`, which {p}"))
                }
                _ => status_effect_problem(self.game, effect, None, 0).map(str::to_string),
            };
            if let Some(problem) = problem {
                self.diags.push(
                    Diagnostic::new(effect.span, format!("rule `{}` of a status {problem}", rule.name))
                        .with_help("a status's rule changes only its target (`self`) and the instance; a rule which changes the rest of the world goes on an entity type, with `applies_to`"),
                );
            }
        }
    }

    /// Whether the target of `status` or `end_status` can have it.
    /// A status given by an expression must give a status, where the
    /// checker can see what it gives; one it cannot is checked in play.
    pub(super) fn status_value(&mut self, given: Option<&Expr>, scope: &Scope) {
        let Some(e) = given else {
            return;
        };
        let shape = self.expr(e, scope);
        if !matches!(
            shape,
            Shape::Block(crate::model::BlockKind::Status) | Shape::Unknown
        ) {
            self.error(
                e.span,
                format!(
                    "`status` must give a status, e.g. `status.poisoned`, but this is {}",
                    shape.describe()
                ),
            );
        }
    }

    pub(super) fn status_target_entity(
        &mut self,
        status: Option<&str>,
        target: &Expr,
        shape: &Shape,
    ) {
        let game = self.game;
        let Some((status, o)) = status.and_then(|s| Some((s, game.status(s)?))) else {
            return;
        };
        let wrong = match shape {
            Shape::Entity(t) => !game.related(t, &o.applies_to),
            Shape::Unknown | Shape::AnyOf(_) => false,
            _ => true,
        };
        if wrong {
            self.error(
                target.span,
                format!(
                    "status `{status}` applies to `{}`, but this is {}",
                    o.applies_to,
                    shape.describe()
                ),
            );
        }
    }

    fn status_attributes(
        &mut self,
        o: &StatusDef,
        attributes: &[(String, Expr)],
        block: Block,
        scope: &Scope,
    ) {
        for (name, value) in attributes {
            let shape = self.expr(value, scope);
            let ty = self.status_target(o, name, value, block);
            if let Some(ty) = ty {
                self.check_set_value(value, &shape, name, &ty);
            }
        }
    }

    /// Whether a status can change this attribute, reporting why not. Gives
    /// its type, if it has a declared one.
    fn status_target(
        &mut self,
        o: &StatusDef,
        name: &str,
        value: &Expr,
        block: Block,
    ) -> Option<AttrType> {
        let game = self.game;
        let ty = &o.applies_to;
        if let Some(a) = game.attribute(ty, name) {
            return Some(a.ty.clone());
        }
        if name == "name" || name == "description" {
            if block == Block::Stores {
                self.diags.push(
                    Diagnostic::new(value.span, format!("`{name}` cannot be in `stores`"))
                        .with_help(format!("replace it in `values` instead: nothing can change `{name}`, so it needs no store of its own")),
                );
                return None;
            }
            return Some(AttrType::String);
        }
        if BUILTIN_ATTRIBUTES.contains(&name) {
            self.diags.push(
                Diagnostic::new(value.span, format!("a status cannot replace `{name}`"))
                    .with_help("a form stands where the entity stood, and is still its type"),
            );
        } else if game.slot_of(ty, name).is_some() || game.container_of(ty, name).is_some() {
            self.diags.push(
                Diagnostic::new(
                    value.span,
                    format!("`{name}` holds things, so it cannot be replaced"),
                )
                .with_help(format!("use `closes = [{name}]` to make it read as empty")),
            );
        } else if game.derived(ty, name).is_some() {
            if block == Block::Stores {
                self.diags.push(
                    Diagnostic::new(
                        value.span,
                        format!(
                            "`{name}` is a derived attribute of `{ty}`, so it cannot be stored"
                        ),
                    )
                    .with_help("replace it in `values` instead"),
                );
            }
        } else {
            let names = game.attributes_of(ty);
            let names = names.iter().map(|a| a.name.as_str());
            let mut d = Diagnostic::new(
                value.span,
                format!("unknown attribute `{name}` on entity type `{ty}`"),
            );
            d = d.with_help(unknown_help(name, names, &format!("attributes of a {ty}")));
            self.diags.push(d);
        }
        None
    }

    /// A status's `bonus` and `final` name numbers of its target. A bonus
    /// is worked out with `self` as the target. `final` has only `under`,
    /// holding the number it sets with every bonus counted, e.g.
    /// `under.SPEED` (see Bonuses and final values in docs/dsl/statuses.md).
    fn numbers_of(&mut self, o: &StatusDef, bonus_scope: &Scope) {
        let game = self.game;
        let bonuses = o.bonuses.iter().flat_map(|b| {
            b.values
                .iter()
                .map(move |v| ("bonus", v, bonus_scope.clone()))
        });
        let finals = o.finals.iter().map(|v| {
            let under = Shape::Fields([(v.0.clone(), Shape::Value(Kind::Number))].into());
            let mut scope = Scope::new();
            scope.insert("under".into(), under);
            ("final", v, scope)
        });
        for (block, (name, value), scope) in bonuses.chain(finals) {
            self.number(value, &scope, &format!("`{name}` in `{block}`"));
            let ty = &o.applies_to;
            let number = match (game.attribute(ty, name), game.derived(ty, name)) {
                (Some(a), _) => Some(a.ty == AttrType::Number),
                (None, Some(_)) => None,
                (None, None) => {
                    let names = game.attributes_of(ty);
                    let mut d = Diagnostic::new(
                        value.span,
                        format!("unknown attribute `{name}` on entity type `{ty}`"),
                    );
                    d = d.with_help(unknown_help(
                        name,
                        names.iter().map(|a| a.name.as_str()),
                        &format!("attributes of a {ty}"),
                    ));
                    self.diags.push(d);
                    continue;
                }
            };
            if number == Some(false) {
                self.error(
                    value.span,
                    format!("`{block}` changes only numbers, and `{name}` of `{ty}` is not one"),
                );
            }
        }
        self.live_cycles(o);
    }

    /// A `live` bonus is worked out when read, so one on `X` which reads `Y`,
    /// where `Y` reads `X` again, through live bonuses or derived attributes,
    /// could read itself. Such a cycle is refused here, by attribute name,
    /// across every status and type, even where no world could put both on
    /// the same entities (see Bonuses and final values in docs/dsl/statuses.md).
    fn live_cycles(&mut self, o: &StatusDef) {
        let game = self.game;
        // By name, whoever it is read on: the source can be the target, and
        // `self.hand.X` reads `X` of something which may have bonuses too.
        // An instance's own values have none, and nor does what `base` reads.
        let reads = |e: &Expr| -> Vec<String> {
            // By address, as `walk` lends each expression only for a moment.
            let mut beneath: Vec<*const Expr> = Vec::new();
            e.walk(&mut |x| {
                if let ExprKind::Call(name, args) = &x.kind
                    && name == "base"
                {
                    args.iter().for_each(|a| {
                        beneath.extend(a.longest_paths().into_iter().map(std::ptr::from_ref))
                    });
                }
            });
            e.longest_paths()
                .into_iter()
                .filter(|p| !beneath.contains(&std::ptr::from_ref(*p)))
                .filter_map(|p| p.path())
                .filter(|(root, _)| matches!(*root, "self" | "source" | "target"))
                .filter_map(|(_, rest)| rest.last().map(|n| n.to_string()))
                .collect()
        };
        // What each attribute name reads when it is read.
        let mut edges: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for s in &game.statuses {
            for b in s.bonuses.iter().filter(|b| b.live) {
                for (name, value) in &b.values {
                    edges.entry(name.clone()).or_default().extend(reads(value));
                }
            }
        }
        for t in &game.entity_types {
            for d in &t.derived {
                edges
                    .entry(d.name.clone())
                    .or_default()
                    .extend(reads(&d.value));
            }
        }
        for b in o.bonuses.iter().filter(|b| b.live) {
            for (name, value) in &b.values {
                let mut seen = std::collections::BTreeSet::new();
                let mut pending: Vec<String> = reads(value);
                while let Some(next) = pending.pop() {
                    if next == *name {
                        self.diags.push(
                            Diagnostic::new(
                                value.span,
                                format!("this `live` bonus to `{name}` could read itself, through what it reads"),
                            )
                            .with_help(format!("work it out once, as it starts, by leaving out `live`, or read the number beneath every status with `base(self.{name})`")),
                        );
                        break;
                    }
                    if seen.insert(next.clone()) {
                        pending.extend(edges.get(&next).cloned().unwrap_or_default());
                    }
                }
            }
        }
    }

    fn status_both(&mut self, o: &StatusDef) {
        for (name, value) in &o.stores {
            if o.values.iter().any(|(n, _)| n == name) {
                self.diags.push(
                    Diagnostic::new(
                        value.span,
                        format!("`{name}` is in both `values` and `stores`"),
                    )
                    .with_help("`values` works it out when read, and `stores` keeps a value of its own, so choose one"),
                );
            }
        }
    }

    /// `carried_by` and `carried_in` go together, and name an item which can
    /// go in a holder of a target, and gives the status there (see Carried
    /// as an item in docs/dsl/statuses.md).
    fn status_carried(&mut self, o: &StatusDef) {
        let game = self.game;
        let (by, holder) = match (&o.carried_by, &o.carried_in) {
            (Some(by), Some(holder)) => (by, holder),
            (None, None) => return,
            (Some(_), None) => {
                self.error(
                    o.span,
                    format!("status `{}` has `carried_by`, so it needs `carried_in`: the slot or container of its target the item goes in", o.name),
                );
                return;
            }
            (None, Some(_)) => {
                self.error(
                    o.span,
                    format!("status `{}` has `carried_in`, so it needs `carried_by`: the definition of the item", o.name),
                );
                return;
            }
        };
        let Some(def) = game.definition(by) else {
            return;
        };
        // The holders of that name on the types it applies to
        let holders: Vec<_> = game
            .entity_types
            .iter()
            .filter(|t| game.is_a(&t.name, &o.applies_to))
            .filter_map(|t| {
                let slot = game.slot_of(&t.name, holder).map(|h| (true, h));
                slot.or_else(|| game.container_of(&t.name, holder).map(|h| (h.grants, h)))
            })
            .collect();
        if holders.is_empty() {
            self.diags.push(
                Diagnostic::new(
                    o.span,
                    format!(
                        "`carried_in` names `{holder}`, which is not a slot or container of any `{}`",
                        o.applies_to
                    ),
                )
                .with_help(unknown_help(
                    holder,
                    holder_names(game, &o.applies_to),
                    &format!("slots and containers of a {}", o.applies_to),
                )),
            );
            return;
        }
        if !holders
            .iter()
            .any(|(_, h)| game.is_a(&def.entity_type, &h.holds))
        {
            self.error(
                o.span,
                format!(
                    "`carried_by` names `{by}`, an item of type `{}`, which `{holder}` does not hold",
                    def.entity_type
                ),
            );
        }
        if !holders.iter().any(|(grants, _)| *grants) {
            self.diags.push(
                Diagnostic::new(
                    o.span,
                    format!("`carried_in` names the container `{holder}`, which does not grant, so the item would give nothing there"),
                )
                .with_help("give the container `grants = true`, or use a slot"),
            );
        }
        let gives = def
            .gives
            .iter()
            .any(|g| matches!(&g.gives, crate::model::Given::Status(s) if s == &o.name));
        if !gives {
            self.diags.push(
                Diagnostic::new(
                    o.span,
                    format!(
                        "`carried_by` names `{by}`, which has no `grant` giving status `{}`, so the item would not give it",
                        o.name
                    ),
                )
                .with_help(format!("add `grant \"{}\" {{ status = {} }}` to the definition", o.name, o.name)),
            );
        }
    }

    fn status_holders(&mut self, o: &StatusDef) {
        let game = self.game;
        for name in &o.closes {
            let ty = &o.applies_to;
            if game.slot_of(ty, name).is_none() && game.container_of(ty, name).is_none() {
                self.diags.push(
                    Diagnostic::new(
                        o.span,
                        format!(
                            "`closes` names `{name}`, which is not a slot or container of `{ty}`"
                        ),
                    )
                    .with_help(unknown_help(
                        name,
                        holder_names(game, ty),
                        &format!("slots and containers of a {ty}"),
                    )),
                );
            }
        }
    }

    fn status_actions(&mut self, o: &StatusDef, actions: &[String], key: &str) {
        let game = self.game;
        for name in actions {
            let Some(a) = game.action(name) else {
                continue;
            };
            let takes = game.is_a(&o.applies_to, &a.actor);
            if !takes && (key == "adds" || !game.is_a(&a.actor, &o.applies_to)) {
                self.diags.push(Diagnostic::new(
                    o.span,
                    format!(
                        "`{key}` names `{name}`, an action of `{}`, which `{}` cannot take",
                        a.actor, o.applies_to
                    ),
                ));
            }
            if key == "adds" && o.removes.contains(name) {
                self.diags.push(Diagnostic::new(
                    o.span,
                    format!("`{name}` is in both `adds` and `removes`"),
                ));
            }
        }
    }

    fn status_hook(&mut self, hook: &StatusHookDef, scope: &Scope) {
        let mut scope = scope.clone();
        self.calls(&hook.effects, &mut scope, false, None);
        if let Some(m) = &hook.message {
            self.expr(m, &scope);
        }
        self.effects(&hook.effects, &scope);
        for e in &hook.effects {
            self.changes_form(e);
        }
    }

    /// `instance` is for reading what the status held. What changes it is `self`.
    fn changes_form(&mut self, e: &EffectDef) {
        let (EffectKind::Set { attribute, .. }
        | EffectKind::Change { attribute, .. }
        | EffectKind::Reset {
            entity: attribute, ..
        }) = &e.kind
        else {
            return;
        };
        if matches!(attribute.path(), Some(("instance", _))) {
            self.diags.push(
                Diagnostic::new(e.span, "`instance` can be read, but not changed")
                    .with_help("to change a value, name it through `self`"),
            );
        }
    }
}

/// Why an effect of a status's rule reaches further than its target and the
/// instance, if it does. In a procedure, `args` are the paths its caller's
/// arguments give, so `param.target` given `self` is the target.
fn status_effect_problem(
    game: &GameDefinition,
    effect: &EffectDef,
    args: Option<&BTreeMap<String, Vec<String>>>,
    depth: usize,
) -> Option<&'static str> {
    let path = |e: &Expr| status_path(e, args);
    let on_self = |e: &Expr| {
        path(e).is_some_and(|p| matches!(p.first().map(String::as_str), Some("self" | "instance")))
    };
    let just_self = |e: &Expr| path(e).is_some_and(|p| p == ["self"]);
    match &effect.kind {
        EffectKind::Set { attribute, .. } | EffectKind::Change { attribute, .. } => {
            (!on_self(attribute))
                .then_some("changes something other than its target or the instance")
        }
        EffectKind::Reset { entity, .. } => {
            (!on_self(entity)).then_some("changes something other than its target or the instance")
        }
        EffectKind::StartStatus { target, many, .. } => (*many || !just_self(target))
            .then_some("starts a status on something other than its target"),
        EffectKind::EndStatus { target, .. } => {
            (!just_self(target)).then_some("ends a status on something other than its target")
        }
        EffectKind::Emit {
            target, targets, ..
        } => (targets.is_some() || !target.as_ref().is_some_and(just_self))
            .then_some("sends an event to something other than its target"),
        EffectKind::Schedule { target, .. } => (!target.as_ref().is_some_and(just_self))
            .then_some("schedules an event for something other than its target"),
        EffectKind::Reroll { .. }
        | EffectKind::AddToRoll { .. }
        | EffectKind::ReplaceRoll { .. } => None,
        // Procedures cannot call themselves, so this ends; the depth is
        // only a guard.
        EffectKind::Call {
            procedure, args: a, ..
        } if depth < 32 => {
            let p = game.procedure(procedure)?;
            let given: BTreeMap<String, Vec<String>> = a
                .iter()
                .filter_map(|(name, value)| Some((name.clone(), status_path(value, args)?)))
                .collect();
            p.effects
                .iter()
                .find_map(|e| status_effect_problem(game, e, Some(&given), depth + 1))
        }
        _ => Some("changes more than its target and the instance"),
    }
}

/// `e` as a path from names a status's rule knows, with a procedure's
/// `param.<name>` the path its argument gives, or `None` if it is not one.
fn status_path(e: &Expr, args: Option<&BTreeMap<String, Vec<String>>>) -> Option<Vec<String>> {
    let (root, rest) = e.path()?;
    let (mut start, rest) = match (root, args) {
        ("param", Some(args)) => {
            let (first, more) = rest.split_first()?;
            (args.get(*first)?.clone(), more)
        }
        // `instance` is the rule's, and a procedure has none of its own
        ("instance", Some(_)) => return None,
        _ => (vec![root.to_string()], rest.as_slice()),
    };
    start.extend(rest.iter().map(|s| (*s).to_string()));
    Some(start)
}
