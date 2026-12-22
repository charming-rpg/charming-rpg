//! Statuses and flags as states (see What it is drawn from in MVP44.md):
//! a flag, an attribute which is true or false, and a choice, one of a
//! list of values, each drawn as its states, and a status as off and on,
//! with what moves each from one to another.
//!
//! A state which can be reached and never left is shown as having no way
//! out. That is often meant, e.g. a creature which is bonked stays bonked,
//! so it is shown, not warned of. The GM can always change any of them.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{Builder, WireKind};
use crate::expr::{Expr, ExprKind};
use crate::model::{AttrType, AttributeDef, EffectKind, GameDefinition, StatusDef, StatusRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineKind {
    /// An attribute which is true or false.
    Flag,
    /// An attribute which is one of a list of values.
    Choice,
    /// A status, off or on.
    Status,
}

/// One move from a state to another, and what makes it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Move {
    /// The state it is from, or `None` for any other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub to: String,
    /// What makes it: a node's id, e.g. `procedure:knock_out`, or words,
    /// e.g. `until self.LIF > 0`.
    pub by: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Machine {
    /// The node it is, e.g. `attribute:being.BONKED` or `status:dazed`.
    pub id: String,
    pub kind: MachineKind,
    pub states: Vec<String>,
    /// Where an entity starts: an attribute's default, or off.
    pub initial: String,
    pub moves: Vec<Move>,
    /// States which can be reached and never left, but by the GM.
    pub no_way_out: Vec<String>,
    /// What the graph cannot know, e.g. a status started by an expression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Machine {
    fn settle(mut self) -> Self {
        self.moves.sort();
        self.moves.dedup();
        let reached: BTreeSet<&str> = self.moves.iter().map(|m| m.to.as_str()).collect();
        self.no_way_out = self
            .states
            .iter()
            .filter(|s| {
                reached.contains(s.as_str())
                    && !self
                        .moves
                        .iter()
                        .any(|m| m.to != **s && m.from.as_ref().is_none_or(|f| f == *s))
            })
            .cloned()
            .collect();
        self
    }
}

/// A value written as it is, as a state: `true`, or the text of a choice.
fn literal(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Bool(b) => Some(b.to_string()),
        ExprKind::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// Every flag and choice a rule sets, and every status, as states.
pub fn states(game: &GameDefinition) -> Vec<Machine> {
    let mut b = Builder::new(game);
    b.build();
    let mut out = Vec::new();
    attribute_machines(game, &b, &mut out);
    status_machines(game, &b, &mut out);
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// A move to each of the states, for a value worked out in play.
fn any_of(states: &[String], by: &str) -> impl Iterator<Item = Move> {
    states.iter().map(move |to| Move {
        from: None,
        to: to.clone(),
        by: format!("{by} (worked out)"),
    })
}

/// The moves into a flag or choice: what sets it, what a recovery refills,
/// and what it refills itself on.
fn attribute_moves(
    game: &GameDefinition,
    b: &Builder,
    a: &AttributeDef,
    id: &str,
    states: &[String],
    initial: &str,
) -> Vec<Move> {
    let mut moves = Vec::new();
    for set in b.sets.iter().filter(|s| s.targets.iter().any(|t| t == id)) {
        let to = if set.reset {
            Some(initial.to_string())
        } else {
            set.to.clone()
        };
        match to {
            Some(to) => moves.push(Move {
                from: None,
                to,
                by: set.by.clone(),
            }),
            // Worked out in play: it can be any of them
            None => moves.extend(any_of(states, &set.by)),
        }
    }
    // A recovery's refill, e.g. a long rest
    for r in &game.recoveries {
        for (name, value) in &r.refill {
            if b.declared(Some(&r.applies_to), name)
                .iter()
                .any(|t| t == id)
            {
                let by = format!("recovery:{}", r.name);
                match literal(value) {
                    Some(to) => moves.push(Move { from: None, to, by }),
                    None => moves.extend(any_of(states, &by)),
                }
            }
        }
    }
    if let Some(refill) = &a.refill {
        let to = refill
            .to
            .as_ref()
            .and_then(literal)
            .unwrap_or_else(|| initial.to_string());
        for event in &refill.on {
            moves.push(Move {
                from: None,
                to: to.clone(),
                by: format!("event:{event} (refill)"),
            });
        }
        for recovery in &refill.recovery {
            moves.push(Move {
                from: None,
                to: to.clone(),
                by: format!("recovery:{recovery} (refill)"),
            });
        }
    }
    moves
}

/// Each flag and choice the rules move.
fn attribute_machines(game: &GameDefinition, b: &Builder, out: &mut Vec<Machine>) {
    for t in &game.entity_types {
        for a in &t.attributes {
            let id = format!("attribute:{}.{}", t.name, a.name);
            let (kind, states) = match &a.ty {
                AttrType::Bool => (
                    MachineKind::Flag,
                    vec!["false".to_string(), "true".to_string()],
                ),
                AttrType::Enum(values) => (MachineKind::Choice, values.clone()),
                _ => continue,
            };
            let default = a.default.as_ref().and_then(literal);
            let initial = default.unwrap_or_else(|| states[0].clone());
            let moves = attribute_moves(game, b, a, &id, &states, &initial);
            // Only those the rules move: the rest are the scenario's or the GM's
            if moves.is_empty() {
                continue;
            }
            out.push(
                Machine {
                    id,
                    kind,
                    states,
                    initial,
                    moves,
                    no_way_out: Vec::new(),
                    note: None,
                }
                .settle(),
            );
        }
    }
}

/// A condition as written, on one line.
fn condition_text(game: &GameDefinition, e: &Expr) -> String {
    e.span
        .and_then(|s| game.sources.text(s))
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "a condition".into())
}

/// Each status, off or on, with what starts and ends it.
fn status_machines(game: &GameDefinition, b: &Builder, out: &mut Vec<Machine>) {
    let worked_out = game.all_effects().any(|e| {
        matches!(
            &e.kind,
            EffectKind::StartStatus {
                status: StatusRef::Given(_),
                ..
            } | EffectKind::EndStatus {
                status: StatusRef::Given(_),
                ..
            }
        )
    });
    for o in &game.statuses {
        let id = format!("status:{}", o.name);
        let (off, on) = ("off".to_string(), "on".to_string());
        let moves = status_moves(game, b, o, &id, &off, &on);
        out.push(
            Machine {
                id,
                kind: MachineKind::Status,
                states: vec![off.clone(), on],
                initial: off,
                moves,
                no_way_out: Vec::new(),
                note: worked_out.then(|| {
                    "a status worked out in play, e.g. a parameter, may also start or end it".into()
                }),
            }
            .settle(),
        );
    }
}

/// What starts a status, and what ends it.
fn status_moves(
    game: &GameDefinition,
    b: &Builder,
    o: &StatusDef,
    id: &str,
    off: &str,
    on: &str,
) -> Vec<Move> {
    let mut moves = Vec::new();
    for w in b.wires.iter().filter(|w| w.to == id) {
        match w.kind {
            WireKind::Starts => moves.push(Move {
                from: Some(off.to_string()),
                to: on.to_string(),
                by: w.from.clone(),
            }),
            WireKind::Ends => moves.push(Move {
                from: Some(on.to_string()),
                to: off.to_string(),
                by: w.from.clone(),
            }),
            _ => {}
        }
    }
    let mut end = |by: String| {
        moves.push(Move {
            from: Some(on.to_string()),
            to: off.to_string(),
            by,
        });
    };
    if let Some(until) = &o.until {
        end(format!("until {}", condition_text(game, until)));
    }
    for e in &o.ends_on {
        end(format!("event:{}", e.event));
    }
    if o.charges.is_some() {
        end("its charges spent".into());
    }
    let lasts = game.all_effects().any(|e| {
        matches!(&e.kind, EffectKind::StartStatus { status, lasts: Some(_), .. } if status.named() == Some(&o.name))
    });
    if lasts {
        end("its time up".into());
    }
    if let Some(group) = &o.group {
        for other in game
            .statuses
            .iter()
            .filter(|x| x.name != o.name && x.group.as_ref() == Some(group))
        {
            end(format!("status:{} starting", other.name));
        }
    }
    moves
}

/// As one Mermaid state diagram, each a state of its own holding its
/// states, for documents.
pub fn to_mermaid(machines: &[Machine]) -> String {
    let mut out = String::from("stateDiagram-v2\n");
    for (i, m) in machines.iter().enumerate() {
        let name = |s: &str| {
            format!(
                "m{i}_{}",
                s.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
            )
        };
        out.push_str(&format!(
            "  state \"{}\" as m{i} {{\n",
            m.id.replace('"', "#quot;")
        ));
        for s in &m.states {
            let way = if m.no_way_out.contains(s) {
                " (no way out)"
            } else {
                ""
            };
            out.push_str(&format!("    state \"{s}{way}\" as {}\n", name(s)));
        }
        out.push_str(&format!("    [*] --> {}\n", name(&m.initial)));
        for mv in &m.moves {
            let froms: Vec<&String> = match &mv.from {
                Some(f) => vec![f],
                None => m.states.iter().filter(|s| **s != mv.to).collect(),
            };
            for f in froms {
                out.push_str(&format!(
                    "    {} --> {} : {}\n",
                    name(f),
                    name(&mv.to),
                    mv.by.replace(':', "#58;")
                ));
            }
        }
        out.push_str("  }\n");
    }
    out
}

/// As Graphviz's DOT, a cluster for each.
pub fn to_dot(machines: &[Machine]) -> String {
    let quote = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
    let mut out = String::from("digraph states {\n  rankdir=LR;\n");
    for (i, m) in machines.iter().enumerate() {
        out.push_str(&format!(
            "  subgraph cluster_{i} {{\n    label={};\n",
            quote(&m.id)
        ));
        for s in &m.states {
            let shape = if m.no_way_out.contains(s) {
                "doublecircle"
            } else {
                "circle"
            };
            out.push_str(&format!(
                "    {} [label={}, shape={shape}];\n",
                quote(&format!("{}/{s}", m.id)),
                quote(s)
            ));
        }
        for mv in &m.moves {
            let froms: Vec<&String> = match &mv.from {
                Some(f) => vec![f],
                None => m.states.iter().filter(|s| **s != mv.to).collect(),
            };
            for f in froms {
                out.push_str(&format!(
                    "    {} -> {} [label={}];\n",
                    quote(&format!("{}/{f}", m.id)),
                    quote(&format!("{}/{}", m.id, mv.to)),
                    quote(&mv.by)
                ));
            }
        }
        out.push_str("  }\n");
    }
    out.push_str("}\n");
    out
}
