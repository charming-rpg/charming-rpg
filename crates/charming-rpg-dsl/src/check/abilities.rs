//! Abilities: Ability Kinds, recoveries, what has which abilities, and the
//! actions and effects which use them (see Abilities in docs/dsl/abilities.md).

use super::Checker;
use super::shapes::{Kind, Scope, Shape, fits, scope_with_self};
use crate::diag::Span;
use crate::expr::Expr;
use crate::model::{ActionDef, AttrType, DefinitionDef, EntityDef, Given, ProgressionDef, SOURCE};

impl<'g> Checker<'g> {
    pub(super) fn check_abilities(&mut self) {
        let game = self.game;
        for t in &game.entity_types {
            let Some(ability) = &t.ability else {
                continue;
            };
            // An ability is had, not put anywhere.
            let chain = game.type_chain(&t.name);
            let thing = chain.iter().any(|c| {
                c.is_map
                    || c.token.is_some()
                    || c.barrier.is_some()
                    || !c.slots.is_empty()
                    || !c.containers.is_empty()
            });
            if thing {
                self.error(
                    ability.span,
                    format!(
                        "`{}` is an Ability Kind, so it cannot be a map, stand on one, or hold anything",
                        t.name
                    ),
                );
            }
            let own = scope_with_self(Shape::Entity(t.name.clone()));
            let label = self.expr(&ability.label, &own);
            self.text(&ability.label, &label, "`label`");
            if let Some(uses) = &ability.uses {
                let mut own = own.clone();
                own.insert("holder".into(), Shape::Entity(ability.holder.clone()));
                self.number(uses, &own, "`uses`");
            }
            if let Some(ready) = &ability.ready {
                let mut holder = Scope::new();
                holder.insert("holder".into(), Shape::Entity(ability.holder.clone()));
                let label = self.expr(&ready.label, &holder);
                self.text(&ready.label, &label, "`label`");
                if let Some(limit) = &ready.limit {
                    self.number(limit, &holder, "`limit`");
                }
            }
        }
        for r in &game.recoveries {
            let scope = scope_with_self(Shape::Entity(r.applies_to.clone()));
            let label = self.expr(&r.label, &Scope::new());
            self.text(&r.label, &label, "`label`");
            for (attr, value) in &r.refill {
                let shape = self.expr(value, &scope);
                match game.attribute(&r.applies_to, attr) {
                    Some(a) if fits(game, &shape, &a.ty) => {}
                    Some(a) => self.error(
                        value.span,
                        format!(
                            "`{attr}` is {}, but this is {}",
                            a.ty.describe(),
                            shape.describe()
                        ),
                    ),
                    None => self.error(
                        value.span,
                        format!("`{attr}` is not a stored attribute of {}", r.applies_to),
                    ),
                }
            }
        }
        for d in &game.definitions {
            self.has_abilities(&d.abilities, &d.entity_type, d.span);
            if let Some(p) = &d.progression {
                self.check_progression(d, p);
            }
            self.check_recharges(d);
            self.check_holds(d);
            self.check_gives(d);
            for g in &d.grants {
                if self.kind_of_ability(g, d.span).is_some()
                    && game.ability_of(&d.entity_type).is_some()
                {
                    self.error(
                        d.span,
                        format!("`{}` is an ability, so it cannot grant one", d.name),
                    );
                }
            }
        }
        for e in &game.entities {
            self.has_abilities(&e.abilities, &e.entity_type, e.span);
            self.has_abilities(&e.abilities_learnt, &e.entity_type, e.span);
            self.check_learnt_not_ready(e);
            if game.ability_of(&e.entity_type).is_some() {
                self.error(
                    e.span,
                    format!(
                        "`{}` is an ability, which a character has, so it cannot be an entity of the scenario",
                        e.key
                    ),
                );
            }
        }
    }

    /// An entity's `abilities_learnt`: abilities of a kind which has `ready`,
    /// as one of a kind with none is always ready, and none also in its
    /// `abilities`, which would give it twice.
    fn check_learnt_not_ready(&mut self, e: &EntityDef) {
        let game = self.game;
        for name in &e.abilities_learnt {
            if e.abilities.contains(name) {
                self.error(
                    e.span,
                    format!(
                        "`{name}` is in `abilities` and in `abilities_learnt` of `{}`, so it would be had twice: keep it in one",
                        e.key
                    ),
                );
            }
            let Some(def) = game.definition(name) else {
                continue;
            };
            if game
                .ability_of(&def.entity_type)
                .is_some_and(|k| k.ready.is_none())
            {
                self.error(
                    e.span,
                    format!(
                        "`{name}` is a {}, which has no `ready` block, so every one had is ready: put it in `abilities`",
                        def.entity_type
                    ),
                );
            }
        }
    }

    /// What a definition holds: each a slot or container of its type, and
    /// each definition one that slot or container can hold, and a slot one
    /// at most (see Definitions in docs/dsl/definitions.md).
    fn check_holds(&mut self, d: &DefinitionDef) {
        let game = self.game;
        for (holder, definitions) in &d.holds {
            let slot = game.slot_of(&d.entity_type, holder);
            let Some(h) = slot.or_else(|| game.container_of(&d.entity_type, holder)) else {
                self.error(
                    d.span,
                    format!(
                        "`{}` holds something in `{holder}`, which is no slot or container of `{}`",
                        d.name, d.entity_type
                    ),
                );
                continue;
            };
            if slot.is_some() && definitions.len() > 1 {
                self.error(
                    d.span,
                    format!(
                        "`{}` holds {} things in slot `{holder}`, which holds one",
                        d.name,
                        definitions.len()
                    ),
                );
            }
            for held in definitions {
                let Some(def) = game.definition(held) else {
                    continue;
                };
                if !game.is_a(&def.entity_type, &h.holds) {
                    self.error(
                        d.span,
                        format!(
                            "`{}` holds `{held}` in `{holder}`, which holds a {}, and `{held}` is a {}",
                            d.name, h.holds, def.entity_type
                        ),
                    );
                }
            }
        }
    }

    /// A definition's recharges: only an ability with uses has them, and
    /// what they roll and give are dice or numbers (see Statuses in docs/dsl/statuses.md).
    fn check_recharges(&mut self, d: &DefinitionDef) {
        let game = self.game;
        if d.recharge.is_empty() {
            return;
        }
        let used = game
            .ability_of(&d.entity_type)
            .is_some_and(|a| a.uses.is_some());
        if !used {
            self.error(
                d.span,
                format!(
                    "`{}` has a recharge, which only an ability whose kind has `uses` can have",
                    d.name
                ),
            );
        }
        let scope = scope_with_self(Shape::Entity(d.entity_type.clone()));
        for r in &d.recharge {
            for (e, what) in r
                .gives
                .iter()
                .map(|e| (e, "`gives`"))
                .chain(r.roll.iter().map(|e| (e, "`roll`")))
            {
                let shape = self.expr(e, &scope);
                self.check_dice_or_number(e, &shape, "1d6+1", what);
            }
            if let Some(n) = &r.needs {
                self.number(n, &scope, "`needs`");
            }
        }
    }

    /// A definition's `grant` blocks: what each gives is a status or an
    /// ability some holder up its chain could have, its `when` a condition
    /// of `self` and `bearer`, and its `label` text (see What a definition
    /// gives in docs/dsl/abilities.md).
    fn check_gives(&mut self, d: &DefinitionDef) {
        let game: &'g crate::model::GameDefinition = self.game;
        if d.gives.is_empty() {
            return;
        }
        let bearers = game.bearer_types(&d.entity_type);
        for g in &d.gives {
            let bearer = match &g.gives {
                Given::Ability(name) => {
                    if game.ability_of(&d.entity_type).is_some() {
                        self.error(
                            g.span,
                            format!("`{}` is an ability, so it cannot grant one", d.name),
                        );
                    }
                    let Some(kind) = self.kind_of_ability(name, g.span) else {
                        continue;
                    };
                    let Some(holder) = game.ability_of(kind).map(|a| a.holder.clone()) else {
                        continue;
                    };
                    holder
                }
                Given::Status(name) => {
                    let Some(status) = game.status(name) else {
                        self.error(g.span, format!("there is no status `{name}`"));
                        continue;
                    };
                    status.applies_to.clone()
                }
            };
            if !bearers.iter().any(|b| game.is_a(b, &bearer)) {
                self.diags.push(
                    crate::diag::Diagnostic::new(
                        g.span,
                        format!(
                            "grant `{}` of `{}` gives `{}`, which only {bearer} can have, and no {bearer} can hold {} in a slot, or a container which grants",
                            g.name, d.name, g.gives.name(), d.entity_type
                        ),
                    )
                    .with_help("what a definition gives goes up through slots, and containers with `grants = true`, to the first holder which can have it"),
                );
            }
            let mut scope = scope_with_self(Shape::Entity(d.entity_type.clone()));
            scope.insert("bearer".into(), Shape::Entity(bearer));
            if let Some(when) = &g.when {
                let shape = self.expr(when, &scope);
                self.check_bool(when, &shape, "`when`");
            }
            if let Some(label) = &g.label {
                let shape = self.expr(label, &scope);
                self.text(label, &shape, "`label`");
            }
        }
    }

    /// A progression: its table keyed by level, a column of the abilities
    /// each level grants, and a level which is a number of what holds it
    /// (see Abilities in docs/dsl/abilities.md).
    fn check_progression(&mut self, d: &DefinitionDef, p: &ProgressionDef) {
        let game: &'g crate::model::GameDefinition = self.game;
        if game.ability_of(&d.entity_type).is_some() {
            self.error(
                p.span,
                format!("`{}` is an ability, so it cannot grant one", d.name),
            );
        }
        let own = scope_with_self(Shape::Entity(d.entity_type.clone()));
        let level = self.expr(&p.level, &own);
        self.check_number(&p.level, &level, "`level`");
        let Some(table) = game.table(&p.table) else {
            self.error(p.span, format!("there is no table `{}`", p.table));
            return;
        };
        let key = table.column(&table.key).map(|i| &table.columns[i]);
        if !table.ranged && !key.is_some_and(|c| c.ty == AttrType::Number) {
            self.error(
                p.span,
                format!(
                    "table `{}` is keyed by `{}`, which is not a level: a progression's table is keyed by a number, or a range",
                    table.name, table.key
                ),
            );
        }
        let Some(column) = table.column(&p.column) else {
            self.error(
                p.span,
                format!("table `{}` has no column `{}`", table.name, p.column),
            );
            return;
        };
        let ty = &table.columns[column].ty;
        let of_definitions = match ty {
            AttrType::Definition(_) => true,
            AttrType::List(inner) | AttrType::Set(inner) => {
                matches!(inner.as_ref(), AttrType::Definition(_))
            }
            _ => false,
        };
        if !of_definitions {
            self.error(
                p.span,
                format!(
                    "column `{}` of table `{}` is {}, and a progression grants definitions: make it `list(definition)`",
                    p.column,
                    table.name,
                    ty.describe()
                ),
            );
            return;
        }
        for row in &table.rows {
            let Some(cell) = row.cells.get(column) else {
                continue;
            };
            let items: Vec<&Expr> = match &cell.kind {
                crate::expr::ExprKind::Array(items) => items.iter().collect(),
                crate::expr::ExprKind::Null => Vec::new(),
                _ => vec![cell],
            };
            for item in items {
                if let Some((_, path)) = item.path()
                    && let [name] = path.as_slice()
                {
                    self.kind_of_ability(name, item.span.or(p.span));
                }
            }
        }
    }

    /// Each of `abilities` must be an ability which `holder` can have.
    fn has_abilities(&mut self, abilities: &[String], holder: &str, span: Option<Span>) {
        let game = self.game;
        for name in abilities {
            let Some(kind) = self.kind_of_ability(name, span) else {
                continue;
            };
            let Some(ability) = game.ability_of(kind) else {
                continue;
            };
            if !holder.is_empty() && !game.is_a(holder, &ability.holder) {
                self.error(
                    span,
                    format!(
                        "`{name}` is a {kind}, which only a {} can have, and this is a {holder}",
                        ability.holder
                    ),
                );
            }
        }
    }

    /// The Ability Kind of a definition named as an ability, reported if it
    /// is not one.
    fn kind_of_ability(&mut self, name: &str, span: Option<Span>) -> Option<&'g str> {
        let game: &'g crate::model::GameDefinition = self.game;
        let def = game.definition(name)?;
        if game.ability_of(&def.entity_type).is_none() {
            self.error(
                span,
                format!(
                    "`{name}` is a {}, which is not an Ability Kind",
                    def.entity_type
                ),
            );
            return None;
        }
        Some(def.entity_type.as_str())
    }

    /// An action's `ability` and `costs`: `source` is the ability, in
    /// everything it works out.
    pub(super) fn action_ability(&mut self, a: &ActionDef, scope: &mut Scope) {
        let game = self.game;
        if let Some(name) = &a.ability {
            match game.ability_kind_named(name) {
                Some(kind) => {
                    let holder = game.ability_of(kind).map(|k| k.holder.clone());
                    if let Some(holder) = holder
                        && !game.related(&a.actor, &holder)
                    {
                        self.error(
                            a.span,
                            format!(
                                "action `{}` is for a {kind}, which only a {holder} can have, and its actor is a {}",
                                a.name, a.actor
                            ),
                        );
                    }
                    scope.insert(SOURCE.into(), Shape::Entity(kind.to_string()));
                }
                None => self.error(
                    a.span,
                    format!(
                        "`ability` must be an Ability Kind or one of its definitions, and `{name}` is neither"
                    ),
                ),
            }
        }
        if !a.costs.is_empty() {
            self.paid_by(&a.actor, &a.costs, scope);
        }
    }

    /// A `learn` effect's ability: a definition of an Ability Kind.
    pub(super) fn learnt(
        &mut self,
        ability: &Expr,
        target: Option<&Expr>,
        source: Option<&Expr>,
        scope: &Scope,
    ) {
        let shape = self.expr(ability, scope);
        match &shape {
            Shape::Definition(Some(t)) if self.game.ability_of(t).is_none() => self.error(
                ability.span,
                format!("`ability` must be an ability's definition, but this is a definition of a {t}"),
            ),
            Shape::Listed(t) if self.game.ability_of(t).is_none() => self.error(
                ability.span,
                format!("`ability` must be an ability's definition, but this is a definition of a {t}"),
            ),
            Shape::Definition(_) | Shape::Listed(_) | Shape::Unknown => {}
            other => self.error(
                ability.span,
                format!(
                    "`ability` must be an ability's definition, e.g. `definition.fire_bolt`, but this is {}",
                    other.describe()
                ),
            ),
        }
        for (e, what) in [(target, "`target`"), (source, "`source`")] {
            let Some(e) = e else {
                continue;
            };
            let shape = self.expr(e, scope);
            if !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
                self.error(
                    e.span,
                    format!("{what} must be an entity, but this is {}", shape.describe()),
                );
            }
        }
    }

    /// An ability, to forget or ready: one a character has.
    pub(super) fn an_ability(&mut self, ability: &Expr, scope: &Scope) {
        let shape = self.expr(ability, scope);
        let ok = match &shape {
            Shape::Entity(t) => self.game.ability_of(t).is_some(),
            Shape::Unknown | Shape::AnyOf(_) => true,
            _ => false,
        };
        if !ok {
            self.error(
                ability.span,
                format!(
                    "`ability` must be an ability a character has, e.g. `input.spell`, but this is {}",
                    shape.describe()
                ),
            );
        }
    }

    /// A `recover` effect's targets.
    pub(super) fn recovers(&mut self, recovery: &str, targets: &Expr, scope: &Scope) {
        let shape = self.expr(targets, scope);
        let applies_to = self.game.recovery(recovery).map(|r| r.applies_to.clone());
        match (&shape, applies_to) {
            (Shape::Entities(t), Some(a)) if !self.game.related(t, &a) => {
                self.error(
                    targets.span,
                    format!("`{recovery}` is for a {a}, and these are {t} entities"),
                );
            }
            (Shape::Entities(_) | Shape::Value(Kind::List) | Shape::Unknown, _) => {}
            _ => self.error(
                targets.span,
                format!(
                    "`targets` must be a list of entities, e.g. `[self]`, but this is {}",
                    shape.describe()
                ),
            ),
        }
    }

    pub(super) fn text(&mut self, e: &Expr, shape: &Shape, what: &str) {
        if !fits(self.game, shape, &AttrType::String) {
            self.error(
                e.span,
                format!("{what} must be text, but this is {}", shape.describe()),
            );
        }
    }
}

/// The shape of what `abilities` and `ready_abilities` give: abilities of
/// the kind named, if it names one.
pub(super) fn abilities_shape(kind: Option<&str>) -> Shape {
    match kind {
        Some(k) => Shape::Entities(k.to_string()),
        None => Shape::Value(Kind::List),
    }
}
