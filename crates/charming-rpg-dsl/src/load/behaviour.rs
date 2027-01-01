//! Functions, procedures, actions, rules, reactions and watchers.

use hcl_edit::structure::{Attribute, Block};

use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::diag::{Diagnostic, closest};
use crate::expr::{BinaryOp, Expr, ExprKind};
use crate::model::{
    ACTION_STARTED, ActionDef, ActionModifierDef, AreaDef, AskDef, CommandDef, CostWay,
    END_SUSTAIN, ENGINE_EVENTS, ENGINE_MOVED, EffectDef, EffectKind, EntitySource, FunctionDef,
    InputDef, PathDef, PointDef, Priority, ProcedureDef, ROLL_EVENTS, ReactionDef, ReadyDef,
    RequireDef, RollDef, RuleDef, RuleTrigger, SETTING, SOURCE, StatusRule, TURN_ENDED,
    TURN_STARTED, TogetherDef, WITH, Wants, WatcherDef, Whose,
};
use crate::shapes;

/// The `require`, `roll`, `let` and `effect` blocks of a procedure, action,
/// command or ask, as they were found.
struct BodyBlocks<'a> {
    requires: Vec<&'a Block>,
    rolls: Vec<&'a Block>,
    lets: Vec<&'a Block>,
    effects: Vec<&'a Block>,
}

impl<'a> BodyBlocks<'a> {
    fn of(r: &mut Reader<'a>) -> Self {
        BodyBlocks {
            requires: r.blocks("require"),
            rolls: r.blocks("roll"),
            lets: r.blocks("let"),
            effects: r.blocks("effect"),
        }
    }
}

/// What a body says, each part read.
struct BodyParts {
    requires: Vec<RequireDef>,
    rolls: Vec<RollDef>,
    lets: Vec<(String, Expr)>,
    effects: Vec<EffectDef>,
}

impl Loader {
    /// A body's blocks, read in the order they are worked out.
    fn read_body(&mut self, file: u32, blocks: &BodyBlocks<'_>) -> BodyParts {
        BodyParts {
            requires: self.read_requires(file, &blocks.requires),
            rolls: self.read_rolls(file, &blocks.rolls),
            lets: self.read_lets(file, &blocks.lets, "a let block"),
            effects: self.read_effects(file, &blocks.effects),
        }
    }

    pub(super) fn read_function(&mut self, file: u32, block: &Block) -> Option<FunctionDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("function `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::FUNCTION, None);
        let label = r.attribute("label");
        let params = r.blocks("param");
        let lets = r.blocks("let");
        let value = r.attribute("value");
        r.finish(&mut self.diags);
        let label = self.string(file, label);
        let params = self.read_params_for(file, &params, Some("function"));
        let lets = self.read_lets(file, &lets, "a let block");
        // Arguments are given in order, so those which can be left out come last.
        let mut seen_default = false;
        for p in &params {
            if p.default.is_some() {
                seen_default = true;
            } else if seen_default {
                self.diags.push(
                    Diagnostic::new(p.span, format!("parameter `{}` has no default, but comes after one which has", p.name))
                        .with_help("a function's arguments are given in order, so parameters with a default must come last"),
                );
            }
        }
        let value = self.required_expr(file, value, block, "value", &what)?;
        let value = self.with_lets_put_in(&lets, value, &what);
        Some(FunctionDef {
            name,
            label,
            params,
            value,
            span: self.span(file, block),
        })
    }

    /// A function's value with each `let.<name>` it reads replaced by that
    /// value's expression, each able to read those before it (see `let` in
    /// rules and functions in MVP36.md). A function is read everywhere as its
    /// value with its arguments put in, so its `let` values are put in too,
    /// and nothing else need know of them.
    fn with_lets_put_in(&mut self, lets: &[(String, Expr)], mut value: Expr, what: &str) -> Expr {
        let mut known: Vec<(String, Expr)> = Vec::new();
        let put_in = |e: &mut Expr, known: &[(String, Expr)], diags: &mut Vec<Diagnostic>| {
            e.walk_mut(&mut |x| {
                let ExprKind::GetAttr(inner, name) = &x.kind else {
                    return true;
                };
                if !matches!(&inner.kind, ExprKind::Var(v) if v == "let") {
                    return true;
                }
                match known.iter().find(|(n, _)| n == name) {
                    Some((_, found)) => *x = found.clone(),
                    None => {
                        let names: Vec<&str> = known.iter().map(|(n, _)| n.as_str()).collect();
                        let mut d = Diagnostic::new(
                            x.span,
                            format!("{what} has no `let` value `{name}` before this"),
                        );
                        d = match closest(name, names.iter().copied()) {
                            Some(c) => d.with_help(format!("did you mean `let.{c}`?")),
                            None => {
                                d.with_help("a `let` value can read only those written before it")
                            }
                        };
                        diags.push(d);
                    }
                }
                false
            });
        };
        for (name, e) in lets {
            let mut e = e.clone();
            put_in(&mut e, &known, &mut self.diags);
            known.push((name.clone(), e));
        }
        put_in(&mut value, &known, &mut self.diags);
        let depth = value.nesting();
        if depth > crate::expr::MAX_NESTING {
            self.diags.push(
                Diagnostic::new(value.span, format!("with its `let` values put in, {what} nests {depth} deep, more than the {} an expression may", crate::expr::MAX_NESTING))
                    .with_help("a `let` value is put in wherever it is read; give part of it to a function of its own"),
            );
        }
        value
    }

    /// Puts an action's `let` values in where its inputs and costs read
    /// them, which are worked out before its rolls, and gives the names of
    /// those read, with what they read, in order (see Let values before and
    /// after rolls in docs/dsl/actions.md).
    fn put_early_lets_in<'e>(
        &mut self,
        body: &BodyParts,
        exprs: impl Iterator<Item = (String, &'e mut Expr)>,
    ) -> Vec<String> {
        // What a `let` value needs which is not known yet, if anything
        let mut needs = crate::model::Body {
            requires: &body.requires,
            rolls: &body.rolls,
            lets: &body.lets,
            effects: &body.effects,
        }
        .lets_needing_rolls();
        for (name, e) in &body.lets {
            let mut paid = lets_read(e)
                .iter()
                .any(|n| needs.get(n).is_some_and(|w| w == "`paid`"));
            e.walk(&mut |x| paid |= matches!(&x.kind, ExprKind::Var(v) if v == crate::model::PAID));
            if paid {
                needs
                    .entry(name.clone())
                    .or_insert_with(|| "`paid`".to_string());
            }
        }
        let mut early = std::collections::BTreeSet::new();
        for (what, e) in exprs {
            let read = lets_read(e);
            if read.is_empty() {
                continue;
            }
            let mut late = None;
            e.walk_mut(&mut |x| {
                let found = match x.path() {
                    Some(("let", rest)) => rest
                        .first()
                        .and_then(|n| Some((n.to_string(), needs.get(*n)?.clone()))),
                    _ => None,
                };
                let Some((name, need)) = found else {
                    return true;
                };
                late.get_or_insert((x.span, name, need));
                // So it is said once, and not as a type which does not fit
                x.kind = ExprKind::Null;
                false
            });
            if let Some((span, name, need)) = late {
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("{what} reads `let.{name}`, which needs {need}, and that is not known until the action is paid for"),
                    )
                    .with_help("inputs and costs are worked out before anything is paid or rolled, so they read only `let` values which need neither"),
                );
                continue;
            }
            let lets = with_those_before(&body.lets, &read);
            early.extend(lets.iter().map(|(n, _)| n.clone()));
            // One there is not is said as it is put in
            let whole = std::mem::replace(e, Expr::new(ExprKind::Null, e.span));
            *e = self.with_lets_put_in(&lets, whole, &what);
        }
        body.lets
            .iter()
            .filter(|(n, _)| early.contains(n))
            .map(|(n, _)| n.clone())
            .collect()
    }

    pub(super) fn read_procedure(&mut self, file: u32, block: &Block) -> Option<ProcedureDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("procedure `{name}`");
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::PROCEDURE, None);
        let label = r.attribute("label");
        let params = r.blocks("param");
        let body = BodyBlocks::of(&mut r);
        let results = r.blocks("result");
        r.finish(&mut self.diags);
        let label = self.string(file, label);
        let params = self.read_params_for(file, &params, Some("procedure"));
        let body = self.read_body(file, &body);
        let results = self.read_lets(file, &results, "a result block");
        Some(ProcedureDef {
            name,
            label,
            params,
            requires: body.requires,
            rolls: body.rolls,
            lets: body.lets,
            results,
            effects: body.effects,
            span: self.span(file, block),
        })
    }

    pub(super) fn read_action(&mut self, file: u32, block: &Block) -> Option<ActionDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("action `{name}`");
        if name == END_SUSTAIN {
            let span = self.span(file, &block.labels[0]);
            self.diags.push(
                Diagnostic::new(span, format!("an action cannot be called `{END_SUSTAIN}`"))
                    .with_help(
                        "the engine offers that action itself, to stop keeping up a sustained use",
                    ),
            );
            return None;
        }
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::ACTION, None);
        let label = r.attribute("label");
        let actor = r.attribute("actor");
        let when = r.attribute("when");
        let message = r.attribute("message");
        let takes = r.attribute("takes");
        let free = r.attribute("free");
        let ends_turn = r.attribute("ends_turn");
        let after_end = r.attribute("after_end");
        let downtime = r.attribute("downtime");
        let housekeeping = r.attribute("housekeeping");
        let in_sight = r.attribute("in_sight");
        let unable = r.attribute("unable");
        let announces = r.attribute("announces");
        let ability = r.attribute("ability");
        let costs = r.blocks("costs");
        let instead = r.blocks("instead");
        let settings = r.blocks("settings");
        let inputs = r.blocks("input");
        let body = BodyBlocks::of(&mut r);
        r.finish(&mut self.diags);

        let label = self.required_expr(file, label, block, "label", &what);
        if settings.len() > 1 {
            let span = self.span(file, settings[1]);
            self.error(span, "an action has at most one `settings` block");
        }
        let settings =
            (!settings.is_empty()).then(|| self.read_lets(file, &settings, "a settings block"));
        if actor.is_none() {
            self.missing(file, block, "actor", format!("{what} needs `actor`"));
        }
        let actor = self.reference(file, actor, &[Kind::EntityType]);
        let mut inputs = self.read_inputs(file, &inputs, &what, "action");
        for input in inputs
            .iter()
            .filter(|i| i.name == WITH || i.name == SETTING)
        {
            self.error(
                input.span,
                format!(
                    "`{}` is the language's own, for action modifiers, so no input of an action can have that name",
                    input.name
                ),
            );
        }
        let ability = match ability {
            Some(a) => {
                Some(self.reference(file, Some(a), &[Kind::EntityType, Kind::Definition])?)
            }
            None => None,
        };
        if costs.len() > 1 {
            let span = self.span(file, costs[1]);
            self.error(span, "an action has at most one `costs` block");
        }
        let mut costs = self.read_lets(file, &costs, "a costs block");
        let mut instead = self.read_ways(file, &instead, &what, !costs.is_empty());
        let mut body = self.read_body(file, &body);
        let mut takes = self.expr(file, takes);
        let early = self.put_early_lets_in(
            &body,
            inputs
                .iter_mut()
                .flat_map(|i| {
                    let of = format!("input `{}` of {what}", i.name);
                    i.exprs_mut().into_iter().map(move |e| (of.clone(), e))
                })
                .chain(
                    costs
                        .iter_mut()
                        .chain(instead.iter_mut().flat_map(|w| &mut w.costs))
                        .map(|(n, e)| (format!("the cost `{n}` of {what}"), e)),
                )
                .chain(takes.iter_mut().map(|e| (format!("`takes` of {what}"), e))),
        );
        for input in &inputs {
            use_cost_of_input(input, &mut body.effects);
        }
        Some(ActionDef {
            label: label?,
            actor: actor?,
            when: self.expr(file, when),
            inputs,
            requires: body.requires,
            rolls: body.rolls,
            lets: body.lets,
            early,
            message: self.expr(file, message),
            takes,
            free: self.bool(file, free),
            ends_turn: self.bool(file, ends_turn),
            after_end: self.bool(file, after_end),
            downtime: self.bool(file, downtime),
            housekeeping: self.bool(file, housekeeping),
            in_sight: self.bool(file, in_sight),
            unable: self.bool(file, unable),
            announces: self.bool(file, announces),
            ability,
            costs,
            instead,
            settings,
            effects: body.effects,
            span: self.span(file, block),
            name,
        })
    }

    /// An action's `instead` blocks, the other ways to pay for it, each by
    /// a name (see Costs in docs/dsl/abilities.md).
    fn read_ways(
        &mut self,
        file: u32,
        blocks: &[&Block],
        what: &str,
        has_costs: bool,
    ) -> Vec<CostWay> {
        let mut out: Vec<CostWay> = Vec::new();
        for b in blocks {
            let span = self.span(file, &**b);
            if b.labels.len() != 1 {
                self.error(
                    span,
                    format!("an `instead` of {what} needs one name, e.g. `instead \"hasted\" {{ ... }}`, which says how it was paid"),
                );
                continue;
            }
            let name = label_text(&b.labels[0]).to_string();
            if name.is_empty() {
                self.error(
                    span,
                    format!("an `instead` of {what} needs a name, which is not empty"),
                );
                continue;
            }
            if out.iter().any(|w| w.name == name) {
                self.error(
                    span,
                    format!("{what} has two `instead` blocks named \"{name}\", and the name says which paid"),
                );
                continue;
            }
            if !has_costs {
                self.error(
                    span,
                    format!("{what} has an `instead` and no `costs`, which it is instead of"),
                );
            }
            let costs = self.read_lets(file, &[b], "a costs block");
            if costs.is_empty() {
                self.error(span, format!("the `instead` \"{name}\" of {what} spends nothing, so it would always be paid"));
            }
            out.push(CostWay { name, costs, span });
        }
        out
    }

    /// An `action_modifier` block (see Action modifiers in docs/dsl/actions.md).
    pub(super) fn read_action_modifier(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<ActionModifierDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("action modifier `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::ACTION_MODIFIER, None);
        let label = r.attribute("label");
        let actor = r.attribute("actor");
        let ability = r.attribute("ability");
        let group = r.attribute("group");
        let fits = r.attribute("fits");
        let when = r.attribute("when");
        let message = r.attribute("message");
        let requires = r.blocks("require");
        let costs = r.blocks("costs");
        let settings = r.blocks("settings");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);

        let label = self.required_expr(file, label, block, "label", &what);
        if actor.is_none() {
            self.missing(file, block, "actor", format!("{what} needs `actor`"));
        }
        let actor = self.reference(file, actor, &[Kind::EntityType]);
        let ability = match ability {
            Some(a) => Some(self.reference(file, Some(a), &[Kind::Definition])?),
            None => None,
        };
        for (blocks, kind) in [(&costs, "costs"), (&settings, "settings")] {
            if blocks.len() > 1 {
                let span = self.span(file, blocks[1]);
                self.error(
                    span,
                    format!("an action modifier has at most one `{kind}` block"),
                );
            }
        }
        let costs = self.read_lets(file, &costs, "a costs block");
        let settings = self.read_lets(file, &settings, "a settings block");
        let requires = self.read_requires(file, &requires);
        let effects = self.read_effects(file, &effects);
        Some(ActionModifierDef {
            label: label?,
            actor: actor?,
            ability,
            group: self.string(file, group),
            fits: self.expr(file, fits),
            when: self.expr(file, when),
            requires,
            costs,
            settings,
            message: self.expr(file, message),
            effects,
            span: self.span(file, block),
            name,
        })
    }

    /// A command the game system offers the GM (see Commands in docs/engine/gm.md).
    pub(super) fn read_command(&mut self, file: u32, block: &Block) -> Option<CommandDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("command `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::COMMAND, None);
        let label = r.attribute("label");
        let on = r.attribute("for");
        let party = r.attribute("party");
        let fight = r.attribute("fight");
        let one = r.attribute("one");
        let help = r.attribute("help");
        let note = r.attribute("note");
        let party_at = r.attribute("party_at");
        let when = r.attribute("when");
        let message = r.attribute("message");
        let params = r.blocks("param");
        let body = BodyBlocks::of(&mut r);
        r.finish(&mut self.diags);
        if label.is_none() {
            self.missing(
                file,
                block,
                "label",
                format!("{what} needs `label`, what the GM sees"),
            );
        }
        if on.is_none() {
            self.missing(
                file,
                block,
                "for",
                format!("{what} needs `for`, the entity type it runs on"),
            );
        }
        let party_at = match self.expr(file, party_at) {
            Some(e) => {
                let names = self.names(&e, "`party_at`").unwrap_or_default();
                for n in names
                    .iter()
                    .filter(|n| !["party", "time", "fight"].contains(&n.as_str()))
                {
                    self.error(
                        e.span,
                        format!("`party_at` names `{n}`, but the places are \"party\", \"time\" and \"fight\""),
                    );
                }
                names
            }
            None => Vec::new(),
        };
        let help = help.map(|h| self.string(file, Some(h))).unwrap_or(None);
        let note = self.expr(file, note);
        let label = self.string(file, label);
        let on = self.reference(file, on, &[Kind::EntityType]);
        let params = self.read_params_for(file, &params, Some("command"));
        let body = self.read_body(file, &body);
        let party = self.bool(file, party);
        let one = self.bool(file, one);
        if one {
            if party {
                self.error(
                    self.span(file, block),
                    format!("{what} is `one`, run on the one the GM names, and `party`, run on everyone in a seat: it cannot be both. Take out `party`, or `one`"),
                );
            }
            for p in params.iter().filter(|p| p.share) {
                self.error(
                    p.span,
                    format!("{what} is `one`, run on one entity, so there is no one to share `{}` between. Take out `share`, or `one`", p.name),
                );
            }
        }
        Some(CommandDef {
            label: label?,
            on: on?,
            party,
            fight: self.bool(file, fight),
            one,
            help,
            note,
            party_at,
            when: self.expr(file, when),
            params,
            requires: body.requires,
            rolls: body.rolls,
            lets: body.lets,
            message: self.expr(file, message),
            effects: body.effects,
            span: self.span(file, block),
            name,
        })
    }

    /// What the GM may ask a player to roll (see Asks in docs/dsl/asks.md): a command's
    /// parts, with an action's inputs, a procedure's `result`, and
    /// `together`.
    pub(super) fn read_ask(&mut self, file: u32, block: &Block) -> Option<AskDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("ask `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::ASK, None);
        let label = r.attribute("label");
        let on = r.attribute("for");
        let question = r.attribute("question");
        let secret = r.attribute("secret");
        let players_may_ask = r.attribute("players_may_ask");
        let message = r.attribute("message");
        let params = r.blocks("param");
        let inputs = r.blocks("input");
        let body = BodyBlocks::of(&mut r);
        let results = r.blocks("result");
        let together = r.blocks("together");
        r.finish(&mut self.diags);
        if label.is_none() {
            self.missing(
                file,
                block,
                "label",
                format!("{what} needs `label`, what the GM sees"),
            );
        }
        if on.is_none() {
            self.missing(
                file,
                block,
                "for",
                format!("{what} needs `for`, the entity type it is asked of"),
            );
        }
        let label = self.string(file, label);
        let on = self.reference(file, on, &[Kind::EntityType]);
        let question = self.required_expr(file, question, block, "question", &what);
        let params = self.read_params_for(file, &params, Some("command"));
        let players_may_ask = match self.expr(file, players_may_ask) {
            Some(e) => self.names(&e, "`players_may_ask`").unwrap_or_default(),
            None => Vec::new(),
        };
        // Chosen as the player answers: from a list, not on a map
        let inputs = self.read_inputs(file, &inputs, &what, "ask");
        for input in inputs.iter().filter(|i| i.wants.is_some()) {
            self.error(
                input.span,
                format!(
                    "input `{}` of {what} asks for a place on a map, which an ask cannot ask for",
                    input.name
                ),
            );
        }
        let body = self.read_body(file, &body);
        let results = self.read_lets(file, &results, "a result block");
        if together.len() > 1 {
            let span = self.span(file, together[1]);
            self.error(span, "an ask has at most one `together` block");
        }
        let together = together.first().map(|t| self.read_together(file, t, &what));
        Some(AskDef {
            label: label?,
            on: on?,
            question: question?,
            secret: self.bool(file, secret),
            players_may_ask,
            params,
            inputs,
            requires: body.requires,
            rolls: body.rolls,
            lets: body.lets,
            message: self.expr(file, message),
            effects: body.effects,
            results,
            together,
            span: self.span(file, block),
            name,
        })
    }

    /// What follows once everyone asked has answered (see Together in
    /// docs/engine/gm.md). A roll is someone's, and `together` is nobody's, so it has
    /// none.
    fn read_together(&mut self, file: u32, block: &Block, what: &str) -> TogetherDef {
        let mut r = Reader::new(file, &block.body, format!("`together` of {what}"))
            .shaped(&shapes::TOGETHER, Some("ask"));
        let lets = r.blocks("let");
        let message = r.attribute("message");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        TogetherDef {
            lets: self.read_lets(file, &lets, "a let block"),
            message: self.expr(file, message),
            effects: self.read_effects(file, &effects),
            span: self.span(file, block),
        }
    }

    pub(super) fn read_rule(&mut self, file: u32, block: &Block) -> Option<RuleDef> {
        self.read_rule_in(file, block, None)
    }

    /// A rule, or with `status` (its name and what it applies to), a
    /// status's own rule (see Rules of a status in docs/dsl/statuses.md).
    pub(super) fn read_rule_in(
        &mut self,
        file: u32,
        block: &Block,
        status: Option<(&str, &str)>,
    ) -> Option<RuleDef> {
        let label = label_text(&block.labels[0]).to_string();
        let (name, what) = match status {
            Some((s, _)) => (
                format!("{s}.{label}"),
                format!("rule `{label}` of status `{s}`"),
            ),
            None => (label.clone(), format!("rule `{label}`")),
        };
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::RULE, status.map(|_| "status"));
        let applies_to = r.attribute("applies_to");
        let on = r.attribute("on");
        let becomes = r.attribute("becomes");
        let of = if status.is_some() {
            r.attribute("of")
        } else {
            None
        };
        let when = r.attribute("when");
        let rolls = r.attribute("rolls");
        let priority = r.attribute("priority");
        let message = r.attribute("message");
        let lets = r.blocks("let");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        let lets = self.read_lets(file, &lets, "a let block");

        let status = match status {
            None => None,
            Some((s, applies)) => {
                let span = self.span(file, block);
                if applies_to.is_some() {
                    self.error(
                        span,
                        format!("{what} has no `applies_to`: it is on whatever the status is on"),
                    );
                }
                if becomes.is_some() {
                    self.diags.push(
                        Diagnostic::new(span, format!("{what} cannot use `becomes`"))
                            .with_help("a status's rule is on an event; for a condition which ends it, use the status's `until`"),
                    );
                    return None;
                }
                let of = match self.expr(file, of) {
                    None => Whose::Target,
                    Some(e) => match &e.kind {
                        ExprKind::Var(v) if v == "target" => Whose::Target,
                        ExprKind::Var(v) if v == "source" => Whose::Source,
                        _ => {
                            self.error(e.span, "write `target` or `source`: whose events it hears");
                            Whose::Target
                        }
                    },
                };
                Some((
                    StatusRule {
                        status: s.to_string(),
                        of,
                    },
                    applies.to_string(),
                ))
            }
        };
        let applies_to = match (applies_to, &status) {
            (_, Some((_, applies))) => Some(applies.clone()),
            (Some(a), None) => Some(self.reference(file, Some(a), &[Kind::EntityType])?),
            (None, None) => None,
        };
        let status = status.map(|(s, _)| s);
        let trigger = match (on, becomes) {
            (Some(on), None) => {
                let e = self.expr(file, Some(on))?;
                if let Some(("action", _)) = e.path() {
                    self.error(
                        e.span,
                        "rules triggered by actions (`on = action.<name>`) are not part of the MVP",
                    );
                    return None;
                }
                RuleTrigger::On(self.trigger_event(&e)?)
            }
            (None, Some(b)) => RuleTrigger::Becomes(self.expr(file, Some(b))?),
            _ => {
                let span = self.span(file, block);
                self.error(
                    span,
                    format!("{what} needs either `on` or `becomes`, but not both"),
                );
                return None;
            }
        };
        let effects = self.read_effects(file, &effects);
        let on = match &trigger {
            RuleTrigger::On(event) => Some(event.as_str()),
            RuleTrigger::Becomes(_) => None,
        };
        let when = self.expr(file, when);
        let when = self.rolls_when(file, rolls, on, when);
        Some(RuleDef {
            applies_to,
            trigger,
            lets,
            when,
            priority: self.priority(file, priority),
            message: self.expr(file, message),
            effects,
            status,
            span: self.span(file, block),
            name,
        })
    }

    /// `rolls = [attack, skill]` on a rule or reaction on a roll event: it
    /// applies only to rolls with any of these tags. Short for a condition on
    /// `trigger.roll.tags`, which goes before the `when` (see Rules of a status in docs/dsl/statuses.md).
    fn rolls_when(
        &mut self,
        file: u32,
        rolls: Option<&Attribute>,
        on: Option<&str>,
        when: Option<Expr>,
    ) -> Option<Expr> {
        let Some(attr) = rolls else {
            return when;
        };
        let span = self.span(file, attr);
        if !on.is_some_and(|ev| ROLL_EVENTS.contains(&ev)) {
            self.diags.push(
                Diagnostic::new(span, "`rolls` is only for a rule or reaction on a roll")
                    .with_help(
                        "use it with `on = engine.roll_made`, `engine.roll_resolved` or `engine.roll_settled`",
                    ),
            );
            return when;
        }
        let tags = self.roll_tag_list(file, Some(attr));
        let at = |kind| Expr::new(kind, span);
        let roll_tags = at(ExprKind::GetAttr(
            Box::new(at(ExprKind::GetAttr(
                Box::new(at(ExprKind::Var("trigger".into()))),
                "roll".into(),
            ))),
            "tags".into(),
        ));
        let any = tags
            .iter()
            .map(|t| {
                at(ExprKind::Call(
                    "contains".into(),
                    vec![roll_tags.clone(), Expr::qualified("roll_tag", t, span)],
                ))
            })
            .reduce(|a, b| at(ExprKind::Binary(BinaryOp::Or, Box::new(a), Box::new(b))))
            .unwrap_or_else(|| at(ExprKind::Bool(false)));
        Some(match when {
            Some(w) => at(ExprKind::Binary(BinaryOp::And, Box::new(any), Box::new(w))),
            None => any,
        })
    }

    /// A reaction's `actor_is`, which says whose event it answers, as the
    /// condition it stands for: `trigger.roll.roller == self` for
    /// `"rolling"`, asked before its `when` and the rolls it names.
    fn actor_when(
        &mut self,
        file: u32,
        actor_is: Option<&Attribute>,
        on: Option<&str>,
        when: Option<Expr>,
    ) -> Option<Expr> {
        let Some(attr) = actor_is else {
            return when;
        };
        let on_roll = on.is_some_and(|ev| ROLL_EVENTS.contains(&ev));
        // An engine event which is not a roll is sent to the one it is about
        let words: [(&str, &[&str]); 3] = [
            ("rolling", &["roll", "roller"]),
            ("rolled_against", &["roll", "against"]),
            ("target", &["target"]),
        ];
        let Some(path) = self.keyword_helped(
            file,
            Some(attr),
            "actor_is",
            &words,
            Some("who the actor is in what it answers: the one rolling, the one rolled against, or the one an event which is no roll is sent to"),
        ) else {
            return when;
        };
        let span = self.span(file, attr);
        if on.is_some() && on_roll == (path == ["target"]) {
            let (message, help) = if on_roll {
                (
                    "a roll has no `\"target\"` of its own",
                    "use `actor_is = \"rolling\"` for the actor's own roll, or `\"rolled_against\"` for a roll against the actor",
                )
            } else {
                (
                    "only a roll has one rolling and one rolled against",
                    "use `actor_is = \"target\"` for an event sent to the actor, or `on = engine.roll_made`, `engine.roll_resolved` or `engine.roll_settled`",
                )
            };
            self.diags
                .push(Diagnostic::new(span, message).with_help(help));
            return when;
        }
        let at = |kind| Expr::new(kind, span);
        let who = path
            .iter()
            .fold(at(ExprKind::Var("trigger".into())), |of, name| {
                at(ExprKind::GetAttr(Box::new(of), (*name).into()))
            });
        let this = at(ExprKind::Var("self".into()));
        let is = at(ExprKind::Binary(
            BinaryOp::Eq,
            Box::new(who),
            Box::new(this),
        ));
        Some(match when {
            Some(w) => at(ExprKind::Binary(BinaryOp::And, Box::new(is), Box::new(w))),
            None => is,
        })
    }

    /// `"first"` or `"last"`, or between them if it does not say.
    fn priority(&mut self, file: u32, attr: Option<&Attribute>) -> Priority {
        let words = [("first", Priority::First), ("last", Priority::Last)];
        let help = "leave it out to run between them; rules which share one run in the order they are written";
        self.keyword_helped(file, attr, "priority", &words, Some(help))
            .unwrap_or(Priority::Normal)
    }

    /// What an input asks of a client, if it asks for a path, point or area.
    /// An action's inputs, in the order written (see Several inputs in docs/dsl/actions.md). A name used
    /// twice, or `source`, is refused.
    fn read_inputs(
        &mut self,
        file: u32,
        blocks: &[&Block],
        what: &str,
        parent: &'static str,
    ) -> Vec<InputDef> {
        let mut out: Vec<InputDef> = Vec::new();
        for b in blocks {
            let Some(input) = self.read_input(file, b, what, parent) else {
                continue;
            };
            if out.iter().any(|i| i.name == input.name) {
                let span = self.span(file, *b);
                self.error(
                    span,
                    format!("{what} has two inputs named `{}`", input.name),
                );
                continue;
            }
            out.push(input);
        }
        out
    }

    fn read_input(
        &mut self,
        file: u32,
        b: &Block,
        what: &str,
        parent: &'static str,
    ) -> Option<InputDef> {
        let name = self.nested_name(file, b);
        let of = format!("input of {what}");
        let mut r =
            Reader::new(file, &b.body, of.clone()).shaped(&shapes::INPUT_SHAPE, Some(parent));
        let options = r.attribute("options");
        let selects = r.blocks("select");
        let maps = [r.blocks("path"), r.blocks("point"), r.blocks("area")].concat();
        let label = r.attribute("label");
        let option_label = r.attribute("option_label");
        let option_note = r.attribute("option_note");
        let option_ask = r.attribute("option_ask");
        let count = r.attribute("count");
        let min = r.attribute("min");
        let max = r.attribute("max");
        let repeat = r.attribute("repeat");
        r.finish(&mut self.diags);
        let span = self.span(file, b);
        let wants = self.input_wants(file, b, what);
        let source = match (options, selects.as_slice(), &wants) {
            (Some(a), [], None) => Some(EntitySource::Items(self.expr(file, Some(a))?)),
            (None, [s], None) => Some(EntitySource::Select(Box::new(self.read_select(file, s)))),
            (None, [], Some(_)) if maps.len() == 1 => None,
            _ => {
                self.error(
                    span,
                    format!("{of} needs one of `options`, a `select` block, or a `path`, `point` or `area` block"),
                );
                return None;
            }
        };
        let input = InputDef {
            name: name?,
            source,
            wants,
            label: self.expr(file, label),
            option_label: self.expr(file, option_label),
            option_note: self.expr(file, option_note),
            option_ask: self.expr(file, option_ask),
            count: self.expr(file, count),
            min: self.expr(file, min),
            max: self.expr(file, max),
            repeat: self.bool(file, repeat),
            span,
        };
        if input.wants.is_some()
            && (input.several()
                || input.repeat
                || input.option_label.is_some()
                || input.option_note.is_some()
                || input.option_ask.is_some())
        {
            self.error(
                span,
                format!("input `{}` is chosen on the map, so it has no `count`, `min`, `max`, `repeat`, `option_label`, `option_note` or `option_ask`", input.name),
            );
        }
        if input.count.is_some() && (input.min.is_some() || input.max.is_some()) {
            self.error(
                span,
                format!(
                    "input `{}` has `count`, so it has no `min` or `max`",
                    input.name
                ),
            );
        }
        if input.repeat && input.count.is_none() && input.max.is_none() {
            self.error(
                span,
                format!(
                    "input `{}` has `repeat`, so it needs `count` or `max`, how many it chooses",
                    input.name
                ),
            );
        }
        if input.name == SOURCE {
            self.error(
                span,
                format!("`{SOURCE}` is the ability an action is used with, so no input can have that name"),
            );
        }

        Some(input)
    }

    fn input_wants(&mut self, file: u32, b: &Block, what: &str) -> Option<Wants> {
        let block = |name: &str| {
            b.body
                .iter()
                .filter_map(|s| s.as_block())
                .find(|x| x.ident.as_str() == name)
        };
        let (paths, points, areas) = (block("path"), block("point"), block("area"));
        if let Some(path) = paths {
            let mut r = Reader::new(file, &path.body, format!("path of {what}"))
                .shaped(&shapes::INPUT_PATH, Some("input"));
            let limit = r.attribute("limit");
            let cost = r.attribute("cost");
            let through = r.attribute("through");
            let counts = r.attribute("counts");
            r.finish(&mut self.diags);
            let counts = self
                .keyword(
                    file,
                    counts,
                    "counts",
                    &[("distance", "distance"), ("time", "time")],
                )
                .map(str::to_string);
            return Some(Wants::Path(PathDef {
                limit: self.expr(file, limit),
                cost: self.expr(file, cost),
                through: self.expr(file, through),
                counts,
                span: self.span(file, path),
            }));
        }
        if let Some(point) = points {
            let mut r = Reader::new(file, &point.body, format!("point of {what}"))
                .shaped(&shapes::INPUT_POINT, Some("input"));
            let from = r.attribute("from");
            let range = r.attribute("range");
            let filter = r.attribute("where");
            r.finish(&mut self.diags);
            return Some(Wants::Point(PointDef {
                from: self.expr(file, from),
                range: self.expr(file, range),
                filter: self.expr(file, filter),
                span: self.span(file, point),
            }));
        }
        let area = areas?;
        let mut r = Reader::new(file, &area.body, format!("area of {what}"))
            .shaped(&shapes::INPUT_AREA, Some("input"));
        let shape = r.attribute("shape");
        let from = r.attribute("from");
        let range = r.attribute("range");
        let needs = r.attribute("needs");
        let blocked_by = r.attribute("blocked_by");
        let ask = r.attribute("ask");
        r.finish(&mut self.diags);
        let shape = self.required_expr(file, shape, area, "shape", what);
        let needs = self
            .keyword(
                file,
                needs,
                "needs",
                &[("sight", "sight"), ("move", "move")],
            )
            .map(str::to_string);
        Some(Wants::Area(AreaDef {
            shape: shape?,
            from: self.expr(file, from),
            range: self.expr(file, range),
            needs,
            blocked_by: self
                .expr(file, blocked_by)
                .map_or_else(Vec::new, |e| self.stoppers(&e)),
            ask: self.expr(file, ask),
            span: self.span(file, area),
        }))
    }

    /// What an area's `blocked_by` says: one text in quotes, or a list.
    fn stoppers(&mut self, e: &Expr) -> Vec<String> {
        let text = |e: &Expr| match &e.kind {
            ExprKind::String(s) => Some(s.clone()),
            _ => None,
        };
        let names = match &e.kind {
            ExprKind::Array(items) => items.iter().map(text).collect(),
            _ => text(e).map(|one| vec![one]),
        };
        names.unwrap_or_else(|| {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    "`blocked_by` must be text in quotes, or a list of it",
                )
                .with_help("e.g. `\"move\"`, or `[\"move\", \"sight\"]` for what stops both"),
            );
            Vec::new()
        })
    }

    /// The event a rule or reaction is triggered by: one the game system
    /// declares, or one of the engine's own, written in full (see The
    /// engine's events in docs/dsl/naming.md).
    pub(super) fn trigger_event(&mut self, e: &Expr) -> Option<String> {
        if let Some(("engine", rest)) = e.path() {
            let name = format!("engine.{}", rest.join("."));
            if ENGINE_EVENTS.contains(&name.as_str()) {
                return Some(name);
            }
            let mut d = Diagnostic::new(e.span, format!("unknown engine event `{name}`"));
            d = match closest(&name, ENGINE_EVENTS.iter().copied()) {
                Some(c) => d.with_help(format!("did you mean `{c}`?")),
                None => d.with_help(format!(
                    "the engine's events are {}",
                    ENGINE_EVENTS.join(", ")
                )),
            };
            self.diags.push(d);
            return None;
        }
        self.resolve_expr(e, &[Kind::Event])
    }

    pub(super) fn read_reaction(&mut self, file: u32, block: &Block) -> Option<ReactionDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("reaction `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::REACTION, None);
        let actor = r.attribute("actor");
        let actor_is = r.attribute("actor_is");
        let on = r.attribute("on");
        let when = r.attribute("when");
        let rolls = r.attribute("rolls");
        let label = r.attribute("label");
        let message = r.attribute("message");
        let unseen = r.attribute("unseen");
        let unable = r.attribute("unable");
        let unplayed = r.attribute("unplayed");
        let required = r.attribute("required");
        let announces = r.attribute("announces");
        let source = r.attribute("source");
        let requires = r.blocks("require");
        let costs = r.blocks("costs");
        let inputs = r.blocks("input");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);

        if actor.is_none() {
            self.missing(file, block, "actor", format!("{what} needs `actor`"));
        }
        let actor = self.reference(file, actor, &[Kind::EntityType]);
        // Chosen as its Prompt is answered: from a list, not on a map (see
        // A choice in a reaction in docs/engine/rolls.md)
        let inputs = self.read_inputs(file, &inputs, &what, "reaction");
        for input in inputs.iter().filter(|i| i.wants.is_some()) {
            self.error(
                input.span,
                format!("input `{}` of {what} asks for a place on a map, which a reaction cannot ask for", input.name),
            );
        }
        if on.is_none() {
            self.missing(
                file,
                block,
                "on",
                format!("{what} needs `on`, e.g. `on = engine.roll_made`"),
            );
        }
        let on = match self.expr(file, on) {
            Some(e) => {
                let event = self.trigger_event(&e);
                // An event the game declares, or one of these of the engine's
                if let Some(ev) = &event
                    && ev.starts_with("engine.")
                    && !ROLL_EVENTS.contains(&ev.as_str())
                    && ev != ENGINE_MOVED
                    && ev != TURN_STARTED
                    && ev != TURN_ENDED
                    && ev != ACTION_STARTED
                {
                    self.diags.push(
                        Diagnostic::new(e.span, format!("a reaction cannot be triggered by `{ev}` yet"))
                            .with_help("reactions can only be on an event the game declares, `engine.roll_made`, `engine.roll_resolved`, `engine.roll_settled`, `engine.moved`, `engine.turn_started`, `engine.turn_ended` or `engine.action_started`"),
                    );
                    return None;
                }
                event
            }
            None => None,
        };
        let label = self.required_expr(file, label, block, "label", &what);
        if costs.len() > 1 {
            let span = self.span(file, costs[1]);
            self.error(span, "a reaction has at most one `costs` block");
        }
        let costs = self.read_lets(file, &costs, "a costs block");
        let requires = self.read_requires(file, &requires);
        let effects = self.read_effects(file, &effects);
        let unseen = self.bool(file, unseen);
        let when = self.expr(file, when);
        let when = self.rolls_when(file, rolls, on.as_deref(), when);
        let when = self.actor_when(file, actor_is, on.as_deref(), when);
        Some(ReactionDef {
            unseen,
            unable: self.bool(file, unable),
            unplayed: self.expr(file, unplayed),
            required: self.bool(file, required),
            announces: self.bool(file, announces),
            source: self.expr(file, source),
            actor: actor?,
            on: on?,
            when,
            requires,
            costs,
            label: label?,
            inputs,
            message: self.expr(file, message),
            effects,
            span: self.span(file, block),
            name,
        })
    }

    /// A `ready` block: what a held action can wait for (see Turns and Encounters in docs/engine/turns.md).
    pub(super) fn read_ready(&mut self, file: u32, block: &Block) -> Option<ReadyDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("ready block `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::READY, None);
        let actor = r.attribute("actor");
        let on = r.attribute("on");
        let when = r.attribute("when");
        let label = r.attribute("label");
        let costs = r.blocks("costs");
        r.finish(&mut self.diags);

        if actor.is_none() {
            self.missing(
                file,
                block,
                "actor",
                format!("{what} needs `actor`, who can hold an action for it"),
            );
        }
        let actor = self.reference(file, actor, &[Kind::EntityType]);
        if on.is_none() {
            self.missing(
                file,
                block,
                "on",
                format!("{what} needs `on`, the event it waits for, e.g. `on = engine.moved`"),
            );
        }
        let on = match self.expr(file, on) {
            Some(e) => {
                let event = self.trigger_event(&e);
                // A roll's moment is not a Pass, so nothing is offered there.
                if let Some(ev) = &event
                    && ROLL_EVENTS.contains(&ev.as_str())
                {
                    self.diags.push(
                        Diagnostic::new(
                            e.span,
                            format!("a held action cannot wait for `{ev}` yet"),
                        )
                        .with_help("wait for an event the roll's rules emit instead"),
                    );
                    return None;
                }
                event
            }
            None => None,
        };
        let label = self.required_expr(file, label, block, "label", &what);
        if costs.len() > 1 {
            let span = self.span(file, costs[1]);
            self.error(span, "a ready block has at most one `costs` block");
        }
        let costs = self.read_lets(file, &costs, "a costs block");
        Some(ReadyDef {
            actor: actor?,
            on: on?,
            when: self.expr(file, when),
            costs,
            label: label?,
            span: self.span(file, block),
            name,
        })
    }

    pub(super) fn read_watcher(&mut self, file: u32, block: &Block) -> Option<WatcherDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("watcher `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::WATCHER, None);
        let applies_to = r.attribute("applies_to");
        let becomes = r.attribute("becomes");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        let applies_to = match applies_to {
            Some(a) => Some(self.reference(file, Some(a), &[Kind::EntityType])?),
            None => None,
        };
        let becomes = self.required_expr(file, becomes, block, "becomes", &what)?;
        let effects = self.read_effects(file, &effects);
        for e in &effects {
            if !matches!(e.kind, EffectKind::Emit { .. }) {
                self.diags.push(
                    Diagnostic::new(e.span, "watchers may only use `emit` effects")
                        .with_help("to change the world when a condition becomes true, use a rule with `becomes`"),
                );
            }
        }
        Some(WatcherDef {
            applies_to,
            becomes,
            effects,
            span: self.span(file, block),
            name,
        })
    }
}

/// The names of the `let` values an expression reads.
fn lets_read(e: &Expr) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    e.walk(&mut |x| {
        if let Some(("let", rest)) = x.path()
            && let Some(name) = rest.first()
        {
            out.insert((*name).to_string());
        }
    });
    out
}

/// Those of `lets` named in `read`, with those they read, in order. Each
/// reads only those before it, so one pass from the last finds them all.
fn with_those_before(
    lets: &[(String, Expr)],
    read: &std::collections::BTreeSet<String>,
) -> Vec<(String, Expr)> {
    let mut read = read.clone();
    let mut out = Vec::new();
    for (name, e) in lets.iter().rev() {
        if read.contains(name) {
            read.extend(lets_read(e));
            out.push((name.clone(), e.clone()));
        }
    }
    out.reverse();
    out
}

/// A `walk` of a `path` input costs what that input says, unless it says.
fn use_cost_of_input(input: &InputDef, effects: &mut [EffectDef]) {
    let Some(Wants::Path(path)) = &input.wants else {
        return;
    };
    for effect in effects {
        if let EffectKind::Walk(walk) = &mut effect.kind
            && walk.cost.is_none()
            && walk.path.path().is_some_and(|(root, rest)| {
                root == "input" && rest.first() == Some(&input.name.as_str())
            })
        {
            walk.cost.clone_from(&path.cost);
        }
    }
}
