//! The guide's and the recipes' side of the server (see The guide and recipes in
//! docs/API.md): where a design is, step by step; what a game system's recipes
//! ask; and the blocks a recipe makes with the answers.

use super::extract::{Designer, PathOf};
use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use charming_rpg_dsl::recipe::{Answer, MadeBlock, Taken, make};
use charming_rpg_dsl::structure::{Edit, edit_hcl, map_with};

use super::builder::loaded;
use super::designs::owned;
use super::{Answer as Reply, ApiError, Sent, blocking};
use crate::worlds::Worlds;

/// Where a design is: each of the guide's eight steps, whether it is done
/// and why not, worked out from the design's files as kept, and `next`, the
/// first not done. A design with errors is answered too, as the guide is
/// for one which has just been made: `loads` says it has none, and the
/// check's first problem is the last step's `why`.
pub(super) async fn guide(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Reply<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let (loaded, loads) = worlds.design_graph(&user.id, &design)?;
        // Loaded with its party still to come, a design with none still has
        // that problem, which Test it says
        let has_party = !loaded.game.scenario.seats().is_empty();
        let problems: Vec<String> = if loads && has_party {
            Vec::new()
        } else {
            worlds
                .check_design(&design.system, &design.files)?
                .errors
                .iter()
                .map(|p| match (&p.file, p.line) {
                    (Some(file), Some(line)) => format!("{file}:{line}: {}", p.message),
                    _ => p.message.clone(),
                })
                .collect()
        };
        let guide = charming_rpg_dsl::guide::of(&loaded.game, &design.files, &problems);
        // The types a new place's map may be, for the guide's Add a place
        let place_types: Vec<&str> = loaded
            .game
            .entity_types
            .iter()
            .filter(|t| !t.is_abstract && loaded.game.is_map(&t.name))
            .map(|t| t.name.as_str())
            .collect();
        Ok(Json(super::no_nulls(json!({
            "next": guide.next,
            "steps": guide.steps,
            "loads": loads,
            "type_words": super::given::type_words(
                &loaded.game,
                place_types.iter().copied(),
            ),
            "place_types": place_types,
            "units": loaded
                .game
                .system
                .space
                .as_ref()
                .map_or("units", |s| s.units.as_str()),
            "sees": loaded
                .game
                .system
                .space
                .as_ref()
                .is_some_and(|s| !s.senses.is_empty()),
            "recipes": charming_rpg_engine::recipe_offers_in(&loaded.game),
        }))))
    })
    .await
}

/// The game system's recipes, each with its questions, as a command's are
/// offered, with what an ask of a definition, an entity or a place chooses
/// from worked out in a world made in memory from the design, which is
/// never kept. A design with errors is answered with the game system's
/// recipes alone, `loads` false, and nothing of the scenario to choose
/// from.
pub(super) async fn recipes(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Reply<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let (loaded, loads) = worlds.design_graph(&user.id, &design)?;
        let offers = if loads {
            worlds.in_memory(loaded.game.clone())?.recipe_offers()
        } else {
            charming_rpg_engine::recipe_offers_in(&loaded.game)
        };
        Ok(Json(json!({ "loads": loads, "recipes": offers })))
    })
    .await
}

/// A seed is a number a page can hold exactly, 53 bits.
const SEED_MASK: u64 = (1 << 53) - 1;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Made {
    /// What the GM answered each ask, by its name, as its kind says (see
    /// Recipes in docs/API.md).
    #[serde(default)]
    answers: BTreeMap<String, Value>,
    /// The file the blocks which are written at the top go in, if not the
    /// one with the scenario's block.
    #[serde(default)]
    file: Option<String>,
    /// For a recipe with questions answered by a roll, the seed of the
    /// generator which rolls those the GM does not answer, up to 2^53 - 1;
    /// one is chosen if not given, and said.
    #[serde(default)]
    seed: Option<u64>,
}

fn wrong_answer(ask: &str, message: impl Into<String>) -> ApiError {
    let mut e = ApiError::bad_request(message);
    e.more = Some(("ask", json!(ask)));
    e
}

/// Each block written where it goes, as the page writes it, one edit at a
/// time, each to the file as the one before left it: a map's inside its
/// block, in place of it, and the rest after the others in `file`. Gives
/// those edits, and the text of each file changed.
fn written(
    game: &charming_rpg_dsl::model::GameDefinition,
    files: &BTreeMap<String, String>,
    made: &[MadeBlock],
    file: Option<&str>,
) -> Result<(Vec<Value>, BTreeMap<String, String>), ApiError> {
    let path_of = |span: Option<charming_rpg_dsl::diag::Span>| -> Option<String> {
        Some(game.sources.file(span?.file)?.path.clone())
    };
    let in_the_design = |path: Option<String>, what: &str| -> Result<String, ApiError> {
        match path {
            Some(path) if files.contains_key(&path) => Ok(path),
            _ => Err(ApiError::bad_request(format!(
                "{what} is not in the design's own files, so a recipe cannot write to it"
            ))),
        }
    };
    let mut changed: BTreeMap<String, String> = BTreeMap::new();
    let mut edits = Vec::new();
    let text_of = |changed: &BTreeMap<String, String>, path: &str| {
        changed
            .get(path)
            .or_else(|| files.get(path))
            .cloned()
            .unwrap_or_default()
    };
    // A map's blocks go in together, as its one block, in place
    let mut inside: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for block in made {
        if let Some(map) = &block.into {
            inside.entry(map).or_default().push(block.text.clone());
        }
    }
    for (map, children) in inside {
        let entity = game.entities.iter().find(|e| e.key == map);
        let path = in_the_design(
            path_of(entity.and_then(|e| e.span)),
            &format!("the map `{map}`"),
        )?;
        let text = text_of(&changed, &path);
        let (at, block) = map_with(&text, map, &children)
            .map_err(ApiError::bad_request)?
            .ok_or_else(|| {
                ApiError::bad_request(format!(
                    "the map `{map}` is not written as a `map` block in `{path}`, so a recipe cannot write inside it"
                ))
            })?;
        let edit = Edit::SetBlock {
            at: vec![at],
            text: block.clone(),
        };
        let now = edit_hcl(&text, &edit).map_err(ApiError::bad_request)?;
        edits.push(json!({
            "file": path,
            "edit": {"edit": "set_block", "at": [at], "text": block},
        }));
        changed.insert(path, now);
    }
    let top: Vec<&MadeBlock> = made.iter().filter(|b| b.into.is_none()).collect();
    if !top.is_empty() {
        let path = match file {
            Some(file) => in_the_design(Some(file.to_string()), &format!("`{file}`"))?,
            None => in_the_design(path_of(game.scenario.span), "the scenario's file")?,
        };
        if !charming_rpg_dsl::is_content_file(&path) {
            return Err(ApiError::bad_request(format!(
                "`{path}` is not an HCL file"
            )));
        }
        for block in top {
            let text = text_of(&changed, &path);
            let edit = Edit::SetBlock {
                at: Vec::new(),
                text: block.text.clone(),
            };
            let now = edit_hcl(&text, &edit).map_err(ApiError::bad_request)?;
            edits.push(json!({
                "file": path,
                "edit": {"edit": "set_block", "at": [], "text": block.text},
            }));
            changed.insert(path.clone(), now);
        }
    }
    Ok((edits, changed))
}

/// The blocks a recipe would write with the GM's answers, which are not
/// written: each with its `kind` and `key`, the `file` it goes in, `in`, the
/// map it is written inside, or `null` for the top of the file, and its
/// `text`; `edits`, the structure edits which write them, in order, each to
/// the file as the one before left it; and `files`, the text of each file
/// as it would be. What they make is loaded with the design before it is
/// offered. An answer which is wrong is `400`, with `ask`, which one.
pub(super) async fn made(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, name)): PathOf<(String, String)>,
    Designer(user): Designer,
    Sent(asked): Sent<Made>,
) -> Reply<Value> {
    let random = super::library::new_character_id()?;
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "recipes")?;
        let game = &loaded.game;
        let recipe = game
            .recipes
            .iter()
            .find(|r| r.name == name)
            .ok_or_else(|| {
                ApiError::not_found(format!("the game system has no recipe `{name}`"))
            })?;
        let mut answers = BTreeMap::new();
        for (ask, value) in &asked.answers {
            let Some(question) = recipe.ask(ask) else {
                return Err(wrong_answer(
                    ask,
                    format!("{} has no question `{ask}`", recipe.label),
                ));
            };
            let answer = Answer::read(&question.kind, value)
                .map_err(|why| wrong_answer(ask, format!("{}: {why}", question.label)))?;
            answers.insert(ask.clone(), answer);
        }
        // Each question the GM left to the dice is rolled, and said
        let seed = asked.seed.map(|s| s & SEED_MASK).unwrap_or_else(|| {
            random
                .get(..16)
                .and_then(|s| u64::from_str_radix(s, 16).ok())
                .map_or(0, |n| n & SEED_MASK)
        });
        let mut rolled = Vec::new();
        if recipe
            .asks
            .iter()
            .any(|a| a.rolled.is_some() && !answers.contains_key(&a.name))
        {
            rolled = worlds
                .in_memory(game.clone())?
                .roll_recipe_asks(recipe, &mut answers, seed)
                .map_err(ApiError::bad_request)?;
        }
        let blocks = make(recipe, &answers, &Taken::of(game), Some(game)).map_err(|e| {
            let message = match &e.ask {
                Some(ask) => format!("{ask}: {}", e.message),
                None => e.message.clone(),
            };
            match &e.ask {
                Some(ask) => wrong_answer(ask, message),
                None => ApiError::bad_request(message),
            }
        })?;
        let (edits, changed) = written(game, &design.files, &blocks, asked.file.as_deref())?;
        // What it wrote must load with the design, as the guide's Test it does
        let mut after = design.files.clone();
        after.extend(changed.clone());
        if let Err(report) = worlds.design_game_for_forms(&design.system, &after)? {
            return Err(ApiError::unprocessable(format!(
                "what {} would make does not load with the design, so it is not offered:\n{report}",
                recipe.label
            )));
        }
        let shown: Vec<Value> = blocks
            .iter()
            .map(|b| {
                let file = match &b.into {
                    Some(map) => game
                        .entities
                        .iter()
                        .find(|e| e.key == *map)
                        .and_then(|e| e.span)
                        .and_then(|s| game.sources.file(s.file))
                        .map(|f| f.path.clone()),
                    None => edits
                        .iter()
                        .rev()
                        .find(|e| e["edit"]["at"] == json!([]))
                        .and_then(|e| e["file"].as_str().map(str::to_string)),
                };
                json!({
                    "kind": b.kind,
                    "key": b.key,
                    "file": file,
                    "in": b.into,
                    "text": b.text,
                })
            })
            .collect();
        Ok(Json(super::no_nulls(json!({
            "recipe": recipe.name,
            "label": recipe.label,
            "seed": seed,
            "rolled": rolled,
            "blocks": shown,
            "edits": edits,
            "files": changed,
        }))))
    })
    .await
}
