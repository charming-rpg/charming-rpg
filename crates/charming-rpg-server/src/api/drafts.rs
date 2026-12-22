//! Characters being made (see Creation in docs/engine/characters.md). What the rules say is worked out by
//! `charming_rpg_engine::draft`. This keeps a user's drafts, and answers the page.
//! A client which ignores the page can make no choice the rules forbid.

use std::sync::Arc;

use super::Json;
use super::extract::{PathOf, Queried, Session};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, DraftError, DraftView, OptionsPage, Request};
use charming_rpg_engine::edit;
use charming_rpg_storage::{Character, StoredDraft, UserStore, UsersError};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::library::{made_character, new_character_id, storable};
use super::{Answer, ApiError, Sent, blocking, no_sign_in};
use crate::signin::User;
use crate::worlds::Worlds;

/// How many drafts a user may have at once, not counting a design's, which are
/// their own (see For a design in docs/page/making-a-character.md).
pub(super) const MAX_DRAFTS: usize = 20;

/// What a user is told who has `MAX_DRAFTS` drafts and starts another.
pub(super) fn too_many_drafts() -> ApiError {
    ApiError::conflict(format!(
        "You have {MAX_DRAFTS} drafts. Finish or throw one away first."
    ))
}

fn no_such_draft(id: &str) -> ApiError {
    ApiError::not_found(format!("you have no draft `{id}`"))
}

pub(super) fn changed_elsewhere() -> ApiError {
    ApiError::conflict("this draft has changed elsewhere; read it again".to_string())
}

/// A refusal is the player's to read. A mistake in the game's rules is its
/// author's, so it is logged, and the player is told whose it is.
/// A choice not made, as it would take others off: `409`, with what, for
/// the player to confirm or not.
fn takes_off(taken: &[draft::TakenOff]) -> ApiError {
    let said: Vec<String> = taken
        .iter()
        .map(|t| format!("{} ({})", t.chosen.join(", "), t.label))
        .collect();
    let mut e = ApiError::conflict(format!("This takes off {}.", said.join("; ")));
    e.more = Some((
        "takes_off",
        charming_rpg_dsl::wire::to_value(taken).unwrap_or_default(),
    ));
    e
}

/// How the server says a mistake in a game's rules, which its author must put
/// right, as against a refusal: a level which cannot start for one is told
/// to the GM too, by these words (see `start_on_seat` in `edits.rs`).
pub(super) const RULES_MISTAKE: &str = "have a mistake, which its author must put right";

pub(super) fn from_draft(e: DraftError) -> ApiError {
    match e {
        DraftError::Refused(m) => ApiError::unprocessable(m),
        DraftError::Broken(m) => {
            tracing::warn!("making a character met a mistake in the game's rules: {m}");
            ApiError::unprocessable(format!(
                "The game's rules for making a character {RULES_MISTAKE}: {m}"
            ))
        }
    }
}

/// A draft, with all the page needs but its options. The state is what the
/// browser's module works from, so the generator is taken out of it: a
/// client which could read it could see what the dice will say.
#[derive(Serialize)]
pub(super) struct DraftAnswer {
    id: String,
    #[serde(flatten)]
    view: DraftView,
    /// The version it was begun under, if that is not the one it is under now.
    #[serde(skip_serializing_if = "Option::is_none")]
    moved_from: Option<String>,
    /// The character it changes, and how, if it is an edit (see Editing a character in play in docs/engine/characters.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    editing: Option<super::edits::EditingAnswer>,
    /// A level can be added to it, as a character is made at a higher level
    /// (see Advancement in docs/engine/characters.md).
    adds_levels: bool,
    state: Draft,
}

/// What a draft answers with. The world, if it is an edit of a character
/// seated in one, is waited on without a blocking thread; the rest is worked
/// out on one.
pub(super) async fn answer(
    worlds: &Arc<Worlds>,
    user: &User,
    game: &Arc<GameDefinition>,
    id: String,
    draft: &Draft,
) -> Result<DraftAnswer, ApiError> {
    let (g, d) = (Arc::clone(game), draft.clone());
    let view = blocking(move || draft::view(&g, &d).map_err(from_draft)).await?;
    let editing = if draft.editing.is_some() {
        let now = super::edits::current(worlds, user, draft).await?;
        let (g, d) = (Arc::clone(game), draft.clone());
        blocking(move || super::edits::editing_answer(&g, &d, now)).await?
    } else {
        None
    };
    let mut state = draft.clone();
    // And from the draft a level is added to, which is replayed first
    let mut hiding = Some(&mut state);
    while let Some(draft) = hiding {
        draft.rng = 0;
        hiding = draft.base.as_deref_mut();
    }
    Ok(DraftAnswer {
        id,
        moved_from: (draft.version != game.system.version).then(|| draft.version.clone()),
        editing,
        adds_levels: draft.editing.is_none() && game.advancement.is_some(),
        view,
        state,
    })
}

pub(super) fn users(worlds: &Worlds) -> Result<&dyn UserStore, ApiError> {
    Ok(worlds.sign_in().ok_or_else(no_sign_in)?.users())
}

/// Runs `f` on the users' store, on a blocking thread, as its calls wait.
pub(super) async fn on_users<R: Send + 'static>(
    worlds: &Arc<Worlds>,
    f: impl FnOnce(&Worlds, &dyn UserStore) -> Result<R, ApiError> + Send + 'static,
) -> Result<R, ApiError> {
    let worlds = Arc::clone(worlds);
    blocking(move || f(&worlds, users(&worlds)?)).await
}

/// The user's draft, and the game system it is for.
pub(super) async fn load(
    worlds: &Arc<Worlds>,
    user: &User,
    id: &str,
) -> Result<(StoredDraft, Arc<GameDefinition>), ApiError> {
    let (owner, id) = (user.id.clone(), id.to_string());
    let stored = on_users(worlds, move |_, store| {
        store.draft(&owner, &id)?.ok_or_else(|| no_such_draft(&id))
    })
    .await?;
    let game = super::edits::game_of(worlds, &stored.draft).await?;
    Ok((stored, game))
}

pub(super) fn check_revision(stored: &StoredDraft, revision: u64) -> Result<(), ApiError> {
    if stored.draft.revision == revision {
        Ok(())
    } else {
        Err(changed_elsewhere())
    }
}

/// Stores a change, if nothing else has changed the draft since it was read.
pub(super) async fn save(
    worlds: &Arc<Worlds>,
    user: &User,
    game: &Arc<GameDefinition>,
    stored: &StoredDraft,
    mut changed: Draft,
) -> Result<Json<DraftAnswer>, ApiError> {
    let shown = answer(worlds, user, game, stored.id.clone(), &changed).await?;
    changed.version.clone_from(&game.system.version);
    let (owner, id, from) = (user.id.clone(), stored.id.clone(), stored.draft.revision);
    let now = worlds.now();
    on_users(worlds, move |_, store| {
        if store.save_draft(&owner, &id, from, &changed, now)? {
            Ok(())
        } else {
            Err(changed_elsewhere())
        }
    })
    .await?;
    Ok(Json(shown))
}

/// A draft in a list. `available` is false if its game system has left the
/// server, and then it cannot be opened, and is kept.
#[derive(Serialize)]
struct DraftEntry {
    id: String,
    system: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    character: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<String>,
    available: bool,
    /// The name of the character it edits, if it is an edit.
    #[serde(skip_serializing_if = "Option::is_none")]
    editing: Option<String>,
    /// The library character it edits, by id, so a client can show the edit
    /// with it, not as a second character; none for one seated in a world.
    #[serde(skip_serializing_if = "Option::is_none")]
    edits: Option<String>,
    /// The design it is made for, by id, if it is for one (see For a design in
    /// docs/page/making-a-character.md): it is the workshop's, not the library's.
    #[serde(skip_serializing_if = "Option::is_none")]
    design: Option<String>,
    /// The world whose seat's character it edits, for a level gained or an
    /// edit in play.
    #[serde(skip_serializing_if = "Option::is_none")]
    world: Option<String>,
    /// An edit sent to the GM, and waiting.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    requested: bool,
}

pub(super) async fn list_drafts(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let mut out = Vec::new();
        for stored in users(&worlds)?.drafts(&user.id)? {
            let view = worlds
                .draft_definitions(&stored.draft.system, &stored.draft.layers)
                .ok()
                .and_then(|game| draft::view(&game, &stored.draft).ok());
            let at = view
                .as_ref()
                .and_then(|v| v.steps.iter().rfind(|s| s.reached))
                .map(|s| s.label.clone());
            out.push(DraftEntry {
                design: stored.draft.design.as_ref().map(|f| f.design.clone()),
                editing: stored.draft.editing.as_ref().map(|e| e.name.clone()),
                edits: stored
                    .draft
                    .editing
                    .as_ref()
                    .filter(|e| e.world.is_none())
                    .map(|e| e.character.clone()),
                world: stored.draft.editing.as_ref().and_then(|e| e.world.clone()),
                requested: stored.draft.editing.as_ref().is_some_and(|e| e.requested),
                id: stored.id,
                system: stored.draft.system,
                available: view.is_some(),
                name: view.as_ref().map(|v| v.name.clone()),
                character: view.and_then(|v| v.character),
                at,
            });
        }
        Ok(Json(json!({ "drafts": out })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewDraft {
    system: String,
    /// Content Layers to make it with, by id, under any scenario, e.g. a
    /// table's homebrew species (see Content Layers in docs/dsl/content-layers.md).
    #[serde(default)]
    layers: Vec<String>,
    /// The world whose seat it is for: it is worked out by that world's own
    /// game, with its house rules, so its scenario's rules reach it (see
    /// Characters fitting a scenario in docs/dsl/scenarios.md). Not with
    /// `layers`, which the world gives.
    #[serde(default)]
    world: Option<String>,
}

pub(super) async fn create_draft(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(body): Sent<NewDraft>,
) -> Result<impl IntoResponse, ApiError> {
    let id = new_character_id()?;
    let seed_bytes = new_character_id()?;
    // A character for a seat is worked out by its world's game
    let in_world = match &body.world {
        Some(_) if !body.layers.is_empty() => {
            return Err(ApiError::bad_request(
                "a draft for a world has the world's house rules: give `world` or `layers`, not both"
                    .to_string(),
            ));
        }
        Some(world) => Some(super::edits::world_game(&worlds, &user, world).await?),
        None => None,
    };
    let (game, made) = {
        let (worlds, user) = (Arc::clone(&worlds), user.clone());
        blocking(move || {
            let (game, layers) = match in_world {
                Some(game) => {
                    if game.system.id != body.system {
                        return Err(ApiError::unprocessable(format!(
                            "that world plays {}, not {}",
                            game.system.id, body.system
                        )));
                    }
                    // The house rules under its scenario, as the world has them
                    let layers: Vec<String> = game
                        .layers
                        .iter()
                        .filter(|l| !l.over)
                        .map(|l| l.id.clone())
                        .collect();
                    (game, layers)
                }
                None => {
                    // A GM's own, made in the workshop, kept to be loaded by its id
                    worlds.resolve_layers(Some(&user), &body.layers)?;
                    layers_for_any_scenario(&worlds, &body.layers)?;
                    let game = worlds.draft_definitions(&body.system, &body.layers)?;
                    (game, body.layers.clone())
                }
            };
            if game.choice_process.is_none() {
                return Err(ApiError::unprocessable(format!(
                    "{} has no character creation",
                    game.system.name
                )));
            }
            // The operating system's, as a draft belongs to no world yet (see
            // Drafts in docs/engine/characters.md). What is rolled comes from this alone.
            let seed = u64::from_str_radix(&seed_bytes[..16], 16)
                .map_err(|e| ApiError::failed(e.to_string()))?;
            let mut made = draft::new_draft(&game, seed).map_err(from_draft)?;
            made.layers = layers;
            made.world.clone_from(&body.world);
            Ok((game, made))
        })
        .await?
    };
    // Worked out before it is kept, so a draft which cannot be shown is
    // not left in the library.
    let shown = answer(&worlds, &user, &game, id.clone(), &made).await?;
    let (kept, owner) = (id.clone(), user.clone());
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let now = worlds.now();
        sign_in
            .remember(&owner, now)
            .map_err(|e| ApiError::from(UsersError(e)))?;
        super::quotas::room_before_a_world(&worlds, &owner)?;
        if !sign_in
            .users()
            .add_draft_within(&owner.id, &kept, &made, now, MAX_DRAFTS)?
        {
            return Err(too_many_drafts());
        }
        Ok(())
    })
    .await?;
    Ok((StatusCode::CREATED, Json(shown)))
}

pub(super) async fn read_draft(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<DraftAnswer> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    answer(&worlds, &user, &game, stored.id, &stored.draft)
        .await
        .map(Json)
}

/// How a value on a draft's sheet was worked out (see Explain in docs/engine/explain.md).
pub(super) async fn explain_draft(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, attribute)): PathOf<(String, String)>,
    Session(user): Session,
) -> Answer<charming_rpg_engine::explain::Explanation> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    blocking(move || {
        draft::explain(&game, &stored.draft, &attribute)
            .map(Json)
            .map_err(from_draft)
    })
    .await
}

pub(super) async fn remove_draft(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        if users(&worlds)?.remove_draft(&user.id, &id)? {
            Ok(Json(json!({ "removed": id })))
        } else {
            Err(no_such_draft(&id))
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OptionsQuery {
    group: Option<String>,
    q: Option<String>,
    page: Option<usize>,
}

pub(super) async fn step_options(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, step)): PathOf<(String, String)>,
    Session(user): Session,
    Queried(query): Queried<OptionsQuery>,
) -> Answer<OptionsPage> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    blocking(move || {
        let page = draft::options(
            &game,
            &stored.draft,
            &step,
            query.group.as_deref(),
            query.q.as_deref(),
            query.page.unwrap_or(1),
        );
        page.map(Json).map_err(from_draft)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Chosen {
    revision: u64,
    choice: Request,
    /// The player has been told what the choice takes off, and goes on.
    #[serde(default)]
    confirm: bool,
}

/// Makes or replaces a step's choice.
pub(super) async fn choose(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, step)): PathOf<(String, String)>,
    Session(user): Session,
    Sent(body): Sent<Chosen>,
) -> Answer<DraftAnswer> {
    if let Request::Text { text } = &body.choice
        && !storable(text)
    {
        return Err(ApiError::bad_request(
            "that text has a character which cannot be kept".to_string(),
        ));
    }
    let (stored, game) = load(&worlds, &user, &id).await?;
    let (owner, held) = (user.id.clone(), Arc::clone(&worlds));
    let (stored, game, changed) = blocking(move || {
        check_revision(&stored, body.revision)?;
        super::edits::refuse_waiting(&stored.draft)?;
        // A portrait is one of the player's own pictures, or one of the
        // game's own, which the engine checks the step offers
        if let Request::Picture { asset: Some(asset) } = &body.choice
            && super::assets::game_picture(asset).is_none()
        {
            super::assets::own_picture(&held, &owner, asset)?;
        }
        // A choice which would take others off is asked about first: the
        // player says whether to go on (see Changing your mind in docs/engine/characters.md)
        if !body.confirm {
            let taken =
                draft::takes_off(&game, &stored.draft, &step, &body.choice).map_err(from_draft)?;
            if !taken.is_empty() {
                return Err(takes_off(&taken));
            }
        }
        let mut changed = stored.draft.clone();
        draft::choose(&game, &mut changed, &step, &body.choice).map_err(from_draft)?;
        Ok((stored, game, changed))
    })
    .await?;
    save(&worlds, &user, &game, &stored, changed).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LevelAsk {
    revision: u64,
}

/// Adds a level to a character being made, once its draft has nothing to
/// put right: the draft becomes the level's, on top of what was chosen, and
/// finishing makes the character with each level (see Made at a higher level in docs/engine/characters.md).
pub(super) async fn add_level(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(body): Sent<LevelAsk>,
) -> Answer<DraftAnswer> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    let (stored, game, level) = blocking(move || {
        check_revision(&stored, body.revision)?;
        if stored.draft.editing.is_some() {
            return Err(ApiError::conflict(
                "this is an edit of a character made already, which gains a level by its own"
                    .to_string(),
            ));
        }
        if game.advancement.is_none() {
            return Err(ApiError::unprocessable(format!(
                "{} has no levels to gain",
                game.system.name
            )));
        }
        let view = draft::view(&game, &stored.draft).map_err(from_draft)?;
        // Not where its scenario starts its characters, which a level meets
        if let Some(first) = view.problems.iter().find(|p| !p.level) {
            return Err(ApiError::unprocessable(format!(
                "Put this right before adding a level: {}",
                first.text
            )));
        }
        let mut level =
            draft::new_level(&game, &edit::made_from(&stored.draft)).map_err(from_draft)?;
        level.revision = stored.draft.revision + 1;
        Ok((stored, game, level))
    })
    .await?;
    save(&worlds, &user, &game, &stored, level).await
}

/// The player goes to a step. Only one they can reach, so the order of the
/// steps holds for a client which ignores the page.
pub(super) async fn reach(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, step)): PathOf<(String, String)>,
    Session(user): Session,
) -> Answer<DraftAnswer> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    let (stored, game, changed) = blocking(move || {
        let mut changed = stored.draft.clone();
        draft::reach(&game, &mut changed, &step).map_err(from_draft)?;
        if changed == stored.draft {
            return Ok((stored, game, None));
        }
        changed.revision += 1;
        Ok((stored, game, Some(changed)))
    })
    .await?;
    match changed {
        Some(changed) => save(&worlds, &user, &game, &stored, changed).await,
        None => answer(&worlds, &user, &game, stored.id, &stored.draft)
            .await
            .map(Json),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RollRequest {
    revision: u64,
    #[serde(default)]
    keep: bool,
}

/// Rolls a step's dice, if they are due. The revision is checked before the
/// generator moves, so two tabs cannot both roll.
pub(super) async fn roll(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, step)): PathOf<(String, String)>,
    Session(user): Session,
    Sent(body): Sent<RollRequest>,
) -> Answer<DraftAnswer> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    let (stored, game, changed) = blocking(move || {
        check_revision(&stored, body.revision)?;
        super::edits::refuse_waiting(&stored.draft)?;
        let mut changed = stored.draft.clone();
        draft::roll(&game, &mut changed, &step, body.keep).map_err(from_draft)?;
        Ok((stored, game, changed))
    })
    .await?;
    save(&worlds, &user, &game, &stored, changed).await
}

/// A draft becomes a character in the library. The server checks everything
/// again, whatever the page said. An edit is applied to its character
/// instead (see Editing a character in play in docs/engine/characters.md).
pub(super) async fn finish(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Result<axum::response::Response, ApiError> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    // One made for a design goes into it (see For a design in docs/page/making-a-character.md)
    if stored.draft.design.is_some() {
        return super::characters::finish_into_design(worlds, user, stored, game).await;
    }
    let new_id = new_character_id()?;
    if let Some(editing) = &stored.draft.editing {
        super::edits::refuse_waiting(&stored.draft)?;
        if editing.world.is_some() {
            let (status, done) =
                super::edits::finish_in_world(&worlds, &user, &game, &stored).await?;
            let done = charming_rpg_dsl::wire::to_value(done)
                .map_err(|e| ApiError::failed(e.to_string()))?;
            return Ok((status, Json(done)).into_response());
        }
        let edited = blocking(move || {
            let edited = super::edits::apply_in_library(&worlds, &user, &game, &stored)?;
            charming_rpg_dsl::wire::to_value(edited).map_err(|e| ApiError::failed(e.to_string()))
        })
        .await?;
        return Ok((StatusCode::OK, Json(edited)).into_response());
    }
    let (status, character) = blocking(move || {
        super::quotas::not_too_fast(&worlds, &user)?;
        super::quotas::room_for_a_character(&worlds, &user, false)?;
        let done = draft::finish(&game, &stored.draft).map_err(from_draft)?;
        // Its portrait, if the picture is still its owner's
        let portrait = done.portrait.clone().filter(|id| {
            super::assets::game_picture(id).is_some()
                || super::assets::own_picture(&worlds, &user.id, id).is_ok()
        });
        let made_from = edit::made_from(&stored.draft)
            .without_pictures()
            .without_world();
        let now = worlds.now();
        let character = made_character(new_id, &game, done, made_from, portrait, now)?;
        let revision = stored.draft.revision;
        if users(&worlds)?.finish_draft(&user.id, &id, revision, &character)? {
            let character = charming_rpg_dsl::wire::to_value(character)
                .map_err(|e| ApiError::failed(e.to_string()))?;
            Ok((StatusCode::CREATED, character))
        } else {
            Err(changed_elsewhere())
        }
    })
    .await?;
    Ok((status, Json(character)).into_response())
}

/// What the browser's module needs to work out a draft: the game system, cut
/// down, with no scenario. It changes only with the game system. It is
/// gzipped for a browser which accepts it, as every one does: a big game
/// system is several megabytes of JSON, and a tenth of that gzipped.
/// The Content Layers the module's game system is made with, by id, each
/// after a comma: `?layers=house_rules`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RulesQuery {
    #[serde(default)]
    layers: Option<String>,
    /// Instead of layers: the rules of a world the user is in, its scenario's
    /// too (see Characters fitting a scenario in docs/dsl/scenarios.md).
    #[serde(default)]
    world: Option<String>,
}

/// Each layer is one a draft may be made with: one for any scenario, not
/// one scenario's alone.
fn layers_for_any_scenario(worlds: &Worlds, layers: &[String]) -> Result<(), ApiError> {
    for id in layers {
        if let Some(scenario) = worlds.layer_header(id).and_then(|h| h.scenario) {
            return Err(ApiError::unprocessable(format!(
                "layer `{id}` is for scenario `{scenario}` alone, so a character in a library cannot be made with it"
            )));
        }
    }
    Ok(())
}

pub(super) async fn creation_rules(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    PathOf(system): PathOf<String>,
    Session(user): Session,
    query: Result<axum::extract::Query<RulesQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, ApiError> {
    let axum::extract::Query(query) = query?;
    let layers: Vec<String> = query
        .layers
        .iter()
        .flat_map(|l| l.split(','))
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    let gzip = headers
        .get_all(axum::http::header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(crate::web::accepts_gzip);
    let asked_for = |tag: &str| {
        headers
            .get_all(axum::http::header::IF_NONE_MATCH)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|t| t.trim() == tag)
    };
    let rules = match query.world {
        Some(world) => {
            if !layers.is_empty() {
                return Err(ApiError::bad_request(
                    "a world has its own house rules: give `world` or `layers`, not both"
                        .to_string(),
                ));
            }
            let game = super::edits::world_game(&worlds, &user, &world).await?;
            if game.system.id != system {
                return Err(ApiError::unprocessable(format!(
                    "that world plays {}, not {system}",
                    game.system.id
                )));
            }
            blocking(move || Ok(worlds.creation_rules_of(game)?)).await?
        }
        None => {
            blocking(move || {
                worlds.resolve_layers(Some(&user), &layers)?;
                Ok(worlds.creation_rules(&system, &layers)?)
            })
            .await?
        }
    };
    Ok(rules_answer(&rules, gzip, asked_for(&rules.tag)))
}

/// The module's rules as an answer: gzipped if the client accepts it, and
/// checked each time by their `ETag`, so a browser which has them is told
/// so (`304`), and fetches them again only when the game system changes.
fn rules_answer(rules: &crate::worlds::CreationRules, gzip: bool, has_them: bool) -> Response {
    use axum::http::header::{CACHE_CONTROL, CONTENT_ENCODING, CONTENT_TYPE, ETAG, VARY};
    let common = [
        (VARY, "accept-encoding".to_string()),
        // Kept by the browser alone, as it needs a session
        (CACHE_CONTROL, "private, no-cache".to_string()),
        (ETAG, rules.tag.clone()),
    ];
    if has_them {
        return (StatusCode::NOT_MODIFIED, common).into_response();
    }
    if gzip {
        (
            common,
            [
                (CONTENT_TYPE, "application/json"),
                (CONTENT_ENCODING, "gzip"),
            ],
            rules.gzipped.clone(),
        )
            .into_response()
    } else {
        (
            common,
            [(CONTENT_TYPE, "application/json")],
            rules.json.clone(),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SheetQuery {
    /// As finishing would leave it, for Review.
    #[serde(default)]
    finished: bool,
}

/// A page of the sheet beside the steps, the first the process shows if it
/// does not say (see The sheet in character creation in docs/engine/sheets.md).
pub(super) async fn draft_sheet(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Queried(query): Queried<SheetQuery>,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    sheet_of(worlds, user, id, None, query).await
}

pub(super) async fn draft_sheet_page(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, page)): PathOf<(String, String)>,
    Session(user): Session,
    Queried(query): Queried<SheetQuery>,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    sheet_of(worlds, user, id, Some(page), query).await
}

async fn sheet_of(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
    page: Option<String>,
    SheetQuery { finished }: SheetQuery,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    // An edit's Review shows the character as it is, with the change
    // applied, so a player sees their real Life (see Editing on the page in
    // docs/page/editing-a-character.md).
    let after = if finished {
        super::edits::as_it_would_be(&worlds, &user, &game, &stored.draft).await?
    } else {
        None
    };
    blocking(move || {
        if let Some(after) = after {
            return draft::finished_sheet(&game, &after, page.as_deref())
                .map(Json)
                .map_err(from_draft);
        }
        draft::sheet(&game, &stored.draft, page.as_deref(), finished)
            .map(Json)
            .map_err(from_draft)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SheetPreview {
    step: String,
    choice: Request,
    #[serde(default)]
    page: Option<String>,
}

/// What a choice would make of a page of the sheet, each value it changes
/// marked with what it was. Nothing is changed.
pub(super) async fn draft_sheet_preview(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(body): Sent<SheetPreview>,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    blocking(move || {
        draft::preview_sheet(
            &game,
            &stored.draft,
            &body.step,
            &body.choice,
            body.page.as_deref(),
        )
        .map(Json)
        .map_err(from_draft)
    })
    .await
}

/// A character in the library, on its game system's sheet, read only.
/// A library character as its game's creation finished it, to show on its
/// sheet: `None` if the game makes none, so has no sheet for it.
pub(super) fn as_finished(game: &GameDefinition, character: Character) -> Option<draft::Finished> {
    let entity_type = character
        .entity_type
        .or_else(|| game.choice_process.as_ref().map(|p| p.creates.clone()))?;
    Some(draft::Finished {
        name: character.name,
        entity_type,
        attributes: character.attributes,
        items: character.items,
        portrait: None,
    })
}

pub(super) async fn character_sheet(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, page)): PathOf<(String, String)>,
    Session(user): Session,
) -> Answer<charming_rpg_engine::sheet::SheetModel> {
    let w = Arc::clone(&worlds);
    let (character, place) = blocking(move || {
        let store = users(&w)?;
        let character = store
            .character(&user.id, &id)?
            .ok_or_else(|| super::library::no_such_character(&id))?;
        let place = store
            .placement(&id)?
            .filter(|p| p.owner == user.id && p.seated);
        Ok((character, place))
    })
    .await?;
    // In a world, what its player writes is the world's copy's
    let character = match place {
        Some(place) => super::library::as_played_in(&worlds, place, character).await,
        None => character,
    };
    blocking(move || library_sheet(&worlds, character, &page).map(Json)).await
}

/// A library character on its game's sheet, at `page`, or its first for
/// `-`.
pub(super) fn library_sheet(
    worlds: &Worlds,
    character: Character,
    page: &str,
) -> Result<charming_rpg_engine::sheet::SheetModel, ApiError> {
    let made_with = super::library::layers_of(&character);
    let game = worlds.draft_definitions(&character.system, &made_with)?;
    let finished = as_finished(&game, character).ok_or_else(|| {
        ApiError::not_found(format!(
            "{} has no sheet for its characters",
            game.system.name
        ))
    })?;
    let page = (page != "-").then_some(page);
    draft::finished_sheet(&game, &finished, page).map_err(from_draft)
}
