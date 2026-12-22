//! Types, starting values and scenarios: what can be checked without following
//! expressions.

use std::collections::{BTreeMap, BTreeSet};

use super::{BUILTIN_ATTRIBUTES, PLACING_ARGUMENTS};
use crate::diag::{Diagnostic, Span, closest, unknown_help};
use crate::expr::{Expr, ExprKind, UnaryOp};
use crate::model::{AttrType, GameDefinition};

pub(super) fn check_types(game: &GameDefinition, diags: &mut Vec<Diagnostic>) {
    for t in &game.entity_types {
        // Inheritance must not loop.
        let mut seen = BTreeSet::new();
        let mut current = Some(t);
        while let Some(c) = current {
            if !seen.insert(c.name.as_str()) {
                diags.push(Diagnostic::new(
                    t.span,
                    format!(
                        "entity type `{}` extends itself, through `{}`",
                        t.name, c.name
                    ),
                ));
                // `type_chain` stops at a loop, so the checks after this
                // one are safe to make.
                break;
            }
            current = c.extends.as_deref().and_then(|p| game.entity_type(p));
        }
    }
    for t in &game.entity_types {
        let mut names: BTreeMap<&str, &str> = BUILTIN_ATTRIBUTES
            .iter()
            .chain(PLACING_ARGUMENTS)
            .map(|n| (*n, "built in"))
            .collect();
        for ancestor in game.type_chain(&t.name).iter().rev() {
            let declared = ancestor
                .attributes
                .iter()
                .map(|a| (a.name.as_str(), a.span))
                .chain(ancestor.derived.iter().map(|d| (d.name.as_str(), d.span)))
                .chain(ancestor.slots.iter().map(|s| (s.name.as_str(), s.span)))
                .chain(
                    ancestor
                        .containers
                        .iter()
                        .map(|c| (c.name.as_str(), c.span)),
                );
            for (name, span) in declared {
                if let Some(previous) = names.insert(name, &ancestor.name) {
                    // Report each clash once, on the type which declares it.
                    if ancestor.name == t.name {
                        let whose = if previous == "built in" {
                            "is a built-in attribute".to_string()
                        } else {
                            format!("is already declared on `{previous}`")
                        };
                        diags.push(Diagnostic::new(span, format!("`{name}` {whose}")));
                    }
                }
            }
        }
        for a in &t.attributes {
            if let Some(default) = &a.default
                && let Some(problem) = literal_problem(game, default, &a.ty)
            {
                diags.push(Diagnostic::new(
                    default.span,
                    format!("default of `{}`: {problem}", a.name),
                ));
            }
        }
        check_type_defaults(game, t, diags);
    }
}

/// A type's `defaults` (see Defaults of a type's own in docs/dsl/entity-types.md): each an
/// attribute it inherits, once, with a value written as an attribute's
/// `default` is, of the attribute's type.
fn check_type_defaults(
    game: &GameDefinition,
    t: &crate::model::EntityTypeDef,
    diags: &mut Vec<Diagnostic>,
) {
    let mut said = BTreeSet::new();
    for (name, value) in &t.defaults {
        let what = format!("`defaults` of `{}`", t.name);
        if !said.insert(name.as_str()) {
            diags.push(Diagnostic::new(
                value.span,
                format!("{what} gives `{name}` twice"),
            ));
            continue;
        }
        if t.attributes.iter().any(|a| &a.name == name) {
            diags.push(
                Diagnostic::new(
                    value.span,
                    format!("{what} gives `{name}`, which `{}` declares itself", t.name),
                )
                .with_help(format!(
                    "`defaults` is for an attribute a type inherits; give `{name}` its `default` in its `attribute` block"
                )),
            );
            continue;
        }
        let Some(a) = game.attribute(&t.name, name) else {
            let inherited = game
                .type_chain(&t.name)
                .into_iter()
                .skip(1)
                .flat_map(|p| p.attributes.iter().map(|a| a.name.as_str()))
                .collect::<Vec<_>>();
            diags.push(
                Diagnostic::new(
                    value.span,
                    format!("{what} gives `{name}`, which it does not inherit"),
                )
                .with_help(unknown_help(
                    name,
                    inherited,
                    &format!("the attributes `{}` inherits", t.name),
                )),
            );
            continue;
        };
        if let Some(problem) = literal_problem(game, value, &a.ty) {
            diags.push(Diagnostic::new(
                value.span,
                format!("{what}, `{name}`: {problem}"),
            ));
        }
    }
}

/// Entities created from a definition take the definition's type.
pub(super) fn fill_entity_types(game: &mut GameDefinition, diags: &mut Vec<Diagnostic>) {
    let definition_types: BTreeMap<String, String> = game
        .definitions
        .iter()
        .map(|d| (d.name.clone(), d.entity_type.clone()))
        .collect();
    for e in &mut game.entities {
        if let Some(d) = &e.definition {
            match definition_types.get(d) {
                Some(t) => e.entity_type = t.clone(),
                None => diags.push(Diagnostic::new(e.span, format!("unknown definition `{d}`"))),
            }
        }
    }
    fill_made_types(game, diags);
}

/// An entity made by choices is of the type the game's choice process creates,
/// and its steps are the process's (see Characters made by choices in docs/dsl/scenarios.md).
/// What each was given is checked by the engine, which works them out.
fn fill_made_types(game: &mut GameDefinition, diags: &mut Vec<Diagnostic>) {
    let process = game.choice_process.clone();
    let advancement = game.advancement.clone();
    for e in &mut game.entities {
        let Some(choices) = &e.choices else {
            continue;
        };
        let what = format!("entity `{}`", e.key);
        let Some(process) = &process else {
            diags.push(Diagnostic::new(
                choices.span,
                format!("{what} has `choices`, but {} has no character creation, a `choice_process`, to make it by", game.system.name),
            ).with_help("write its values, and what it holds, as for any entity"));
            continue;
        };
        if e.definition.is_some() {
            diags.push(Diagnostic::new(
                e.span,
                format!(
                    "{what} is made by its `choices`, so it cannot also be made from a `definition`"
                ),
            ));
        } else if e.entity_type.is_empty() {
            e.entity_type = process.creates.clone();
        } else if e.entity_type != process.creates {
            diags.push(
                Diagnostic::new(
                    e.span,
                    format!(
                        "{what} is of type `{}`, but its `choices` make a `{}`",
                        e.entity_type, process.creates
                    ),
                )
                .with_help("leave `type` out: the choices say it"),
            );
        }
        let steps: Vec<&str> = process.steps.iter().map(|s| s.id.as_str()).collect();
        for s in &choices.steps {
            unknown_step(&what, "making it", &s.step, s.span, &steps, diags);
        }
        if choices.levels.is_empty() {
            continue;
        }
        let Some(advancement) = &advancement else {
            diags.push(Diagnostic::new(
                choices.span,
                format!(
                    "{what} gains levels in its `choices`, but {} has no advancement",
                    game.system.name
                ),
            ));
            continue;
        };
        let steps: Vec<&str> = advancement.steps.iter().map(|s| s.id.as_str()).collect();
        for level in &choices.levels {
            for s in level {
                unknown_step(&what, "a level", &s.step, s.span, &steps, diags);
            }
        }
    }
}

fn unknown_step(
    what: &str,
    of: &str,
    step: &str,
    span: Option<crate::diag::Span>,
    steps: &[&str],
    diags: &mut Vec<Diagnostic>,
) {
    if steps.contains(&step) {
        return;
    }
    let mut d = Diagnostic::new(
        span,
        format!("{what} chooses for a step `{step}`, which {of} has not"),
    );
    if let Some(near) = crate::diag::closest(step, steps.iter().copied()) {
        d = d.with_help(format!("did you mean `{near}`?"));
    }
    diags.push(d);
}

pub(super) fn check_values(game: &mut GameDefinition, diags: &mut Vec<Diagnostic>) {
    let entity_types: BTreeMap<String, String> = game
        .entities
        .iter()
        .map(|e| (e.key.clone(), e.entity_type.clone()))
        .collect();

    // A copy, so a value can name another definition while this one is
    // checked (see Definitions as values in docs/dsl/entity-types.md).
    let mut definitions = game.definitions.clone();
    for d in &mut definitions {
        let what = format!("definition `{}`", d.name);
        check_abstract(game, &d.entity_type, d.span, &what, diags);
        for (name, value) in &mut d.values {
            check_value(
                game,
                &entity_types,
                &d.entity_type,
                name,
                value,
                d.span,
                diags,
            );
        }
    }
    game.definitions = definitions;
    game.forget_names();

    let mut entities = std::mem::take(&mut game.entities);
    // The maps stay, so a value can name a region of one (see Regions as
    // references in MVP36.md)
    game.entities = entities
        .iter()
        .filter(|e| e.map.is_some())
        .cloned()
        .collect();
    for e in &mut entities {
        let what = format!("entity `{}`", e.key);
        check_abstract(game, &e.entity_type, e.span, &what, diags);
        for (name, value) in &mut e.values {
            check_value(
                game,
                &entity_types,
                &e.entity_type,
                name,
                value,
                e.span,
                diags,
            );
        }
        // Every attribute without a default must be set, by the entity or its
        // definition.
        let from_definition: BTreeSet<&str> = e
            .definition
            .as_deref()
            .and_then(|d| game.definition(d))
            .map(|d| d.values.iter().map(|(n, _)| n.as_str()).collect())
            .unwrap_or_default();
        for a in game.attributes_of(&e.entity_type) {
            let set = e.values.iter().any(|(n, _)| n == &a.name)
                || from_definition.contains(a.name.as_str());
            if game.default_of(&e.entity_type, &a.name).is_none() && !set {
                diags.push(
                    Diagnostic::new(e.span, format!("{what} needs a value for `{}`", a.name))
                        .with_help(format!(
                            "`{}` has no default, e.g. `{} = ...`",
                            a.name, a.name
                        )),
                );
            }
        }
        if let Some(location) = &e.location
            && location == &e.key
        {
            diags.push(Diagnostic::new(
                e.span,
                format!("{what} cannot be located in itself"),
            ));
        }
    }
    game.entities = entities;
}

pub(super) fn check_abstract(
    game: &GameDefinition,
    type_name: &str,
    span: Option<Span>,
    what: &str,
    diags: &mut Vec<Diagnostic>,
) {
    if game.entity_type(type_name).is_some_and(|t| t.is_abstract) {
        diags.push(Diagnostic::new(
            span,
            format!("{what} cannot be of type `{type_name}`, which is abstract"),
        ));
    }
}

/// Checks one attribute value of a definition or entity, and turns bare
/// entity names in entity-valued attributes into full references.
pub(super) fn check_value(
    game: &GameDefinition,
    entities: &BTreeMap<String, String>,
    type_name: &str,
    name: &str,
    value: &mut Expr,
    block_span: Option<Span>,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(attr) = game.attribute(type_name, name) else {
        let span = value.span.or(block_span);
        if game.derived(type_name, name).is_some() {
            diags.push(Diagnostic::new(
                span,
                format!("`{name}` is a derived attribute of `{type_name}`, so it cannot be set"),
            ));
        } else {
            let candidates: Vec<&str> = game
                .attributes_of(type_name)
                .iter()
                .map(|a| a.name.as_str())
                .collect();
            let mut d = Diagnostic::new(
                span,
                format!("unknown attribute `{name}` on entity type `{type_name}`"),
            );
            d = d.with_help(unknown_help(
                name,
                candidates,
                &format!("attributes of a {type_name}"),
            ));
            diags.push(d);
        }
        return;
    };
    qualify_entities(value, &attr.ty, entities);
    qualify_definitions(game, value, &attr.ty);
    if let Some(problem) = literal_problem_with(game, value, &attr.ty, Some(entities)) {
        diags.push(Diagnostic::new(value.span, format!("`{name}`: {problem}")));
    }
}

/// `ITEM = sprint` means `definition.sprint`, for an attribute of type
/// `definition` (see Definitions as values in docs/dsl/entity-types.md).
pub(super) fn qualify_definitions(game: &GameDefinition, value: &mut Expr, ty: &AttrType) {
    match (&mut value.kind, ty) {
        (ExprKind::Var(name), AttrType::Definition(_)) if game.definition(name).is_some() => {
            *value = Expr::qualified("definition", &name.clone(), value.span);
        }
        (ExprKind::Array(items), AttrType::List(inner) | AttrType::Set(inner)) => {
            for item in items {
                qualify_definitions(game, item, inner);
            }
        }
        _ => {}
    }
}

/// `EXITS = [outside]` means `[entity.outside]`.
pub(super) fn qualify_entities(
    value: &mut Expr,
    ty: &AttrType,
    entities: &BTreeMap<String, String>,
) {
    match (&mut value.kind, ty) {
        (ExprKind::Var(name), AttrType::Entity(_)) if entities.contains_key(name.as_str()) => {
            *value = Expr::qualified("entity", &name.clone(), value.span);
        }
        (ExprKind::Array(items), AttrType::List(inner) | AttrType::Set(inner)) => {
            for item in items {
                qualify_entities(item, inner, entities);
            }
        }
        _ => {}
    }
}

pub(super) fn literal_problem(
    game: &GameDefinition,
    value: &Expr,
    ty: &AttrType,
) -> Option<String> {
    literal_problem_with(game, value, ty, None)
}

/// Why `value` is not a valid fixed value of type `ty`, if it is not.
pub(super) fn literal_problem_with(
    game: &GameDefinition,
    value: &Expr,
    ty: &AttrType,
    entities: Option<&BTreeMap<String, String>>,
) -> Option<String> {
    let expected = || format!("expected {}", ty.describe());
    match (ty, &value.kind) {
        (AttrType::Number, ExprKind::Number(_)) => None,
        (AttrType::Number, ExprKind::Unary(UnaryOp::Neg, inner))
            if matches!(inner.kind, ExprKind::Number(_)) =>
        {
            None
        }
        (AttrType::String, ExprKind::String(_) | ExprKind::Template(_)) => None,
        (AttrType::Bool, ExprKind::Bool(_)) => None,
        // No point, e.g. somewhere not yet chosen.
        (AttrType::Point, ExprKind::Null) => None,
        (AttrType::Point, _) if value.point().is_some() => None,
        (AttrType::Enum(values), ExprKind::String(s)) => {
            if values.contains(s) {
                None
            } else {
                Some(crate::model::not_among_values(s, values))
            }
        }
        (AttrType::Set(inner) | AttrType::List(inner), ExprKind::Array(items)) => items
            .iter()
            .find_map(|i| literal_problem_with(game, i, inner, entities)),
        // An encounter, by `encounter.<name>`, or none
        (AttrType::Encounter, ExprKind::Null) => None,
        (AttrType::Encounter, _) => match value.path() {
            Some(("encounter", rest)) if rest.len() == 1 => {
                let name = rest[0];
                if game.encounter(name).is_some() {
                    None
                } else {
                    let names: Vec<&str> =
                        game.encounters.iter().map(|e| e.name.as_str()).collect();
                    let mut msg = format!("unknown encounter `{name}`");
                    if let Some(c) = closest(name, names) {
                        msg.push_str(&format!(" (did you mean `{c}`?)"));
                    }
                    Some(msg)
                }
            }
            _ => Some(format!("{}, e.g. `encounter.goblin_band`", expected())),
        },
        // A status, by `status.<name>`, or none
        (AttrType::Status, ExprKind::Null) => None,
        (AttrType::Status, _) => match value.path() {
            Some(("status", rest)) if rest.len() == 1 => {
                let name = rest[0];
                if game.status(name).is_some() {
                    None
                } else {
                    let names: Vec<&str> = game.statuses.iter().map(|s| s.name.as_str()).collect();
                    let mut msg = format!("unknown status `{name}`");
                    if let Some(c) = closest(name, names) {
                        msg.push_str(&format!(" (did you mean `{c}`?)"));
                    }
                    Some(msg)
                }
            }
            _ => Some(format!("{}, e.g. `status.poisoned`", expected())),
        },
        // A region, by `region.<name>`, or none
        (AttrType::Region, ExprKind::Null) => None,
        (AttrType::Region, _) => {
            let name = match value.path() {
                Some(("region", rest)) if rest.len() == 1 => rest[0].to_string(),
                _ => return Some(format!("{}, e.g. `region.finish`", expected())),
            };
            let names = game.region_names();
            if names.is_empty() || names.contains(&name.as_str()) {
                None
            } else {
                let mut msg = format!("unknown region `{name}`");
                if let Some(c) = closest(&name, names) {
                    msg.push_str(&format!(" (did you mean `{c}`?)"));
                }
                Some(msg)
            }
        }
        // No definition, e.g. a move open to every calling.
        (AttrType::Definition(_), ExprKind::Null) => None,
        (AttrType::Definition(wanted), _) => {
            let name = match (&value.kind, value.path()) {
                (ExprKind::Var(name), _) => name.clone(),
                (_, Some(("definition", rest))) if rest.len() == 1 => rest[0].to_string(),
                _ => return Some(expected()),
            };
            match game.definition(&name) {
                None => {
                    let mut msg = format!("unknown definition `{name}`");
                    if let Some(c) =
                        closest(&name, game.definitions.iter().map(|d| d.name.as_str()))
                    {
                        msg.push_str(&format!(" (did you mean `{c}`?)"));
                    }
                    Some(msg)
                }
                Some(d) => match wanted {
                    Some(t) if !game.is_a(&d.entity_type, t) => Some(format!(
                        "`{name}` is a definition of a {}, but one of a {t} is needed",
                        d.entity_type
                    )),
                    _ => None,
                },
            }
        }
        // No entity, e.g. a creature not yet angry with anyone.
        (AttrType::Entity(_), ExprKind::Null) => None,
        (AttrType::Entity(t), _) => {
            // A bare name which is not an entity was left unqualified.
            if let (ExprKind::Var(name), Some(entities)) = (&value.kind, entities) {
                let mut msg = format!("unknown entity `{name}`");
                if let Some(c) = closest(name, entities.keys().map(String::as_str)) {
                    msg.push_str(&format!(" (did you mean `{c}`?)"));
                }
                return Some(msg);
            }
            let Some(("entity", rest)) = value.path() else {
                return Some(expected());
            };
            let (Some(entities), [key]) = (entities, rest.as_slice()) else {
                return Some(expected());
            };
            match entities.get(*key) {
                None => {
                    let mut msg = format!("unknown entity `{key}`");
                    if let Some(c) = closest(key, entities.keys().map(String::as_str)) {
                        msg.push_str(&format!(" (did you mean `{c}`?)"));
                    }
                    Some(msg)
                }
                Some(actual) if !game.is_a(actual, t) => {
                    Some(format!("`{key}` is a {actual}, but a {t} is needed"))
                }
                Some(_) => None,
            }
        }
        _ => Some(format!("{}, as a fixed value", expected())),
    }
}

pub(super) fn check_scenario(game: &GameDefinition, diags: &mut Vec<Diagnostic>) {
    let s = &game.scenario;
    if !s.id.is_empty() && s.system != game.system.id {
        diags.push(Diagnostic::new(
            s.span,
            format!(
                "scenario `{}` is for game system `{}`, but the game system is `{}`",
                s.id, s.system, game.system.id
            ),
        ));
        return;
    }
    let Some(min) = &s.min_system_version else {
        return;
    };
    diags.extend(needs_version(
        &format!("scenario `{}`", s.id),
        min,
        &game.system,
    ));
}

/// What is wrong with a game system's version, for a scenario or a layer
/// which needs at least `min` of it, e.g. "scenario `x`".
pub(crate) fn needs_version(
    who: &str,
    min: &crate::model::MinVersion,
    system: &crate::model::SystemDef,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    // Checked when it was read.
    let Some(least) = crate::version::Least::parse(&min.version) else {
        return diags;
    };
    let needs = format!("{who} needs game system `{}` {}", system.id, least.words());
    match semver::Version::parse(&system.version) {
        Err(_) if system.version.is_empty() => diags.push(
            Diagnostic::new(min.span, format!("{needs}, but the game system gives no version"))
                .with_help("give the game system a `version` in semver, e.g. \"1.0.0\""),
        ),
        Err(_) => diags.push(
            Diagnostic::new(
                min.span,
                format!(
                    "{needs}, but the game system's version `{}` is not in semver, so they cannot be compared",
                    system.version
                ),
            )
            .with_help("give the game system a `version` in semver, e.g. \"1.0.0\""),
        ),
        Ok(version) if !least.allows(&version) => diags.push(
            Diagnostic::new(min.span, format!("{needs}, and this is {version}")).with_help(
                "use a version of the game system which will do, or change `min_system_version` if it works with this one",
            ),
        ),
        Ok(_) => {}
    }
    diags
}
