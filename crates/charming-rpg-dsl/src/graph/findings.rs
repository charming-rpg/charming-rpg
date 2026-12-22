//! What is wrong that no picture shows (see What the graph answers, 4, in
//! MVP44.md): an event sent and never heard, one heard and never sent, a
//! procedure or function nothing uses, and an attribute changed and never
//! read.
//!
//! Each is found from the whole loaded game, not only the graph, so that
//! something the graph does not draw yet, such as a sheet reading an
//! attribute, still counts as a use. A name is counted wherever it is
//! written, so two things with one name hide each other's findings: a
//! finding may be missed, but one given is so.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::diag::{Diagnostic, Span};
use crate::model::{EffectKind, GameDefinition, RuleTrigger};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    EventNotHeard,
    EventNotSent,
    ProcedureNotUsed,
    FunctionNotUsed,
    AttributeNotRead,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub kind: FindingKind,
    /// The node it is about, e.g. `event:provoked`.
    pub node: String,
    pub message: String,
    pub help: String,
    #[serde(skip)]
    pub span: Option<Span>,
}

impl Finding {
    /// As `charming-rpg check` gives a warning.
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic::new(self.span, self.message.clone()).with_help(self.help.clone())
    }
}

/// What is written in a game: how many times each name is, and which
/// attributes are read, which is any `x.<name>` but what a `set` or
/// `change` writes to.
#[derive(Default)]
struct Written {
    names: BTreeMap<String, usize>,
    reads: BTreeSet<String>,
}

impl Written {
    fn of(game: &GameDefinition) -> Self {
        let mut w = Written::default();
        // The source files are text, not names
        let mut value = serde_json::to_value(game).unwrap_or(Value::Null);
        if let Some(map) = value.as_object_mut() {
            map.remove("sources");
        }
        w.scan(&value);
        // A world does not keep the `worth` block, so it is not in the
        // value, but its budget is a function it names
        if let Some(budget) = game
            .system
            .turns
            .as_ref()
            .and_then(|t| t.worth.as_ref())
            .and_then(|w| w.budget.as_ref())
        {
            *w.names.entry(budget.clone()).or_default() += 1;
        }
        w
    }

    fn scan(&mut self, v: &Value) {
        match v {
            Value::String(s) => *self.names.entry(s.clone()).or_default() += 1,
            Value::Array(items) => items.iter().for_each(|i| self.scan(i)),
            Value::Object(map) => {
                for (key, inner) in map {
                    match (key.as_str(), inner) {
                        ("GetAttr", Value::Array(pair)) if pair.len() == 2 => {
                            if let Value::String(name) = &pair[1] {
                                self.reads.insert(name.clone());
                                *self.names.entry(name.clone()).or_default() += 1;
                            }
                            self.scan(&pair[0]);
                        }
                        ("Set" | "Change", Value::Object(effect)) => {
                            for (field, x) in effect {
                                if field == "attribute" {
                                    self.scan_written(x);
                                } else {
                                    self.scan(x);
                                }
                            }
                        }
                        _ => self.scan(inner),
                    }
                }
            }
            _ => {}
        }
    }

    /// What a `set` or `change` writes to: only what leads to it is read.
    fn scan_written(&mut self, x: &Value) {
        match x.get("kind").and_then(|k| k.get("GetAttr")) {
            Some(Value::Array(pair)) if pair.len() == 2 => self.scan(&pair[0]),
            _ => self.scan(x),
        }
    }

    fn count(&self, name: &str) -> usize {
        self.names.get(name).copied().unwrap_or(0)
    }
}

/// Everything found, in order of the node's id.
pub fn findings(game: &GameDefinition) -> Vec<Finding> {
    let written = Written::of(game);
    let mut out = Vec::new();
    let sent = events_sent(game);
    events_not_heard(game, &written, &sent, &mut out);
    events_not_sent(game, &sent, &mut out);
    not_used(game, &written, &mut out);
    attributes_not_read(game, &written, &mut out);
    out.sort_by(|a, b| a.node.cmp(&b.node).then(a.kind.cmp(&b.kind)));
    out
}

/// Events sent by the game's own effects, and how many times.
fn events_sent(game: &GameDefinition) -> BTreeMap<&str, usize> {
    let mut sent: BTreeMap<&str, usize> = BTreeMap::new();
    for effect in game.all_effects() {
        match &effect.kind {
            EffectKind::Emit { event, .. } | EffectKind::Schedule { event, .. } => {
                *sent.entry(event).or_default() += 1;
            }
            EffectKind::Create(c) => {
                if let Some(event) = &c.then {
                    *sent.entry(event).or_default() += 1;
                }
            }
            EffectKind::Walk(w) => {
                if let Some(event) = &w.then {
                    *sent.entry(event).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    sent
}

fn events_not_heard(
    game: &GameDefinition,
    written: &Written,
    sent: &BTreeMap<&str, usize>,
    out: &mut Vec<Finding>,
) {
    for (event, times) in sent {
        let declared = game.events.iter().find(|e| e.name == *event);
        if declared.is_some_and(|e| e.message.is_some()) {
            continue;
        }
        // Named nowhere but where it is sent and declared
        if written.count(event) <= times + usize::from(declared.is_some()) {
            out.push(Finding {
                kind: FindingKind::EventNotHeard,
                node: format!("event:{event}"),
                message: format!("event `{event}` is sent, but nothing hears it"),
                help: "no rule, reaction or status is on it, and it has no message, so sending it does nothing; hear it, give it a `message`, or stop sending it".into(),
                span: declared.and_then(|e| e.span),
            });
        }
    }
}

/// Events something is on, each with where the first is.
fn events_heard(game: &GameDefinition) -> BTreeMap<&str, Option<Span>> {
    let mut heard: BTreeMap<&str, Option<Span>> = BTreeMap::new();
    for r in &game.rules {
        if let RuleTrigger::On(event) = &r.trigger {
            heard.entry(event).or_insert(r.span);
        }
    }
    for r in &game.reactions {
        heard.entry(&r.on).or_insert(r.span);
    }
    for r in &game.ready {
        heard.entry(&r.on).or_insert(r.span);
    }
    for o in &game.statuses {
        for e in &o.ends_on {
            heard.entry(&e.event).or_insert(e.span);
        }
    }
    heard
}

fn events_not_sent(game: &GameDefinition, sent: &BTreeMap<&str, usize>, out: &mut Vec<Finding>) {
    let by_engine: BTreeSet<&str> = game
        .system
        .time
        .iter()
        .map(|t| t.event.as_str())
        .chain(game.system.turns.iter().filter_map(|t| t.event.as_deref()))
        .collect();
    for (event, span) in &events_heard(game) {
        if sent.contains_key(event)
            || by_engine.contains(event)
            || event.starts_with("engine.")
            || event.starts_with("action.")
        {
            continue;
        }
        out.push(Finding {
            kind: FindingKind::EventNotSent,
            node: format!("event:{event}"),
            message: format!("event `{event}` is heard, but nothing sends it"),
            help: "no effect emits or schedules it, and it is not the time or turn event, so what hears it never runs".into(),
            span: *span,
        });
    }
}

/// Procedures and functions named only where they are declared.
fn not_used(game: &GameDefinition, written: &Written, out: &mut Vec<Finding>) {
    for p in &game.procedures {
        if written.count(&p.name) <= 1 {
            out.push(Finding {
                kind: FindingKind::ProcedureNotUsed,
                node: format!("procedure:{}", p.name),
                message: format!("procedure `{}` is never used", p.name),
                help: "no effect calls it".into(),
                span: p.span,
            });
        }
    }
    // A function with a `label` is offered by the workshop as a condition
    // on an item, so it is there to be used (see Conditions a game offers
    // in docs/dsl/abilities.md)
    for f in game.functions.iter().filter(|f| f.label.is_none()) {
        if written.count(&f.name) <= 1 {
            out.push(Finding {
                kind: FindingKind::FunctionNotUsed,
                node: format!("function:{}", f.name),
                message: format!("function `{}` is never used", f.name),
                help: "no expression calls it".into(),
                span: f.span,
            });
        }
    }
}

/// The names of the attributes an effect changes.
fn attributes_changed(game: &GameDefinition) -> BTreeSet<&str> {
    let mut changed: BTreeSet<&str> = BTreeSet::new();
    for effect in game.all_effects() {
        match &effect.kind {
            EffectKind::Set { attribute, .. } | EffectKind::Change { attribute, .. } => {
                if let Some((_, path)) = attribute.path()
                    && let Some(name) = path.last()
                {
                    changed.insert(name);
                }
            }
            EffectKind::Reset { attributes, .. } => {
                changed.extend(attributes.iter().map(String::as_str));
            }
            _ => {}
        }
    }
    changed
}

/// Attributes an effect changes, which nothing reads.
fn attributes_not_read(game: &GameDefinition, written: &Written, out: &mut Vec<Finding>) {
    let changed = attributes_changed(game);
    let spent: BTreeSet<&str> = game
        .actions
        .iter()
        .flat_map(|a| {
            a.costs
                .iter()
                .chain(a.instead.iter().flat_map(|w| w.costs.iter()))
        })
        .chain(game.reactions.iter().flat_map(|r| r.costs.iter()))
        .chain(game.ready.iter().flat_map(|r| r.costs.iter()))
        .map(|(name, _)| name.as_str())
        .collect();
    for t in &game.entity_types {
        for a in &t.attributes {
            let name = a.name.as_str();
            if !changed.contains(name) || written.reads.contains(name) || spent.contains(name) {
                continue;
            }
            // One not hidden is shown, where a view shows every attribute
            let (message, help) = if a.hidden {
                (
                    format!(
                        "attribute `{name}` of `{}` is changed, but never read",
                        t.name
                    ),
                    "it is hidden, and no expression, sheet or view reads it, so changing it makes no difference; read it, or stop changing it",
                )
            } else {
                (
                    format!(
                        "attribute `{name}` of `{}` is changed, but no rule reads it",
                        t.name
                    ),
                    "it can be shown, but nothing in the rules, sheets or views reads it, so it changes nothing in play; if it should, a rule or requirement reads it",
                )
            };
            out.push(Finding {
                kind: FindingKind::AttributeNotRead,
                node: format!("attribute:{}.{name}", t.name),
                message,
                help: help.into(),
                span: a.span,
            });
        }
    }
}
