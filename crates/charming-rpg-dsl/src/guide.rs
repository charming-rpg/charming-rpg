//! The scenario guide: where a design is, step by step, in the order
//! docs/SCENARIO_DESIGN.md designs one (see The scenario guide in docs/page/gm-screen.md).
//!
//! Whether a step is done is worked out from the design's files as they are
//! kept, each time, and never kept apart, so a design made by hand, or
//! changed in the text, is in the guide where its files say. It reads the
//! files' structure, not the game they make, so it answers for a design
//! which has errors too: a new design, which needs its characters, is just
//! the one at the first step.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::model::{GameDefinition, RecipeDef};
use crate::structure::{self, Element};

/// One thing a step has so far: a character, a place, a trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub key: String,
    /// What it is called, if it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The file it is written in, and the line it starts on.
    pub path: String,
    pub line: usize,
    /// What a cast member is made from: the key of its definition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// What a cast member is there for: the GM's note of a trigger which
    /// reminds them of the member by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One step of the guide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub id: &'static str,
    /// From 1.
    pub number: usize,
    pub title: &'static str,
    /// What the guide asks the GM, in a GM's words.
    pub question: &'static str,
    pub done: bool,
    /// Why it is not done, if it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// What it has so far.
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Guide {
    /// The first step not done, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<&'static str>,
    pub steps: Vec<Step>,
}

/// A top-level block of one of the design's files.
struct Top<'a> {
    path: &'a str,
    ident: &'a str,
    labels: &'a [String],
    line: usize,
    body: &'a [Element],
}

fn attribute<'a>(body: &'a [Element], key: &str) -> Option<&'a str> {
    body.iter().find_map(|e| match e {
        Element::Attribute { key: k, value, .. } if k == key => Some(value.as_str()),
        _ => None,
    })
}

/// A value written as text in quotes, without them.
fn unquoted(value: &str) -> Option<String> {
    value
        .trim()
        .strip_prefix('"')?
        .strip_suffix('"')
        .map(str::to_string)
}

/// The names in a value such as `brannoc`, `entity.brannoc` or `[brannoc,
/// entity.wren]`.
fn names(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|n| n.trim().trim_start_matches("entity.").to_string())
        .filter(|n| !n.is_empty())
        .collect()
}

/// Whether a trigger does nothing but remind the GM, such as the note
/// Someone to meet leaves for when the party comes near: that stands in no
/// one's way, so it is not a challenge.
fn only_reminds(body: &[Element]) -> bool {
    attribute(body, "remind").is_some()
        && !body
            .iter()
            .any(|e| matches!(e, Element::Block { ident, .. } if ident == "effect"))
}

/// Which step of the guide a recipe is offered at: the cast, if it makes an
/// entity from a definition, someone from the game's catalogue; else the
/// challenges.
pub fn step_of(recipe: &RecipeDef) -> &'static str {
    let from_a_definition = recipe.makes.iter().any(|m| {
        m.kind == "entity"
            && structure::hcl(&m.text).is_ok_and(|elements| {
                elements.iter().any(|e| match e {
                    Element::Block { body, .. } => attribute(body, "definition").is_some(),
                    _ => false,
                })
            })
    });
    if from_a_definition {
        "cast"
    } else {
        "challenges"
    }
}

/// The entity types the recipes of the challenges step make, which a design
/// has one of when a recipe made it, e.g. a door.
fn made_by_challenges(game: &GameDefinition) -> BTreeSet<String> {
    let mut types = BTreeSet::new();
    for recipe in game.recipes.iter().filter(|r| step_of(r) == "challenges") {
        for make in recipe.makes.iter().filter(|m| m.kind == "entity") {
            let Ok(elements) = structure::hcl(&make.text) else {
                continue;
            };
            for e in elements {
                if let Element::Block { body, .. } = e
                    && let Some(t) = attribute(&body, "type")
                {
                    types.insert(t.trim().trim_start_matches("entity_type.").to_string());
                }
            }
        }
    }
    types
}

/// The guide of a design: its files, as kept, and the game they are played
/// on, which may be the game system alone if the design has errors, and
/// what the check found: how many problems, and the first.
pub fn of(game: &GameDefinition, files: &BTreeMap<String, String>, problems: &[String]) -> Guide {
    let parsed: Vec<(&str, Vec<Element>)> = files
        .iter()
        .filter(|(path, _)| crate::is_content_file(path))
        .filter_map(|(path, text)| Some((path.as_str(), structure::hcl(text).ok()?)))
        .collect();
    let tops: Vec<Top> = parsed
        .iter()
        .flat_map(|(path, elements)| {
            elements.iter().filter_map(move |e| match e {
                Element::Block {
                    ident,
                    labels,
                    line,
                    body,
                    ..
                } => Some(Top {
                    path,
                    ident,
                    labels,
                    line: *line,
                    body,
                }),
                Element::Attribute { .. } => None,
            })
        })
        .collect();
    let item = |t: &Top, key: &str| Item {
        key: key.to_string(),
        name: attribute(t.body, "name")
            .or_else(|| attribute(t.body, "label"))
            .and_then(unquoted),
        path: t.path.to_string(),
        line: t.line,
        kind: None,
        note: None,
    };
    let key_of = |t: &Top| t.labels.first().cloned().unwrap_or_default();

    // The seats
    let scenario = tops.iter().find(|t| t.ident == "scenario");
    let seats: Vec<String> = scenario
        .map(|s| {
            attribute(s.body, "players")
                .or_else(|| attribute(s.body, "player"))
                .map(names)
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let entities: Vec<&Top> = tops.iter().filter(|t| t.ident == "entity").collect();
    let type_of = |t: &Top| -> Option<String> {
        attribute(t.body, "type")
            .map(|v| v.trim().trim_start_matches("entity_type.").to_string())
            .or_else(|| {
                let def = attribute(t.body, "definition")?
                    .trim()
                    .trim_start_matches("definition.");
                game.definition(def).map(|d| d.entity_type.clone())
            })
    };
    let is_place = |t: &Top| type_of(t).is_some_and(|ty| game.is_map(&ty));
    // Whether an entity is a seat's, or is what a seat carries
    let is_the_partys = |t: &Top| {
        let mut at = Some(key_of(t));
        for _ in 0..8 {
            let Some(key) = at else { return false };
            if seats.contains(&key) {
                return true;
            }
            at = entities
                .iter()
                .find(|e| key_of(e) == key)
                .and_then(|e| attribute(e.body, "location"))
                .map(|l| l.trim().trim_start_matches("entity.").to_string());
        }
        false
    };
    let challenge_types = made_by_challenges(game);

    let seated: Vec<Item> = seats
        .iter()
        .map(|key| match entities.iter().find(|e| key_of(e) == *key) {
            Some(t) => item(t, key),
            None => Item {
                key: key.clone(),
                name: None,
                path: scenario.map(|s| s.path.to_string()).unwrap_or_default(),
                line: scenario.map_or(0, |s| s.line),
                kind: None,
                note: None,
            },
        })
        .collect();
    let described = scenario
        .and_then(|s| attribute(s.body, "description"))
        .and_then(unquoted)
        .is_some_and(|d| !d.trim().is_empty());
    let cast: Vec<Item> = entities
        .iter()
        .filter(|t| !is_place(t) && !is_the_partys(t))
        .filter(|t| !type_of(t).is_some_and(|ty| challenge_types.contains(&ty)))
        .map(|t| {
            let mut made = item(t, &key_of(t));
            made.kind = attribute(t.body, "definition")
                .map(|d| d.trim().trim_start_matches("definition.").to_string());
            // A trigger which reminds the GM, labelled with their name, says
            // what they are there for
            made.note = made.name.as_ref().and_then(|name| {
                tops.iter()
                    .filter(|m| m.ident == "map")
                    .flat_map(|m| m.body.iter())
                    .find_map(|e| match e {
                        Element::Block { ident, body, .. }
                            if ident == "trigger"
                                && attribute(body, "label").and_then(unquoted).as_ref()
                                    == Some(name) =>
                        {
                            attribute(body, "remind").and_then(unquoted)
                        }
                        _ => None,
                    })
            });
            made
        })
        .collect();
    let mut places: Vec<Item> = tops
        .iter()
        .filter(|t| t.ident == "map" || (t.ident == "entity" && is_place(t)))
        .map(|t| item(t, &key_of(t)))
        .collect();
    places.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    let mut challenges: Vec<Item> = tops
        .iter()
        .filter(|t| t.ident == "map")
        .flat_map(|m| {
            m.body.iter().filter_map(|e| match e {
                Element::Block {
                    ident,
                    labels,
                    line,
                    body,
                    ..
                } if ident == "trigger" && !only_reminds(body) => {
                    let key = labels.first().cloned().unwrap_or_default();
                    Some(Item {
                        name: attribute(body, "label").and_then(unquoted),
                        key,
                        path: m.path.to_string(),
                        line: *line,
                        kind: None,
                        note: None,
                    })
                }
                _ => None,
            })
        })
        .collect();
    challenges.extend(
        entities
            .iter()
            .filter(|t| type_of(t).is_some_and(|ty| challenge_types.contains(&ty)))
            .map(|t| item(t, &key_of(t))),
    );
    let of_ident = |ident: &str| -> Vec<Item> {
        tops.iter()
            .filter(|t| t.ident == ident)
            .map(|t| item(t, &key_of(t)))
            .collect()
    };
    let (encounters, endings) = (of_ident("encounter"), of_ident("ending"));

    // Testing is for a scenario with something to test: a place, and a
    // fight or an ending, not a bare design the check has nothing to say of
    let testable = !(places.is_empty() || encounters.is_empty() && endings.is_empty());
    let check_why = match problems.first() {
        Some(first) => Some(format!(
            "The check found {} problem{}; the first is: {first}",
            problems.len(),
            if problems.len() == 1 { "" } else { "s" }
        )),
        None if !testable => Some(
            "There is not much to test yet: it needs a place, and an encounter or an ending."
                .to_string(),
        ),
        None => None,
    };
    let step = |number: usize,
                id: &'static str,
                title: &'static str,
                question: &'static str,
                items: Vec<Item>,
                done: bool,
                why: &str| Step {
        id,
        number,
        title,
        question,
        done,
        why: (!done).then(|| why.to_string()),
        items,
    };
    let mut steps = vec![
        step(
            1,
            "table",
            "The table",
            "Who will play?",
            seated.clone(),
            !seated.is_empty(),
            "No one is in a seat yet. A scenario needs at least one character to play.",
        ),
        step(
            2,
            "situation",
            "The situation",
            "What is going on?",
            Vec::new(),
            described,
            "The scenario does not say what is going on. Give it a description of a sentence or two.",
        ),
        // The places before the cast, as whoever is met stands somewhere:
        // a recipe which puts them on a map needs one first
        step(
            3,
            "places",
            "The places",
            "Where does it happen?",
            places.clone(),
            !places.is_empty(),
            "It has no place yet: a scenario happens somewhere.",
        ),
        step(
            4,
            "cast",
            "The cast",
            "Who else is in it?",
            cast.clone(),
            !cast.is_empty(),
            "No one is in it but the party yet. A monster made in the Editor is a kind, not yet someone here: put one in below.",
        ),
        step(
            5,
            "challenges",
            "The challenges",
            "What stands in the way?",
            challenges.clone(),
            !challenges.is_empty(),
            "Nothing stands in the way yet: no trigger, and nothing a recipe made.",
        ),
        step(
            6,
            "fights",
            "The fights",
            "Who will they fight?",
            encounters.clone(),
            !encounters.is_empty(),
            "It has no encounter yet.",
        ),
        step(
            7,
            "ending",
            "The ending",
            "How can it end?",
            endings.clone(),
            !endings.is_empty(),
            "It has no ending yet.",
        ),
    ];
    steps.push(step(
        8,
        "test",
        "Test it",
        "Does it work?",
        Vec::new(),
        problems.is_empty() && testable,
        check_why.as_deref().unwrap_or(""),
    ));
    let next = steps.iter().find(|s| !s.done).map(|s| s.id);
    Guide { next, steps }
}
