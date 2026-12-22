//! The Endings tab's side of the server (see The Endings tab in docs/API.md): what a
//! design's endings are, the rewards the game offers and whom they may be
//! given to, and rewards chosen put into words. Each is worked out in a
//! world made in memory from the design, which is never kept.

use super::extract::{Designer, PathOf};
use charming_rpg_dsl::wire::Wire;
use std::sync::Arc;

use super::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use charming_rpg_dsl::chosen::Reward;

use super::builder::loaded;
use super::designs::owned;
use super::{Answer, ApiError, Sent, blocking};
use crate::worlds::Worlds;

/// What the Endings tab needs of a design: `offers`, the procedures the
/// game offers as rewards; `to`, whom each type of entity a reward is given
/// to may be; and `endings`, each with its words, where it is written, and
/// the rewards read back from its effects, `chosen`, or `null` and `why`
/// for one the form could not have made.
pub(super) async fn endings(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "endings")?;
        let game = &loaded.game;
        let g = worlds.in_memory(game.clone())?;
        let offers = g.reward_offers();
        let named = charming_rpg_dsl::endings_named(game);
        let endings: Vec<Value> = game
            .endings
            .iter()
            .map(|e| {
                let (chosen, why) = match Reward::of(game, &e.effects) {
                    Ok(rewards) => (json!(rewards), Value::Null),
                    Err(why) => (Value::Null, json!(why)),
                };
                let (path, line) = e
                    .span
                    .and_then(|span| game.sources.location(span))
                    .map_or((Value::Null, Value::Null), |at| {
                        (json!(at.path), json!(at.line))
                    });
                // Words which are templates are given as written, and named, so
                // a form which changes another of them writes them back as
                // they were (see Endings in docs/dsl/scenarios.md)
                let mut templated = Vec::new();
                let mut written =
                    |key: &'static str, words: &Option<charming_rpg_dsl::expr::Expr>| {
                        let words = words.as_ref()?;
                        if let Some(text) = words.literal() {
                            return Some(text.to_string());
                        }
                        templated.push(key);
                        let source = words.span.and_then(|s| game.sources.text(s))?;
                        Some(
                            source
                                .strip_prefix('"')
                                .and_then(|s| s.strip_suffix('"'))
                                .unwrap_or(source)
                                .to_string(),
                        )
                    };
                let (read_aloud, notes, rewards) = (
                    written("read_aloud", &e.read_aloud),
                    written("notes", &e.notes),
                    written("rewards", &e.rewards),
                );
                super::no_nulls(json!({
                    "name": e.name,
                    "label": e.label(),
                    "read_aloud": read_aloud,
                    "notes": notes,
                    "rewards": rewards,
                    "templated": templated,
                    "path": path,
                    "line": line,
                    "reached": named.contains(&e.name.as_str()),
                    "reached_in": reached_in(game, &e.name),
                    "chosen": chosen,
                    "why": why,
                }))
            })
            .collect();
        Ok(Json(json!({
            "offers": Wire(&offers.offers),
            "to": offers.to,
            "definitions": offers.definitions,
            "conditions": g.condition_offers(),
            "auto": game.scenario.gm == charming_rpg_dsl::model::GmMode::Auto,
            "endings": endings,
        })))
    })
    .await
}

/// The files of the design in which an `end_scenario` names the ending, in
/// the order of the files, each once: where a rule, trigger or anything else
/// ends the scenario with it, as the loaded design has it, so Remove can say
/// so (see Endings in the workshop in docs/page/gm-screen.md).
fn reached_in(game: &charming_rpg_dsl::model::GameDefinition, ending: &str) -> Vec<String> {
    let mut files: Vec<String> = game
        .all_effects()
        .filter_map(|e| match &e.kind {
            charming_rpg_dsl::model::EffectKind::EndScenario {
                ending: Some(named),
                ..
            } if matches!(named.path(), Some(("ending", rest)) if rest == [ending]) => {
                game.sources.location(e.span?).map(|at| at.path.to_string())
            }
            _ => None,
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Words {
    rewards: Vec<Reward>,
}

/// Rewards chosen, in words, for the ending's `rewards`: "100 XP each, 50
/// gold pieces to the party's treasure". One the game does not offer, or
/// which is not given its values, is `400`, saying which.
pub(super) async fn words(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Designer(user): Designer,
    Sent(asked): Sent<Words>,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "endings")?;
        let g = worlds.in_memory(loaded.game.clone())?;
        let words = g
            .reward_words(&asked.rewards)
            .map_err(ApiError::bad_request)?;
        Ok(Json(json!({ "words": words })))
    })
    .await
}

/// A definition drawn by its type's `card` form, for the Endings' rewards
/// and Give an item (see An option drawn by its game's card in ENGINE.md):
/// `{"card": ...}`, or `{}` where its type has none.
pub(super) async fn definition_card(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, definition)): PathOf<(String, String)>,
    Designer(user): Designer,
) -> Answer<Value> {
    blocking(move || {
        let design = owned(&worlds, &user, &id)?;
        let loaded = loaded(&worlds, &user, &design, "cards")?;
        let card = charming_rpg_engine::draft::option_card(&loaded.game, &definition)
            .map_err(|e| ApiError::not_found(e.to_string()))?;
        Ok(Json(match card {
            Some(card) => json!({ "card": Wire(&card) }),
            None => json!({}),
        }))
    })
    .await
}
