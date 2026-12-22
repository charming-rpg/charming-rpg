//! Events and actions, and the modifiers a game system lets change an action
//! (see Actions in docs/dsl/actions.md).

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventDef {
    pub name: String,
    /// What a GM's trigger offers it as, if a GM may send it (see Events in
    /// DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Values given when the event is emitted, read by rules as
    /// `trigger.<name>`.
    pub params: Vec<ParamDef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    /// The events it is also sent with: wherever one is sent, so is this,
    /// with the same `trigger` (see Events in docs/dsl/events.md). The module for the
    /// browser takes no turns and makes no rests, so it hears none (see What
    /// the module carries in docs/page/module.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionDef {
    pub name: String,
    pub label: Expr,
    pub actor: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// Chosen in the order written; each reads only those before it (see
    /// Several inputs in docs/dsl/actions.md).
    pub inputs: Vec<InputDef>,
    pub requires: Vec<RequireDef>,
    /// Rolled in order before `lets`.
    pub rolls: Vec<RollDef>,
    pub lets: Vec<(String, Expr)>,
    /// Those of `lets` an input, a cost or `takes` reads, and what they read:
    /// worked out before anything is paid, and kept. Where they are read,
    /// each is put in (see Let values before and after rolls in
    /// docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub early: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    /// The time the action requests, in place of the system's `action` time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub takes: Option<Expr>,
    /// Does not count towards a turn's `actions` (see Turns and Encounters in docs/engine/turns.md).
    pub free: bool,
    /// Taking it ends the turn of whoever took it, in a game with turns (see
    /// Decks and making entities in docs/engine/decks.md).
    pub ends_turn: bool,
    /// Still offered once the scenario has ended, as sharing out what was
    /// found is (see Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_end: bool,
    /// Downtime: offered between sessions, when nothing else is (see
    /// Sessions in docs/engine/seats.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub downtime: bool,
    /// Housekeeping, not part of a fight: the page folds it out of a fight's
    /// list, though it is still offered (see Actions in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub housekeeping: bool,
    /// Kept in sight: the page lists it above the fold of what costs no part
    /// of the turn, never in it (see Actions in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_sight: bool,
    /// May be taken by one who cannot act (see Who cannot act in docs/dsl/entity-types.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unable: bool,
    /// Sends `engine.action_started` as it begins (see Stopping an act in
    /// DSL.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub announces: bool,
    /// An Ability Kind, or one ability's definition: the action is offered
    /// once for each ready ability of its actor which matches, as `source`
    /// (see Abilities in docs/dsl/abilities.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub ability: Option<String>,
    /// Attributes of the actor, and the amount each is reduced by, as it is
    /// taken.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub costs: Vec<(String, Expr)>,
    /// Other ways to pay, each by a name, tried in order when `costs` cannot
    /// be paid; the first which can is paid, and its name is read as `paid`
    /// (see Costs in docs/dsl/abilities.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub instead: Vec<CostWay>,
    /// Named values a modifier may change, read as `setting.<name>`, worked
    /// out from `self` and `source` before anything else (see Settings in
    /// DSL.md). Only an action with them can be changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Vec<(String, Expr)>>,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// One other way to pay for an action: an `instead` block, with the costs it
/// spends in place of the action's own (see Costs in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostWay {
    pub name: String,
    pub costs: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// An `action_modifier` block: what it changes of the actions it fits, as
/// they are chosen (see Action modifiers in docs/dsl/actions.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionModifierDef {
    pub name: String,
    /// Its name as it is offered, and added to the label of each action it
    /// changes.
    pub label: Expr,
    pub actor: String,
    /// A definition the actor must hold an ability of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability: Option<String>,
    /// At most one modifier of a group on an action.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Which actions it can change, reading `source` and `setting`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fits: Option<Expr>,
    /// Whether the actor can use it now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub requires: Vec<RequireDef>,
    /// Added to the action's, name by name.
    pub costs: Vec<(String, Expr)>,
    /// The action's settings it changes, reading them as they were.
    pub settings: Vec<(String, Expr)>,
    /// Added after the action's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    /// Run before the action's own, in the same moment.
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl ActionModifierDef {
    /// The group it is in: its own name if it gives none.
    pub fn group(&self) -> &str {
        self.group.as_deref().unwrap_or(&self.name)
    }
}

impl ActionDef {
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &self.requires,
            rolls: &self.rolls,
            lets: &self.lets,
            effects: &self.effects,
        }
    }

    /// See [`Body::lets_needing_rolls`].
    pub fn lets_needing_rolls(&self) -> std::collections::BTreeMap<String, String> {
        self.body().lets_needing_rolls()
    }

    /// The input the action is listed by, once for each of its options: the
    /// first, when it chooses one (see Several inputs in docs/dsl/actions.md).
    pub fn listing_input(&self) -> Option<&InputDef> {
        self.inputs.first().filter(|i| i.chooses_one())
    }

    /// The inputs chosen as the action is taken, in order.
    pub fn wanted_inputs(&self) -> impl Iterator<Item = &InputDef> {
        let skip = usize::from(self.listing_input().is_some());
        self.inputs.iter().skip(skip)
    }

    pub fn input(&self, name: &str) -> Option<&InputDef> {
        self.inputs.iter().find(|i| i.name == name)
    }

    /// The first input which is a path, a point or an area.
    pub fn map_input(&self) -> Option<&InputDef> {
        self.inputs.iter().find(|i| i.wants.is_some())
    }

    /// The `let` values which read an input of `pending`, directly or through
    /// another `let`, in order.
    pub fn lets_waiting(
        &self,
        pending: &std::collections::BTreeSet<String>,
    ) -> std::collections::BTreeSet<String> {
        let mut waiting = std::collections::BTreeSet::new();
        for (name, e) in &self.lets {
            if reads_pending(e, pending, &waiting) {
                waiting.insert(name.clone());
            }
        }
        waiting
    }
}

impl GameDefinition {
    pub fn event(&self, name: &str) -> Option<&EventDef> {
        self.events.iter().find(|e| e.name == name)
    }

    /// The events also sent when `event` is, through others too: each once,
    /// in the order the events are declared, breadth first, never `event`
    /// itself (see Events in docs/dsl/events.md).
    pub fn heard_as(&self, event: &str) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        let mut from = vec![event];
        while !from.is_empty() {
            let mut next = Vec::new();
            for e in &self.events {
                if e.name != event
                    && !found.contains(&e.name.as_str())
                    && e.on.iter().any(|o| from.contains(&o.as_str()))
                {
                    found.push(e.name.as_str());
                    next.push(e.name.as_str());
                }
            }
            from = next;
        }
        found
    }

    /// Whether an attribute fills again as a turn starts: its `refill` is
    /// on `engine.turn_started`, or on an event sent with it.
    pub fn refills_each_turn(&self, a: &AttributeDef) -> bool {
        a.refill.as_ref().is_some_and(|r| {
            r.on.iter()
                .any(|o| o == TURN_STARTED || self.heard_as(TURN_STARTED).contains(&o.as_str()))
        })
    }

    /// The events `event` is sent with, through others too: what `heard_as`
    /// is the reverse of.
    pub fn heard_with(&self, event: &str) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        let mut from: Vec<&str> = self
            .event(event)
            .map(|e| e.on.iter().map(String::as_str).collect())
            .unwrap_or_default();
        while let Some(o) = from.pop() {
            if o == event || found.contains(&o) {
                continue;
            }
            found.push(o);
            if let Some(e) = self.event(o) {
                from.extend(e.on.iter().map(String::as_str));
            }
        }
        found
    }

    pub fn action(&self, name: &str) -> Option<&ActionDef> {
        by_name(&self.actions, &self.names().actions, name, |a| {
            a.name.as_str()
        })
    }

    pub fn action_modifier(&self, name: &str) -> Option<&ActionModifierDef> {
        self.action_modifiers.iter().find(|m| m.name == name)
    }

    /// Every setting any action or modifier names, so an action which does
    /// not have one reads it as `null` (see Settings in docs/dsl/actions.md).
    pub fn setting_names(&self) -> std::collections::BTreeSet<&str> {
        let actions = self
            .actions
            .iter()
            .flat_map(|a| a.settings.iter().flatten());
        let modifiers = self.action_modifiers.iter().flat_map(|m| &m.settings);
        actions.chain(modifiers).map(|(n, _)| n.as_str()).collect()
    }

    /// `with` in the order its modifiers are declared, once each, as an
    /// action changed by them is kept.
    pub fn in_order(&self, with: &[String]) -> Vec<String> {
        let place = |n: &String| self.action_modifiers.iter().position(|m| m.name == *n);
        let mut out: Vec<String> = with.to_vec();
        out.sort_by_key(place);
        out.dedup();
        out
    }

    /// An action as the modifiers `with` change it, made once for every set
    /// of modifiers, at most one of each group, when first asked for. `None`
    /// where they cannot change it (see `modified`).
    pub fn changed_action(&self, name: &str, with: &[String]) -> Option<&ActionDef> {
        let changed = self.names.changed.get_or_init(|| {
            let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
            for m in &self.action_modifiers {
                match groups.iter_mut().find(|(g, _)| *g == m.group()) {
                    Some((_, members)) => members.push(&m.name),
                    None => groups.push((m.group(), vec![&m.name])),
                }
            }
            // Every choice of none or one from each group, but none at all
            let mut sets: Vec<Vec<String>> = vec![Vec::new()];
            for (_, members) in &groups {
                let mut next = Vec::new();
                for set in &sets {
                    next.push(set.clone());
                    for m in members {
                        let mut with = set.clone();
                        with.push((*m).to_string());
                        next.push(with);
                    }
                }
                sets = next;
                sets.truncate(MOST_CHANGED);
            }
            let mut out = BTreeMap::new();
            'all: for action in self.actions.iter().filter(|a| a.settings.is_some()) {
                for with in sets.iter().filter(|s| !s.is_empty()) {
                    if out.len() >= MOST_CHANGED {
                        break 'all;
                    }
                    let with = self.in_order(with);
                    if let Ok(changed) = self.modified(action, &with) {
                        out.insert((action.name.clone(), with), changed);
                    }
                }
            }
            out
        });
        changed.get(&(name.to_string(), self.in_order(with)))
    }

    /// An action as `with` changes it, its modifiers in the order declared:
    /// its settings changed, its costs added to, their requirements, effects
    /// and messages added, and its `when` holding only where each fits and
    /// can be used. The modifiers' own `ability` is not asked here. An error
    /// names a modifier which does not exist, two of one group, or an action
    /// with no settings (see Action modifiers in docs/dsl/actions.md).
    pub fn modified(&self, action: &ActionDef, with: &[String]) -> Result<ActionDef, String> {
        if with.is_empty() {
            return Ok(action.clone());
        }
        let Some(settings) = &action.settings else {
            return Err(format!("{} cannot be changed", action.name));
        };
        let mut modifiers = Vec::new();
        for name in with {
            let Some(m) = self.action_modifier(name) else {
                return Err(format!("There is no action modifier `{name}`."));
            };
            if modifiers
                .iter()
                .any(|o: &&ActionModifierDef| o.group() == m.group())
            {
                return Err(format!("Only one of {} can be chosen.", m.group()));
            }
            modifiers.push(m);
        }
        modifiers.sort_by_key(|m| self.action_modifiers.iter().position(|o| o.name == m.name));
        let mut out = action.clone();
        let mut settings = settings.clone();
        let mut whens: Vec<Expr> = action.when.iter().cloned().collect();
        let mut effects = Vec::new();
        for m in &modifiers {
            whens.extend(m.fits.iter().chain(&m.when).cloned());
            for (name, e) in &m.settings {
                let changed = with_settings(e, &settings);
                match settings.iter_mut().find(|(n, _)| n == name) {
                    Some((_, was)) => *was = changed,
                    None => settings.push((name.clone(), changed)),
                }
            }
            // What a modifier costs is paid whichever way the action is
            for costs in
                std::iter::once(&mut out.costs).chain(out.instead.iter_mut().map(|w| &mut w.costs))
            {
                for (name, e) in &m.costs {
                    match costs.iter_mut().find(|(n, _)| n == name) {
                        Some((_, was)) => *was = at_least_none(was.clone(), e.clone()),
                        None => costs.push((name.clone(), e.clone())),
                    }
                }
            }
            out.requires.extend(m.requires.iter().cloned());
            effects.extend(m.effects.iter().cloned());
            out.label = joined(&out.label, ", ", &m.label);
            out.message = match (&out.message, &m.message) {
                (Some(a), Some(b)) => Some(joined(a, "", b)),
                (a, b) => a.clone().or_else(|| b.clone()),
            };
        }
        out.when = whens.into_iter().reduce(|a, b| {
            let span = a.span;
            Expr {
                kind: crate::expr::ExprKind::Binary(
                    crate::expr::BinaryOp::And,
                    Box::new(a),
                    Box::new(b),
                ),
                span,
            }
        });
        effects.append(&mut out.effects);
        out.effects = effects;
        out.settings = Some(settings);
        Ok(out)
    }
}

/// `e` with each `setting.<name>` in it replaced by what `settings` gives
/// for that name, or `null`: a modifier's setting reads the action's as it
/// was.
fn with_settings(e: &Expr, settings: &[(String, Expr)]) -> Expr {
    use crate::expr::ExprKind;
    let mut out = e.clone();
    out.walk_mut(&mut |x: &mut Expr| {
        let ExprKind::GetAttr(inner, name) = &x.kind else {
            return true;
        };
        if !matches!(&inner.kind, ExprKind::Var(v) if v == SETTING) {
            return true;
        }
        let span = x.span;
        *x = settings.iter().find(|(n, _)| n == name).map_or(
            Expr {
                kind: ExprKind::Null,
                span,
            },
            |(_, e)| e.clone(),
        );
        false
    });
    out
}

/// `max(0, a + b)`: a cost added to, never below 0.
fn at_least_none(a: Expr, b: Expr) -> Expr {
    use crate::expr::{BinaryOp, ExprKind};
    let span = a.span;
    let zero = Expr {
        kind: ExprKind::Number(crate::decimal::Decimal::ZERO),
        span,
    };
    let sum = Expr {
        kind: ExprKind::Binary(BinaryOp::Add, Box::new(a), Box::new(b)),
        span,
    };
    Expr {
        kind: ExprKind::Call("max".into(), vec![zero, sum]),
        span,
    }
}

/// Two templates as one, with `between` between them.
fn joined(a: &Expr, between: &str, b: &Expr) -> Expr {
    use crate::expr::{ExprKind, TemplatePart};
    let mut parts = vec![TemplatePart::Interp(a.clone())];
    if !between.is_empty() {
        parts.push(TemplatePart::Literal(between.into()));
    }
    parts.push(TemplatePart::Interp(b.clone()));
    Expr {
        kind: ExprKind::Template(parts),
        span: a.span,
    }
}
