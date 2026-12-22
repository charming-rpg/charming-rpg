//! Things which must not depend on themselves.

use std::collections::{BTreeMap, BTreeSet};

use super::Checker;
use crate::diag::{Diagnostic, Span};
use crate::expr::{Expr, ExprKind};
use crate::model::{DerivedDef, EffectKind, GameDefinition, StatusRef};

impl Checker<'_> {
    /// Functions and procedures may not use themselves, directly or through
    /// others, so every calculation finishes (see Language limits in docs/dsl/language-rules.md).
    pub(super) fn check_recursion(&mut self) {
        let game = self.game;
        let mut functions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for f in &game.functions {
            let mut uses = Vec::new();
            f.value.walk(&mut |e| {
                if let ExprKind::Call(name, _) = &e.kind
                    && game.function(name).is_some()
                {
                    uses.push(name.clone());
                }
            });
            functions.insert(f.name.clone(), uses);
        }
        let mut procedures: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in &game.procedures {
            let uses = p
                .effects
                .iter()
                .filter_map(|e| match &e.kind {
                    EffectKind::Call { procedure, .. } => Some(procedure.clone()),
                    _ => None,
                })
                .collect();
            procedures.insert(p.name.clone(), uses);
        }
        for (graph, noun) in [(functions, "function"), (procedures, "procedure")] {
            for cycle in name_cycles(&graph) {
                let span = if noun == "function" {
                    game.function(&cycle[0]).and_then(|f| f.span)
                } else {
                    game.procedure(&cycle[0]).and_then(|p| p.span)
                };
                let mut text = cycle.clone();
                text.push(cycle[0].clone());
                self.diags.push(
                    Diagnostic::new(span, format!("{noun} `{}` uses itself: {}", cycle[0], text.join(" -> ")))
                        .with_help(format!("a {noun} cannot use itself, directly or through others, so that every calculation finishes")),
                );
                self.recursive.extend(cycle);
            }
        }
    }

    /// A status's `on_start` and `on_end` run within their effect, so one
    /// which can set itself off again, directly or through others, would be
    /// recursion. A status points at another its hooks can start or end,
    /// directly or through procedures, and at the others in the group of one
    /// it starts, which that ends (see Statuses which set each other off in
    /// DSL.md).
    pub(super) fn check_status_cycles(&mut self) {
        let game = self.game;
        let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let sustained = sustained_statuses(game);
        for o in &game.statuses {
            let mut points = Vec::new();
            let mut seen = BTreeSet::new();
            for hook in [&o.on_start, &o.on_end] {
                status_edges(game, &sustained, &hook.effects, &mut points, &mut seen);
            }
            points.sort();
            points.dedup();
            graph.insert(o.name.clone(), points);
        }
        for cycle in name_cycles(&graph) {
            let span = game.status(&cycle[0]).and_then(|o| o.span);
            let mut text = cycle.clone();
            text.push(cycle[0].clone());
            self.diags.push(
                Diagnostic::new(span, format!("status `{}` sets itself off: {}", cycle[0], text.join(" -> ")))
                    .with_help("a status's `on_start` and `on_end` run within their effect, so they cannot start or end it again, directly or through others; a status which comes back does so through a rule or time"),
            );
        }
    }

    pub(super) fn derived_edges(&self) -> Vec<Edge> {
        self.derived_reads.clone()
    }
}

/// The statuses these effects can start or end, through procedures too,
/// each procedure followed once.
fn status_edges(
    game: &GameDefinition,
    sustained: &BTreeMap<String, BTreeSet<String>>,
    effects: &[crate::model::EffectDef],
    out: &mut Vec<String>,
    seen: &mut BTreeSet<String>,
) {
    for e in effects {
        match &e.kind {
            EffectKind::StartStatus {
                status: StatusRef::Named(status),
                ..
            } => {
                out.push(status.clone());
                let group = game.status(status).and_then(|o| o.group.as_ref());
                if let Some(g) = group {
                    out.extend(
                        game.statuses
                            .iter()
                            .filter(|o| o.group.as_ref() == Some(g))
                            .map(|o| o.name.clone()),
                    );
                }
            }
            EffectKind::EndStatus {
                status: StatusRef::Named(status),
                ..
            } => out.push(status.clone()),
            // Ending a sustain's uses can end any status started under it;
            // one use, named by id, any status under any sustain.
            EffectKind::EndSustain { sustain, .. } => match sustain {
                Some(s) => out.extend(sustained.get(s).into_iter().flatten().cloned()),
                None => out.extend(sustained.values().flatten().cloned()),
            },
            EffectKind::Call { procedure, .. } => {
                if seen.insert(procedure.clone())
                    && let Some(p) = game.procedure(procedure)
                {
                    status_edges(game, sustained, &p.effects, out, seen);
                }
            }
            _ => {}
        }
    }
}

/// The statuses each sustain can keep up: those any effect in the game
/// starts with that `sustain`.
fn sustained_statuses(game: &GameDefinition) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in game.all_effects() {
        if let EffectKind::StartStatus {
            status: StatusRef::Named(status),
            sustain: Some(s),
            ..
        } = &e.kind
        {
            out.entry(s.clone()).or_default().insert(status.clone());
        }
    }
    out
}

/// The cycles in a graph of names, each once, starting from its first name
/// in order.
pub(super) fn name_cycles(graph: &BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    fn visit(
        graph: &BTreeMap<String, Vec<String>>,
        within: &dyn Fn(&String) -> bool,
        path: &mut Vec<String>,
        found: &mut Vec<Vec<String>>,
    ) {
        let Some(last) = path.last().cloned() else {
            return;
        };
        for next in graph.get(&last).into_iter().flatten().filter(|n| within(n)) {
            if let Some(i) = path.iter().position(|n| n == next) {
                let cycle = path[i..].to_vec();
                let mut key = cycle.clone();
                key.sort();
                if !found.iter().any(|c| {
                    let mut k = c.clone();
                    k.sort();
                    k == key
                }) {
                    found.push(cycle);
                }
            } else if path.len() < 64 {
                path.push(next.clone());
                visit(graph, within, path, found);
                path.pop();
            }
        }
    }
    let components = looping_components(graph);
    let mut found = Vec::new();
    for (start, component) in &components {
        let within = |n: &String| components.get(n) == Some(component);
        visit(graph, &within, &mut vec![start.clone()], &mut found);
    }
    found
}

/// The strongly connected components of a graph which hold a loop, each
/// node's numbered: two nodes or more, or one which leads to itself. Every
/// loop is within one, so a search for loops need start only from their
/// nodes and go only between nodes of the same one, and a graph with many
/// ways through it but no loop costs nothing to search (Tarjan's algorithm).
pub(super) fn looping_components<N: Ord + Clone>(
    graph: &BTreeMap<N, Vec<N>>,
) -> BTreeMap<N, usize> {
    struct Search<'g, N> {
        graph: &'g BTreeMap<N, Vec<N>>,
        index: BTreeMap<N, usize>,
        low: BTreeMap<N, usize>,
        stack: Vec<N>,
        on_stack: BTreeSet<N>,
        components: usize,
        found: BTreeMap<N, usize>,
    }
    impl<N: Ord + Clone> Search<'_, N> {
        fn visit(&mut self, v: &N) {
            let at = self.index.len();
            self.index.insert(v.clone(), at);
            self.low.insert(v.clone(), at);
            self.stack.push(v.clone());
            self.on_stack.insert(v.clone());
            let graph = self.graph;
            for w in graph.get(v).into_iter().flatten() {
                let reached = if !self.index.contains_key(w) {
                    self.visit(w);
                    self.low.get(w).copied()
                } else if self.on_stack.contains(w) {
                    self.index.get(w).copied()
                } else {
                    None
                };
                if let (Some(r), Some(low)) = (reached, self.low.get_mut(v)) {
                    *low = (*low).min(r);
                }
            }
            if self.low.get(v) != self.index.get(v) {
                return;
            }
            let mut component = Vec::new();
            while let Some(w) = self.stack.pop() {
                self.on_stack.remove(&w);
                let done = w == *v;
                component.push(w);
                if done {
                    break;
                }
            }
            let loops = component.len() > 1 || graph.get(v).is_some_and(|to| to.contains(v));
            if loops {
                for w in component {
                    self.found.insert(w, self.components);
                }
            }
            self.components += 1;
        }
    }
    let mut search = Search {
        graph,
        index: BTreeMap::new(),
        low: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        components: 0,
        found: BTreeMap::new(),
    };
    for v in graph.keys() {
        if !search.index.contains_key(v) {
            search.visit(v);
        }
    }
    search.found
}

/// A derived attribute, as (declaring entity type, attribute name).
pub(super) type Node = (String, String);

/// A derived attribute which reads another, and where it does so.
pub(super) type Edge = (Node, Node, Option<Span>);

/// Circular dependencies between Derived Attributes, reported with the cycle.
pub(super) fn check_cycles(game: &GameDefinition, edges: &[Edge], diags: &mut Vec<Diagnostic>) {
    let mut graph: BTreeMap<&Node, Vec<&Node>> = BTreeMap::new();
    for (from, to, _) in edges {
        // A read made twice is one way through, not two.
        let reads = graph.entry(from).or_default();
        if !reads.contains(&to) {
            reads.push(to);
        }
    }
    let components = looping_components(&graph);
    let mut reported: BTreeSet<Vec<Node>> = BTreeSet::new();
    for (start, component) in &components {
        let within = |n: &&Node| components.get(n) == Some(component);
        let mut path = vec![*start];
        find_cycle(&graph, &within, &mut path, &mut |cycle| {
            // Report each cycle once, whichever attribute it is found from.
            let mut key: Vec<Node> = cycle.iter().map(|n| (*n).clone()).collect();
            key.sort();
            if reported.insert(key) {
                let text: Vec<String> = cycle
                    .iter()
                    .chain(std::iter::once(&cycle[0]))
                    .map(|(t, a)| format!("{t}.{a}"))
                    .collect();
                let span = game
                    .entity_type(&cycle[0].0)
                    .and_then(|t| t.derived.iter().find(|d| d.name == cycle[0].1))
                    .and_then(|d| d.span);
                diags.push(
                    Diagnostic::new(
                        span,
                        format!(
                            "circular dependency between derived attributes: {}",
                            text.join(" -> ")
                        ),
                    )
                    .with_help(
                        "a derived attribute cannot depend on itself, directly or through others",
                    ),
                );
            }
        });
    }
}

/// Each loop through the last of `path`, going only to nodes `within`.
pub(super) fn find_cycle<'a>(
    graph: &BTreeMap<&'a Node, Vec<&'a Node>>,
    within: &dyn Fn(&&'a Node) -> bool,
    path: &mut Vec<&'a Node>,
    found: &mut dyn FnMut(&[&'a Node]),
) {
    let Some(last) = path.last().copied() else {
        return;
    };
    for next in graph.get(last).into_iter().flatten().filter(|n| within(n)) {
        if let Some(i) = path.iter().position(|n| n == next) {
            found(&path[i..]);
        } else {
            path.push(next);
            find_cycle(graph, within, path, found);
            path.pop();
        }
    }
}

/// A `name` or `description` must not depend on itself, directly or through
/// other names, descriptions and Derived Attributes (see Text Templates in
/// DSL.md). Reads through `self` and `entity.<name>` are followed; others,
/// such as `self.hand.name`, are only known in play, where the engine's depth
/// limit stops them.
pub(super) fn check_name_cycles(game: &GameDefinition, diags: &mut Vec<Diagnostic>) {
    // Each name or description: its owner (an entity, or a definition, whose
    // `self` is the entity made from it), and the owner's type.
    let mut texts: BTreeMap<Node, (&Expr, &str)> = BTreeMap::new();
    for d in &game.definitions {
        let owner = format!("definition.{}", d.name);
        for (field, text) in [("name", &d.display_name), ("description", &d.description)] {
            if let Some(t) = text {
                texts.insert((owner.clone(), field.into()), (t, &d.entity_type));
            }
        }
    }
    for e in &game.entities {
        let def = e.definition.as_deref().and_then(|d| game.definition(d));
        let name = e
            .display_name
            .as_ref()
            .or(def.and_then(|d| d.display_name.as_ref()));
        let description = e
            .description
            .as_ref()
            .or(def.and_then(|d| d.description.as_ref()));
        for (field, text) in [("name", name), ("description", description)] {
            if let Some(t) = text {
                texts.insert((e.key.clone(), field.into()), (t, &e.entity_type));
            }
        }
    }
    // The graph of what each reads, through Derived Attributes too, so the
    // whole path can be shown. Each owner's type, for its Derived Attributes.
    let mut types: BTreeMap<String, String> = texts
        .iter()
        .map(|((owner, _), (_, ty))| (owner.clone(), (*ty).to_string()))
        .collect();
    let mut edges: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
    let mut work: Vec<Node> = texts.keys().cloned().collect();
    while let Some(node) = work.pop() {
        if edges.contains_key(&node) {
            continue;
        }
        let Some(ty) = types.get(&node.0).cloned() else {
            continue;
        };
        let expr = match texts.get(&node) {
            Some((t, _)) => Some(*t),
            None => derived_of(game, &ty, &node.1).map(|d| &d.value),
        };
        let mut reads = Vec::new();
        for (to, to_ty) in expr
            .map(|e| text_reads(game, e, &node.0, &ty))
            .unwrap_or_default()
        {
            // Only names and descriptions with a template, and Derived
            // Attributes, can lead back
            if texts.contains_key(&to) || derived_of(game, &to_ty, &to.1).is_some() {
                types.entry(to.0.clone()).or_insert(to_ty);
                work.push(to.clone());
                reads.push(to);
            }
        }
        edges.insert(node, reads);
    }
    let graph: BTreeMap<&Node, Vec<&Node>> = edges
        .iter()
        .map(|(from, to)| {
            let mut reads: Vec<&Node> = Vec::new();
            for t in to {
                if !reads.contains(&t) {
                    reads.push(t);
                }
            }
            (from, reads)
        })
        .collect();
    let components = looping_components(&graph);
    let mut reported: BTreeSet<Vec<Node>> = BTreeSet::new();
    // A loop with a name or description in it is found from one.
    for start in texts.keys() {
        let Some(component) = components.get(&start) else {
            continue;
        };
        let within = |n: &&Node| components.get(n) == Some(component);
        let mut path = vec![start];
        find_cycle(&graph, &within, &mut path, &mut |cycle| {
            // Loops between Derived Attributes alone are reported with them;
            // this one is shown from its first name or description.
            let Some(first) = cycle.iter().position(|n| texts.contains_key(*n)) else {
                return;
            };
            let mut key: Vec<Node> = cycle.iter().map(|n| (*n).clone()).collect();
            key.sort();
            if reported.insert(key) {
                let order: Vec<&Node> = cycle[first..]
                    .iter()
                    .chain(&cycle[..first])
                    .copied()
                    .collect();
                let text: Vec<String> = order
                    .iter()
                    .chain(std::iter::once(&order[0]))
                    .map(|(o, f)| format!("{o}.{f}"))
                    .collect();
                let span = texts.get(order[0]).and_then(|(t, _)| t.span);
                diags.push(
                    Diagnostic::new(
                        span,
                        format!("the {} of `{}` depends on itself: {}", order[0].1, order[0].0, text.join(" -> ")),
                    )
                    .with_help("a name or description cannot read itself, directly or through other names, descriptions and derived attributes"),
                );
            }
        });
    }
}

/// A Derived Attribute of an entity type, or of one of its parents.
pub(super) fn derived_of<'a>(
    game: &'a GameDefinition,
    ty: &str,
    name: &str,
) -> Option<&'a DerivedDef> {
    game.type_chain(ty)
        .into_iter()
        .flat_map(|t| t.derived.iter())
        .find(|d| d.name == name)
}

/// What a template or Derived Attribute reads directly through `self`, which
/// is `owner`, of type `ty`, and `entity.<name>`: each as (owner, attribute),
/// with that owner's type.
pub(super) fn text_reads(
    game: &GameDefinition,
    e: &Expr,
    owner: &str,
    ty: &str,
) -> Vec<(Node, String)> {
    let mut reads = Vec::new();
    for x in e.longest_paths() {
        match x.path() {
            Some(("self", rest)) if !rest.is_empty() => {
                reads.push(((owner.to_string(), rest[0].to_string()), ty.to_string()));
            }
            Some(("entity", rest)) if rest.len() >= 2 => {
                if let Some(t) = game.entities.iter().find(|n| n.key == rest[0]) {
                    reads.push(((t.key.clone(), rest[1].to_string()), t.entity_type.clone()));
                }
            }
            _ => {}
        }
    }
    reads
}
