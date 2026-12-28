//! Load-time checks on a [`GameDefinition`] whose blocks have been read and
//! whose references have been resolved (see DSL.md, Load-time Checks).

use std::collections::{BTreeMap, BTreeSet};

use crate::diag::{Diagnostic, Span, unknown_help};
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AttrType, BlockKind, EffectDef, EffectKind, EntityDef, FogMode, GameDefinition, HolderDef,
    ModifierEffect, ORIGIN, PanelKind, ParamType, RollModifierDef, RuleTrigger, TURN_ENDED,
    TURN_STARTED,
};

mod abilities;
mod actions;
mod calls;
mod creation;
mod cycles;
mod effects;
mod exprs;
mod functions;
mod maps;
mod names;
mod rolls;
mod shapes;
mod sheets;
mod shorter;
mod statuses;
mod time;
mod values;

pub(crate) use values::needs_version;

use cycles::{Edge, check_cycles, check_name_cycles};
use shapes::{Scope, Shape, narrowed, origin_shape, scope_with_self};
use values::{check_scenario, check_types, check_values, fill_entity_types};

const BUILTIN_ATTRIBUTES: &[&str] = &[
    "name",
    "description",
    "location",
    "type",
    "definition",
    "position",
    "map",
    "facing",
];

/// What an entity's block says of where it stands, so they cannot be
/// attributes.
const PLACING_ARGUMENTS: &[&str] = &["at", "facing"];

/// Whether expressions can name blocks by this root, e.g. `entity.rabbit`:
/// the kinds of `BlockKind`, and the two which have none of their own.
fn is_block_root(root: &str) -> bool {
    matches!(root, "entity" | "clock") || BlockKind::named(root).is_some()
}

/// Completes what was read, before it is checked: the types of entities
/// made from a definition or by choices, the type each status's instances
/// have, and values read as their attributes' types. Reports what is wrong
/// with the types, and gives whether they are sound: if not, nothing which
/// depends on them can be checked.
pub(crate) fn complete(game: &mut GameDefinition, diags: &mut Vec<Diagnostic>) -> bool {
    let before = diags.len();
    check_types(game, diags);
    if diags.len() > before {
        return false;
    }
    fill_entity_types(game, diags);
    status_types(game, diags);
    check_values(game, diags);
    true
}

/// Runs the checks on a game completed (see `complete`), adding to `diags`.
/// Blocks which could not be read are already missing from `game`, so the
/// checks still apply to everything else. Gives what may be meant, and so
/// stops nothing (see `GameDefinition::warnings`).
pub(crate) fn check(
    game: &GameDefinition,
    diags: &mut Vec<Diagnostic>,
    broken: &BTreeSet<String>,
) -> Vec<Diagnostic> {
    check_scenario(game, diags);
    let mut checker = Checker {
        game,
        diags: Vec::new(),
        derived_reads: Vec::new(),
        broken,
        after_rolls: BTreeMap::new(),
        results_after: BTreeMap::new(),
        settled: false,
        recursive: BTreeSet::new(),
        attr_params: BTreeSet::new(),
        expanding: Vec::new(),
        expanded: Vec::new(),
        walk_ends: walk_ends(game),
        warnings: Vec::new(),
        not_null: Vec::new(),
    };
    checker.check_all();
    let edges = checker.derived_edges();
    diags.append(&mut checker.diags);
    let warned = std::mem::take(&mut checker.warnings);
    check_cycles(game, &edges, diags);
    check_name_cycles(game, diags);
    warned
}

/// Whether a trigger kept by a world still reads only what `game` defines, as
/// a chapter may have taken away what it needs (see Maps through chapters in docs/engine/maps.md).
/// Gives what is wrong, if anything is.
pub fn trigger_problems(
    game: &GameDefinition,
    map_type: &str,
    trigger: &crate::model::TriggerDef,
) -> Vec<String> {
    let broken = BTreeSet::new();
    let mut checker = Checker {
        game,
        diags: Vec::new(),
        derived_reads: Vec::new(),
        broken: &broken,
        after_rolls: BTreeMap::new(),
        results_after: BTreeMap::new(),
        settled: false,
        recursive: BTreeSet::new(),
        attr_params: BTreeSet::new(),
        expanding: Vec::new(),
        expanded: Vec::new(),
        walk_ends: walk_ends(game),
        warnings: Vec::new(),
        not_null: Vec::new(),
    };
    checker.check_trigger(map_type, trigger);
    let mut out: Vec<String> = checker.diags.into_iter().map(|d| d.message).collect();
    // What names these was checked as it was read, against the old scenario.
    for effect in &trigger.effects {
        match &effect.kind {
            EffectKind::Emit { event, .. } | EffectKind::Schedule { event, .. }
                if game.event(event).is_none() =>
            {
                out.push(format!("there is no event `{event}`"));
            }
            EffectKind::Call { procedure, .. } if game.procedure(procedure).is_none() => {
                out.push(format!("there is no procedure `{procedure}`"));
            }
            _ => {}
        }
    }
    out
}

/// The text written in the lists of an expression which is a list, or
/// chooses between lists, e.g. the slot names of `each.BIG ? ["off_paw"] : []`.
fn slot_names_in(e: &Expr, out: &mut Vec<(String, Option<Span>)>) {
    match &e.kind {
        ExprKind::Array(items) => {
            for i in items {
                if let ExprKind::String(name) = &i.kind {
                    out.push((name.clone(), i.span));
                }
            }
        }
        ExprKind::Cond(_, then, otherwise) => {
            slot_names_in(then, out);
            slot_names_in(otherwise, out);
        }
        _ => {}
    }
}

/// A container's `capacity`, if it is the same whatever has the container.
/// An expression is worked out in play, as it can read `self`.
fn fixed_capacity(container: &crate::model::HolderDef) -> Option<usize> {
    match container.capacity.as_ref()?.kind {
        ExprKind::Number(n) => usize::try_from(n.to_int()?).ok(),
        _ => None,
    }
}

/// Each status's instances are entities of a type made for it, which holds
/// what the status `stores`, typed as its target's attributes are (see
/// Instances in docs/engine/statuses.md).
fn status_types(game: &mut GameDefinition, diags: &mut Vec<Diagnostic>) {
    let mut made = Vec::new();
    for s in &game.statuses {
        if game.entity_type(&s.name).is_some() {
            diags.push(
                Diagnostic::new(
                    s.span,
                    format!("status `{}` has the name of an entity type", s.name),
                )
                .with_help("a status is a type of its own, so give it another name"),
            );
            continue;
        }
        let mut attributes: Vec<crate::model::AttributeDef> = s
            .stores
            .iter()
            .filter_map(|(name, _)| game.attribute(&s.applies_to, name))
            .map(|a| crate::model::AttributeDef {
                default: None,
                seat: false,
                // Read on the entity it is stored for, not the instance
                max: None,
                min: None,
                refill: None,
                ..a.clone()
            })
            .collect();
        // A status which stacks counts them, and one with charges counts
        // what it has left (see Several at once and A status's own roll modifiers and charges in
        // DSL.md).
        let counts = [
            (s.repeat == crate::model::Repeat::Stack, "stacks", "Stacks"),
            (s.charges.is_some(), "charges", "Charges"),
        ];
        for (_, name, label) in counts.into_iter().filter(|(has, ..)| *has) {
            attributes.push(crate::model::AttributeDef {
                name: name.into(),
                ty: crate::model::AttrType::Number,
                default: None,
                label: Some(label.into()),
                hidden: false,
                visible: None,
                logged: false,
                logged_to: None,
                short: None,
                help: None,
                unpaid: None,
                seat: false,
                written_by_player: false,
                max: None,
                min: None,
                refill: None,
                section: None,
                folded: false,
                span: s.span,
            });
        }
        made.push(crate::model::EntityTypeDef {
            name: s.name.clone(),
            extends: None,
            is_abstract: false,
            label: None,
            short: None,
            help: None,
            is_map: false,
            party_store: false,
            visible: None,
            attributes_visible: None,
            token: None,
            barrier: None,
            zone: None,
            commanded_by: None,
            companion: false,
            immune_to: None,
            acts: None,
            defaults: Vec::new(),
            ability: None,
            attributes,
            derived: Vec::new(),
            slots: Vec::new(),
            containers: Vec::new(),
            status: true,
            span: s.span,
        });
    }
    game.entity_types.extend(made);
    game.forget_names();
}

/// What may be meant, so stops nothing, but its author should hear of.
pub fn warnings(game: &GameDefinition) -> Vec<Diagnostic> {
    let mut out = game.warnings.clone();
    out.extend(untargeted_emits(game));
    out.extend(map_with_no_panel(game));
    out.extend(reads_after_walks(game));
    out.extend(sets_overwritten(game));
    out.extend(creation::fixed_steps(game));
    out.extend(unreached_endings(game));
    out.extend(barriers_on_walls(game));
    out.extend(hidden_grants_with_no_when(game));
    out.extend(sites_with_no_entry(game));
    out.extend(encounters_with_nobody(game));
    out.extend(names::written_out(game));
    for entity in &game.entities {
        let Some(map) = &entity.map else {
            continue;
        };
        out.extend(doubled_triggers(&entity.key, map));
        for t in &map.triggers {
            if t.on == crate::model::TriggerOn::Sees && map.fog != FogMode::Sight {
                out.push(
                    Diagnostic::new(
                        t.span,
                        format!(
                            "trigger `{}` is on \"sees\", which needs `fog = \"sight\"` on its map",
                            t.name
                        ),
                    )
                    .with_help("nothing works out what is seen on a map with any other `fog`, so it will not fire until the GM changes that"),
                );
            }
            if t.remind.is_some() && game.scenario.gm == crate::model::GmMode::Auto {
                out.push(
                    Diagnostic::new(
                        t.span,
                        format!(
                            "trigger `{}` reminds the GM, and this scenario has `gm = \"auto\"`",
                            t.name
                        ),
                    )
                    .with_help(
                        "with nobody to read it the note waits; use `gm = \"manual\"` if someone will",
                    ),
                );
            }
        }
    }
    out
}

/// A map a site leads to which has no `entry`: everyone going in waits in
/// the GM's tray (see Sites in docs/dsl/maps.md).
/// An encounter with no `creature`: it loads, as the workshop's Add an
/// empty one makes it, and starting it refuses, saying it has nobody.
fn encounters_with_nobody(game: &GameDefinition) -> Vec<Diagnostic> {
    game.encounters
        .iter()
        .filter(|e| e.creatures.is_empty())
        .map(|e| {
                                        Diagnostic::new(
                    e.span,
                    format!("encounter `{}` has no `creature`, so it starts nothing", e.name),
                )
                .with_help(
                    "add one, e.g. `creature \"guards\" { definition = definition.guard }`; until then the GM's Start refuses it",
                )
        })
        .collect()
}

fn sites_with_no_entry(game: &GameDefinition) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for entity in &game.entities {
        let Some(map) = &entity.map else {
            continue;
        };
        for site in &map.sites {
            let to = game.entities.iter().find(|o| o.key == site.to);
            let entries = to.and_then(|o| o.map.as_ref()).map(|m| m.entries.len());
            if to.is_some_and(|o| o.map.is_some()) && entries == Some(0) {
                out.push(
                    Diagnostic::new(
                        site.span,
                        format!(
                            "site `{}` leads to `{}`, which has no `entry`, so everyone going in is placed near the fight, not where you mean",
                            site.name, site.to
                        ),
                    )
                    .with_help(format!(
                        "give `{}` an `entry {{ from = entity.{} }}`, where they arrive",
                        site.to, entity.key
                    )),
                );
            }
        }
    }
    out
}

/// A trigger which does what an earlier one on its map does, on the same
/// cells, for the same moment and the same who: it fires twice, as a
/// trigger taken out of a design's maps and made again may (see Triggers in
/// DSL.md). Its name and label are not compared, as they are what changes.
fn doubled_triggers(key: &str, map: &crate::model::MapDef) -> Vec<Diagnostic> {
    use crate::model::TriggerWhere;
    use serde_json::Value;
    fn without_spans(value: &mut Value) {
        match value {
            Value::Object(o) => {
                o.remove("span");
                o.values_mut().for_each(without_spans);
            }
            Value::Array(a) => a.iter_mut().for_each(without_spans),
            _ => {}
        }
    }
    // What it is, with its place as the cells it covers, if they are known
    let what = |t: &crate::model::TriggerDef| -> Option<Value> {
        let mut v = serde_json::to_value(t).ok()?;
        let place = match &t.place {
            Some(TriggerWhere::Region(name)) => {
                let region = map.regions.iter().find(|r| &r.name == name)?;
                serde_json::to_value(&region.covers).ok()?
            }
            Some(TriggerWhere::Cells(cells)) => {
                serde_json::to_value(crate::model::Coverage::Cells(cells.clone())).ok()?
            }
            _ => Value::Null,
        };
        let o = v.as_object_mut()?;
        for gone in ["id", "name", "label"] {
            o.remove(gone);
        }
        // What one which does something says, its note to the GM or its
        // message, does not make it another: both still do it
        if !t.effects.is_empty() {
            o.remove("remind");
            o.remove("message");
        }
        if !place.is_null() {
            o.insert("place".into(), place);
        }
        without_spans(&mut v);
        Some(v)
    };
    let seen: Vec<Option<Value>> = map.triggers.iter().map(what).collect();
    let mut out = Vec::new();
    for (i, t) in map.triggers.iter().enumerate() {
        let Some(mine) = &seen[i] else {
            continue;
        };
        let Some(first) = (0..i).find(|j| seen[*j].as_ref() == Some(mine)) else {
            continue;
        };
        let other = &map.triggers[first];
        out.push(
            Diagnostic::new(
                t.span,
                format!(
                    "trigger `{}` on `map.{key}` does the same as `{}`, on the same cells, at the same moment, for the same who: both fire, so it happens twice",
                    t.name, other.name
                ),
            )
            .with_help(
                "take one of them out, or make them differ if they are meant to be two; a trigger made again in a design's maps may leave the old one there",
            ),
        );
    }
    out
}

/// A hidden grant with no `when` is given as soon as its item is held, so
/// it is hidden from nobody for long (see Hidden until it is given in
/// DSL.md).
fn hidden_grants_with_no_when(game: &GameDefinition) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for d in &game.definitions {
        for g in d.gives.iter().filter(|g| g.hidden && g.when.is_none()) {
            out.push(
                Diagnostic::new(
                    g.span,
                    format!(
                        "grant `{}` of `{}` is hidden, and has no `when`, so it is given as soon as it is held",
                        g.name, d.name
                    ),
                )
                .with_help("give it a `when`, e.g. `when = self.ATTUNED && bearer.LEVEL >= 12`, which it is hidden until"),
            );
        }
    }
    out
}

/// A game with a map is valid with no panel to show it, and plays blind.
fn map_with_no_panel(game: &GameDefinition) -> Option<Diagnostic> {
    let map = game.entities.iter().find(|e| e.map.is_some())?;
    if game.panels.iter().any(|c| c.kind == PanelKind::Map) {
        return None;
    }
    Some(
        Diagnostic::new(
            map.span,
            format!("map `{}` is in no view, so nobody can see it", map.key),
        )
        .with_help("add a panel with `kind = \"map\"` and `map = subject.map` to a view"),
    )
}

/// An `emit` with no target reaches no rule with `applies_to`, and nothing
/// says so, so an event only they listen to would simply do nothing.
fn untargeted_emits(game: &GameDefinition) -> Vec<Diagnostic> {
    let hears = |event: &str, applies: bool| {
        game.rules.iter().any(|r| {
            r.applies_to.is_some() == applies
                && matches!(&r.trigger, RuleTrigger::On(on) if on == event)
        })
    };
    let lists = game
        .actions
        .iter()
        .map(|a| &a.effects)
        .chain(game.rules.iter().map(|r| &r.effects));
    let mut out = Vec::new();
    for effect in lists.flatten() {
        let EffectKind::Emit {
            event,
            target: None,
            targets: None,
            ..
        } = &effect.kind
        else {
            continue;
        };
        if hears(event, true) && !hears(event, false) {
            out.push(
                Diagnostic::new(
                    effect.span,
                    format!(
                        "`emit` of `{event}` has no target, and only rules with `applies_to` are on it, so none of them will run"
                    ),
                )
                .with_help("give it `target`, or `targets` for several"),
            );
        }
    }
    out
}

/// An effect written after a `walk` runs before its steps, which come in
/// later Passes, so one which reads where the walker is, or what it spends,
/// reads them as they were before it set off (see Walking in
/// DSL.md).
/// A `set` after another `set` of the same attribute in one moment, through
/// the procedures called too. Both work from the world as it was before
/// either, so only the last counts: Scorching Ray's three hits each set Life
/// from what it was before the first, and the target gained Life. A `set`
/// after a `change` may mean to replace it, as Kinetic Campus's
/// `quest_paid` does, so it is not said.
fn sets_overwritten(game: &GameDefinition) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for effects in game.effect_lists() {
        // Each `set`, with the effect of this list it comes from.
        let mut seen: Vec<(String, usize)> = Vec::new();
        for (i, e) in effects.iter().enumerate() {
            let mut written = Vec::new();
            sets(game, std::slice::from_ref(e), None, 0, &mut written);
            let mut said = false;
            for path in written {
                if !said && seen.iter().any(|(p, j)| *p == path && *j != i) {
                    out.push(
                        Diagnostic::new(
                            e.span,
                            format!("this sets `{path}`, which an earlier effect also sets in the same moment, so only the last counts"),
                        )
                        .with_help("each works out its value from the world as it was before either; use `change`, which adds to what is there, or `emit` an event and set it in a rule"),
                    );
                    said = true;
                }
                seen.push((path, i));
            }
        }
    }
    out
}

/// What `effects` set, in order, each as a path from names the caller
/// knows. A procedure's `param.x` is the path its argument gives, and a
/// `set` whose entity cannot be known before play is left out.
fn sets(
    game: &GameDefinition,
    effects: &[EffectDef],
    args: Option<&BTreeMap<String, String>>,
    depth: usize,
    out: &mut Vec<String>,
) {
    for e in effects {
        match &e.kind {
            EffectKind::Set { attribute, .. } => out.extend(written_path(attribute, args)),
            // Procedures cannot call themselves, so this ends; the depth
            // is only a guard.
            EffectKind::Call {
                procedure, args: a, ..
            } if depth < 32 => {
                if let Some(p) = game.procedure(procedure) {
                    let given = a
                        .iter()
                        .filter_map(|(name, value)| {
                            Some((name.clone(), written_path(value, args)?))
                        })
                        .collect();
                    sets(game, &p.effects, Some(&given), depth + 1, out);
                }
            }
            _ => {}
        }
    }
}

/// `e` as a path, e.g. `input.target.LIF`, with a procedure's parameters
/// given by its caller, or `None` if it is not one, or reads what differs
/// between calls, such as `let`.
fn written_path(e: &Expr, args: Option<&BTreeMap<String, String>>) -> Option<String> {
    let (root, rest) = e.path()?;
    if matches!(root, "let" | "call" | "roll" | "each" | "this") {
        return None;
    }
    let (start, rest) = match (root, args) {
        ("param", Some(args)) => {
            let (first, more) = rest.split_first()?;
            (args.get(*first)?.clone(), more.to_vec())
        }
        _ => (root.to_string(), rest),
    };
    Some(
        std::iter::once(start.as_str())
            .chain(rest)
            .collect::<Vec<_>>()
            .join("."),
    )
}

fn reads_after_walks(game: &GameDefinition) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for effects in game.effect_lists() {
        for (i, e) in effects.iter().enumerate() {
            let EffectKind::Walk(walk) = &e.kind else {
                continue;
            };
            let walker = walk.entity.path();
            let spends = walk.spends.as_ref().and_then(Expr::path);
            for later in &effects[i + 1..] {
                let mut reads = None;
                for x in later.exprs() {
                    x.walk(&mut |x| {
                        let found = match &x.kind {
                            ExprKind::GetAttr(inner, attr)
                                if (attr == "position" || attr == "map")
                                    && walker.is_some()
                                    && inner.path() == walker =>
                            {
                                Some(format!("`{attr}` of what walks"))
                            }
                            _ if spends.is_some() && x.path() == spends => {
                                Some("what the walk spends".to_string())
                            }
                            _ => None,
                        };
                        if reads.is_none() {
                            reads = found;
                        }
                    });
                }
                if let Some(what) = reads {
                    out.push(
                        Diagnostic::new(
                            later.span,
                            format!("this reads {what}, and comes after a `walk`, so it runs before the walk's steps, and reads them as they were before it set off"),
                        )
                        .with_help("do it in a rule on the walk's `then` event, which is sent when the walk stops"),
                    );
                }
            }
        }
    }
    out
}

/// The events named by the `then` of any `walk`.
fn walk_ends(game: &GameDefinition) -> BTreeSet<String> {
    game.all_effects()
        .filter_map(|e| match &e.kind {
            EffectKind::Walk(walk) => walk.then.clone(),
            _ => None,
        })
        .collect()
}

/// A function's name, the shapes of its arguments and the derived attribute
/// being checked.
type ExpandedCall = (String, Shape, Option<(String, String)>);

struct Checker<'g> {
    game: &'g GameDefinition,
    diags: Vec<Diagnostic>,
    /// Which derived attributes each derived attribute reads.
    derived_reads: Vec<Edge>,
    /// Entities whose blocks could not be read, so are not reported again.
    broken: &'g BTreeSet<String>,
    /// While checking what comes before an action's rolls: the `let` values
    /// which need a roll, and what each needs.
    after_rolls: BTreeMap<String, String>,
    /// Likewise, the results of calls which need a roll.
    results_after: BTreeMap<String, String>,
    /// While checking a rule or reaction on `engine.roll_settled`, which
    /// cannot change the roll.
    settled: bool,
    /// Functions and procedures which use themselves, which are reported,
    /// and not expanded where they are used.
    recursive: BTreeSet<String>,
    /// While checking a procedure: its parameters which are attributes.
    attr_params: BTreeSet<String>,
    /// The functions and procedures being checked where they are used,
    /// innermost last.
    expanding: Vec<String>,
    /// The shape and diagnostics a function gave, by name, the shapes of its
    /// arguments and the derived attribute being checked, so a body is
    /// checked once for each (see `user_call`).
    expanded: Vec<(ExpandedCall, Shape, Vec<Diagnostic>)>,
    /// What is allowed and likely a mistake, kept on the game (see
    /// `GameDefinition::warnings`).
    warnings: Vec<Diagnostic>,
    /// Paths shown not to be `null` where this is checked, e.g. `self.hand`
    /// after `self.hand != null &&` (see Null in docs/dsl/language-rules.md), innermost last.
    not_null: Vec<String>,
    /// The events a `walk` sends when it stops, which tell how it went.
    walk_ends: BTreeSet<String>,
}

/// What is known of a body's results: before its rolls (for labels), and
/// after.
struct Results {
    before: Shape,
    after: Shape,
}

/// The names of the slots and containers of a type, its parents' too.
pub(super) fn holder_names<'a>(game: &'a GameDefinition, ty: &str) -> Vec<&'a str> {
    game.type_chain(ty)
        .iter()
        .flat_map(|t| t.slots.iter().chain(t.containers.iter()))
        .map(|h| h.name.as_str())
        .collect()
}

impl Checker<'_> {
    fn error(&mut self, span: Option<Span>, message: impl Into<String>) {
        self.diags.push(Diagnostic::new(span, message));
    }

    fn check_all(&mut self) {
        let game = self.game;
        self.check_recursion();
        self.check_status_cycles();
        self.check_sustains();
        self.check_time();
        self.check_turns();
        self.check_functions();
        self.check_procedures();
        self.check_entity_types();
        self.check_definitions();
        self.check_entities();
        self.check_abilities();
        self.check_space();
        self.check_tokens();
        self.check_maps();
        self.check_events();
        self.check_clocks();
        self.check_encounters();
        self.check_endings();
        self.check_session_questions();
        self.check_starting_level();
        self.check_workshops();
        self.check_random_tables();
        self.check_table_rolls();
        self.check_table_rolled_by();
        self.check_recipe_rolls();
        self.check_table_encounters();
        for tag in &game.system.log_rolls {
            if game.roll_tag(tag).is_none() {
                self.error(
                    game.system.log_rolls_span,
                    format!("`log_rolls` names `{tag}`, which is no roll tag; declare it with `roll_tag \"{tag}\" {{}}`"),
                );
            }
        }
        for a in &game.actions {
            self.check_action(a);
        }
        for m in &game.action_modifiers {
            self.check_action_modifier(m);
        }
        for c in &game.commands {
            self.check_command(c);
        }
        for a in &game.asks {
            self.check_ask(a);
        }
        self.check_rules();
        for r in &game.reactions {
            self.check_reaction(r);
        }
        for r in &game.ready {
            self.check_ready(r);
        }
        self.check_roll_modifiers();
        self.check_stackings();
        self.check_statuses();
        self.check_watchers();
        self.check_views();
        self.check_sheets();
        self.check_choice_process();
    }

    fn check_functions(&mut self) {
        let game = self.game;
        for f in &game.functions {
            let mut scope = Scope::new();
            scope.insert("param".into(), Self::param_shapes(&f.params));
            for p in &f.params {
                if let Some(d) = &p.default {
                    self.expr(d, &Scope::new());
                }
                if matches!(p.ty, Some(ParamType::Attribute(_))) {
                    self.diags.push(
                        Diagnostic::new(p.span, format!("parameter `{}` is an attribute, but functions only take values", p.name))
                            .with_help("only procedures can take attributes, so their effects can change them; use `type = number` here"),
                    );
                }
            }
            self.expr(&f.value, &scope);
        }
    }

    fn check_procedures(&mut self) {
        let game = self.game;
        for p in &game.procedures {
            let mut scope = Scope::new();
            scope.insert("self".into(), Shape::Unknown);
            scope.insert("param".into(), Self::param_shapes(&p.params));
            if p.label.is_some() {
                self.offered_procedure(p);
            } else {
                for param in &p.params {
                    if let Some(options) = &param.options {
                        self.diags.push(
                            Diagnostic::new(options.span, format!("parameter `{}` has `options`, but procedure `{}` has no `label`, so no GM is asked for it", param.name, p.name))
                                .with_help("give the procedure a `label`, so an ending can give it as a reward, or take `options` out"),
                        );
                    }
                    if let Some(d) = &param.default {
                        self.expr(d, &Scope::new());
                    }
                }
            }
            // Already checked where it is used, if it is used before here
            let mark = self.diags.len();
            self.procedure_body(p, scope, true);
            self.keep_new_diagnostics(mark);
        }
    }

    /// A clock's label, its segments, a whole number above 0, and who sees
    /// it (see Clocks in MVP36.md).
    fn check_clocks(&mut self) {
        let game = self.game;
        for c in &game.clocks {
            self.expr(&c.label, &Scope::new());
            self.number(&c.segments, &Scope::new(), "`segments`");
            if let Some(n) = c.segments.number()
                && n.to_int().is_none_or(|n| n < 1)
            {
                self.error(
                    c.segments.span,
                    "`segments` must be a whole number above 0, e.g. 6",
                );
            }
            if let Some(v) = &c.visible {
                let mut seeing = Scope::new();
                seeing.insert("viewer".into(), Shape::Unknown);
                self.condition(v, &seeing, "`visible`");
            }
        }
    }

    /// Endings held to their form (see Endings in docs/dsl/scenarios.md): `likely` a
    /// condition, and effects as a rule's, with no `self`.
    fn check_endings(&mut self) {
        let game = self.game;
        for ending in &game.endings {
            let mut scope = Scope::new();
            if let Some(l) = &ending.likely {
                self.condition(l, &scope, "`likely`");
            }
            // Its words are templates, read with no `self`
            for e in [&ending.read_aloud, &ending.notes, &ending.rewards]
                .into_iter()
                .flatten()
            {
                self.expr(e, &scope);
            }
            self.calls(&ending.effects, &mut scope, false, None);
            self.effects(&ending.effects, &scope);
        }
    }

    /// A scenario's `starting_level` needs a game which gains levels, and
    /// a character maker to make a character with (see Characters fitting a
    /// scenario in docs/dsl/scenarios.md).
    fn check_starting_level(&mut self) {
        let game = self.game;
        let Some(level) = game.scenario.starting_level else {
            return;
        };
        let span = game.scenario.span;
        if game.choice_process.is_none() {
            self.error(
                span,
                format!(
                    "scenario `{}` says its characters start at level {level}, and {} has no character maker to make them with",
                    game.scenario.id, game.system.name
                ),
            );
        } else if level > 1 && game.advancement.is_none() {
            self.error(
                span,
                format!(
                    "scenario `{}` says its characters start at level {level}, and {} has no levels to gain: it has no `choice_process` with `advances`",
                    game.scenario.id, game.system.name
                ),
            );
        }
    }

    /// Session questions held to their form (see Session questions in
    /// DSL.md): each answer runs a command offered for the whole party, which
    /// asks the GM for no value, as the answer gives none.
    fn check_session_questions(&mut self) {
        let game = self.game;
        for q in &game.session_questions {
            for a in &q.answers {
                let Some(command) = game.command(&a.command) else {
                    continue;
                };
                if !command.party {
                    self.error(
                        a.span,
                        format!(
                            "answer `{}` of session question `{}` runs `{}`, which is not offered for the whole party, so it cannot run for the characters ticked; add `party = true` to the command",
                            a.name, q.name, command.name
                        ),
                    );
                }
                if let Some(p) = command.params.iter().find(|p| p.default.is_none()) {
                    self.error(
                        a.span,
                        format!(
                            "answer `{}` of session question `{}` runs `{}`, which needs `{}` from the GM, and an answer gives no values; give the parameter a `default`",
                            a.name, q.name, command.name, p.name
                        ),
                    );
                }
            }
        }
    }

    /// The workshop's groups held to the kinds the game has (see The
    /// workshop block in docs/dsl/workshop.md): each kind one the Editor lists, in one
    /// group, and each group's name its own.
    fn check_workshops(&mut self) {
        let game = self.game;
        let ids = crate::design::kind_ids(game);
        let mut groups: BTreeMap<&str, &str> = BTreeMap::new();
        let mut placed: BTreeMap<&str, &str> = BTreeMap::new();
        for w in &game.workshops {
            for g in &w.groups {
                if let Some(first) = groups.insert(&g.name, &w.name) {
                    self.error(
                        g.span,
                        format!(
                            "group `{}` of workshop `{}` is in workshop `{first}` already: each group has a name of its own",
                            g.name, w.name
                        ),
                    );
                }
                for k in &g.kinds {
                    if !ids.contains(&k.name) {
                        let help = crate::diag::unknown_help(
                            &k.name,
                            ids.iter().map(String::as_str),
                            "the kinds the Editor lists",
                        );
                        self.diags.push(
                            Diagnostic::new(
                                k.span,
                                format!(
                                    "kind `{}` of group `{}` is no kind the Editor lists: a kind is a table whose rows make definitions, or an entity type with definitions of its own",
                                    k.name, g.name
                                ),
                            )
                            .with_help(help),
                        );
                    } else {
                        if let Some(first) = placed.insert(&k.name, &g.name) {
                            self.error(
                                k.span,
                                format!(
                                    "kind `{}` is in group `{first}` already, and a kind is in one group",
                                    k.name
                                ),
                            );
                        }
                        let fields = crate::design::kind_fields(game, &k.name);
                        self.check_kinds_within(k, &k.name, &fields);
                    }
                }
            }
        }
    }

    /// Kinds within a kind, each narrowing it by fields the kind has, to
    /// values they can hold (see The workshop block in docs/dsl/workshop.md).
    fn check_kinds_within(
        &mut self,
        parent: &crate::model::WorkshopKindDef,
        kind: &str,
        fields: &BTreeMap<String, AttrType>,
    ) {
        for sub in &parent.kinds {
            for (field, value) in &sub.narrows {
                let Some(ty) = fields.get(field) else {
                    let help = unknown_help(
                        field,
                        fields.keys().map(String::as_str),
                        &format!("the fields of `{kind}`"),
                    );
                    self.diags.push(
                        Diagnostic::new(
                            sub.span,
                            format!(
                                "kind `{}` within `{}` narrows by `{field}`, which `{kind}` has no field of",
                                sub.name, parent.name
                            ),
                        )
                        .with_help(help),
                    );
                    continue;
                };
                let inner = match ty {
                    AttrType::Set(t) | AttrType::List(t) => t.as_ref(),
                    t => t,
                };
                let fits = match inner {
                    AttrType::Enum(values) => values.contains(value),
                    AttrType::Bool => value == "true" || value == "false",
                    // A number as written, decimals too, e.g. 0.125
                    AttrType::Number => {
                        let digits = value.strip_prefix('-').unwrap_or(value);
                        let parts: Vec<&str> = digits.split('.').collect();
                        parts.len() <= 2
                            && parts
                                .iter()
                                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                    }
                    _ => true,
                };
                if !fits {
                    let can = match inner {
                        AttrType::Enum(values) => format!("one of {}", values.join(", ")),
                        AttrType::Bool => "`true` or `false`".to_string(),
                        _ => "a number".to_string(),
                    };
                    self.error(
                        sub.span,
                        format!(
                            "kind `{}` within `{}` narrows by `{field}` = \"{value}\", which `{field}` cannot be: it is {can}",
                            sub.name, parent.name
                        ),
                    );
                }
            }
            self.check_kinds_within(sub, kind, fields);
        }
    }

    /// Prepared encounters held to their form (see The `encounter` block in
    /// MVP44.md): a game system with Encounters; a place; creatures of the
    /// type which takes part, from a definition or an entity of the
    /// scenario, an entity in at most one; and `at` points, only for a
    /// place which is a map.
    fn check_encounters(&mut self) {
        let game = self.game;
        for enc in &game.encounters {
            let what = format!("encounter `{}`", enc.name);
            let from = match &game.system.turns {
                Some(t) if t.mode == crate::model::TurnMode::Encounter => Some(t.from.clone()),
                _ => {
                    self.error(
                        enc.span,
                        format!(
                            "{what} needs a game system with Encounters: a `turns` block with `mode = \"encounter\"`"
                        ),
                    );
                    None
                }
            };
            for e in [&enc.read_aloud, &enc.notes, &enc.treasure, &enc.rewards]
                .into_iter()
                .flatten()
            {
                self.expr(e, &Scope::new());
            }
            // Its effects give its treasure, as an ending's give its rewards:
            // they read the world, with no `self`
            let mut scope = Scope::new();
            self.calls(&enc.effects, &mut scope, false, None);
            self.effects(&enc.effects, &scope);
            let place = self.expr(&enc.place, &Scope::new());
            if !matches!(place, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
                self.error(
                    enc.place.span,
                    format!(
                        "`place` must be an entity, a place, but this is {}",
                        place.describe()
                    ),
                );
            }
            // A place written as `entity.<key>`, which can be looked at now
            let fixed = match enc.place.path() {
                Some(("entity", rest)) if rest.len() == 1 => {
                    game.entities.iter().find(|e| e.key == rest[0])
                }
                _ => None,
            };
            let mut entities: Vec<&str> = Vec::new();
            for c in &enc.creatures {
                let creature = format!("creature `{}` of {what}", c.name);
                if let Some(d) = &c.definition {
                    match self.expr(d, &Scope::new()) {
                        Shape::Definition(Some(t)) => {
                            if let Some(from) = &from
                                && !game.is_a(&t, from)
                            {
                                self.error(
                                    d.span,
                                    format!("{creature} is made from a {t}, and only a {from} takes part in Encounters"),
                                );
                            }
                        }
                        Shape::Definition(None) | Shape::Unknown => {}
                        shape => self.error(
                            d.span,
                            format!("`definition` must be a definition, e.g. `definition.skeleton`, but this is {}", shape.describe()),
                        ),
                    }
                }
                if let Some(e) = &c.entity {
                    match self.expr(e, &Scope::new()) {
                        Shape::Entity(t) => {
                            if let Some(from) = &from
                                && !game.is_a(&t, from)
                            {
                                self.error(
                                    e.span,
                                    format!("{creature} is a {t}, and only a {from} takes part in Encounters"),
                                );
                            }
                        }
                        Shape::AnyOf(_) | Shape::Unknown => {}
                        shape => self.error(
                            e.span,
                            format!("`entity` must be an entity, e.g. `entity.old_warden`, but this is {}", shape.describe()),
                        ),
                    }
                    if let Some(("entity", rest)) = e.path()
                        && rest.len() == 1
                    {
                        if entities.contains(&rest[0]) {
                            self.error(
                                e.span,
                                format!("`entity.{}` is in another creature of {what}; an entity can only be in one", rest[0]),
                            );
                        }
                        entities.push(rest[0]);
                    }
                }
                if let Some(at) = &c.at {
                    if let Some(p) = fixed
                        && p.map.is_none()
                    {
                        self.error(
                            at.span,
                            format!("`{}` has no map, so {creature} takes no `at`", p.key),
                        );
                    }
                    let points: Vec<&crate::expr::Expr> = match &at.kind {
                        crate::expr::ExprKind::Array(items) => items.iter().collect(),
                        _ => vec![at],
                    };
                    for point in points {
                        if let (Some(p), Some(map)) =
                            (point.point(), fixed.and_then(|f| f.map.as_ref()))
                            && !map.grid.contains(p)
                        {
                            self.error(
                                point.span,
                                format!(
                                    "this point is not on `{}`'s map",
                                    fixed.map_or("", |f| f.key.as_str())
                                ),
                            );
                        }
                        let shape = self.expr(point, &Scope::new());
                        if !matches!(shape, Shape::Value(shapes::Kind::Point) | Shape::Unknown) {
                            self.error(
                                point.span,
                                format!("`at` must be a point, e.g. `point(4, 5)`, or a list of them, but this is {}", shape.describe()),
                            );
                        }
                    }
                }
                if let Some(f) = &c.facing {
                    self.number(f, &Scope::new(), "`facing`");
                }
                if let Some(n) = &c.count {
                    if c.entity.is_some() {
                        self.error(
                            n.span,
                            format!("{creature} is one of the scenario's entities, which is one, so it takes no `count`; a `count` is of those made from a definition"),
                        );
                    }
                    self.encounter_count(n, &creature);
                }
            }
        }
    }

    /// A creature's `count`: a whole number, 0 or more, or dice summed
    /// whole, which have a mean to weigh the fight by (see The `encounter`
    /// block in MVP44.md).
    fn encounter_count(&mut self, n: &crate::expr::Expr, creature: &str) {
        let game = self.game;
        match &n.kind {
            crate::expr::ExprKind::Number(d) => {
                if d.thousandths() < 0
                    || d.to_int().is_none()
                    || d.to_int().and_then(|n| usize::try_from(n).ok())
                        > Some(crate::model::MOST_OF_A_CREATURE)
                {
                    self.error(
                        n.span,
                        format!("`count` of {creature} is how many are made, a whole number from 0 to {}, or dice, e.g. `\"1d4\"`", crate::model::MOST_OF_A_CREATURE),
                    );
                }
            }
            crate::expr::ExprKind::String(text) => match crate::dice::Dice::parse(text) {
                Err(message) => self.error(
                    n.span,
                    format!(
                        "`count` of {creature} is a number, or dice rolled as it starts: {message}"
                    ),
                ),
                Ok(dice) => {
                    if let Err(message) = dice.check(|d| game.die_faces(d)) {
                        self.error(n.span, message);
                    } else if let Some((least, Some(most))) =
                        rolls::dice_bounds(&dice, |d| game.die_numbers(d))
                        && (least < 0
                            || usize::try_from(most).ok() > Some(crate::model::MOST_OF_A_CREATURE))
                    {
                        self.error(
                            n.span,
                            format!("`count` of {creature} rolls `{text}`, from {least} to {most}, and a creature makes from 0 to {}", crate::model::MOST_OF_A_CREATURE),
                        );
                    } else if dice.mean_thousandths(|d| game.die_numbers(d)).is_none() {
                        self.error(
                            n.span,
                            format!("`count` of {creature} rolls `{text}`, which keeps or explodes dice; a count adds its dice whole, e.g. `\"2d4\"`, or a die of the game's for 0 to 2, `die \"few\" {{ faces = [0, 1, 2] }}`"),
                        );
                    }
                }
            },
            _ => {
                let shape = self.expr(n, &Scope::new());
                if exprs::is_not_of_kind(&shape, shapes::Kind::Number)
                    && exprs::is_not_of_kind(&shape, shapes::Kind::Text)
                {
                    self.error(
                        n.span,
                        format!("`count` of {creature} is a number, or dice, e.g. `\"1d4\"`, but this is {}", shape.describe()),
                    );
                }
            }
        }
    }

    fn check_entity_types(&mut self) {
        let game = self.game;
        for t in &game.entity_types {
            for d in &t.derived {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                let node = (t.name.clone(), d.name.clone());
                self.expr_for(&d.value, &scope, Some(&node));
            }
            // An attribute's `max` and `min`, numbers read on the entity,
            // which cannot read what they hold (see MVP36.md)
            for a in &t.attributes {
                // A refill goes back to something: its `to`, `max` or default
                if let Some(refill) = &a.refill {
                    let scope = scope_with_self(Shape::Entity(t.name.clone()));
                    if let Some(to) = &refill.to {
                        let shape = self.expr(to, &scope);
                        self.check_set_value(to, &shape, &a.name, &a.ty);
                    } else if a.max.is_none() && a.default.is_none() {
                        self.diags.push(
                            Diagnostic::new(refill.span, format!("`{}` has no `max` or default for its `refill` to fill it to", a.name))
                                .with_help("give the refill `to`, e.g. `to = self.SPEED`, or the attribute a `max` or a default"),
                        );
                    }
                    if let Some(by) = &refill.by {
                        self.number(by, &scope, "`by` of a `refill`");
                    }
                    for r in &refill.recovery {
                        if let Some(def) = game.recovery(r)
                            && !game.is_a(&t.name, &def.applies_to)
                            && !game.is_a(&def.applies_to, &t.name)
                        {
                            self.diags.push(Diagnostic::new(
                                refill.span,
                                format!(
                                    "`{r}` is for a {}, and `{}` is an attribute of a {}",
                                    def.applies_to, a.name, t.name
                                ),
                            ));
                        }
                    }
                }
                for (limit, what) in [(&a.max, "`max`"), (&a.min, "`min`")] {
                    let Some(limit) = limit else {
                        continue;
                    };
                    let scope = scope_with_self(Shape::Entity(t.name.clone()));
                    self.number(limit, &scope, what);
                    let mut reads_itself = false;
                    limit.walk(&mut |x| {
                        if let Some(("self", rest)) = x.path()
                            && rest.first() == Some(&a.name.as_str())
                        {
                            reads_itself = true;
                        }
                    });
                    if reads_itself {
                        self.error(
                            limit.span,
                            format!(
                                "the {what} of `{}` reads `{}` itself, which it holds",
                                a.name, a.name
                            ),
                        );
                    }
                }
            }
            for c in &t.containers {
                if let Some(capacity) = &c.capacity {
                    let scope = scope_with_self(Shape::Entity(t.name.clone()));
                    self.number(capacity, &scope, "`capacity`");
                }
                if let Some(discard) = &c.discard {
                    self.check_discard(&t.name, c, discard);
                }
                self.check_sizes(&t.name, c);
            }
            for s in &t.slots {
                self.check_spans(&t.name, s);
            }
            let mut seeing = scope_with_self(Shape::Entity(t.name.clone()));
            seeing.insert("viewer".into(), Shape::Unknown);
            let attributes = t
                .attributes
                .iter()
                .flat_map(|a| [a.visible.as_ref(), a.logged_to.as_ref()]);
            let derived = t.derived.iter().map(|d| d.visible.as_ref());
            let visible = attributes
                .chain(derived)
                .chain([t.visible.as_ref(), t.attributes_visible.as_ref()]);
            for e in visible.flatten() {
                self.expr(e, &seeing);
            }
            for h in t.slots.iter().chain(&t.containers) {
                if let Some(e) = &h.contents_visible {
                    self.condition(e, &seeing, "`contents_visible`");
                }
                // A deck is played with, so it records nothing of how an entity was made
                if h.record && h.ordered {
                    self.diags.push(
                        Diagnostic::new(
                            h.span,
                            format!(
                                "`{}` is a record of what an entity was made by, and a deck is not one",
                                h.name
                            ),
                        )
                        .with_help("take `record = true` out, or `ordered = true`"),
                    );
                }
            }
        }
    }

    /// A deck's `discard` names another ordered container, which a card
    /// drawn goes onto, so the deck itself must be ordered (see Decks in
    /// DSL.md).
    /// A container's `size` and `overfill` (see Sizes in docs/dsl/containers.md).
    fn check_sizes(&mut self, ty: &str, container: &HolderDef) {
        if let Some(size) = &container.size {
            let mut scope = scope_with_self(Shape::Entity(ty.to_string()));
            scope.insert("each".into(), Shape::Entity(container.holds.clone()));
            self.number(size, &scope, "`size`");
            if container.capacity.is_none() {
                self.diags.push(
                    Diagnostic::new(
                        size.span,
                        format!(
                            "`{}` has a `size` but no `capacity`, so nothing counts it against a limit",
                            container.name
                        ),
                    )
                    .with_help(
                        "add `capacity`, or take `size` out; `used(self, \"name\")` still reads it",
                    ),
                );
            }
        }
        if container.overfill && container.capacity.is_none() {
            self.diags.push(
                Diagnostic::new(
                    container.span,
                    format!(
                        "`{}` may be overfilled, but has no `capacity` to be over",
                        container.name
                    ),
                )
                .with_help("add `capacity`, or take `overfill` out"),
            );
        }
    }

    /// A slot's `spans`: the other slots of its entity what is put in it
    /// also fills (see Filling several slots in docs/dsl/containers.md).
    fn check_spans(&mut self, ty: &str, slot: &HolderDef) {
        let Some(spans) = &slot.spans else {
            return;
        };
        let mut scope = scope_with_self(Shape::Entity(ty.to_string()));
        scope.insert("each".into(), Shape::Entity(slot.holds.clone()));
        let shape = self.expr(spans, &scope);
        if exprs::is_not_of_kind(&shape, shapes::Kind::List) {
            self.error(
                spans.span,
                format!(
                    "`spans` needs a list of slot names, but this is {}",
                    shape.describe()
                ),
            );
        }
        let mut named = Vec::new();
        slot_names_in(spans, &mut named);
        for (name, span) in named {
            let game = self.game;
            if name == slot.name {
                self.error(
                    span,
                    format!(
                        "`{}` spans itself; `spans` names the other slots it fills",
                        slot.name
                    ),
                );
            } else if game.slot_of(ty, &name).is_none() {
                let slots: Vec<String> = game
                    .type_chain(ty)
                    .iter()
                    .flat_map(|t| t.slots.iter().map(|s| format!("`{}`", s.name)))
                    .collect();
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("`spans` names `{name}`, but a {ty} has no slot of that name"),
                    )
                    .with_help(format!("the slots are {}", slots.join(", "))),
                );
            }
        }
    }

    fn check_discard(&mut self, ty: &str, deck: &HolderDef, discard: &Expr) {
        if !deck.ordered {
            self.diags.push(
                Diagnostic::new(
                    discard.span,
                    format!(
                        "only a deck has a `discard`, and `{}` is not ordered",
                        deck.name
                    ),
                )
                .with_help("add `ordered = true` to the container, or take `discard` out"),
            );
        }
        let scope = scope_with_self(Shape::Entity(ty.to_string()));
        self.holder_argument(discard, &scope, "discard", true);
        if let ExprKind::GetAttr(owner, name) = &discard.kind
            && matches!(&owner.kind, ExprKind::Var(v) if v == "self")
            && name == &deck.name
        {
            self.error(
                discard.span,
                format!(
                    "`{}`'s `discard` is itself; it must be another container, e.g. `self.discard`",
                    deck.name
                ),
            );
        }
    }

    fn check_definitions(&mut self) {
        let game = self.game;
        for d in &game.definitions {
            let scope = scope_with_self(Shape::Entity(d.entity_type.clone()));
            for e in d.display_name.iter().chain(d.description.iter()) {
                self.expr(e, &scope);
            }
            if let Some(e) = &d.help {
                self.expr(e, &scope);
            }
        }
    }

    fn check_entities(&mut self) {
        let game = self.game;
        for e in &game.entities {
            let scope = scope_with_self(Shape::Entity(e.entity_type.clone()));
            for x in e.display_name.iter().chain(e.description.iter()) {
                self.expr(x, &scope);
            }
            if let Some(location) = &e.location
                && !game.entities.iter().any(|o| &o.key == location)
                && !self.broken.contains(location)
            {
                self.error(e.span, format!("unknown location `{location}`"));
            }
            self.check_entity_holder(e);
            if e.location.is_some() && game.is_map(&e.entity_type) {
                self.error(
                    e.span,
                    format!(
                        "`{}` is a map, so it cannot be anywhere; a map on a map is not allowed",
                        e.key
                    ),
                );
            }
        }
    }

    /// The slot or container an entity starts in must be on its `location`,
    /// and take it. A location from an earlier chapter is checked in play.
    fn check_entity_holder(&mut self, e: &EntityDef) {
        let Some(holder) = &e.holder else {
            return;
        };
        let game = self.game;
        let Some(location) = &e.location else {
            self.error(e.span, "`holder` needs a `location` for it to be on");
            return;
        };
        let Some(parent) = game.entities.iter().find(|o| &o.key == location) else {
            return;
        };
        let ty = &parent.entity_type;
        let slot = game.slot_of(ty, holder);
        let Some(found) = slot.or_else(|| game.container_of(ty, holder)) else {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!("a {ty} has no slot or container called `{holder}`"),
                )
                .with_help(unknown_help(
                    holder,
                    holder_names(game, ty),
                    &format!("slots and containers of a {ty}"),
                )),
            );
            return;
        };
        if !game.is_a(&e.entity_type, &found.holds) {
            self.error(
                e.span,
                format!(
                    "`{holder}` holds {} entities, and `{}` is a {}",
                    found.holds, e.key, e.entity_type
                ),
            );
        }
        let same = |o: &&EntityDef| {
            o.location.as_ref() == Some(location) && o.holder.as_ref() == Some(holder)
        };
        if slot.is_some() && game.entities.iter().filter(same).count() > 1 {
            self.error(
                e.span,
                format!(
                    "`{holder}` is a slot, so `{location}` can start with only one thing in it"
                ),
            );
        }
        // Sizes and overfilling are worked out in play.
        let counted = game
            .container_of(ty, holder)
            .is_some_and(|c| c.size.is_none() && !c.overfill);
        let capacity = game
            .container_of(ty, holder)
            .filter(|_| counted)
            .and_then(fixed_capacity);
        let place = game.entities.iter().filter(same).position(|o| o == e);
        if capacity.is_some() && place == capacity {
            self.error(
                e.span,
                format!(
                    "`{holder}` holds at most {}, so `{location}` cannot start with `{}` in it",
                    place.unwrap_or_default(),
                    e.key
                ),
            );
        }
    }

    fn check_events(&mut self) {
        let game = self.game;
        for ev in &game.events {
            let mut scope = Scope::new();
            scope.insert("trigger".into(), self.trigger_shape(Some(&ev.name)));
            if ev.label.is_some() {
                self.offered_event(ev);
            }
            for p in &ev.params {
                if ev.label.is_none() {
                    if let Some(options) = &p.options {
                        self.diags.push(
                            Diagnostic::new(options.span, format!("parameter `{}` has `options`, but event `{}` has no `label`, so no GM is asked for it", p.name, ev.name))
                                .with_help("give the event a `label`, so a GM's trigger can send it, or take `options` out"),
                        );
                    }
                    if let Some(d) = &p.default {
                        self.expr(d, &Scope::new());
                    }
                }
            }
            if let Some(m) = &ev.message {
                self.expr(m, &scope);
            }
            // An event heard with others is not heard with itself, nor
            // through them, or it would be sent for ever
            let mut seen: Vec<&str> = Vec::new();
            let mut from: Vec<&str> = ev.on.iter().map(String::as_str).collect();
            while let Some(e) = from.pop() {
                if e == ev.name {
                    self.diags.push(
                        Diagnostic::new(ev.span, format!("event `{}` is sent with itself: its `on` reaches it again", ev.name))
                            .with_help("take it out of the `on` of the events which are sent with it, or those out of its own"),
                    );
                    break;
                }
                if seen.contains(&e) {
                    continue;
                }
                seen.push(e);
                if let Some(other) = game.event(e) {
                    from.extend(other.on.iter().map(String::as_str));
                }
            }
        }
    }

    /// An event with a `label`, which a GM's trigger sends with values the
    /// GM gives, as a command's: each parameter has a type a form can ask
    /// for (see Events in docs/dsl/events.md).
    fn offered_event(&mut self, ev: &crate::model::EventDef) {
        self.gm_params(&ev.params, "event", &ev.name, None);
        for p in &ev.params {
            let Some(ParamType::Value(ty)) = &p.ty else {
                continue;
            };
            if !matches!(
                ty,
                AttrType::Number | AttrType::String | AttrType::Enum(_) | AttrType::Bool
            ) {
                self.diags.push(
                    Diagnostic::new(p.span, format!("parameter `{}` of event `{}` is {}, which a GM's trigger cannot give", p.name, ev.name, ty.describe()))
                        .with_help("a trigger gives an event a number, text, or true or false; take the event's `label` out if no GM sends it"),
                );
            }
        }
    }

    /// A procedure with a `label`, which an ending gives as a reward with
    /// values the GM gives: each parameter has a type a form can ask for,
    /// and at most one is an entity, the one it is given to (see
    /// Procedures offered as rewards in docs/dsl/procedures.md).
    fn offered_procedure(&mut self, p: &crate::model::ProcedureDef) {
        self.gm_params(&p.params, "procedure", &p.name, None);
        let mut given_to: Option<&str> = None;
        for param in &p.params {
            let Some(ParamType::Value(ty)) = &param.ty else {
                continue;
            };
            match ty {
                AttrType::Number
                | AttrType::String
                | AttrType::Enum(_)
                | AttrType::Bool
                | AttrType::Definition(Some(_)) => {}
                AttrType::Entity(_) => {
                    if let Some(first) = given_to {
                        self.diags.push(
                            Diagnostic::new(param.span, format!("parameter `{}` of procedure `{}` is an entity, as `{first}` is, but an ending gives a reward to one", param.name, p.name))
                                .with_help("keep one entity parameter, the one it is given to; take the procedure's `label` out if it needs more"),
                        );
                    } else {
                        given_to = Some(&param.name);
                    }
                }
                other => self.diags.push(
                    Diagnostic::new(param.span, format!("parameter `{}` of procedure `{}` is {}, which an ending cannot give", param.name, p.name, other.describe()))
                        .with_help("an ending gives a number, text, true or false, a definition of a type, or one entity; take the procedure's `label` out if no GM gives it"),
                ),
            }
        }
    }

    fn check_rules(&mut self) {
        let game = self.game;
        for r in &game.rules {
            let mut scope =
                scope_with_self(r.applies_to.clone().map_or(Shape::Unknown, Shape::Entity));
            if let RuleTrigger::Becomes(e) = &r.trigger {
                self.condition(e, &scope, "`becomes`");
            }
            let event = match &r.trigger {
                RuleTrigger::On(e) => Some(e.as_str()),
                RuleTrigger::Becomes(_) => None,
            };
            if (event == Some(TURN_STARTED) || event == Some(TURN_ENDED))
                && game.system.turns.is_none()
            {
                self.diags.push(
                    Diagnostic::new(r.span, "this game system has no turns, so this never runs")
                        .with_help("add a `turns` block to the system"),
                );
            }
            scope.insert("trigger".into(), self.trigger_shape(event));
            if let Some(status) = &r.status {
                scope.insert(
                    "instance".into(),
                    Shape::Instance(Some(status.status.clone())),
                );
                scope.insert("source".into(), Shape::Unknown);
                self.status_rule_effects(r);
            }
            // Its `let` values, each able to read those before it, and read
            // by all that follows.
            let mut lets = BTreeMap::new();
            for (name, e) in &r.lets {
                scope.insert("let".into(), Shape::Fields(lets.clone()));
                let shape = self.expr(e, &scope);
                lets.insert(name.clone(), shape);
            }
            if !r.lets.is_empty() {
                scope.insert("let".into(), Shape::Fields(lets));
            }
            if let Some(w) = &r.when {
                self.condition(w, &scope, "`when`");
            }
            self.always_true(r);
            // A rule runs only when its `when` holds.
            let mut scope = narrowed(&scope, r.when.as_ref()).into_owned();
            let mark = self.not_null.len();
            if let Some(w) = &r.when {
                exprs::null_facts(self.game, w, true, &mut self.not_null);
            }
            self.settled = event == Some(crate::model::ROLL_SETTLED);
            self.calls(&r.effects, &mut scope, false, None);
            if let Some(m) = &r.message {
                self.expr(m, &scope);
            }
            self.effects(&r.effects, &scope);
            self.settled = false;
            self.not_null.truncate(mark);
        }
    }

    /// A `stacking`'s `cap` is a number, read on the entity whose number it
    /// is, which any entity could be.
    fn check_stackings(&mut self) {
        let game = self.game;
        for s in &game.stackings {
            if let Some(cap) = &s.cap {
                self.number(cap, &scope_with_self(Shape::Unknown), "`cap`");
            }
        }
        for (what, m, _) in all_roll_modifiers(game) {
            let Some(s) = m.stacking.as_ref().and_then(|s| game.stacking(s)) else {
                continue;
            };
            if s.combine == crate::model::Combine::Highest
                && matches!(&m.effect, ModifierEffect::Add(e) if !matches!(e.kind, ExprKind::Number(_)))
            {
                self.error(
                    m.span,
                    format!("{what} adds dice, which cannot be compared before they are rolled, so it cannot be under the \"highest\" stacking `{}`", s.name),
                );
            }
        }
    }

    fn check_roll_modifiers(&mut self) {
        let game = self.game;
        for (_, m, status) in all_roll_modifiers(game) {
            let mut scope = scope_with_self(Shape::Entity(m.applies_to.clone()));
            scope.insert("roller".into(), Shape::Unknown);
            scope.insert("target".into(), Shape::Unknown);
            scope.insert(ORIGIN.into(), origin_shape());
            // A status's own sees its instance, and `self` is its target
            // (see A status's own roll modifiers and charges in docs/dsl/statuses.md)
            if let Some(status) = status {
                scope.insert("instance".into(), Shape::Instance(Some(status.to_string())));
            }
            if let Some(w) = &m.when {
                self.condition(w, &scope, "`when`");
            }
            if let ModifierEffect::Add(e) = &m.effect {
                let shape = self.expr(e, &scope);
                self.check_dice_or_number(e, &shape, "-1d10", "`add`");
            }
            if let Some((by, _)) = &m.scale {
                self.number(by, &scope, "`scale`");
            }
            if let Some(floor) = &m.at_least {
                self.number(floor, &scope, "`at_least`");
            }
        }
    }

    fn check_watchers(&mut self) {
        let game = self.game;
        for w in &game.watchers {
            let scope = scope_with_self(w.applies_to.clone().map_or(Shape::Unknown, Shape::Entity));
            self.condition(&w.becomes, &scope, "`becomes`");
            for e in &w.effects {
                if let EffectKind::Call { procedure, .. } = &e.kind {
                    self.diags.push(
                        Diagnostic::new(
                            e.span,
                            format!("a watcher cannot use procedure `{procedure}`"),
                        )
                        .with_help("watchers can only `emit`; use a rule for anything else"),
                    );
                }
            }
            self.effects(&w.effects, &scope);
        }
    }

    fn check_views(&mut self) {
        let game = self.game;
        // `player` in a view is whichever seat is looking, so what it can
        // be is known only if every seat is of the same type.
        let mut seat_types = game.scenario.seats().iter().filter_map(|key| {
            let seat = game.entities.iter().find(|e| e.key == *key);
            seat.map(|e| e.entity_type.clone())
        });
        let first_type = seat_types.next();
        let player_type = first_type.filter(|t| seat_types.all(|other| other == *t));
        let mut view_scope = Scope::new();
        view_scope.insert(
            "viewer".into(),
            player_type.map_or(Shape::Unknown, Shape::Entity),
        );
        // What each view shows, so a panel's text is checked against it.
        let mut subjects: BTreeMap<&str, Shape> = BTreeMap::new();
        for v in &game.views {
            let subject = match (&v.subject, &v.subject_type) {
                (Some(s), None) => self.expr(s, &view_scope),
                (None, Some(t)) => Shape::Entity(t.clone()),
                _ => {
                    self.error(
                        v.span,
                        format!("view `{}` needs either `subject` or `subject_type`", v.name),
                    );
                    Shape::Unknown
                }
            };
            subjects.insert(&v.name, subject);
        }
        let mut panel_scope = view_scope.clone();
        panel_scope.insert("subject".into(), Shape::Unknown);
        let mut seeing_scope = panel_scope.clone();
        seeing_scope.insert("viewer".into(), Shape::Unknown);
        let shown_to = game.panels.iter().map(|c| c.visible.as_ref());
        let shown_to = shown_to.chain(game.views.iter().map(|v| v.visible.as_ref()));
        for e in shown_to.flatten() {
            self.expr(e, &seeing_scope);
        }
        for c in &game.panels {
            let shown_in = game
                .views
                .iter()
                .filter(|v| v.panels.contains(&c.name))
                .map(|v| {
                    subjects
                        .get(v.name.as_str())
                        .cloned()
                        .unwrap_or(Shape::Unknown)
                });
            let before = self.diags.len();
            for subject in panel_subjects(game, shown_in) {
                let mut scope = panel_scope.clone();
                scope.insert("subject".into(), subject);
                let read = c.title.iter().chain(&c.text).chain(&c.actor).chain(&c.map);
                for e in read {
                    self.expr(e, &scope);
                }
                for l in &c.lists {
                    self.source(&l.source, &scope);
                }
            }
            // A mistake which is not about the subject is found for each.
            let mut found = self.diags.split_off(before);
            while !found.is_empty() {
                let d = found.remove(0);
                found.retain(|other| other != &d);
                self.diags.push(d);
            }
            let needs_actor = c.kind == PanelKind::Actions;
            if needs_actor != c.actor.is_some() {
                let msg = if needs_actor {
                    "an actions panel needs `actor`"
                } else {
                    "`actor` is only used by actions panels"
                };
                self.error(c.span, msg);
            }
            let needs_map = c.kind == PanelKind::Map;
            if needs_map != c.map.is_some() {
                let msg = if needs_map {
                    "a map panel needs `map`, e.g. `map = subject.map`"
                } else {
                    "`map` is only used by map panels"
                };
                self.error(c.span, msg);
            }
        }
    }
}

/// What a panel's `subject` may be, from the views it is shown in, so it is
/// checked once against each: the most general of their subjects' types, if
/// every one is of it, or else each type. One not known until play, or no
/// view at all, leaves it unknown.
fn panel_subjects(game: &GameDefinition, shown_in: impl Iterator<Item = Shape>) -> Vec<Shape> {
    let mut types: Vec<String> = Vec::new();
    for shape in shown_in {
        match shape {
            Shape::Entity(t) if !types.contains(&t) => types.push(t),
            Shape::Entity(_) => {}
            _ => return vec![Shape::Unknown],
        }
    }
    if types.is_empty() {
        return vec![Shape::Unknown];
    }
    if let Some(general) = types
        .iter()
        .find(|general| types.iter().all(|t| game.is_a(t, general)))
    {
        return vec![Shape::Entity(general.clone())];
    }
    types.into_iter().map(Shape::Entity).collect()
}

/// Every roll modifier, top-level and a status's own, each with how an error
/// names it.
fn all_roll_modifiers(
    game: &GameDefinition,
) -> impl Iterator<Item = (String, &RollModifierDef, Option<&str>)> {
    let top = game
        .roll_modifiers
        .iter()
        .map(|m| (format!("roll modifier `{}`", m.name), m, None));
    let own = game.statuses.iter().flat_map(|o| {
        o.roll_modifiers.iter().map(move |m| {
            (
                format!("a roll modifier of status `{}`", o.name),
                m,
                Some(o.name.as_str()),
            )
        })
    });
    top.chain(own)
}

/// The endings some `end_scenario` names, in a rule, a trigger or anywhere
/// else (see Endings in docs/dsl/scenarios.md).
pub fn endings_named(game: &GameDefinition) -> Vec<&str> {
    game.all_effects()
        .filter_map(|e| match &e.kind {
            crate::model::EffectKind::EndScenario {
                ending: Some(ending),
                ..
            } => match ending.path() {
                Some(("ending", rest)) if rest.len() == 1 => Some(rest[0]),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Endings nothing can reach: no `end_scenario` names one, and with `gm =
/// "auto"` no GM will choose it (see Endings in docs/dsl/scenarios.md).
fn unreached_endings(game: &GameDefinition) -> Vec<Diagnostic> {
    if game.scenario.gm != crate::model::GmMode::Auto {
        return Vec::new();
    }
    let named = endings_named(game);
    game.endings
        .iter()
        .filter(|e| !named.contains(&e.name.as_str()))
        .map(|e| {
            Diagnostic::new(
                e.span,
                format!("ending `{}` is never reached: no rule ends the scenario with it, and the GM is automatic, so no one will choose it", e.name),
            )
            .with_help("make a rule end the scenario with it (`end_scenario` with `ending = ending.escaped`), or let a GM run the scenario (`gm = \"manual\"`), who chooses it from the ending's list")
        })
        .collect()
}

/// An entity's `barrier` along a wall of its map: the wall blocks it even
/// when it is open (see Maps in docs/dsl/maps.md).
fn barriers_on_walls(game: &GameDefinition) -> Vec<Diagnostic> {
    use crate::decimal::Decimal;
    use crate::geometry::{Grid, Lattice, Segment};
    fn delta(from: i64, to: i64) -> i128 {
        i128::from(to) - i128::from(from)
    }
    // How far along `a` a point is, scaled
    fn along(a: Segment, p: Lattice) -> i128 {
        delta(a.from.x, a.to.x) * delta(a.from.x, p.x)
            + delta(a.from.y, a.to.y) * delta(a.from.y, p.y)
    }
    // Zero for a point on the line of `a`
    fn off(a: Segment, p: Lattice) -> i128 {
        delta(a.from.x, a.to.x) * delta(a.from.y, p.y)
            - delta(a.from.y, a.to.y) * delta(a.from.x, p.x)
    }
    // The part of `a` which `b` lies along, if it has any length
    fn shared(a: Segment, b: Segment) -> Option<(Lattice, Lattice)> {
        if a.from == a.to || off(a, b.from) != 0 || off(a, b.to) != 0 {
            return None;
        }
        let end = along(a, a.to);
        let mut ends = [b.from, b.to];
        ends.sort_by_key(|p| along(a, *p));
        let lo = if along(a, ends[0]) < 0 {
            a.from
        } else {
            ends[0]
        };
        let hi = if along(a, ends[1]) > end {
            a.to
        } else {
            ends[1]
        };
        (along(a, lo) < along(a, hi)).then_some((lo, hi))
    }
    let mut out = Vec::new();
    for e in &game.entities {
        let (Some(line), Some(location)) = (&e.line, &e.location) else {
            continue;
        };
        if game.barrier_of(&e.entity_type).is_none() {
            continue;
        }
        let Some(place) = game.entities.iter().find(|o| &o.key == location) else {
            continue;
        };
        let Some(map) = &place.map else {
            continue;
        };
        let walls: Vec<Segment> = map
            .walls
            .iter()
            .flat_map(|w| map.grid.segments(&w.line))
            .collect();
        let found = map
            .grid
            .segments(line)
            .into_iter()
            .find_map(|a| walls.iter().find_map(|b| shared(a, *b)));
        let Some((from, to)) = found else {
            continue;
        };
        let at = match map.grid {
            Grid::Square { .. } => {
                let p = |l: Lattice| {
                    format!(
                        "({}, {})",
                        Decimal::from_thousandths(l.x),
                        Decimal::from_thousandths(l.y)
                    )
                };
                format!(" from {} to {}", p(from), p(to))
            }
            _ => String::new(),
        };
        out.push(
            Diagnostic::new(
                e.span,
                format!(
                    "`entity.{}`'s barrier lies on a wall of `map.{}`{at}: the wall blocks it even when it is open",
                    e.key, place.key
                ),
            )
            .with_help("leave a gap in the wall where it stands"),
        );
    }
    out
}
