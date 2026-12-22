//! Effects, and the events they send.

use std::collections::BTreeMap;

use super::shapes::{
    Kind, Scope, Shape, die_shape, fits, fits_parameter, narrowed, roll_shape, step_shape,
    type_shape,
};
use super::{BUILTIN_ATTRIBUTES, Checker, holder_names};
use crate::diag::{Diagnostic, Span, closest, unknown_help};
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AttrType, CONTROL_CHANGED, CreateDef, ENGINE_ENTERED, ENGINE_LEFT, ENGINE_MOVED, EffectDef,
    EffectKind, ORIGIN, ParamType, RECOVERED, ROLL_EVENTS, TURN_ENDED, TURN_STARTED, WalkDef,
};

/// What a `walk`'s `then` event is told, which it may also declare.
const WALK_ENDED_FIELDS: &[&str] = &["from", "to", "how", "steps", "stopped"];

impl Checker<'_> {
    /// A command a `remind` offers is one there is, which runs once: a
    /// command for the whole party would run for each seat.
    fn check_reminded_command(&mut self, span: Option<Span>, name: &str) {
        let game = self.game;
        let Some(command) = game.commands.iter().find(|c| c.name == name) else {
            let mut d = Diagnostic::new(
                span,
                format!("a `remind` offers command `{name}`, and there is no such command"),
            );
            if let Some(c) = closest(name, game.commands.iter().map(|c| c.name.as_str())) {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
            return;
        };
        if command.party {
            self.diags.push(
                Diagnostic::new(span, format!("a `remind` offers command `{name}`, which is for the whole party, so it would run once for each seated character"))
                    .with_help("name a command which runs once, or one for the GM's choice (`one = true`)"),
            );
        }
    }
    pub(super) fn effects(&mut self, effects: &[EffectDef], scope: &Scope) {
        for e in effects {
            let each;
            let scope = match &e.for_each {
                Some(list) => {
                    each = self.for_each_scope(list, scope);
                    &each
                }
                None => scope,
            };
            if let Some(w) = &e.when {
                self.condition(w, scope, "`when`");
            }
            let narrow = narrowed(scope, e.when.as_ref());
            match &e.when {
                Some(w) => self.knowing(w, true, |c| c.effect(e, &narrow)),
                None => self.effect(e, &narrow),
            }
        }
    }

    /// The scope of an effect run for each item of a list, with `each` the
    /// item (see `for_each` on options and on effects in MVP36.md).
    pub(super) fn for_each_scope(&mut self, list: &Expr, scope: &Scope) -> Scope {
        let shape = self.expr(list, scope);
        let item = match &shape {
            Shape::Entities(t) => Shape::Entity(t.clone()),
            Shape::Definitions(t) => Shape::Definition(t.clone()),
            Shape::Instances => Shape::Instance(None),
            Shape::Records(fields) => Shape::Fields(fields.clone()),
            Shape::Value(Kind::List) | Shape::Unknown | Shape::AnyOf(_) => Shape::Unknown,
            other => {
                self.error(
                    list.span,
                    format!("`for_each` needs a list, but this is {}", other.describe()),
                );
                Shape::Unknown
            }
        };
        let mut inner = scope.clone();
        inner.insert("each".into(), item);
        inner
    }

    fn effect(&mut self, e: &EffectDef, scope: &Scope) {
        match &e.kind {
            EffectKind::Set { attribute, value } => {
                let target = self.target_attribute(attribute, scope, "set");
                let shape = self.expr(value, scope);
                if let Some((name, ty)) = target {
                    self.check_set_value(value, &shape, &name, &ty);
                }
            }
            EffectKind::Change { attribute, by } => {
                self.target_attribute(attribute, scope, "change");
                let shape = self.expr(by, scope);
                if !fits(self.game, &shape, &AttrType::Number) {
                    self.error(
                        by.span,
                        format!("`by` must be a number, but this is {}", shape.describe()),
                    );
                }
            }
            EffectKind::Reset { entity, attributes } => self.check_reset(entity, attributes, scope),
            EffectKind::Move { entity, to, at } => {
                self.check_move(entity, to.as_ref(), at.as_ref(), scope)
            }
            EffectKind::Walk(walk) => self.check_walk(e, walk, scope),
            EffectKind::Create(create) => self.check_create(e, create, scope),
            EffectKind::Remove { entity } => self.moving_entity(entity, scope, "`remove`"),
            EffectKind::Learn {
                ability,
                target,
                source,
            } => self.learnt(ability, target.as_ref(), source.as_ref(), scope),
            EffectKind::Forget { ability }
            | EffectKind::Use { ability }
            | EffectKind::RecoverUse { ability } => {
                self.an_ability(ability, scope);
            }
            EffectKind::Prepare { ability, ready } => {
                self.an_ability(ability, scope);
                self.condition(ready, scope, "`ready`");
            }
            EffectKind::Recover { recovery, targets } => self.recovers(recovery, targets, scope),
            EffectKind::Shuffle { container, gather } => {
                self.holder_argument(container, scope, "container", true);
                for g in gather {
                    self.holder_argument(g, scope, "gather", false);
                }
            }
            EffectKind::Draw {
                from,
                to,
                count,
                until,
                refill,
            } => self.check_draw(
                from,
                to,
                count.as_ref(),
                until.as_ref(),
                refill.as_ref(),
                scope,
            ),
            EffectKind::StopWalk { entity } => self.moving_entity(entity, scope, "`stop_walk`"),
            EffectKind::StopAct { act, .. } => {
                self.expr(act, scope);
            }
            EffectKind::Face { entity, degrees } => {
                self.moving_entity(entity, scope, "`face`");
                self.number(degrees, scope, "`degrees`");
            }
            EffectKind::Emit {
                event,
                target,
                targets,
                args,
            } => {
                if let Some(t) = target {
                    self.expr(t, scope);
                    self.time_event_target(t, event);
                }
                if let Some(t) = targets {
                    self.emit_targets(t, event, scope);
                }
                self.event_args(e, event, args, scope);
            }
            EffectKind::EndScenario { message, ending } => {
                if let Some(m) = message {
                    self.expr(m, scope);
                }
                if let Some(e) = ending {
                    self.check_ending(e, scope);
                }
            }
            EffectKind::RequestTime {
                amount,
                reason,
                long,
                key,
            } => {
                self.needs_time(e.span, "`request_time`");
                self.number(amount, scope, "`amount`");
                if let Some(r) = reason {
                    self.expr(r, scope);
                }
                if let Some(l) = long {
                    self.condition(l, scope, "`long`");
                }
                if let Some(k) = key {
                    self.expr(k, scope);
                }
            }
            EffectKind::Remind {
                note,
                title,
                entity,
                command,
                label,
                on,
            } => {
                self.expr(note, scope);
                for e in title.iter().chain(entity).chain(label).chain(on) {
                    self.expr(e, scope);
                }
                if let Some(name) = command {
                    self.check_reminded_command(e.span, name);
                }
            }
            EffectKind::Reroll { roll, dice, .. } => {
                self.roll_argument(roll, scope);
                if let Some(d) = dice {
                    let mut at = scope.clone();
                    at.insert("each".into(), die_shape());
                    self.condition(d, &at, "`dice`");
                }
            }
            EffectKind::AddToRoll {
                roll,
                add,
                source,
                tags,
            } => {
                self.roll_argument(roll, scope);
                let shape = self.expr(add, scope);
                self.check_dice_or_number(add, &shape, "1d6", "`add`");
                if let Some(s) = source {
                    self.expr(s, scope);
                }
                if let Some(t) = tags {
                    self.roll_tags(t, scope);
                }
            }
            EffectKind::SetOutcome {
                roll,
                succeeded,
                source,
            } => {
                self.roll_argument(roll, scope);
                self.condition(succeeded, scope, "`succeeded`");
                if let Some(s) = source {
                    self.expr(s, scope);
                }
            }
            EffectKind::ReplaceRoll {
                roll,
                value,
                source,
            } => {
                self.roll_argument(roll, scope);
                self.number(value, scope, "`value`");
                if let Some(s) = source {
                    self.expr(s, scope);
                }
            }
            EffectKind::StartStatus {
                status,
                target,
                many,
                source,
                lasts,
                sustain: _,
                sustain_when,
                params,
            } => {
                self.status_value(status.given(), scope);
                self.status_params(e, status.named(), params, scope);
                let one = self.status_targets(target, *many, scope);
                self.status_target_entity(status.named(), target, &one);
                if let Some(s) = source {
                    let shape = self.expr(s, scope);
                    if !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
                        self.error(
                            s.span,
                            format!(
                                "`source` must be an entity, but this is {}",
                                shape.describe()
                            ),
                        );
                    }
                }
                if let Some(l) = lasts {
                    self.lasts(e, l, scope);
                }
                if let Some(w) = sustain_when {
                    self.condition(w, scope, "what `sustain` asks");
                }
            }
            EffectKind::EndStatus {
                status,
                target,
                stacks,
                source,
            } => {
                self.status_value(status.given(), scope);
                let shape = self.expr(target, scope);
                self.status_target_entity(status.named(), target, &shape);
                if let Some(n) = stacks {
                    self.number(n, scope, "`stacks`");
                }
                if let Some(s) = source {
                    self.expr(s, scope);
                }
            }
            EffectKind::EndSustain { source, of_use, .. } => {
                if let Some(s) = source {
                    self.expr(s, scope);
                }
                if let Some(u) = of_use {
                    self.expr(u, scope);
                }
            }
            EffectKind::EndUse { of_use } => {
                self.expr(of_use, scope);
            }
            EffectKind::Play {
                seat,
                entity,
                lasts,
            } => {
                self.expr(seat, scope);
                self.moving_entity(entity, scope, "`play`");
                if let Some(l) = lasts {
                    self.lasts(e, l, scope);
                }
            }
            EffectKind::EndPlay { seat } => {
                self.expr(seat, scope);
            }
            EffectKind::Schedule {
                event,
                target,
                after,
                args,
                key,
            } => {
                self.needs_time(e.span, "`schedule`");
                if let Some(k) = key {
                    self.expr(k, scope);
                }
                if let Some(t) = target {
                    self.expr(t, scope);
                    self.time_event_target(t, event);
                }
                self.number(after, scope, "`after`");
                self.event_args(e, event, args, scope);
            }
            EffectKind::Unschedule { key } => {
                self.needs_time(e.span, "`unschedule`");
                self.expr(key, scope);
            }
            EffectKind::StartEncounter { .. }
            | EffectKind::EndEncounter
            | EffectKind::JoinEncounter { .. }
            | EffectKind::LeaveEncounter { .. } => self.check_encounter(e, scope),
            // Checked with the calls, in the order they are made.
            EffectKind::Call { .. } => {}
        }
    }

    fn check_move(&mut self, entity: &Expr, to: Option<&Expr>, at: Option<&Expr>, scope: &Scope) {
        self.moving_entity(entity, scope, "`move`");
        if let Some(to) = to {
            self.move_destination(to, scope);
        }
        if let Some(at) = at {
            let shape = self.expr(at, scope);
            if !matches!(shape, Shape::Value(Kind::Point) | Shape::Unknown) {
                self.error(
                    at.span,
                    format!("`at` must be a point, but this is {}", shape.describe()),
                );
            }
        }
    }

    fn check_draw(
        &mut self,
        from: &Expr,
        to: &Expr,
        count: Option<&Expr>,
        until: Option<&Expr>,
        refill: Option<&Expr>,
        scope: &Scope,
    ) {
        self.holder_argument(from, scope, "from", true);
        self.holder_argument(to, scope, "to", false);
        if let Some(r) = refill {
            self.holder_argument(r, scope, "refill", true);
        }
        for (name, e) in [("`count`", count), ("`until`", until)] {
            if let Some(e) = e {
                self.number(e, scope, name);
            }
        }
        let others = [Some(to), refill];
        let mut pairs = others
            .iter()
            .flatten()
            .map(|o| (from, *o))
            .collect::<Vec<_>>();
        pairs.extend(refill.map(|r| (to, r)));
        for (a, b) in pairs {
            if a.path().is_some() && a.path() == b.path() {
                self.error(
                    b.span,
                    "`from`, `to` and `refill` must all be different, or the draw would never end",
                );
            }
        }
    }

    /// An `emit`'s `targets`, which are a list of entities.
    fn emit_targets(&mut self, t: &Expr, event: &str, scope: &Scope) {
        let shape = self.expr(t, scope);
        self.time_event_target(t, event);
        if !matches!(
            shape,
            Shape::Entities(_) | Shape::Value(Kind::List) | Shape::Unknown
        ) {
            self.error(
                t.span,
                format!(
                    "`targets` must be a list of entities, but this is {}",
                    shape.describe()
                ),
            );
        }
    }

    /// An `end_scenario`'s `ending`, which is one of the scenario's endings.
    fn check_ending(&mut self, e: &Expr, scope: &Scope) {
        match self.expr(e, scope) {
            Shape::Block(crate::model::BlockKind::Ending) | Shape::Unknown => {}
            shape => self.error(
                e.span,
                format!("`ending` must be one of the scenario's endings, e.g. `ending.escaped`, but this is {}", shape.describe()),
            ),
        }
    }

    /// An `add_to_roll`'s `tags`, which are a list of roll tags.
    fn roll_tags(&mut self, t: &Expr, scope: &Scope) {
        let shape = self.expr(t, scope);
        if !matches!(shape, Shape::Value(Kind::List) | Shape::Unknown) {
            self.error(
                t.span,
                format!(
                    "`tags` must be a list of roll tags, e.g. [fire], but this is {}",
                    shape.describe()
                ),
            );
        }
    }

    /// What one of a `start_status`'s targets is: with `many`, the target is
    /// a list of them.
    fn status_targets(&mut self, target: &Expr, many: bool, scope: &Scope) -> Shape {
        let shape = self.expr(target, scope);
        match (&shape, many) {
            (Shape::Entities(t), true) => Shape::Entity(t.clone()),
            (Shape::Value(Kind::List) | Shape::Unknown, true) => Shape::Unknown,
            (other, true) => {
                self.error(
                    target.span,
                    format!(
                        "`targets` must be a list of entities, but this is {}",
                        other.describe()
                    ),
                );
                Shape::Unknown
            }
            (other, false) => other.clone(),
        }
    }

    /// An effect's `lasts`, a time, which needs the game to have time.
    /// What a `status` effect gives the params its status declares (see A
    /// status's own params in docs/dsl/statuses.md): each given is declared, and each
    /// declared without a `default` is given. Of a status worked out in
    /// play, only that some status declares what is given can be said; the
    /// rest is held where it starts.
    fn status_params(
        &mut self,
        e: &EffectDef,
        named: Option<&str>,
        params: &[(String, Expr)],
        scope: &Scope,
    ) {
        let game = self.game;
        let declared = |name: &str| match named {
            Some(s) => game
                .status(s)
                .and_then(|o| o.params.iter().find(|p| p.name == name)),
            None => game
                .statuses
                .iter()
                .find_map(|o| o.params.iter().find(|p| p.name == name)),
        };
        for (name, value) in params {
            let shape = self.expr(value, scope);
            let Some(param) = declared(name) else {
                let known: Vec<&str> = match named.and_then(|s| game.status(s)) {
                    Some(o) => o.params.iter().map(|p| p.name.as_str()).collect(),
                    None => Vec::new(),
                };
                let of = match named {
                    Some(s) => format!("status `{s}`"),
                    None => "any status".to_string(),
                };
                let mut d = Diagnostic::new(value.span, format!("{of} declares no param `{name}`"));
                if let Some(c) = closest(name, known.iter().copied()) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                } else if !known.is_empty() {
                    d = d.with_help(format!("its params are {}", known.join(", ")));
                } else {
                    d = d.with_help("declare it in the status with a `param` block");
                }
                self.diags.push(d);
                continue;
            };
            if let Some(ParamType::Value(ty)) = &param.ty
                && !fits_parameter(game, &shape, ty)
            {
                self.error(
                    value.span,
                    format!(
                        "param `{name}` is {}, but this is {}",
                        ty.describe(),
                        shape.describe()
                    ),
                );
            }
        }
        if let Some(o) = named.and_then(|s| game.status(s)) {
            for p in &o.params {
                if p.default.is_none() && !params.iter().any(|(n, _)| n == &p.name) {
                    self.error(
                        e.span,
                        format!(
                            "status `{}` needs its param `{}`: give it in a `params` block",
                            o.name, p.name
                        ),
                    );
                }
            }
        }
    }

    fn lasts(&mut self, e: &EffectDef, l: &Expr, scope: &Scope) {
        self.needs_time(e.span, "`lasts`");
        self.number(l, scope, "`lasts`");
    }

    /// Where a `move` or `create` puts something.
    fn move_destination(&mut self, to: &Expr, scope: &Scope) {
        match to.path() {
            None => self.error(
                to.span,
                "`to` must name a place, slot or container, e.g. `entity.<place>` or `self.<slot>`",
            ),
            Some((root, rest)) if root != "off_map" || !rest.is_empty() => {
                // A place, e.g. `entity.hall`, or what `let` and `call`
                // hold, are checked as any expression is.
                if let ExprKind::GetAttr(owner, name) = &to.kind
                    && !matches!(&owner.kind, ExprKind::Var(v) if !scope.contains_key(v))
                    && !matches!(owner.path(), Some(("let" | "call", _)))
                {
                    let shape = self.expr(owner, scope);
                    if let Shape::Instance(_) = shape {
                        self.holds_nothing(to.span, &shape, "`to`");
                    } else {
                        self.get_attr(to.span, shape, name, None, None);
                    }
                } else {
                    self.expr(to, scope);
                }
            }
            _ => {}
        }
    }

    /// A `reset` names attributes of its entity which have defaults to go
    /// back to.
    fn check_reset(&mut self, entity: &Expr, attributes: &[String], scope: &Scope) {
        let Shape::Entity(ty) = self.expr(entity, scope) else {
            return;
        };
        let game = self.game;
        for name in attributes {
            match game.attribute(&ty, name) {
                Some(_) if game.default_of(&ty, name).is_none() => self.diags.push(
                    Diagnostic::new(
                        entity.span,
                        format!(
                            "`{name}` has no default, so `reset` has nothing to put it back to"
                        ),
                    )
                    .with_help(format!("give `{name}` a `default`, or `set` it")),
                ),
                Some(_) => {}
                None if game.derived(&ty, name).is_some() => self.error(
                    entity.span,
                    format!("`{name}` is a derived attribute of `{ty}`, so it cannot be reset"),
                ),
                None => {
                    let mut d = Diagnostic::new(
                        entity.span,
                        format!("unknown attribute `{name}` on entity type `{ty}`"),
                    );
                    d = d.with_help(unknown_help(
                        name,
                        game.attributes_of(&ty).iter().map(|a| a.name.as_str()),
                        &format!("attributes of a {ty}"),
                    ));
                    self.diags.push(d);
                }
            }
        }
    }

    /// Whether what a `create` makes can ever go where `to` says, where the
    /// types show it.
    fn made_fits(&mut self, made: &str, to: &Expr, scope: &Scope) {
        let ExprKind::GetAttr(owner, name) = &to.kind else {
            return;
        };
        // `entity.hall` is a place, which holds anything.
        if matches!(&owner.kind, ExprKind::Var(v) if !scope.contains_key(v)) {
            return;
        }
        let Shape::Entity(ty) = self.expr(owner, scope) else {
            return;
        };
        let game = self.game;
        let Some(holder) = game
            .slot_of(&ty, name)
            .or_else(|| game.container_of(&ty, name))
        else {
            return;
        };
        if !game.related(made, &holder.holds) {
            self.error(
                to.span,
                format!(
                    "this makes a {made}, and `{name}` holds a {}, so it can never go there",
                    holder.holds
                ),
            );
        }
    }

    fn check_create(&mut self, e: &EffectDef, create: &CreateDef, scope: &Scope) {
        let shape = self.expr(&create.definition, scope);
        let made = match &shape {
            Shape::Definition(made) => made.clone(),
            Shape::Listed(made) => Some(made.clone()),
            Shape::Unknown => None,
            other => {
                self.diags.push(
                    Diagnostic::new(
                        create.definition.span,
                        format!(
                            "`definition` must be a definition, but this is {}",
                            other.describe()
                        ),
                    )
                    .with_help("name one, e.g. `definition.leap`, or read an attribute of type `definition`"),
                );
                None
            }
        };
        self.move_destination(&create.to, scope);
        if let Some(made) = &made {
            self.made_fits(made, &create.to, scope);
        }
        if let Some(at) = &create.at {
            let shape = self.expr(at, scope);
            // A list is a barrier's line (see Walls in docs/dsl/maps.md).
            if !matches!(
                shape,
                Shape::Value(Kind::Point | Kind::List) | Shape::Unknown
            ) {
                self.error(
                    at.span,
                    format!(
                        "`at` must be a point, or a list of them for a barrier's line, but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        for (name, value) in &create.values {
            let shape = self.expr(value, scope);
            let game = self.game;
            let Some(ty) = made.as_deref() else {
                continue;
            };
            let Some(attribute) = game.attribute(ty, name) else {
                self.diags.push(
                    Diagnostic::new(value.span, format!("a {ty} has no attribute `{name}`"))
                        .with_help(unknown_help(
                            name,
                            game.attributes_of(ty).iter().map(|a| a.name.as_str()),
                            &format!("attributes of a {ty}"),
                        )),
                );
                continue;
            };
            self.check_set_value(value, &shape, name, &attribute.ty);
        }
        if let Some(event) = &create.then {
            self.event_args(e, event, &create.args, scope);
        }
        // Kept up, or for a while (see Keeping up what was made in docs/dsl/statuses.md)
        if let Some(s) = &create.source {
            let shape = self.expr(s, scope);
            if !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
                self.error(
                    s.span,
                    format!(
                        "`source` must be an entity, but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        if let Some(w) = &create.sustain_when {
            self.condition(w, scope, "what `sustain` asks");
        }
        if let Some(l) = &create.lasts {
            self.needs_time(e.span, "`lasts`");
            self.number(l, scope, "`lasts`");
        }
    }

    /// A `shuffle` or `draw` names a slot or container, and where it takes
    /// the top card or changes the order, an ordered container. What is not
    /// known until the game runs is checked then.
    pub(super) fn holder_argument(&mut self, e: &Expr, scope: &Scope, what: &str, ordered: bool) {
        let ExprKind::GetAttr(owner, name) = &e.kind else {
            self.error(
                e.span,
                format!("`{what}` must name a slot or container, e.g. `self.deck`"),
            );
            return;
        };
        let ty = match self.expr(owner, scope) {
            Shape::Entity(ty) => ty,
            shape @ Shape::Instance(_) => {
                self.holds_nothing(e.span, &shape, &format!("`{what}`"));
                return;
            }
            _ => return,
        };
        let game = self.game;
        let container = game.container_of(&ty, name);
        if container.is_none() && game.slot_of(&ty, name).is_none() {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!("`{what}` must name a slot or container, and a {ty} has no `{name}`"),
                )
                .with_help(unknown_help(
                    name,
                    holder_names(game, &ty),
                    &format!("slots and containers of a {ty}"),
                )),
            );
        } else if ordered && !container.is_some_and(|c| c.ordered) {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!("`{what}` must be an ordered container, and `{name}` is not"),
                )
                .with_help("add `ordered = true` to the container, which only containers can have"),
            );
        }
    }

    /// What a `move`, `remove`, `walk`, `face` or `play` works on must be an
    /// entity, and not a status, which is in no place (see Instances in
    /// docs/engine/statuses.md).
    /// `start_encounter`, `end_encounter`, `join_encounter` and
    /// `leave_encounter` (see The GM in docs/engine/gm.md).
    fn check_encounter(&mut self, e: &EffectDef, scope: &Scope) {
        let Some(turns) = &self.game.system.turns else {
            self.error(
                e.span,
                "this game system has no turns; add a `turns` block to the system",
            );
            return;
        };
        let from = turns.from.clone();
        match &e.kind {
            EffectKind::StartEncounter {
                encounter: Some(prepared),
                with,
            } => {
                if let Some(with) = with {
                    self.error(
                        with.span,
                        "`with` and `encounter` cannot both be given: a prepared encounter takes its own creatures, and those in its place, as the rules choose",
                    );
                }
                let shape = self.expr(prepared, scope);
                if !matches!(
                    shape,
                    Shape::Block(crate::model::BlockKind::Encounter) | Shape::Unknown
                ) {
                    self.error(
                        prepared.span,
                        format!(
                            "`encounter` must be a prepared encounter, e.g. `encounter.hall_of_bones`, but this is {}",
                            shape.describe()
                        ),
                    );
                }
            }
            EffectKind::StartEncounter {
                with: Some(with), ..
            } => {
                let shape = self.expr(with, scope);
                if !matches!(
                    shape,
                    Shape::Entities(_) | Shape::Value(Kind::List) | Shape::Unknown
                ) {
                    self.error(
                        with.span,
                        format!(
                            "`with` must be a list of entities, but this is {}",
                            shape.describe()
                        ),
                    );
                }
            }
            EffectKind::JoinEncounter { entity, .. } | EffectKind::LeaveEncounter { entity } => {
                if let EffectKind::JoinEncounter { after: Some(a), .. } = &e.kind {
                    let shape = self.expr(a, scope);
                    if !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
                        self.error(
                            a.span,
                            format!(
                                "`after` must be an entity, but this is {}",
                                shape.describe()
                            ),
                        );
                    }
                }
                let what = if matches!(e.kind, EffectKind::JoinEncounter { .. }) {
                    "`join_encounter`"
                } else {
                    "`leave_encounter`"
                };
                match self.expr(entity, scope) {
                    Shape::Entity(t) if !self.game.related(&t, &from) => {
                        self.error(
                            entity.span,
                            format!("{what} needs a {from}, who can take part in turns, but this is a {t}"),
                        );
                    }
                    Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown => {}
                    shape => self.error(
                        entity.span,
                        format!("{what} needs an entity, but this is {}", shape.describe()),
                    ),
                }
            }
            _ => {}
        }
    }

    fn moving_entity(&mut self, entity: &Expr, scope: &Scope, what: &str) {
        let shape = self.expr(entity, scope);
        if let Shape::Instance(_) = shape {
            self.not_a_thing(entity.span, &shape, what);
        } else if !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
            self.error(
                entity.span,
                format!("{what} needs an entity, but this is {}", shape.describe()),
            );
        }
    }

    /// A status is in no place and holds nothing, so it cannot be moved,
    /// nor have anything put on it.
    fn not_a_thing(&mut self, span: Option<Span>, shape: &Shape, what: &str) {
        self.diags.push(
            Diagnostic::new(
                span,
                format!("{what} cannot act on {}, which is in no place", shape.describe()),
            )
            .with_help("a status starts and ends with `status` and `end_status`; to move what it is on, use `instance.target`"),
        );
    }

    fn holds_nothing(&mut self, span: Option<Span>, shape: &Shape, what: &str) {
        self.diags.push(
            Diagnostic::new(
                span,
                format!(
                    "{what} must name a place, slot or container, but {} holds nothing",
                    shape.describe()
                ),
            )
            .with_help(
                "a status has no slots or containers; to use what it is on, use `instance.target`",
            ),
        );
    }

    fn check_walk(&mut self, e: &EffectDef, walk: &WalkDef, scope: &Scope) {
        self.moving_entity(&walk.entity, scope, "`walk`");
        let shape = self.expr(&walk.path, scope);
        if !matches!(shape, Shape::Value(Kind::List) | Shape::Unknown) {
            self.error(
                walk.path.span,
                format!(
                    "`path` must be a list of points, e.g. `input.route`, but this is {}",
                    shape.describe()
                ),
            );
        }
        if let Some(forced) = &walk.forced {
            self.condition(forced, scope, "`forced`");
        }
        if let Some(with) = &walk.with {
            let shape = self.expr(with, scope);
            if !matches!(
                shape,
                Shape::Entities(_) | Shape::Value(Kind::List) | Shape::Unknown
            ) {
                self.error(
                    with.span,
                    format!(
                        "`with` must be a list of entities, e.g. `[for e in contents(self.location) : e if e != self]`, but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        if let Some(spends) = &walk.spends {
            self.target_attribute(spends, scope, "change");
        }
        if let Some(cost) = &walk.cost {
            let mut at = scope.clone();
            at.insert("each".into(), step_shape());
            self.number(cost, &at, "`cost`");
        }
        let game = self.game;
        let needs = walk.then.iter().filter_map(|t| game.event(t));
        for p in needs.flat_map(|ev| &ev.params) {
            if p.default.is_none() && !WALK_ENDED_FIELDS.contains(&p.name.as_str()) {
                self.error(
                    e.span,
                    format!(
                        "`then` sends an event with only what the walk knows, so `{}` needs a default",
                        p.name
                    ),
                );
            }
        }
    }

    /// What is added to a roll, or given back by a recharge, must be dice or
    /// a number. `what` names it, e.g. "`add`".
    pub(super) fn check_dice_or_number(&mut self, e: &Expr, shape: &Shape, dice: &str, what: &str) {
        if !fits(self.game, shape, &AttrType::String) && !fits(self.game, shape, &AttrType::Number)
        {
            self.error(
                e.span,
                format!(
                    "{what} must be dice, e.g. \"{dice}\", or a number, but this is {}",
                    shape.describe()
                ),
            );
        }
        // A number in quotes is text, which is not dice: it is refused here,
        // as the roll would halt on it (see Dice notation in docs/dsl/dice.md)
        if let ExprKind::String(text) = &e.kind
            && let Err(message) = crate::dice::Addition::parse(text)
        {
            let help = if text.trim().parse::<i64>().is_ok() {
                format!("write a number without quotes, e.g. `{}`", text.trim())
            } else {
                format!("write dice as notation, e.g. \"{dice}\", or a number without quotes")
            };
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!("{what} is \"{text}\", which is not dice notation ({message})"),
                )
                .with_help(help),
            );
            return;
        }
        self.notation(e);
    }

    /// `trigger` in a rule or event message: the event's target, and its
    /// parameters (see Events in docs/dsl/events.md).
    pub(super) fn trigger_shape(&self, event: Option<&str>) -> Shape {
        let mut fields = BTreeMap::new();
        fields.insert("target".to_string(), Shape::Unknown);
        fields.insert(ORIGIN.to_string(), super::shapes::origin_shape());
        if event.is_some_and(|e| ROLL_EVENTS.contains(&e)) {
            fields.insert("roll".to_string(), roll_shape(self.game));
        }
        if event == Some(RECOVERED) {
            fields.insert(
                "recovery".to_string(),
                Shape::Block(crate::model::BlockKind::Recovery),
            );
        }
        if event == Some(CONTROL_CHANGED) {
            for field in ["seat", "was", "now"] {
                fields.insert(field.to_string(), Shape::Unknown);
            }
        }
        if event == Some(ENGINE_MOVED) {
            fields.insert("from".to_string(), Shape::Unknown);
            fields.insert("to".to_string(), Shape::Value(Kind::Point));
            fields.insert("how".to_string(), Shape::Value(Kind::Text));
            fields.insert("step".to_string(), Shape::Value(Kind::Number));
        }
        if event == Some(crate::model::CLOCK_FILLED) {
            fields.insert("clock".to_string(), Shape::Value(Kind::Text));
        }
        if event == Some(crate::model::SESSION_STARTED)
            || event == Some(crate::model::SESSION_ENDED)
        {
            fields.insert("session".to_string(), Shape::Value(Kind::Number));
        }
        if event == Some(ENGINE_ENTERED) || event == Some(ENGINE_LEFT) {
            fields.insert(
                "region".to_string(),
                Shape::Block(crate::model::BlockKind::Region),
            );
        }
        if event == Some(crate::model::SITE_ENTERED) || event == Some(crate::model::SITE_LEFT) {
            fields.insert("site".to_string(), Shape::Value(Kind::Text));
            fields.insert("from".to_string(), Shape::Unknown);
            fields.insert("to".to_string(), Shape::Unknown);
        }
        if event == Some(TURN_STARTED) || event == Some(TURN_ENDED) {
            fields.insert("slot".to_string(), Shape::Value(Kind::Number));
        }
        // The inputs the act was taken with, as it chose them
        if event == Some(crate::model::ACTION_STARTED) {
            fields.insert("input".to_string(), Shape::Unknown);
        }
        if event.is_some_and(|e| self.walk_ends.contains(e)) {
            fields.insert("from".to_string(), Shape::Unknown);
            fields.insert("to".to_string(), Shape::Unknown);
            fields.insert("how".to_string(), Shape::Value(Kind::Text));
            fields.insert("steps".to_string(), Shape::Value(Kind::Number));
            fields.insert("stopped".to_string(), Shape::Unknown);
        }
        if let Some(ev) = event.and_then(|e| self.game.event(e)) {
            for p in &ev.params {
                let shape = match &p.ty {
                    Some(ParamType::Value(ty) | ParamType::Attribute(ty)) => type_shape(ty),
                    None => Shape::Unknown,
                };
                fields.insert(p.name.clone(), shape);
            }
        }
        Shape::Fields(fields)
    }

    /// An `emit`'s `args` must be the event's parameters.
    /// The time event has no target: a rule on it runs for every entity of
    /// its type (see Time in docs/dsl/time.md).
    pub(super) fn time_event_target(&mut self, target: &Expr, event: &str) {
        if self
            .game
            .system
            .time
            .as_ref()
            .is_some_and(|t| t.event == event)
        {
            self.diags.push(
                Diagnostic::new(
                    target.span,
                    format!("event `{event}` is the time event, so it has no target"),
                )
                .with_help("leave out `target`: a rule on the time event runs once for every entity of its type"),
            );
        }
    }

    pub(super) fn event_args(
        &mut self,
        e: &EffectDef,
        event: &str,
        args: &[(String, Expr)],
        scope: &Scope,
    ) {
        let game = self.game;
        let Some(ev) = game.event(event) else {
            return;
        };
        for (arg, value) in args {
            let shape = self.expr(value, scope);
            match ev.params.iter().find(|p| &p.name == arg) {
                None => {
                    let known: Vec<&str> = ev.params.iter().map(|p| p.name.as_str()).collect();
                    let mut d = Diagnostic::new(
                        value.span,
                        format!("event `{event}` has no parameter `{arg}`"),
                    );
                    if let Some(c) = closest(arg, known.iter().copied()) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    } else if known.is_empty() {
                        d = d.with_help(format!("add `param \"{arg}\" {{}}` to event `{event}`"));
                    } else {
                        d = d.with_help(format!("its parameters are {}", known.join(", ")));
                    }
                    self.diags.push(d);
                }
                Some(p) => {
                    if let Some(ParamType::Value(ty)) = &p.ty
                        && !fits_parameter(game, &shape, ty)
                    {
                        self.error(
                            value.span,
                            format!(
                                "parameter `{arg}` of event `{event}` is {}, but this is {}",
                                ty.describe(),
                                shape.describe()
                            ),
                        );
                    }
                }
            }
        }
        for p in &ev.params {
            if p.default.is_none() && !args.iter().any(|(a, _)| a == &p.name) {
                self.error(
                    e.span,
                    format!("event `{event}` needs `{}` in `args`", p.name),
                );
            }
        }
    }

    /// The `attribute` of `set` and `change` must name a stored attribute.
    /// Gives its name and type, where they can be known before play.
    pub(super) fn target_attribute(
        &mut self,
        attribute: &Expr,
        scope: &Scope,
        effect: &str,
    ) -> Option<(String, AttrType)> {
        if let Some(("param", [name])) = attribute.path().as_ref().map(|(r, x)| (*r, x.as_slice()))
        {
            let name = (*name).to_string();
            if self.attr_params.contains(&name) {
                return None;
            }
            self.diags.push(
                Diagnostic::new(attribute.span, format!("parameter `{name}` is a value, not an attribute, so it cannot be changed by `{effect}`"))
                    .with_help("declare it with `type = attribute(number)` to pass the attribute itself"),
            );
            return None;
        }
        let (owner, name) = match &attribute.kind {
            ExprKind::GetAttr(owner, name) => (owner.as_ref(), name.as_str()),
            _ => {
                self.error(
                    attribute.span,
                    format!("`attribute` must name an attribute, e.g. `input.target.<ATTRIBUTE>`, for `{effect}`"),
                );
                return None;
            }
        };
        // A clock is set and changed as an attribute is (see Clocks in
        // MVP36.md)
        if matches!(&owner.kind, ExprKind::Var(v) if v == "clock" && !scope.contains_key(v)) {
            self.expr(attribute, scope);
            return self
                .game
                .clock(name)
                .map(|_| (name.to_string(), AttrType::Number));
        }
        let type_name = match self.expr(owner, scope) {
            Shape::Entity(t) => t,
            // Several, where `set` and `change` reach one.
            list @ (Shape::Entities(_)
            | Shape::Instances
            | Shape::Records(_)
            | Shape::Value(Kind::List)) => {
                self.diags.push(
                    Diagnostic::new(
                        owner.span,
                        format!(
                            "this is {}, so it has no one `{name}` for `{effect}`",
                            list.describe()
                        ),
                    )
                    .with_help(
                        "name one of them, e.g. `[0]`, or `emit` an event with `targets` and change each in a rule",
                    ),
                );
                return None;
            }
            _ => return None,
        };
        let game = self.game;
        if let Some(a) = game.attribute(&type_name, name) {
            if effect == "change" && a.ty != AttrType::Number {
                self.error(
                    attribute.span,
                    format!(
                        "`change` needs a number attribute, but `{name}` is {}",
                        a.ty.describe()
                    ),
                );
            }
            return Some((name.to_string(), a.ty.clone()));
        }
        if game.derived(&type_name, name).is_some() {
            self.diags.push(
                Diagnostic::new(
                    attribute.span,
                    format!(
                        "`{name}` is a derived attribute, so it cannot be changed by `{effect}`"
                    ),
                )
                .with_help("change the attributes it is calculated from instead"),
            );
        } else if game.slot_of(&type_name, name).is_some()
            || game.container_of(&type_name, name).is_some()
        {
            self.diags.push(
                Diagnostic::new(
                    attribute.span,
                    format!(
                        "`{name}` is a slot or container, so it cannot be changed by `{effect}`"
                    ),
                )
                .with_help("use a `move` effect to move entities into or out of it"),
            );
        } else if BUILTIN_ATTRIBUTES.contains(&name) {
            self.error(
                attribute.span,
                format!("`{name}` is a built-in attribute, and cannot be changed by `{effect}`"),
            );
        } else {
            self.unknown_attribute(attribute.span, &type_name, name);
        }
        None
    }

    /// The value given to `set` must suit the attribute's type.
    pub(super) fn check_set_value(
        &mut self,
        value: &Expr,
        shape: &Shape,
        name: &str,
        ty: &AttrType,
    ) {
        if !fits(self.game, shape, ty) {
            self.diags.push(
                Diagnostic::new(
                    value.span,
                    format!(
                        "`{name}` is {}, but this value is {}",
                        ty.describe(),
                        shape.describe()
                    ),
                )
                .with_help(format!("give `{name}` a value of the right kind")),
            );
        } else {
            // One text, or each of those a set or list is written as
            let (values, items) = match (ty, &value.kind) {
                (AttrType::Enum(values), ExprKind::String(_)) => {
                    (values, std::slice::from_ref(value))
                }
                (AttrType::Set(inner) | AttrType::List(inner), ExprKind::Array(items)) => {
                    match inner.as_ref() {
                        AttrType::Enum(values) => (values, items.as_slice()),
                        _ => return,
                    }
                }
                _ => return,
            };
            for item in items {
                if let ExprKind::String(s) = &item.kind
                    && !values.contains(s)
                {
                    self.error(
                        item.span,
                        format!("`{name}`: {}", crate::model::not_among_values(s, values)),
                    );
                }
            }
        }
    }
}
