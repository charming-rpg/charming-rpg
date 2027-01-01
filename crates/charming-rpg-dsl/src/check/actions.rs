//! Actions, reactions, commands, asks and procedure bodies (their rolls are in `rolls`, time in `time`, and calls in `calls`).

use std::collections::{BTreeMap, BTreeSet};

use super::calls::Staged;
use super::shapes::{Kind, Scope, Shape, fits, narrowed, scope_with_self, step_shape};
use super::{Checker, Results};

use crate::diag::{Diagnostic, Span, closest};
use crate::expr::{Expr, ExprKind, UnaryOp};
use crate::model::{
    ActionDef, AskDef, AttrType, Body, CommandDef, DEFAULT_SENSE, EntitySource, InputDef, ParamDef,
    ParamType, ProcedureDef, ReactionDef, ReadyDef, STOPS_MOVE, SelectDef, Wants,
};

impl<'g> Checker<'g> {
    /// A reaction (see Rolls in docs/engine/rolls.md), checked like a rule on its event, with its
    /// actor as `self`.
    pub(super) fn check_reaction(&mut self, r: &ReactionDef) {
        let mut scope = scope_with_self(Shape::Entity(r.actor.clone()));
        scope.insert("trigger".into(), self.trigger_shape(Some(&r.on)));
        if let Some(w) = &r.when {
            self.condition(w, &scope, "`when`");
        }
        if let Some(u) = &r.unplayed {
            self.condition(u, &scope, "`unplayed`");
        }
        // A required reaction is always put to its actor, so nothing may make it quietly
        // unavailable: its `when` says whether it applies, and that is all
        if r.required {
            if let Some(q) = r.requires.first() {
                self.error(
                    q.span,
                    format!(
                        "reaction `{}` is `required`, so it cannot have a `require` block, which would leave it unasked: put the condition in `when`",
                        r.name
                    ),
                );
            }
            if !r.costs.is_empty() {
                self.error(
                    r.span,
                    format!(
                        "reaction `{}` is `required`, so it cannot have `costs`, which would leave it unasked when they cannot be paid",
                        r.name
                    ),
                );
            }
        }
        for q in &r.requires {
            self.condition(&q.condition, &scope, "a `require` condition");
            self.expr(&q.reason, &scope);
        }
        self.paid_by(&r.actor, &r.costs, &scope);
        self.expr(&r.label, &scope);
        if let Some(inputs) = self.reaction_inputs(r, &scope) {
            scope.insert("input".into(), inputs);
        }
        if let Some(source) = &r.source {
            self.expr(source, &scope);
            scope.insert("source".into(), Shape::Unknown);
        }
        self.settled = r.on == crate::model::ROLL_SETTLED;
        self.calls(&r.effects, &mut scope, false, None);
        if let Some(m) = &r.message {
            self.expr(m, &scope);
        }
        self.effects(&r.effects, &scope);
        self.settled = false;
    }

    /// A reaction's inputs (see A choice in a reaction in docs/engine/rolls.md), worked out as its Prompt is
    /// raised, with `self` and `trigger`, so none reads another. The shape
    /// of `input` they give the effects and `message`, if there are any.
    fn reaction_inputs(&mut self, r: &ReactionDef, scope: &Scope) -> Option<Shape> {
        if r.inputs.is_empty() {
            return None;
        }
        let mut own = scope.clone();
        let unknown = r
            .inputs
            .iter()
            .map(|i| (i.name.clone(), Shape::Unknown))
            .collect();
        own.insert("input".into(), Shape::Fields(unknown));
        let mut fields = BTreeMap::new();
        for input in &r.inputs {
            let mut said = false;
            for e in input.exprs() {
                e.walk(&mut |x| {
                    if !said && matches!(x.path(), Some(("input", _))) {
                        said = true;
                        self.diags.push(
                            Diagnostic::new(x.span, format!("input `{}` of reaction `{}` reads `input`", input.name, r.name))
                                .with_help("a reaction's inputs are all worked out as its Prompt is raised, so none can read another"),
                        );
                    }
                });
            }
            let options = match &input.source {
                Some(source) => self.source(source, &own),
                None => Shape::Unknown,
            };
            let one = match &options {
                Shape::Entities(t) => Shape::Entity(t.clone()),
                Shape::Definitions(t) => Shape::Definition(t.clone()),
                Shape::Instances => Shape::Instance(None),
                _ => match &input.source {
                    Some(EntitySource::Items(e)) => written_item(e),
                    _ => Shape::Unknown,
                },
            };
            let shape = self.input_shape(input, options, one, &own);
            fields.insert(input.name.clone(), shape);
        }
        Some(Shape::Fields(fields))
    }

    /// A `ready` block (see Turns and Encounters in docs/engine/turns.md), checked like a reaction on its
    /// event, with its holder as `self`. Only turns have holds.
    pub(super) fn check_ready(&mut self, r: &ReadyDef) {
        if self.game.system.turns.is_none() {
            self.diags.push(
                Diagnostic::new(
                    r.span,
                    "this game system has no turns, so no action can be held for this",
                )
                .with_help("add a `turns` block to the system"),
            );
        }
        let mut scope = scope_with_self(Shape::Entity(r.actor.clone()));
        scope.insert("trigger".into(), self.trigger_shape(Some(&r.on)));
        if let Some(w) = &r.when {
            self.condition(w, &scope, "`when`");
        }
        self.paid_by(&r.actor, &r.costs, &scope);
        self.expr(&r.label, &scope);
    }

    /// A reaction's or ready block's costs: each a number attribute of
    /// `actor`.
    pub(super) fn paid_by(&mut self, actor: &str, costs: &[(String, Expr)], scope: &Scope) {
        let game = self.game;
        for (attr, amount) in costs {
            // A list of numbers is spent an item at a time, `{ at = <index>,
            // by = <number> }` (see Abilities in docs/dsl/abilities.md)
            if let Some(a) = game.attribute(actor, attr)
                && a.ty == AttrType::List(Box::new(AttrType::Number))
            {
                let shape = self.expr(amount, scope);
                match &shape {
                    Shape::Fields(f) if f.contains_key("at") && f.contains_key("by") && f.len() == 2 => {
                        for field in ["at", "by"] {
                            self.check_number(amount, &f[field], &format!("a cost's `{field}`"));
                        }
                    }
                    Shape::Unknown => {}
                    other => self.error(
                        amount.span,
                        format!(
                            "cost `{attr}` is a list of numbers, so it is spent as `{{ at = <index>, by = <number> }}`, but this is {}",
                            other.describe()
                        ),
                    ),
                }
                continue;
            }
            match game.attribute(actor, attr) {
                Some(a) if a.ty == AttrType::Number => {}
                Some(a) => self.error(
                    amount.span,
                    format!(
                        "cost `{attr}` must be a number attribute of {}, but it is {}",
                        actor,
                        a.ty.describe()
                    ),
                ),
                None => {
                    let mut d = Diagnostic::new(
                        amount.span,
                        format!("cost `{attr}` is not a stored attribute of {}", actor),
                    );
                    let names: Vec<&str> = game
                        .attributes_of(actor)
                        .into_iter()
                        .map(|a| a.name.as_str())
                        .collect();
                    if let Some(c) = closest(attr, names.iter().copied()) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                }
            }
            self.number(amount, scope, "a cost");
        }
    }

    pub(super) fn check_action(&mut self, a: &ActionDef) {
        let mut scope = scope_with_self(Shape::Entity(a.actor.clone()));
        // `when` reads the ability an action is offered for as `source`, so
        // it can leave out one of two copies of a spell (see Abilities in
        // DSL.md)
        if let Some(kind) = a
            .ability
            .as_deref()
            .and_then(|n| self.game.ability_kind_named(n))
        {
            scope.insert(crate::model::SOURCE.into(), Shape::Entity(kind.to_string()));
        }
        if let Some(w) = &a.when {
            self.condition(w, &scope, "`when`");
        }
        // An action is offered only when its `when` holds.
        let mut scope = narrowed(&scope, a.when.as_ref()).into_owned();
        let mark = self.not_null.len();
        if let Some(w) = &a.when {
            super::exprs::null_facts(self.game, w, true, &mut self.not_null);
        }
        // An input can read the ability it is used with (see Abilities in
        // DSL.md), as the engine gives it before the inputs
        if let Some(kind) = a
            .ability
            .as_deref()
            .and_then(|n| self.game.ability_kind_named(n))
        {
            scope.insert(crate::model::SOURCE.into(), Shape::Entity(kind.to_string()));
        }
        // Its settings read `self` and `source`, and everything else reads
        // them (see Settings in docs/dsl/actions.md)
        if let Some(settings) = &a.settings {
            let mut fields = BTreeMap::new();
            for (name, e) in settings {
                fields.insert(name.clone(), self.expr(e, &scope));
            }
            scope.insert(crate::model::SETTING.into(), Shape::Fields(fields));
        }
        self.check_inputs(&a.inputs, &mut scope);
        self.action_ability(a, &mut scope);
        // What the action does reads how it was paid for, once it has been
        // (see Costs in docs/dsl/abilities.md); nothing before that does
        for way in &a.instead {
            self.paid_by(&a.actor, &way.costs, &scope);
        }
        if !a.instead.is_empty() {
            scope.insert(crate::model::PAID.into(), Shape::Value(Kind::Text));
        }
        if let Some(t) = &a.takes {
            self.needs_time(t.span, "`takes`");
            self.number(t, &scope, "`takes`");
        }
        self.body(a.body(), scope, Some(&a.label), a.message.as_ref(), None);
        self.not_null.truncate(mark);
    }

    /// An action modifier (see Action modifiers in docs/dsl/actions.md): its `fits`,
    /// `when` and settings read `self`, `source` and the settings any action
    /// has; its costs are the actor's; its effects read the same, and
    /// `input`, which may be any action's.
    pub(super) fn check_action_modifier(&mut self, m: &crate::model::ActionModifierDef) {
        let mut scope = scope_with_self(Shape::Entity(m.actor.clone()));
        scope.insert(crate::model::SOURCE.into(), Shape::Unknown);
        let names = self.game.setting_names();
        let fields = names
            .iter()
            .map(|n| (n.to_string(), Shape::Unknown))
            .collect();
        scope.insert(crate::model::SETTING.into(), Shape::Fields(fields));
        for (what, e) in [("`fits`", &m.fits), ("`when`", &m.when)] {
            if let Some(e) = e {
                self.condition(e, &scope, what);
            }
        }
        for (_, e) in &m.settings {
            self.expr(e, &scope);
        }
        self.expr(&m.label, &scope);
        if let Some(message) = &m.message {
            self.expr(message, &scope);
        }
        for r in &m.requires {
            self.condition(&r.condition, &scope, "`require`");
            self.expr(&r.reason, &scope);
        }
        self.paid_by(&m.actor, &m.costs, &scope);
        if let Some(ability) = &m.ability
            && self.game.definition(ability).is_none()
        {
            self.error(m.span, format!("there is no definition `{ability}`"));
        }
        scope.insert("input".into(), Shape::Unknown);
        self.effects(&m.effects, &scope);
    }

    /// An action's or an ask's inputs, in order: each reads only those
    /// before it, and gives `input.<name>` its shape (see Several inputs in docs/dsl/actions.md).
    fn check_inputs(&mut self, inputs: &[InputDef], scope: &mut Scope) {
        let mut fields = BTreeMap::new();
        for (i, input) in inputs.iter().enumerate() {
            // Itself and those after it read as unknown, and are refused once.
            let mut known = fields.clone();
            for later in &inputs[i..] {
                known.insert(later.name.clone(), Shape::Unknown);
            }
            let mut own = scope.clone();
            own.insert("input".into(), Shape::Fields(known));
            self.input_order(inputs, i);
            let options = match (&input.source, &input.wants) {
                (Some(source), _) => self.source(source, &own),
                (None, Some(wants)) => {
                    let shape = self.check_wants(wants, &own);
                    fields.insert(input.name.clone(), shape);
                    continue;
                }
                (None, None) => Shape::Unknown,
            };
            let one = match &options {
                Shape::Entities(t) => Shape::Entity(t.clone()),
                Shape::Definitions(t) => Shape::Definition(t.clone()),
                Shape::Instances => Shape::Instance(None),
                Shape::Value(Kind::List) => match &input.source {
                    Some(EntitySource::Items(e)) => written_item(e),
                    _ => Shape::Unknown,
                },
                Shape::Unknown => Shape::Unknown,
                other => {
                    if let Some(EntitySource::Items(e)) = &input.source {
                        self.error(
                            e.span,
                            format!("`options` must be a list, but this is {}", other.describe()),
                        );
                    }
                    Shape::Unknown
                }
            };
            let shape = self.input_shape(input, options, one, &own);
            fields.insert(input.name.clone(), shape);
        }
        if !inputs.is_empty() {
            scope.insert("input".into(), Shape::Fields(fields));
        }
    }

    /// What an input's count, labels and options are held to, and the shape
    /// it gives `input.<name>`: `one` of its options, or, if it takes
    /// several, all of them.
    fn input_shape(&mut self, input: &InputDef, options: Shape, one: Shape, own: &Scope) -> Shape {
        for e in [&input.count, &input.min, &input.max].into_iter().flatten() {
            self.number(e, own, "how many an input chooses");
        }
        if let Some(e) = &input.label {
            self.expr(e, own);
        }
        for e in [&input.option_label, &input.option_note, &input.option_ask]
            .into_iter()
            .flatten()
        {
            let mut each = own.clone();
            each.insert("each".into(), one.clone());
            self.expr(e, &each);
        }
        match (input.several(), options) {
            (false, _) => one,
            (true, Shape::Entities(t)) => Shape::Entities(t),
            (true, Shape::Definitions(t)) => Shape::Definitions(t),
            (true, Shape::Instances) => Shape::Instances,
            (true, _) => Shape::Value(Kind::List),
        }
    }

    /// Refuses an input reading itself, or an input after it.
    fn input_order(&mut self, inputs: &[InputDef], i: usize) {
        let input = &inputs[i];
        let mut exprs = input.exprs();
        if let Some(w) = &input.wants {
            exprs.extend(w.exprs());
        }
        let after: Vec<&str> = inputs[i..].iter().map(|x| x.name.as_str()).collect();
        let mut seen = BTreeSet::new();
        for e in exprs {
            e.walk(&mut |x| {
                if let Some(("input", rest)) = x.path()
                    && let Some(name) = rest.first().filter(|n| after.contains(n))
                    && seen.insert(name.to_string())
                {
                    let message = if *name == input.name {
                        format!("input `{}` reads itself", input.name)
                    } else {
                        format!("input `{}` reads `input.{name}`, which is chosen after it", input.name)
                    };
                    self.diags.push(
                        Diagnostic::new(x.span, message)
                            .with_help("inputs are chosen in the order written, so each reads only those before it; move this one after the inputs it reads"),
                    );
                }
            });
        }
    }

    /// A command: an action for the GM, with `self` of its `for` type and
    /// the values the GM gives as `param` (see Commands in docs/engine/gm.md).
    pub(super) fn check_command(&mut self, c: &CommandDef) {
        let mut scope = scope_with_self(Shape::Entity(c.on.clone()));
        scope.insert("param".into(), Self::param_shapes(&c.params));
        self.gm_params(&c.params, "command", &c.name, Some(&c.on));
        if let Some(note) = &c.note {
            let only_self = scope_with_self(Shape::Entity(c.on.clone()));
            let shape = self.expr(note, &only_self);
            self.text(note, &shape, "a command's `note`");
        }
        if let Some(when) = &c.when {
            let only_self = scope_with_self(Shape::Entity(c.on.clone()));
            self.condition(when, &only_self, "a command's `when`");
        }
        self.body(c.body(), scope, None, c.message.as_ref(), None);
    }

    /// The values the GM gives a command or an ask (`kind`): each a value
    /// of a declared type, with a default and options of that type.
    ///
    /// A command's `default` and `options` may read `self`, the entity it runs
    /// on, worked out for each (`own` is its type); another's may not (see
    /// Commands in docs/dsl/commands.md).
    pub(super) fn gm_params(
        &mut self,
        params: &[ParamDef],
        kind: &str,
        name: &str,
        own: Option<&str>,
    ) {
        let own_scope = |own: Option<&str>| match own {
            Some(t) => scope_with_self(Shape::Entity(t.to_string())),
            // Read as unknown, so a `self` is said once, as below
            None => scope_with_self(Shape::Unknown),
        };
        let article = if kind == "ask" || kind == "event" {
            "an"
        } else {
            "a"
        };
        for p in params {
            if matches!(p.ty, Some(ParamType::Attribute(_))) {
                self.diags.push(
                    Diagnostic::new(p.span, format!("parameter `{}` is an attribute, but the GM gives {article} {kind} values", p.name))
                        .with_help(format!("{article} {kind}'s parameters are values the GM types or chooses, e.g. `type = number`")),
                );
            }
            let Some(ParamType::Value(ty)) = &p.ty else {
                self.diags.push(
                    Diagnostic::new(
                        p.span,
                        format!("parameter `{}` of {kind} `{name}` needs a `type`", p.name),
                    )
                    .with_help("the GM is asked for each value by its type, e.g. `type = number`"),
                );
                continue;
            };
            for (what, e) in [("default", &p.default), ("options", &p.options)] {
                if let Some(e) = e
                    && own.is_none()
                    && e.reads_self()
                {
                    self.diags.push(
                        Diagnostic::new(e.span, format!("`{what}` of parameter `{}` of {kind} `{name}` reads `self`, which {article} {kind}'s parameters cannot", p.name))
                            .with_help("only a command's parameters are worked out for the one it runs on; give the same choice to everyone, or make a command of it"),
                    );
                }
            }
            if let Some(value) = &p.default {
                let shape = self.expr(value, &own_scope(own));
                if !fits(self.game, &shape, ty) {
                    self.error(
                        value.span,
                        format!(
                            "`default` must be {}, but this is {}",
                            ty.describe(),
                            shape.describe()
                        ),
                    );
                }
            }
            if let Some(named) = &p.option_label {
                if p.options.is_none() {
                    self.diags.push(
                        Diagnostic::new(named.span, format!("parameter `{}` has an `option_label`, but no `options` to name", p.name))
                            .with_help("list what may be chosen in `options`, or take `option_label` out; a definition is named by its name already"),
                    );
                }
                let mut each = Scope::new();
                each.insert("each".into(), Shape::Unknown);
                let shape = self.expr(named, &each);
                self.text(named, &shape, "a parameter's `option_label`");
            }
            if let Some(options) = &p.options {
                let shape = self.expr(options, &own_scope(own));
                if !matches!(
                    shape,
                    Shape::Value(Kind::List)
                        | Shape::Entities(_)
                        | Shape::Definitions(_)
                        | Shape::Unknown
                ) {
                    self.error(
                        options.span,
                        format!("`options` must be a list, but this is {}", shape.describe()),
                    );
                }
                // Definitions worked out are of the parameter's type, too
                if let (Shape::Definitions(Some(of)), AttrType::Definition(Some(want))) =
                    (&shape, ty)
                    && !self.game.related(of, want)
                {
                    self.error(
                        options.span,
                        format!(
                            "each option of `{}` must be {}, but these are definitions of a {of}",
                            p.name,
                            ty.describe()
                        ),
                    );
                }
                // Each option written out is a value of the parameter's type
                if let ExprKind::Array(items) = &options.kind {
                    if items.is_empty() {
                        self.diags.push(
                            Diagnostic::new(options.span, format!("`options` of `{}` is empty, so nothing could be chosen", p.name))
                                .with_help("list what may be chosen, or work it out, e.g. `options = [for d in definitions(entity_type.cantrip) : d]`"),
                        );
                    }
                    for item in items {
                        let shape = self.expr(item, &own_scope(own));
                        if !fits(self.game, &shape, ty) {
                            self.error(
                                item.span,
                                format!(
                                    "each option of `{}` must be {}, but this is {}",
                                    p.name,
                                    ty.describe(),
                                    shape.describe()
                                ),
                            );
                        }
                    }
                }
            }
        }
    }

    /// An ask a player may ask the GM for (see Asks a player may ask for in
    /// DSL.md): it names parameters it has, every other has a `default`, as
    /// the automatic GM runs it at once with no more, and it is not secret.
    fn check_players_may_ask(&mut self, a: &AskDef) {
        if a.players_may_ask.is_empty() {
            return;
        }
        let names: Vec<&str> = a.params.iter().map(|p| p.name.as_str()).collect();
        for n in &a.players_may_ask {
            if !names.contains(&n.as_str()) {
                self.diags.push(
                    Diagnostic::new(
                        a.span,
                        format!(
                            "`players_may_ask` of ask `{}` names `{n}`, which is not one of its parameters",
                            a.name
                        ),
                    )
                    .with_help(if names.is_empty() {
                        "the ask has no `param` to name".to_string()
                    } else {
                        format!("its parameters are {}", names.join(", "))
                    }),
                );
            }
        }
        for p in a
            .params
            .iter()
            .filter(|p| !a.players_may_ask.contains(&p.name) && p.default.is_none())
        {
            self.diags.push(
                Diagnostic::new(
                    p.span.or(a.span),
                    format!(
                        "parameter `{}` of ask `{}` has no `default`, but a player may ask for it without it",
                        p.name, a.name
                    ),
                )
                .with_help("the automatic GM runs a player's request at once, so each parameter the player does not choose needs a `default`; or add it to `players_may_ask`"),
            );
        }
        if a.secret {
            self.error(
                a.span,
                format!(
                    "ask `{}` is secret, but a player may ask for it: a secret ask asks nobody, so a player has nothing to ask of the GM",
                    a.name
                ),
            );
        }
    }

    /// An ask (see Asks in docs/dsl/asks.md): a command its subject's player answers, with
    /// `self` of its `for` type, the GM's `param`s, and the player's
    /// inputs, which `question` cannot read, as none is chosen yet.
    pub(super) fn check_ask(&mut self, a: &AskDef) {
        let mut scope = scope_with_self(Shape::Entity(a.on.clone()));
        scope.insert("param".into(), Self::param_shapes(&a.params));
        self.gm_params(&a.params, "ask", &a.name, None);
        self.check_players_may_ask(a);
        self.refuse_roots(
            &[&a.question],
            &["input"],
            "`question`",
            "the question is asked before the player chooses anything; say what is asked, from `self` and `param`",
        );
        let mut asking = scope.clone();
        asking.insert("input".into(), Shape::Unknown);
        self.expr(&a.question, &asking);
        self.check_inputs(&a.inputs, &mut scope);
        let results = self.body(a.body(), scope, None, a.message.as_ref(), Some(&a.results));
        let Some(together) = &a.together else {
            return;
        };
        if a.results.is_empty() {
            self.diags.push(
                Diagnostic::new(together.span, format!("ask `{}` has `together`, but no `result`", a.name))
                    .with_help("`together` reads each answer's `result`, e.g. `result { success = call.try.success }`"),
            );
        }
        // Each answer: the entity asked, and what its `result` gave.
        let mut answer = match results.after {
            Shape::Fields(mut f) => {
                f.remove("roll");
                f
            }
            _ => BTreeMap::new(),
        };
        answer.insert("asked".into(), Shape::Entity(a.on.clone()));
        let exprs: Vec<&Expr> = together
            .lets
            .iter()
            .map(|(_, e)| e)
            .chain(&together.message)
            .chain(together.effects.iter().flat_map(|e| e.exprs()))
            .collect();
        self.refuse_roots(
            &exprs,
            &["self", "input"],
            "`together`",
            "`together` runs once for everyone asked, so it has no one entity or input; read each answer, e.g. `[for a in answers : a.asked]`",
        );
        let mut scope = Scope::new();
        scope.insert("param".into(), Self::param_shapes(&a.params));
        scope.insert("answers".into(), Shape::Records(answer));
        scope.insert("self".into(), Shape::Unknown);
        scope.insert("input".into(), Shape::Unknown);
        self.body(
            together.body(),
            scope,
            None,
            together.message.as_ref(),
            None,
        );
    }

    /// Reports `what` reading any of `roots`, once for each.
    fn refuse_roots(&mut self, exprs: &[&Expr], roots: &[&str], what: &str, help: &str) {
        let mut seen = BTreeSet::new();
        for e in exprs {
            e.walk(&mut |x| {
                if let ExprKind::Var(name) = &x.kind
                    && roots.contains(&name.as_str())
                    && seen.insert(name.clone())
                {
                    self.diags.push(
                        Diagnostic::new(x.span, format!("{what} reads `{name}`"))
                            .with_help(help.to_string()),
                    );
                }
            });
        }
    }

    /// A path, point or area input. Gives what `input.<name>` is.
    fn check_wants(&mut self, wants: &Wants, scope: &Scope) -> Shape {
        let mut each = scope.clone();
        let place = |checker: &mut Self, from: Option<&Expr>, range: Option<&Expr>| {
            if let Some(e) = from {
                checker.expr(e, scope);
            }
            if let Some(e) = range {
                let shape = checker.expr(e, scope);
                checker.check_number(e, &shape, "`range`");
            }
        };
        match wants {
            Wants::Path(path) => {
                if let Some(e) = &path.limit {
                    self.number(e, scope, "`limit`");
                }
                if let Some(e) = &path.through {
                    self.condition(e, scope, "`through`");
                }
                if let Some(e) = &path.cost {
                    each.insert("each".into(), step_shape());
                    self.number(e, &each, "`cost`");
                }
                Shape::Value(Kind::List)
            }
            Wants::Point(point) => {
                place(self, point.from.as_ref(), point.range.as_ref());
                if let Some(e) = &point.filter {
                    each.insert("each".into(), Shape::Unknown);
                    self.condition(e, &each, "`where`");
                }
                Shape::Value(Kind::Point)
            }
            Wants::Area(area) => {
                place(self, area.from.as_ref(), area.range.as_ref());
                each.insert("each".into(), Shape::Value(Kind::Point));
                let shape = self.expr(&area.shape, &each);
                if !matches!(shape, Shape::Value(Kind::Area) | Shape::Unknown) {
                    self.error(
                        area.shape.span,
                        format!("`shape` must be an area, but this is {}", shape.describe()),
                    );
                }
                for what in &area.blocked_by {
                    self.stopper(area.span, what, "`blocked_by`");
                }
                if let Some(e) = &area.ask {
                    // What it catches, a list of entities
                    let mut caught = scope.clone();
                    caught.insert("caught".into(), Shape::Value(Kind::List));
                    self.expr(e, &caught);
                }
                Shape::Value(Kind::Area)
            }
        }
    }

    /// Checks a procedure where it is defined (`standalone`), or where it is
    /// used, with the shapes of its arguments.
    pub(super) fn procedure_body(
        &mut self,
        p: &ProcedureDef,
        mut scope: Scope,
        standalone: bool,
    ) -> Results {
        let attr_params: BTreeSet<String> = p
            .params
            .iter()
            .filter(|x| matches!(x.ty, Some(ParamType::Attribute(_))))
            .map(|x| x.name.clone())
            .collect();
        let outer = std::mem::replace(&mut self.attr_params, attr_params);
        let after_rolls = std::mem::take(&mut self.after_rolls);
        let results_after = std::mem::take(&mut self.results_after);
        if !standalone {
            scope.remove("input");
        }
        let results = self.body(p.body(), scope, None, None, Some(&p.results));
        self.attr_params = outer;
        self.after_rolls = after_rolls;
        self.results_after = results_after;
        results
    }

    /// Checks an action's or procedure's values, rolls, calls and effects,
    /// in the order they are worked out (see Rolls in procedures in
    /// DSL.md). Gives what is known of the results.
    pub(super) fn body(
        &mut self,
        body: Body<'_>,
        mut scope: Scope,
        label: Option<&Expr>,
        message: Option<&Expr>,
        results: Option<&[(String, Expr)]>,
    ) -> Results {
        // `let` values which do not need a roll are worked out first, and can
        // be used in the label, requirements, roll blocks and calls.
        let needs = body.lets_needing_rolls();
        let mut lets = BTreeMap::new();
        for (name, e) in body.lets.iter().filter(|(n, _)| !needs.contains_key(n)) {
            scope.insert("let".into(), Shape::Fields(lets.clone()));
            let shape = self.expr(e, &scope);
            lets.insert(name.clone(), shape);
        }
        scope.insert("let".into(), Shape::Fields(lets.clone()));
        let outer_after = std::mem::replace(&mut self.after_rolls, needs.clone());
        let outer_results = std::mem::take(&mut self.results_after);
        // Rolls are made once the action is chosen; before that, only each
        // roll's flags are known.
        let mut previews = BTreeMap::new();
        let mut rolls = BTreeMap::new();
        for r in body.rolls {
            previews.insert(
                r.name.clone(),
                Shape::Fields(BTreeMap::from([("flags".to_string(), self.flags_shape())])),
            );
            rolls.insert(r.name.clone(), self.roll(r, &scope));
            scope.insert("roll".into(), Shape::Fields(rolls.clone()));
        }
        // Calls, in order, each able to use the results of those before it,
        // and the `let` values which need a roll worked out before it.
        let before_lets = lets.clone();
        let mut staged = Staged {
            defs: body.lets,
            stages: body.let_stages(),
            lets,
            requires: body.requires,
        };
        self.lets_at(&mut staged, |s| s == 0, &mut scope);
        let before_calls = self.calls(body.effects, &mut scope, true, Some(&mut staged));
        // Any reading a call which is not there
        let past = body.effects.len();
        self.lets_at(&mut staged, |s| s > past, &mut scope);
        // The label and requirements know only what is known before the rolls.
        let mut listing = scope.clone();
        listing.insert("let".into(), Shape::Fields(before_lets));
        listing.insert("roll".into(), Shape::Fields(previews.clone()));
        listing.insert("call".into(), Shape::Fields(before_calls));
        if let Some(label) = label {
            self.expr(label, &listing);
        }
        for r in body.requires {
            self.condition(&r.condition, &listing, "a `require` condition");
            self.expr(&r.reason, &listing);
        }
        // What follows the requirements knows what they prove of entity
        // types. Calls do not, as those the requirements read come first.
        let mark = self.not_null.len();
        for r in body.requires {
            scope = narrowed(&scope, Some(&r.condition)).into_owned();
            super::exprs::null_facts(self.game, &r.condition, true, &mut self.not_null);
        }
        self.after_rolls = outer_after;
        self.results_after = outer_results;
        scope.insert("let".into(), Shape::Fields(staged.lets));
        let mut before = BTreeMap::new();
        let mut after = BTreeMap::new();
        let calls = body.calls();
        for (name, e) in results.unwrap_or_default() {
            let shape = self.expr(e, &scope);
            if self.game.needs_roll(e, &needs, &calls).is_none() {
                before.insert(name.clone(), shape.clone());
            }
            after.insert(name.clone(), shape);
        }
        before.insert("roll".into(), Shape::Fields(previews));
        after.insert("roll".into(), Shape::Fields(rolls));
        if let Some(m) = message {
            self.expr(m, &scope);
        }
        self.effects(body.effects, &scope);
        self.not_null.truncate(mark);
        Results {
            before: Shape::Fields(before),
            after: Shape::Fields(after),
        }
    }

    pub(super) fn source(&mut self, source: &EntitySource, scope: &Scope) -> Shape {
        match source {
            EntitySource::Items(e) => self.expr(e, scope),
            EntitySource::Select(s) => self.select(s, scope),
        }
    }

    /// Checks the name of something a wall may stop: moving, or a sense.
    pub(super) fn stopper(&mut self, span: Option<Span>, what: &str, asks: &str) {
        let mut senses = self.game.system.space.iter().flat_map(|sp| &sp.senses);
        let known = what == STOPS_MOVE || what == DEFAULT_SENSE || senses.any(|n| n.name == what);
        if !known {
            self.error(
                span,
                format!("{asks} is \"move\" or the name of a sense, not `{what}`"),
            );
        }
    }

    /// Checks a `select`, which picks entities by what it is given, and works out what it picks.
    fn select(&mut self, s: &SelectDef, scope: &Scope) -> Shape {
        let from = s.from.clone();
        if let Some(inside) = &s.inside {
            self.expr(inside, scope);
        }
        if let Some(area) = &s.area {
            self.expr(area, scope);
        }
        if let Some(who) = &s.visible_to {
            self.expr(who, scope);
        }
        if s.blocked_by.is_some() && s.area.is_none() {
            self.error(
                s.span,
                "`blocked_by` says what cuts things off from a `within` area, and this `select` has none; add `within`, or take it out",
            );
        }
        if let Some(what) = &s.blocked_by {
            self.stopper(s.span, what, "`blocked_by`");
        }
        if from.is_none() {
            self.unnarrowed_select(s);
        }
        let mut inner = scope.clone();
        inner.insert(
            "each".into(),
            from.clone().map_or(Shape::Unknown, Shape::Entity),
        );
        if let Some(f) = &s.filter {
            self.condition(f, &inner, "`where`");
        }
        if let Some(e) = &s.exclude {
            self.expr(e, &inner);
        }
        if let Some(e) = &s.order_by {
            self.expr(e, &inner);
        }
        if let Some(e) = &s.descending {
            self.condition(e, scope, "`descending`");
        }
        if let Some(e) = &s.limit {
            self.expr(e, scope);
        }
        from.map_or(Shape::Unknown, Shape::Entities)
    }
}

impl Checker<'_> {
    /// Warns of a `select` with no `from`: with nothing else to narrow it, it
    /// chooses every entity there is, and where it reads an attribute of
    /// `each`, a map or an item which has none stops it (see Selectors in
    /// DSL.md).
    fn unnarrowed_select(&mut self, s: &SelectDef) {
        if s.inside.is_none() && s.area.is_none() && s.visible_to.is_none() {
            let warning = Diagnostic::new(
                s.span,
                "this `select` has no `from`, `in`, `within` or `visible_to`, so it chooses every entity: maps and places, the off-map holder and the party's treasure too",
            )
            .with_help("add `from = <entity type>` to choose only what you mean");
            self.warn_once(warning);
        }
        let mut read: Vec<(String, Option<Span>)> = Vec::new();
        for e in [&s.filter, &s.exclude, &s.order_by].into_iter().flatten() {
            e.walk(&mut |x| {
                if let ExprKind::GetAttr(owner, attr) = &x.kind
                    && matches!(&owner.kind, ExprKind::Var(v) if v == "each")
                    && !read.iter().any(|(a, _)| a == attr)
                {
                    read.push((attr.clone(), x.span));
                }
            });
        }
        for (attr, span) in read {
            let has = |n: &str| {
                self.game.attribute(n, &attr).is_some() || self.game.derived(n, &attr).is_some()
            };
            // The types which have it, but for those which only inherit it
            let owners: Vec<&str> = self
                .game
                .entity_types
                .iter()
                .filter(|t| has(&t.name) && !t.extends.as_deref().is_some_and(has))
                .map(|t| t.name.as_str())
                .collect();
            let shown: Vec<String> = owners.iter().take(3).map(|n| format!("`{n}`")).collect();
            let which = match owners.len() {
                0 => format!("no entity type has `{attr}`"),
                1..=3 => format!("`{attr}` is on {}", shown.join(", ")),
                n => format!("`{attr}` is on {} and {} more", shown.join(", "), n - 3),
            };
            let help = match owners.first() {
                Some(one) => format!("add `from = {one}`, or the type you mean"),
                None => "check the name of the attribute".to_string(),
            };
            let warning = Diagnostic::new(
                span,
                format!(
                    "`each.{attr}` is read with no `from`, so a map or an item, which has no `{attr}`, stops the selection; {which}"
                ),
            )
            .with_help(help);
            self.warn_once(warning);
        }
    }

    pub(super) fn warn_once(&mut self, warning: Diagnostic) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }
}

/// What each item of a list written out is, if they are all numbers or all
/// text, e.g. `[1, 2, 3]` for a spell's level, so what reads the one chosen
/// is checked as it is.
fn written_item(e: &Expr) -> Shape {
    let ExprKind::Array(items) = &e.kind else {
        return Shape::Unknown;
    };
    let kind = |i: &Expr| match &i.kind {
        ExprKind::Number(_) => Some(Kind::Number),
        ExprKind::Unary(UnaryOp::Neg, inner) if matches!(inner.kind, ExprKind::Number(_)) => {
            Some(Kind::Number)
        }
        ExprKind::String(_) | ExprKind::Template(_) => Some(Kind::Text),
        _ => None,
    };
    let Some(first) = items.first().and_then(kind) else {
        return Shape::Unknown;
    };
    if items.iter().all(|i| kind(i) == Some(first)) {
        Shape::Value(first)
    } else {
        Shape::Unknown
    }
}
