//! Editing a finished character (see Editing a character in play in docs/engine/characters.md). An edit is a draft, kept with
//! the user's drafts, and worked out by `charming_rpg_engine::edit`. This starts
//! one, says what it would change, and applies it.

use std::sync::Arc;

use super::Json;
use super::extract::{Keeper, PathOf, Session, WorldRole};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{Draft, DraftError};
use charming_rpg_engine::edit::{self, Change, Current, Editing, Keep};
use charming_rpg_storage::{AppliedEdit, Character, StoredDraft, UserStore};
use serde::{Deserialize, Serialize};

use super::drafts::{
    DraftAnswer, MAX_DRAFTS, answer, changed_elsewhere, from_draft, load, on_users,
    too_many_drafts, users,
};
use super::library::{check_attributes, check_character_name, new_character_id, no_such_character};
use super::members::tell_seats;
use super::offers::{already_placed, placed_since};
use super::{ApiError, NO_NAME, Sent, blocking, read_world, seat_by_key, seat_named};
use crate::signin::User;
use crate::worlds::Worlds;

/// The game a world plays, for a member of it who makes a character for one
/// of its seats (see Characters fitting a scenario in docs/dsl/scenarios.md).
pub(super) async fn world_game(
    worlds: &Arc<Worlds>,
    user: &User,
    world: &str,
) -> Result<Arc<GameDefinition>, ApiError> {
    let (w, u, id) = (Arc::clone(worlds), user.clone(), world.to_string());
    let role = blocking(move || Ok(w.member_role(&id, &u)?)).await?;
    if role.is_none() {
        return Err(ApiError::forbidden(format!(
            "you are not a member of world `{world}`, so you cannot make a character for it"
        )));
    }
    read_world(worlds, world, |g| Ok(g.shared_definition())).await
}

/// What a draft which is an edit says of it, beside the draft.
#[derive(Debug, Serialize)]
pub(super) struct EditingAnswer {
    /// The character: its id in the library, or its seat in a world.
    character: String,
    name: String,
    /// `library`, or `world`.
    place: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    world: Option<String>,
    /// What it would change now. None, with `problem`, if that cannot be
    /// worked out, e.g. as the character has gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<Change>,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
    /// Finishing applies it at once; otherwise it goes to the GM.
    applies: bool,
    /// Sent to the GM, and waiting.
    requested: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sent_back: Option<String>,
}

/// The character an edit changes, as it is now. None for a world's
/// character whose seat its user no longer holds: whoever is in it now is
/// not theirs to read.
pub(super) async fn current(
    worlds: &Arc<Worlds>,
    user: &User,
    draft: &Draft,
) -> Result<Option<Current>, ApiError> {
    let Some(editing) = &draft.editing else {
        return Ok(None);
    };
    if let Some(world) = &editing.world {
        if !holds_seat(worlds, world, &user.id, editing).await? {
            return Ok(None);
        }
        let key = editing.character.clone();
        return read_world(worlds, world, move |g| {
            Ok(seat_by_key(g, &key).map(|id| g.current_character(id)))
        })
        .await;
    }
    let (owner, id) = (user.id.clone(), editing.character.clone());
    on_users(worlds, move |_, store| {
        Ok(store.character(&owner, &id)?.map(|c| Current {
            name: c.name,
            attributes: c.attributes,
            items: c.items,
        }))
    })
    .await
}

/// The game system a draft is worked out by: the world's, for an edit of a
/// seated character, or the newest on the server (see Starting an edit in
/// docs/engine/characters.md).
pub(super) async fn game_of(
    worlds: &Arc<Worlds>,
    draft: &Draft,
) -> Result<Arc<GameDefinition>, ApiError> {
    if let Some(world) = draft.editing.as_ref().and_then(|e| e.world.clone()) {
        return read_world(worlds, &world, |g| Ok(g.shared_definition())).await;
    }
    // A character made for a world's seat is worked out by its game, so its
    // scenario's rules and patches reach it; if the world has gone, it is a
    // library character's draft as any (see Characters fitting a scenario in
    // docs/dsl/scenarios.md)
    if let Some(world) = &draft.world
        && let Ok(game) = read_world(worlds, world, |g| Ok(g.shared_definition())).await
    {
        return Ok(game);
    }
    let (w, system, layers) = (
        Arc::clone(worlds),
        draft.system.clone(),
        draft.layers.clone(),
    );
    blocking(move || Ok(w.draft_definitions(&system, &layers)?)).await
}

/// What a draft's answer says of the edit it is, if it is one.
///
/// `now` is the character as `current` read it.
pub(super) fn editing_answer(
    game: &GameDefinition,
    draft: &Draft,
    now: Option<Current>,
) -> Result<Option<EditingAnswer>, ApiError> {
    let Some(editing) = &draft.editing else {
        return Ok(None);
    };
    let (change, problem) = match now {
        None => (
            None,
            Some(format!("{} is no longer there to edit", editing.name)),
        ),
        Some(now) => match edit::change(game, draft, &now) {
            Ok(c) => (Some(c), None),
            Err(DraftError::Refused(m)) => (None, Some(m)),
            Err(e) => return Err(from_draft(e)),
        },
    };
    let applies = editing.world.is_none() || !change.as_ref().is_some_and(|c| c.needs_gm);
    Ok(Some(EditingAnswer {
        character: editing.character.clone(),
        name: editing.name.clone(),
        place: if editing.world.is_some() {
            "world"
        } else {
            "library"
        },
        world: editing.world.clone(),
        change,
        problem,
        applies,
        requested: editing.requested,
        sent_back: editing.sent_back.clone(),
    }))
}

/// The character an edit changes, with the change applied, on a copy. None
/// if the draft is not an edit, or the change cannot be worked out.
pub(super) async fn as_it_would_be(
    worlds: &Arc<Worlds>,
    user: &User,
    game: &Arc<GameDefinition>,
    draft: &Draft,
) -> Result<Option<charming_rpg_engine::draft::Finished>, ApiError> {
    if game.choice_process.is_none() {
        return Ok(None);
    }
    let Some(now) = current(worlds, user, draft).await? else {
        return Ok(None);
    };
    let (game, draft) = (Arc::clone(game), draft.clone());
    blocking(move || {
        let Some(process) = &game.choice_process else {
            return Ok(None);
        };
        let Ok(change) = edit::change(&game, &draft, &now) else {
            return Ok(None);
        };
        let after = edit::apply(&change, &now);
        Ok(Some(charming_rpg_engine::draft::Finished {
            name: after.name,
            entity_type: process.creates.clone(),
            attributes: after.attributes,
            items: after.items,
            portrait: None,
        }))
    })
    .await
}

/// A draft waiting for the GM cannot change until the player takes it back.
pub(super) fn refuse_waiting(draft: &Draft) -> Result<(), ApiError> {
    if draft.editing.as_ref().is_some_and(|e| e.requested) {
        return Err(ApiError::conflict(
            "this edit is waiting for the GM; take it back to change it".to_string(),
        ));
    }
    Ok(())
}

/// The user's edit of this character, if they have one.
fn edit_of(
    store: &dyn UserStore,
    owner: &str,
    character: &str,
    world: Option<&str>,
) -> Result<Option<StoredDraft>, ApiError> {
    Ok(store.drafts(owner)?.into_iter().find(|d| {
        d.draft
            .editing
            .as_ref()
            .is_some_and(|e| e.character == character && e.world.as_deref() == world)
    }))
}

/// What a change to a finished character starts as: an edit of its choices
/// (see Editing a character in play in docs/engine/characters.md), or a level gained, one revised by its place among those
/// gained from 0, or the last taken back (see Advancement in docs/engine/characters.md). Each is a draft
/// with `editing`, finished as any edit is.
#[derive(Clone, Copy)]
pub(super) enum Start {
    Edit,
    Gain,
    Revise(usize),
    TakeBack,
}

impl Start {
    /// The process it runs, which the game must have.
    fn check(self, game: &GameDefinition) -> Result<(), ApiError> {
        match self {
            Start::Edit if game.choice_process.is_none() => Err(ApiError::unprocessable(format!(
                "{} has no character creation",
                game.system.name
            ))),
            Start::Gain | Start::Revise(_) | Start::TakeBack if game.advancement.is_none() => Err(
                ApiError::unprocessable(format!("{} has no levels to gain", game.system.name)),
            ),
            _ => Ok(()),
        }
    }

    fn draft(
        self,
        game: &GameDefinition,
        made_from: &Draft,
        character: &str,
        name: &str,
        world: Option<&str>,
    ) -> Result<Draft, ApiError> {
        match self {
            Start::Edit => Ok(edit::start(game, made_from, character, name, world)),
            Start::Gain => edit::start_level(game, made_from, character, name, world),
            Start::Revise(i) => edit::start_level_edit(game, made_from, i, character, name, world),
            Start::TakeBack => edit::take_back_level(game, made_from, character, name, world),
        }
        .map_err(from_draft)
    }
}

/// Starts an edit of a library character, or gives the one there is.
pub(super) async fn edit_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_character(worlds, user, id, Start::Edit).await
}

/// Starts a change to a library character, or gives the edit there is: a
/// character has one change at a time.
pub(super) async fn start_on_character(
    worlds: Arc<Worlds>,
    user: User,
    id: String,
    start: Start,
) -> Result<(StatusCode, Json<DraftAnswer>), ApiError> {
    let draft_id = new_character_id()?;
    let (status, id, game, draft) = {
        let (worlds, user) = (Arc::clone(&worlds), user.clone());
        blocking(move || {
            let store = users(&worlds)?;
            let character = store
                .character(&user.id, &id)?
                .ok_or_else(|| no_such_character(&id))?;
            if let Some(found) = edit_of(store, &user.id, &id, None)? {
                let game = worlds.draft_definitions(&found.draft.system, &found.draft.layers)?;
                return Ok((StatusCode::OK, found.id, game, found.draft));
            }
            // The world's copy is the one being played (see In the library in
            // docs/engine/characters.md).
            if let Some(place) = store.placement(&id)? {
                return Err(already_placed(&character.name, &place));
            }
            let Some(made_from) = &character.made_from else {
                return Err(ApiError::conflict(format!(
                    "{} was not made by choices, so there are none to change",
                    character.name
                )));
            };
            let made_with = super::library::layers_of(&character);
            let game = worlds.draft_definitions(&character.system, &made_with)?;
            start.check(&game)?;
            let draft = start.draft(&game, made_from, &id, &character.name, None)?;
            if !store.add_draft_within(&user.id, &draft_id, &draft, worlds.now(), MAX_DRAFTS)? {
                return Err(too_many_drafts());
            }
            Ok((StatusCode::CREATED, draft_id, game, draft))
        })
        .await?
    };
    let shown = answer(&worlds, &user, &game, id, &draft).await?;
    Ok((status, Json(shown)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClashAnswer {
    revision: u64,
    keep: Keep,
}

/// Answers a clash: which value an attribute play has changed keeps.
pub(super) async fn answer_clash(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, attribute)): PathOf<(String, String)>,
    Session(user): Session,
    Sent(body): Sent<ClashAnswer>,
) -> Result<Json<DraftAnswer>, ApiError> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    let (stored, changed) = blocking(move || {
        super::drafts::check_revision(&stored, body.revision)?;
        refuse_waiting(&stored.draft)?;
        let mut changed = stored.draft.clone();
        let Some(editing) = changed.editing.as_mut() else {
            return Err(ApiError::bad_request("this draft is not an edit"));
        };
        editing.answers.insert(attribute, body.keep);
        changed.revision += 1;
        Ok((stored, changed))
    })
    .await?;
    super::drafts::save(&worlds, &user, &game, &stored, changed).await
}

/// Applies an edit of a library character: the change, on the character as
/// it is, and the edit kept on it.
pub(super) fn apply_in_library(
    worlds: &Worlds,
    user: &User,
    game: &GameDefinition,
    stored: &StoredDraft,
) -> Result<Character, ApiError> {
    let draft = &stored.draft;
    let Some(editing) = &draft.editing else {
        return Err(ApiError::bad_request("this draft is not an edit"));
    };
    let store = users(worlds)?;
    let mut character = store
        .character(&user.id, &editing.character)?
        .ok_or_else(|| no_such_character(&editing.character))?;
    if let Some(place) = store.placement(&character.id)? {
        return Err(already_placed(&character.name, &place));
    }
    let now = Current {
        name: character.name.clone(),
        attributes: character.attributes.clone(),
        items: character.items.clone(),
    };
    let change = applicable(game, draft, &now)?;
    let after = edit::apply(&change, &now);
    check_character_name(&after.name)?;
    check_attributes(&after.attributes)?;
    let time = worlds.now();
    character.name = after.name;
    character.attributes = after.attributes;
    character.items = after.items;
    character.system_version.clone_from(&game.system.version);
    character.checked = Some(game.system.version.clone());
    character.made_from = Some(edit::made_from(draft));
    character.updated = time;
    character.edits.push(AppliedEdit {
        at: time,
        world: None,
        change,
    });
    if store.finish_edit(&user.id, &stored.id, draft.revision, &character)? {
        Ok(character)
    } else {
        let otherwise = changed_elsewhere();
        Err(placed_since(
            store,
            &character.id,
            &character.name,
            otherwise,
        ))
    }
}

/// The change, if nothing stops it, or why not.
pub(super) fn applicable(
    game: &GameDefinition,
    draft: &Draft,
    now: &Current,
) -> Result<Change, ApiError> {
    let change = edit::change(game, draft, now).map_err(from_draft)?;
    if let Some(why) = change.problems.first() {
        return Err(ApiError::unprocessable(why.clone()));
    }
    if let Some(clash) = change.clashes.iter().find(|c| c.answer.is_none()) {
        return Err(ApiError::conflict(format!(
            "{} is {} now, and the edit gives {}: say which to keep",
            clash.label, clash.now, clash.edit
        )));
    }
    if change.is_empty() {
        return Err(ApiError::conflict(
            "this edit changes nothing yet".to_string(),
        ));
    }
    Ok(change)
}

/// Who asked, as the Timeline and the GM see them.
fn who(user: &User) -> String {
    user.name
        .clone()
        .or_else(|| user.email.clone())
        .unwrap_or_else(|| "A player".to_string())
}

/// Starts an edit of the character in a seat of a world, for its player.
pub(super) async fn edit_seat(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, seat)): PathOf<(String, String)>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_seat(worlds, user, world, seat, Start::Edit).await
}

/// Starts a change to the character in a seat of a world, for its player,
/// or gives the edit there is. A level is gained only when the advancement
/// says one is due (see Advancement in docs/engine/characters.md).
pub(super) async fn start_on_seat(
    worlds: Arc<Worlds>,
    user: User,
    world: String,
    seat: String,
    start: Start,
) -> Result<(StatusCode, Json<DraftAnswer>), ApiError> {
    let gaining = matches!(start, Start::Gain);
    let (by, key, named) = (who(&user), seat.clone(), world.clone());
    let started = start_on_seat_for(Arc::clone(&worlds), user, world, seat, start).await;
    // A level which cannot start is the game's mistake, which its player is
    // told, and so is the GM, on the Timeline and in what is wrong now
    if gaining
        && let Err(e) = &started
        && e.status == StatusCode::UNPROCESSABLE_ENTITY
        && e.message.contains(super::drafts::RULES_MISTAKE)
    {
        let said = e.message.clone();
        let told = read_world(&worlds, &named, move |g| {
            if let Some(seat) = seat_by_key(g, &key) {
                let who = g.current_character(seat).name;
                g.record_errors(&[format!(
                    "{by} pressed Gain a level for {who}, and it could not start: {said}"
                )])?;
            }
            Ok(())
        })
        .await;
        // Told as far as it can be: the player has their answer either way
        if told.is_ok() {
            tell_seats(&worlds, &named).await?;
        }
    }
    started
}

async fn start_on_seat_for(
    worlds: Arc<Worlds>,
    user: User,
    world: String,
    seat: String,
    start: Start,
) -> Result<(StatusCode, Json<DraftAnswer>), ApiError> {
    let draft_id = new_character_id()?;
    let (held, found) = {
        let (worlds, user, world, seat) = (
            Arc::clone(&worlds),
            user.clone(),
            world.clone(),
            seat.clone(),
        );
        blocking(move || {
            let store = users(&worlds)?;
            let held = super::offers::seated_here(&worlds, &world, &user.id)?;
            if held.as_ref().is_none_or(|p| p.seat != seat) {
                return Err(ApiError::forbidden(format!(
                    "you have no character of your own in seat `{seat}`"
                )));
            }
            Ok((held, edit_of(store, &user.id, &seat, Some(&world))?))
        })
        .await?
    };
    if let Some(found) = found {
        let game = game_of(&worlds, &found.draft).await?;
        let shown = answer(&worlds, &user, &game, found.id, &found.draft).await?;
        return Ok((StatusCode::OK, Json(shown)));
    }
    let key = seat.clone();
    let (game, found) = read_world(&worlds, &world, move |g| {
        let id = seat_by_key(g, &key);
        let found = id.and_then(|id| {
            Some((
                g.seat_choices(id)?.made_from.clone(),
                g.current_character(id).name,
                g.level_due(id).map_err(|e| g.error_text(&e)),
            ))
        });
        Ok((g.shared_definition(), found))
    })
    .await?;
    let game = Arc::new(game);
    let (draft_id, draft) = {
        let (worlds, user, game) = (Arc::clone(&worlds), user.clone(), Arc::clone(&game));
        let (world, seat) = (world.clone(), seat.clone());
        blocking(move || {
            let Some((made_from, name, due)) = found else {
                return Err(ApiError::conflict(
                    "this character was not made by choices, so there are none to change"
                        .to_string(),
                ));
            };
            start.check(&game)?;
            // A mistake in the game's rules is said as one, not taken as "no".
            let due = due.map_err(|e| {
                ApiError::unprocessable(format!(
                    "The game's rules for levels {}: {e}",
                    super::drafts::RULES_MISTAKE
                ))
            });
            if matches!(start, Start::Gain) && !due? {
                return Err(ApiError::conflict(format!(
                    "{name} has no level due yet. The GM says when one is."
                )));
            }
            let mut draft = start.draft(&game, &made_from, &seat, &name, Some(&world))?;
            if let Some(editing) = draft.editing.as_mut() {
                editing.library = held.as_ref().map(|p| p.character.clone());
            }
            if !users(&worlds)?.add_draft_within(
                &user.id,
                &draft_id,
                &draft,
                worlds.now(),
                MAX_DRAFTS,
            )? {
                return Err(too_many_drafts());
            }
            Ok((draft_id, draft))
        })
        .await?
    };
    let shown = answer(&worlds, &user, &game, draft_id, &draft).await?;
    Ok((StatusCode::CREATED, Json(shown)))
}

/// What finishing an edit in a world did.
#[derive(Serialize)]
pub(super) struct WorldFinish {
    /// Applied at once; otherwise waiting for the GM.
    applied: bool,
    change: Change,
}

/// Finishes an edit of a seated character: applies it, if it needs no GM or
/// the GM is automatic, or sends it to the GM.
pub(super) async fn finish_in_world(
    worlds: &Arc<Worlds>,
    user: &User,
    game: &Arc<GameDefinition>,
    stored: &StoredDraft,
) -> Result<(StatusCode, WorldFinish), ApiError> {
    let Some(editing) = &stored.draft.editing else {
        return Err(ApiError::bad_request("this draft is not an edit"));
    };
    let Some(world) = editing.world.clone() else {
        return Err(ApiError::bad_request(
            "this edit is not of a world's character",
        ));
    };
    if !holds_seat(worlds, &world, &user.id, editing).await? {
        return Err(ApiError::conflict(format!(
            "{} is no longer yours to edit in this world",
            editing.name
        )));
    }
    let now = current(worlds, user, &stored.draft)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("{} has gone", editing.name)))?;
    let (g, d) = (Arc::clone(game), stored.draft.clone());
    let change = blocking(move || applicable(&g, &d, &now)).await?;
    let automatic = read_world(worlds, &world, |g| {
        Ok(charming_rpg_engine::gm_mode(g.definition(), g.world())
            == charming_rpg_dsl::model::GmMode::Auto)
    })
    .await?;
    if change.needs_gm && !automatic {
        let mut waiting = stored.draft.clone();
        if let Some(e) = waiting.editing.as_mut() {
            e.requested = true;
            e.sent_back = None;
        }
        waiting.revision += 1;
        let (owner, id, from) = (user.id.clone(), stored.id.clone(), stored.draft.revision);
        let at = worlds.now();
        on_users(worlds, move |_, store| {
            if store.save_draft(&owner, &id, from, &waiting, at)? {
                Ok(())
            } else {
                Err(changed_elsewhere())
            }
        })
        .await?;
        return Ok((
            StatusCode::ACCEPTED,
            WorldFinish {
                applied: false,
                change,
            },
        ));
    }
    let change = apply_in_world(worlds, &user.id, &who(user), game, stored, false).await?;
    Ok((
        StatusCode::OK,
        WorldFinish {
            applied: true,
            change,
        },
    ))
}

/// Whether `owner` has their character in `seat` of `world` now.
async fn holds_seat(
    worlds: &Arc<Worlds>,
    world: &str,
    owner: &str,
    editing: &Editing,
) -> Result<bool, ApiError> {
    let (world, owner) = (world.to_string(), owner.to_string());
    let held = on_users(worlds, move |worlds, _| {
        super::offers::seated_here(worlds, &world, &owner)
    })
    .await?;
    // The same character, not another of theirs brought into the seat since
    // (an edit started before it was kept says only the seat)
    Ok(held.is_some_and(|p| {
        p.seat == editing.character && editing.library.as_ref().is_none_or(|l| *l == p.character)
    }))
}

/// Applies an edit of a seated character as one GM edit, and the draft goes.
/// Refused by the game, it is said as the GM reads it, if `by_gm`, or else
/// as its player does.
async fn apply_in_world(
    worlds: &Arc<Worlds>,
    owner: &str,
    asked_by: &str,
    game: &Arc<GameDefinition>,
    stored: &StoredDraft,
    by_gm: bool,
) -> Result<Change, ApiError> {
    let draft = &stored.draft;
    let Some(editing) = &draft.editing else {
        return Err(ApiError::bad_request("this draft is not an edit"));
    };
    let Some(world) = editing.world.clone() else {
        return Err(ApiError::bad_request(
            "this edit is not of a world's character",
        ));
    };
    // Only while its player holds the seat: once they take their character
    // back, someone else's may be there.
    if !holds_seat(worlds, &world, owner, editing).await? {
        return Err(ApiError::conflict(format!(
            "{} is no longer in that seat, so the edit cannot be applied; send it back",
            editing.name
        )));
    }
    // Taken first, at the revision it was read at, so two tabs, or a request
    // cut short and sent again, cannot both apply it. Should the world not
    // apply it, it is put back.
    let (by, id, revision) = (owner.to_string(), stored.id.clone(), draft.revision);
    let taken = on_users(worlds, move |_, store| {
        Ok(store.take_draft(&by, &id, revision)?)
    })
    .await?;
    if !taken {
        return Err(changed_elsewhere());
    }
    // The rest runs in a task of its own, which a wait for the world ending
    // does not stop, so the draft is put back only once the world has said
    // it did not apply the edit, and never while it may still do so.
    let task = tokio::spawn(super::as_asked(apply_taken(
        Arc::clone(worlds),
        owner.to_string(),
        asked_by.to_string(),
        Arc::clone(game),
        stored.clone(),
        by_gm,
    )));
    match tokio::time::timeout(worlds.world_time(), task).await {
        Ok(Ok(done)) => done,
        Ok(Err(e)) => Err(ApiError::failed(format!(
            "the request stopped before it was answered: {e}"
        ))),
        Err(_) => Err(ApiError::unavailable(format!(
            "the world did not answer in {} seconds, so it is busy or stuck. The edit is neither lost nor applied twice: it is applied or put back when the world answers, so look at the character again in a moment, before sending it again",
            worlds.world_time().as_secs().max(1)
        ))),
    }
}

/// The part of `apply_in_world` after the draft is taken: it waits for the
/// world as long as it takes, and puts the draft back if the world did not
/// apply it.
async fn apply_taken(
    worlds: Arc<Worlds>,
    owner: String,
    asked_by: String,
    game: Arc<GameDefinition>,
    stored: StoredDraft,
    by_gm: bool,
) -> Result<Change, ApiError> {
    let (worlds, owner, asked_by, game, stored) = (&worlds, &*owner, &*asked_by, &game, &stored);
    let draft = &stored.draft;
    let Some(editing) = &draft.editing else {
        return Err(ApiError::bad_request("this draft is not an edit"));
    };
    let Some(world) = editing.world.clone() else {
        return Err(ApiError::bad_request(
            "this edit is not of a world's character",
        ));
    };
    let key = editing.character.clone();
    let name = editing.name.clone();
    let (game, draft2, asked) = (Arc::clone(game), draft.clone(), asked_by.to_string());
    let time = worlds.now();
    let named = world.clone();
    let applied = super::read_world_through(worlds, &world.clone(), move |g| {
        g.record_noted()?;
        let seat = seat_named(g, &key)?;
        // Worked out again, from the character as it is now.
        let change = applicable(&game, &draft2, &g.current_character(seat))?;
        let reason = format!("{asked}'s {name} edited: {}", change.summary());
        let applied = AppliedEdit {
            at: time,
            world: Some(world),
            change: change.clone(),
        };
        let rolls = edit::rolled(&draft2);
        match g.apply_character_edit(seat, reason, applied, edit::made_from(&draft2), &rolls)? {
            // Applied, with time passing after it
            charming_rpg_engine::Outcome::Accepted { .. }
            | charming_rpg_engine::Outcome::Passing { .. } => Ok(change),
            refused @ (charming_rpg_engine::Outcome::Rejected { .. }
            | charming_rpg_engine::Outcome::Halted { .. }) => Err(ApiError::refused(g.outcome_as(
                refused,
                if by_gm {
                    charming_rpg_engine::Viewer::gm(None)
                } else {
                    charming_rpg_engine::Viewer::player(Some(seat))
                },
            ))),
            charming_rpg_engine::Outcome::Waiting { question } => Err(ApiError::conflict(question)),
        }
    })
    .await;
    let not_applied = match applied {
        Ok(change) => return Ok(change),
        Err(why) => why,
    };
    // Halted by the game's rules as the GM applies it: it goes back to its
    // player with why, in words, as one the GM sends back does, so it
    // neither waits for an Apply which cannot work nor leaves its player not
    // knowing. A player reads why as they read any halt. One refused as a
    // Prompt waits stays, to be applied once it is answered.
    let what = if editing.gaining { "level" } else { "edit" };
    let refused = match not_applied.refused.as_deref().filter(|_| by_gm) {
        Some(charming_rpg_engine::Outcome::Halted { reason }) => Some((
            reason.clone(),
            charming_rpg_engine::HALTED_FOR_PLAYERS.to_string(),
        )),
        _ => None,
    };
    let mut kept = draft.clone();
    let sent_back = refused
        .as_ref()
        .map(|(_, to_player)| format!("the {what} could not be applied: {to_player}"));
    if let (Some(reason), Some(back)) = (&sent_back, kept.editing.as_mut()) {
        back.requested = false;
        back.sent_back = Some(reason.clone());
        kept.revision += 1;
    }
    let (by, id, at) = (owner.to_string(), stored.id.clone(), worlds.now());
    let kept_again = on_users(worlds, move |_, store| {
        Ok(store.add_draft(&by, &id, &kept, at).map_err(|e| e.0))
    })
    .await?;
    if let Err(lost) = kept_again {
        return Err(ApiError::internal(
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "{} was not edited ({}), and the edit could not be kept; make it again",
                editing.name,
                not_applied.reason()
            ),
            lost,
        ));
    }
    let (Some((to_gm, _)), Some(said)) = (refused, sent_back) else {
        return Err(not_applied);
    };
    // On the seat's Timeline for the GM, as a sent back edit is
    let key = editing.character.clone();
    read_world(worlds, &named, move |g| {
        if let Some(seat) = seat_by_key(g, &key) {
            g.record_sent_back(seat, said)?;
        }
        Ok(())
    })
    .await?;
    // Its player's windows read again, as the GM's notice of it says nothing
    tell_seats(worlds, &named).await?;
    Err(ApiError::refused(charming_rpg_engine::Outcome::Rejected {
        reason: format!(
            "{}'s {what} was not applied, and goes back to its player: {to_gm}",
            editing.name
        ),
    }))
}

/// An edit request, as the GM sees it.
#[derive(Serialize)]
pub(super) struct EditRequest {
    id: String,
    /// The seat.
    character: String,
    name: String,
    from: String,
    steps: Vec<String>,
    /// As it would apply now, or why it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<Change>,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
}

/// The edits of this world's characters waiting for the GM, with who sent
/// each, by member, then draft.
async fn requests(
    worlds: &Arc<Worlds>,
    world: &str,
) -> Result<Vec<(charming_rpg_storage::Member, StoredDraft)>, ApiError> {
    let world = world.to_string();
    on_users(worlds, move |_, store| Ok(store.requested_edits(&world)?)).await
}

fn member_name(m: &charming_rpg_storage::Member) -> String {
    m.name
        .clone()
        .or_else(|| m.email.clone())
        .unwrap_or_else(|| NO_NAME.to_string())
}

pub(super) async fn edit_requests(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Keeper>,
) -> Result<Json<Vec<EditRequest>>, ApiError> {
    Ok(Json(requests_read(&worlds, &world, None).await?))
}

/// One edit request, as the list gives it, or `404`.
pub(super) async fn edit_request(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
) -> Result<Json<EditRequest>, ApiError> {
    let found = requests_read(&worlds, &world, Some(&id)).await?;
    found
        .into_iter()
        .next()
        .map(Json)
        .ok_or_else(|| no_such_request(&id))
}

/// The edit requests, or the one `only` names, as the GM reads them.
async fn requests_read(
    worlds: &Arc<Worlds>,
    world: &str,
    only: Option<&str>,
) -> Result<Vec<EditRequest>, ApiError> {
    let mut out = Vec::new();
    for (member, stored) in requests(worlds, world).await? {
        if only.is_some_and(|id| id != stored.id) {
            continue;
        }
        let game = game_of(worlds, &stored.draft).await?;
        let Some(editing) = &stored.draft.editing else {
            continue;
        };
        let owner = User {
            id: member.id.clone(),
            email: member.email.clone(),
            name: member.name.clone(),
            admin: false,
            gm: false,
            named_gm: false,
        };
        let now = current(worlds, &owner, &stored.draft).await?;
        let (change, problem) = match now {
            None => (
                None,
                Some(format!("{} is no longer in the world", editing.name)),
            ),
            Some(now) => {
                let (game, draft) = (Arc::clone(&game), stored.draft.clone());
                match blocking(move || Ok(edit::change(&game, &draft, &now))).await? {
                    Ok(c) => (Some(c), None),
                    Err(e) => (None, Some(e.to_string())),
                }
            }
        };
        out.push(EditRequest {
            id: stored.id.clone(),
            character: editing.character.clone(),
            name: editing.name.clone(),
            from: member_name(&member),
            steps: change.as_ref().map(|c| c.steps.clone()).unwrap_or_default(),
            change,
            problem,
        });
    }
    Ok(out)
}

fn no_such_request(id: &str) -> ApiError {
    ApiError::not_found(format!("there is no edit `{id}` waiting in this world"))
}

pub(super) async fn apply_request(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
) -> Result<Json<WorldFinish>, ApiError> {
    let found = requests(&worlds, &world)
        .await?
        .into_iter()
        .find(|(_, d)| d.id == id);
    let Some((member, stored)) = found else {
        return Err(no_such_request(&id));
    };
    let game = game_of(&worlds, &stored.draft).await?;
    let change = apply_in_world(
        &worlds,
        &member.id,
        &member_name(&member),
        &game,
        &stored,
        true,
    )
    .await?;
    Ok(Json(WorldFinish {
        applied: true,
        change,
    }))
}

/// The longest reason the GM may give, as anything written is held to a size.
const MAX_REASON: usize = 500;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SendBack {
    reason: String,
}

impl SendBack {
    pub(super) fn reason(&self) -> &str {
        &self.reason
    }
}

/// Why a reason cannot be kept, if it cannot: plain text, and not too long.
pub(super) fn check_reason(reason: &str) -> Result<String, ApiError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(ApiError::bad_request(format!(
            "a reason is from 1 to {MAX_REASON} characters of plain text"
        )));
    }
    super::maps::plain_lines(reason, "a reason", MAX_REASON)
}

pub(super) async fn send_back_request(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
    Sent(body): Sent<SendBack>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let reason = check_reason(&body.reason)?;
    let found = requests(&worlds, &world)
        .await?
        .into_iter()
        .find(|(_, d)| d.id == id);
    let Some((member, stored)) = found else {
        return Err(no_such_request(&id));
    };
    let mut back = stored.draft.clone();
    let Some(editing) = back.editing.as_mut() else {
        return Err(no_such_request(&id));
    };
    editing.requested = false;
    editing.sent_back = Some(reason.clone());
    let key = editing.character.clone();
    let sent_editing = editing.clone();
    back.revision += 1;
    let (owner, draft_id, from, at) = (
        member.id.clone(),
        id.clone(),
        stored.draft.revision,
        worlds.now(),
    );
    on_users(&worlds, move |_, store| {
        if store.save_draft(&owner, &draft_id, from, &back, at)? {
            Ok(())
        } else {
            Err(changed_elsewhere())
        }
    })
    .await?;
    // Said on the seat only while its player holds it, as someone else's
    // character may be there now.
    if holds_seat(&worlds, &world, &member.id, &sent_editing).await? {
        let said = reason.clone();
        read_world(&worlds, &world, move |g| {
            g.record_noted()?;
            if let Some(seat) = seat_by_key(g, &key) {
                g.record_sent_back(seat, said)?;
            }
            Ok(())
        })
        .await?;
        tell_seats(&worlds, &world).await?;
    }
    Ok(Json(
        serde_json::json!({ "sent_back": id, "reason": reason }),
    ))
}

/// The player takes back an edit they sent, which reopens it.
pub(super) async fn take_back_request(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, id)): PathOf<(String, String)>,
    Session(user): Session,
) -> Result<Json<DraftAnswer>, ApiError> {
    let (stored, game) = load(&worlds, &user, &id).await?;
    let waiting = stored
        .draft
        .editing
        .as_ref()
        .is_some_and(|e| e.requested && e.world.as_deref() == Some(world.as_str()));
    if !waiting {
        return Err(no_such_request(&id));
    }
    let mut open = stored.draft.clone();
    if let Some(e) = open.editing.as_mut() {
        e.requested = false;
    }
    open.revision += 1;
    super::drafts::save(&worlds, &user, &game, &stored, open).await
}
