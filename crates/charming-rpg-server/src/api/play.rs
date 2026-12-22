//! Playing a world: views, actions, Prompts, turns, time and edits.

use charming_rpg_dsl::wire::Wire;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Keeper, Player, Queried, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use serde_json::json;

use charming_rpg_engine::timeline::{Answerer, EntryKind, Segment};
use charming_rpg_engine::world::{EntityId, Inputs, Value};
use charming_rpg_engine::{Choosing, Game, Outcome, ViewError, Viewer};
use charming_rpg_storage::{Role, SqliteStorage};

use super::{
    Answer, ApiError, Sent, acting, as_seat, bearer, blocking, on_world, seated, viewer_of,
};
use crate::worlds::Worlds;

/// What the game said as it ran what the GM asked of it: the messages of its
/// tick, or none if it was not accepted.
pub(super) fn messages_of(g: &Game<SqliteStorage>, outcome: &Outcome) -> Vec<String> {
    let Outcome::Accepted { tick } = outcome else {
        return Vec::new();
    };
    g.held_timeline()
        .iter()
        .filter(|e| e.tick == *tick)
        .filter_map(|e| match &e.kind {
            EntryKind::Message { message } => Some(g.render(message)),
            _ => None,
        })
        .collect()
}

pub(super) async fn summary(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<WorldSummary> {
    let me = bearer(&headers).and_then(|t| worlds.session(t));
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let keeper = role == Role::Gm
        || match me {
            Some(user) => blocking(move || Ok(w.is_creator(&id, &user)?)).await?,
            None => false,
        };
    let slug = world.clone();
    // Who holds each seat, to say who answers what waits (see Who answers in ENGINE.md)
    let (w, id) = (Arc::clone(&worlds), world.clone());
    // A users' database which is down leaves it unsaid, and fails nothing
    let holders = blocking(move || Ok(w.held(&id)?))
        .await
        .map_err(|e| tracing::warn!("who holds each seat could not be read: {e:?}"))
        .ok();
    let presence = Arc::clone(&worlds.presence);
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let seat = g
            .seat_of(viewer)
            .and_then(|id| g.world().entity(id))
            .and_then(|e| e.key.clone());
        let mut summary = g.summary_as(viewer);
        if let (Some(prompt), Some(holders)) = (&mut summary.prompt, &holders) {
            who_answers(g, prompt, (&holders.seats, &holders.names), |key| {
                presence.token_last(&slug, key).is_some()
            });
        }
        Ok(Json(WorldSummary {
            summary,
            // What its GM calls it, where the id would be shown (see A
            // world's name in SERVER.md); the id for one with no name
            name: g.storage().name().ok().flatten().unwrap_or(slug),
            next_session: g.storage().next_session().ok().flatten(),
            role,
            keeper,
            seat,
        }))
    })
    .await
}

/// Says who answers a Prompt which a seat plays or commands: its holder, by
/// name, where the world has one, or its token's player, or the GM, who plays
/// what nobody holds. What the engine does not know of who holds a seat.
fn who_answers(
    g: &Game<SqliteStorage>,
    prompt: &mut charming_rpg_engine::PromptSummary,
    held: (&BTreeMap<String, String>, &BTreeMap<String, String>),
    token_played: impl Fn(&str) -> bool,
) {
    let Some(seat) = prompt.seat else {
        return;
    };
    let Some(key) = g.world().entity(seat).and_then(|e| e.key.clone()) else {
        return;
    };
    let (seats, names) = held;
    if seats.contains_key(&key) {
        prompt.answers = "player".into();
        prompt.by = names.get(&key).cloned();
    } else if token_played(&key) {
        prompt.answers = "player".into();
    } else {
        prompt.answers = "gm".into();
    }
}

/// A world's summary, with what the person asking is in it.
#[derive(Serialize)]
pub(super) struct WorldSummary {
    #[serde(flatten)]
    pub(super) summary: charming_rpg_engine::Summary,
    /// The world's name, which its GM chose.
    pub(super) name: String,
    /// The link to where the group says when it next meets, if its GM
    /// gave one (see When the group next meets in docs/server/api-server.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) next_session: Option<String>,
    pub(super) role: Role,
    /// They look after the world: its GM, or its creator (see Who is who in a world in docs/server/roles.md).
    pub(super) keeper: bool,
    /// The key of the seat they play from, if they play one: what `GET
    /// .../seats` calls its `character`, so a client need not read every
    /// seat to find its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) seat: Option<String>,
}

/// A view a client can ask for.
#[derive(Serialize)]
pub(super) struct ViewInfo {
    pub(super) name: String,
    /// Its name as the game says it, its label or its name in words.
    pub(super) label: String,
    /// The type of entity it shows, if it is given one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) subject_type: Option<String>,
}

/// The views the person asking can see. Those with `visible` depend on who
/// is looking and at what, so are listed for the GM alone. With `subject`,
/// only those which can show that entity.
pub(super) async fn views(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<ViewQuery>,
) -> Answer<Vec<ViewInfo>> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let game = g.definition();
        // Something they cannot see is as if it were not there.
        let of = query
            .subject
            .as_deref()
            .and_then(|named| match Named::parse(named) {
                Named::Id(id) => Some(EntityId(id)),
                Named::Key(key) => g.by_key(&key),
            })
            .filter(|id| g.can_see(*id, viewer));
        let of = of.and_then(|id| g.world().entity(id));
        let fits = |v: &&charming_rpg_dsl::model::ViewDef| match (&v.subject_type, of) {
            (Some(t), Some(e)) => game.is_a(&e.entity_type, t),
            _ => true,
        };
        let list = game.views.iter().filter(fits);
        let list = list.filter(|v| role == Role::Gm || v.visible.is_none());
        Ok(Json(
            list.map(|v| ViewInfo {
                name: v.name.clone(),
                label: v
                    .label
                    .clone()
                    .unwrap_or_else(|| charming_rpg_dsl::model::spoken(&v.name)),
                subject_type: v.subject_type.clone(),
            })
            .collect(),
        ))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ViewQuery {
    /// What the view is of, by its id or key.
    pub(super) subject: Option<String>,
}

pub(super) async fn view(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, name),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Queried(query): Queried<ViewQuery>,
) -> Answer<charming_rpg_engine::ViewModel> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let seat = seated(seat)?;
        // As `look`: the player only sees what their character could, and a
        // key is found only as its id would be
        let subject = match query.subject.as_deref() {
            None => None,
            Some(named) => {
                let id = match Named::parse(named) {
                    Named::Id(id) => Some(EntityId(id)),
                    Named::Key(key) => g.by_key(&key),
                };
                match id {
                    Some(id) if role == Role::Gm || g.nearby_for(seat.character).contains(&id) => {
                        Some(id)
                    }
                    _ => {
                        return Err(ApiError::not_found(format!(
                            "there is no entity {named} here to show; `nearby` lists what there is"
                        )));
                    }
                }
            }
        };
        // A view the viewer cannot see is one which is not there.
        let viewer = viewer_of(Some(seat), role);
        let view = match g.view_for(&name, subject, viewer) {
            Ok(view) => view,
            Err(ViewError::NoView(_)) => {
                let names: Vec<String> = g
                    .definition()
                    .views
                    .iter()
                    .filter(|v| role == Role::Gm || v.visible.is_none())
                    .map(|v| format!("`{}`", v.name))
                    .collect();
                return Err(ApiError::not_found(format!(
                    "there is no view `{name}`; the views are {}",
                    names.join(", ")
                )));
            }
            Err(e) => return Err(e.into()),
        };
        // Recorded when something is next done (see Errors while running
        // in docs/engine/ticks.md).
        g.note_errors(&view.errors);
        Ok(Json(view))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ActionsQuery {
    /// Action modifiers by name, separated by commas (see Action modifiers
    /// in docs/dsl/actions.md).
    #[serde(default)]
    with: Option<String>,
}

pub(super) async fn actions(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<ActionsQuery>,
) -> Answer<serde_json::Value> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let seat = seated(seat)?;
        if seat.watching {
            return Ok(Json(json!({ "actions": [], "modifiers": [] })));
        }
        let with: Vec<String> = query
            .with
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .collect();
        // Changed by modifiers, the seat's own character's alone
        let mut actions = if with.is_empty() {
            g.seat_actions(seat.character)
        } else {
            g.actions_changed(seat.character, &with)
        };
        // A player is told what they may not take out of turn; the GM acting
        // for them may take anything
        if seat.by == Answerer::Player {
            g.mark_out_of_turn(&mut actions, seat.character);
            g.hide_errors_from_player(&mut actions);
        }
        let modifiers = g.modifiers_for(seat.character);
        Ok(Json(json!({
            "actions": Wire(&actions),
            "modifiers": modifiers,
            "ask_offers": Wire(g.ask_request_offers(Some(seat.character))),
        })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Submit {
    pub(super) action: String,
    #[serde(default)]
    pub(super) inputs: Inputs,
    /// Who takes it, if not the seat's own character: an entity it
    /// commands, by id or key (see Commanded entities in docs/dsl/maps.md).
    #[serde(default)]
    pub(super) actor: Option<Named>,
}

/// Who takes an action: the seat's own character, or what it commands,
/// which the GM may name for anything.
fn actor_of(
    g: &Game<SqliteStorage>,
    seat: super::Seat,
    actor: Option<Named>,
) -> Result<EntityId, ApiError> {
    let Some(actor) = actor else {
        return Ok(seat.character);
    };
    let viewer = if seat.by == Answerer::Gm {
        Viewer::gm(Some(seat.character))
    } else {
        Viewer::player(Some(seat.character))
    };
    let actor = found_as(g, actor, viewer)?;
    if seat.by == Answerer::Gm || g.may_act_for(seat.character, actor) {
        return Ok(actor);
    }
    Err(ApiError::forbidden(
        "your seat does not command that, so cannot act for it".to_string(),
    ))
}

pub(super) async fn submit(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(body): Sent<Submit>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let seat = acting(seat)?;
        let actor = actor_of(g, seat, body.actor)?;
        let outcome = g.submit_as(Some(actor), &body.action, &body.inputs, seat.by)?;
        Ok(Json(g.outcome_as(outcome, viewer_of(Some(seat), role))))
    })
    .await
}

/// While choosing an action's inputs: its label and reason as they stand,
/// and the next input with its options (see Several inputs in docs/dsl/actions.md). It changes nothing.
pub(super) async fn choosing(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(body): Sent<Submit>,
) -> Answer<Choosing> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let seat = acting(seat)?;
        let actor = actor_of(g, seat, body.actor)?;
        let choosing = g.choosing(actor, &body.action, &body.inputs, seat.by)?;
        // The GM is shown where a rule has an error; a player is not
        Ok(Json(if seat.by == Answerer::Player {
            choosing.for_player()
        } else {
            choosing
        }))
    })
    .await
}

pub(super) async fn prompt(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<serde_json::Value> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    // A users' database which is down leaves it unsaid, and fails nothing
    let holders = blocking(move || Ok(w.held(&id)?))
        .await
        .map_err(|e| tracing::warn!("who holds each seat could not be read: {e:?}"))
        .ok();
    let presence = Arc::clone(&worlds.presence);
    let slug = world.clone();
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        // With none waiting, `prompt` is left out, as anything missing is
        // (see How answers look in docs/API.md)
        Ok(Json(match g.summary_as(viewer).prompt {
            Some(mut prompt) => {
                if let Some(holders) = &holders {
                    who_answers(g, &mut prompt, (&holders.seats, &holders.names), |key| {
                        presence.token_last(&slug, key).is_some()
                    });
                }
                json!({ "prompt": Wire(prompt) })
            }
            None => json!({}),
        }))
    })
    .await
}

/// An entity named by its id or key, e.g. `4` or `"uugh"`.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Named {
    Id(u64),
    Key(String),
}

impl Named {
    /// An entity named in a path, a query or a header, which are text: its
    /// id, if it is a whole number, or else its key.
    pub(super) fn parse(text: &str) -> Named {
        text.parse()
            .map_or_else(|_| Named::Key(text.to_string()), Named::Id)
    }
}

/// The entity `named` names: an id as it is, for what asks for it to check,
/// or the one with the key, if there is one. The one place a name becomes
/// an entity; what the asker may know of it is for its callers to say,
/// as `found`, `found_as` and `seen_entity` do.
fn named_entity(game: &Game<SqliteStorage>, named: &Named) -> Option<EntityId> {
    match named {
        Named::Id(id) => Some(EntityId(*id)),
        Named::Key(key) => game.by_key(key),
    }
}

/// The entity `named` names, as `viewer` may know of it: a key of what they
/// cannot see is not found, as its id would not be, so a key tells nobody
/// what is hidden. An id is given as it is, for what asks for it to check.
pub(super) fn found_as(
    game: &Game<SqliteStorage>,
    named: Named,
    viewer: Viewer,
) -> Result<EntityId, ApiError> {
    let hidden =
        |id: EntityId| matches!(named, Named::Key(_)) && !viewer.gm && !game.can_see(id, viewer);
    named_entity(game, &named)
        .filter(|id| !hidden(*id))
        .ok_or_else(|| match &named {
            Named::Key(key) => ApiError::not_found(format!("there is no `{key}` you can see")),
            Named::Id(id) => ApiError::not_found(format!("there is no entity {id}")),
        })
}

/// The entity `named` names, for the GM, who may know of any: an id or a
/// key, if there is such an entity, as the API says, not the engine.
pub(super) fn found(game: &Game<SqliteStorage>, named: Named) -> Result<EntityId, ApiError> {
    named_entity(game, &named)
        .filter(|id| game.world().entity(*id).is_some())
        .ok_or_else(|| match &named {
            Named::Key(key) => ApiError::not_found(format!("there is no entity `{key}`")),
            Named::Id(id) => ApiError::not_found(format!("there is no entity {id}")),
        })
}

/// The GM's mode, as the API names it.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mode {
    Auto,
    Manual,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AnswerPrompt {
    /// The Prompt's id, from the summary.
    pub(super) prompt: u64,
    /// The answer to a reaction, or for a throw, a no to roll it by the
    /// generator.
    #[serde(default)]
    pub(super) yes: Option<bool>,
    /// What a yes chooses, for a reaction's inputs (see A choice in a reaction in docs/engine/rolls.md).
    #[serde(default)]
    pub(super) inputs: Inputs,
    /// A throw's faces, in the order of its dice (see Real dice in
    /// docs/engine/randomness.md).
    #[serde(default)]
    pub(super) faces: Option<Vec<u32>>,
    /// Rolls a throw by the generator after all, and the rest of its tick's.
    #[serde(default)]
    pub(super) generator: bool,
}

pub(super) async fn answer(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(body): Sent<AnswerPrompt>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        if role != Role::Gm && g.prompt().is_some_and(|p| p.gm) {
            return Err(ApiError::forbidden("only the GM can answer this"));
        }
        let whose = g.prompt().map(|p| p.key.actor);
        let playing = seat.filter(|s| !s.watching);
        // Its own, or that of what it commands (see Zones in docs/dsl/maps.md).
        let own = whose
            .zip(playing)
            .is_some_and(|(w, s)| g.may_act_for(s.character, w));
        let by = match role {
            Role::Gm if !own => Answerer::Gm,
            Role::Player if !own => {
                // A stale answer is the engine's to refuse.
                if let Some(actor) = whose {
                    let name = vec![Segment::Entity(actor)];
                    let who = g.render_for(&name, viewer_of(seat, role));
                    return Err(ApiError::forbidden(format!("this is {who}'s decision")));
                }
                Answerer::Player
            }
            _ => seat.map_or(Answerer::Player, |s| s.by),
        };
        let viewer = viewer_of(seat, role);
        // A number which is no longer the Prompt's is refused as stale.
        let prompt = g.prompt_seen_as(body.prompt, viewer).unwrap_or(0);
        let outcome = match (body.yes, body.faces, body.generator) {
            (Some(yes), None, false) => g.answer_prompt(prompt, yes, &body.inputs, by)?,
            (None, Some(faces), false) => g.enter_faces(prompt, &faces, by)?,
            (None, None, true) => g.roll_by_generator(prompt, by)?,
            _ => {
                return Err(ApiError::bad_request(
                    "give one of `yes`, `faces` and `\"generator\": true`",
                ));
            }
        };
        Ok(Json(g.outcome_as(outcome, viewer)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PromptQuery {
    pub(super) prompt: u64,
}

/// The GM cancels a Prompt, which answers no for the player.
pub(super) async fn cancel_prompt(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Queried(query): Queried<PromptQuery>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        Ok(Json(g.answer_prompt(
            query.prompt,
            false,
            &Inputs::new(),
            Answerer::Gm,
        )?))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AfterQuery {
    #[serde(default)]
    pub(super) after: u64,
    pub(super) limit: Option<usize>,
    /// An entity, for its journal: the Event Log about it, as the asker
    /// may read it (see The journal in docs/engine/sheets.md).
    #[serde(default)]
    pub(super) about: Option<String>,
}

/// The most entries one page of the Event Log, or a journal, holds, and how
/// many it holds if no limit is asked for.
pub(super) const LOG_PAGE: usize = super::TIMELINE_PAGE_LIMIT;

/// The limit a request asks for, from 1 to `LOG_PAGE`.
pub(super) fn log_limit(asked: Option<usize>) -> Result<Option<usize>, ApiError> {
    match asked {
        Some(0) => Err(ApiError::bad_request(format!(
            "the limit must be from 1 to {LOG_PAGE}"
        ))),
        asked => Ok(asked.map(|l| l.min(LOG_PAGE))),
    }
}

pub(super) async fn log(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<AfterQuery>,
) -> Answer<serde_json::Value> {
    let limit = log_limit(query.limit)?;
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        // A page of entries from `after`, and where the next starts; with no
        // `limit`, the newest ones, so a client which knows no better still
        // reads the end of the log.
        let (lines, next) = g.event_log_page_for(
            g.entry_seen_as(query.after, viewer),
            viewer,
            limit.unwrap_or(LOG_PAGE),
            query.limit.is_none(),
        );
        Ok(Json(super::no_nulls(json!({
            "lines": lines,
            "last_entry": g.summary_as(viewer).last_entry,
            "next": next,
        }))))
    })
    .await
}

pub(super) async fn time(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, |g| {
        let summary = g.summary_as(Viewer::everything());
        Ok(Json(super::no_nulls(json!({
            "gm": summary.gm,
            "time": summary.time,
            "request": summary.time_request,
            "passing": summary.passing,
        }))))
    })
    .await
}

/// The GM's answer to requests for time (see Time in docs/dsl/time.md).
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum TimeCommand {
    Approve {
        /// The GM has been told how much time would pass, and says to go on
        /// (see Time passing in docs/engine/time.md).
        #[serde(default)]
        confirm: bool,
    },
    Hold,
    Advance {
        amount: u64,
        /// As for `Approve`.
        #[serde(default)]
        confirm: bool,
    },
}

/// Says that more time would pass than a GM passes without being sure, with
/// how much, so the page can ask and send again (see Time passing in
/// docs/engine/time.md).
fn not_sure(g: &Game<SqliteStorage>, amount: u64, reason: String) -> ApiError {
    let mut e = ApiError::conflict(reason);
    e.more = Some((
        "not_sure",
        json!({
            "amount": amount,
            "text": g.time_amount(amount),
            "limit": charming_rpg_engine::SURE_TIME_LIMIT,
            "limit_text": g.time_amount(charming_rpg_engine::SURE_TIME_LIMIT),
        }),
    ));
    e
}

pub(super) async fn answer_time(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(command): Sent<TimeCommand>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        // More than a GM passes without being sure is asked about first
        let (amount, sure) = match command {
            TimeCommand::Approve { confirm } => (
                g.time_request().map(|r| (r.amount, g.check_request(r))),
                confirm,
            ),
            TimeCommand::Advance { amount, confirm } => {
                (Some((amount, g.check_time(amount))), confirm)
            }
            TimeCommand::Hold => (None, true),
        };
        if let Some((amount, charming_rpg_engine::TimeCheck::NotSure(reason))) = amount
            && !sure
        {
            return Err(not_sure(g, amount, reason));
        }
        Ok(Json(match command {
            TimeCommand::Approve { confirm: true } => g.approve_time_sure()?,
            TimeCommand::Approve { .. } => g.approve_time()?,
            TimeCommand::Hold => g.hold_time()?,
            TimeCommand::Advance {
                amount,
                confirm: true,
            } => g.advance_time_sure(amount)?,
            TimeCommand::Advance { amount, .. } => g.advance_time(amount)?,
        }))
    })
    .await
}

pub(super) async fn restart(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Keeper>,
) -> Answer<charming_rpg_engine::Summary> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    on_world(Arc::clone(&worlds), world.clone(), move |g| {
        g.restart()?;
        super::offers::settle(g, &w, &id)
    })
    .await?;
    // Told as whoever asked sees it: a creator who is a player is told no
    // more than any player.
    as_seat(worlds, world, &headers, role, move |g, seat| {
        Ok(Json(g.summary_as(viewer_of(seat, role))))
    })
    .await
}

/// The game system's commands, for the GM (see Commands in docs/engine/gm.md).
#[derive(Serialize)]
pub(super) struct CommandList {
    commands: Vec<charming_rpg_engine::CommandOffer>,
    /// What the GM can ask (see Asks in docs/dsl/asks.md).
    asks: Vec<charming_rpg_engine::AskOffer>,
    /// With `?fight=true` or `?party=true`, for each command, whom of the fight
    /// or the party it is offered on.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    fits: BTreeMap<String, Vec<EntityId>>,
}

/// With `for`, only those which run on that entity, for the GM's Chosen
/// (see The GM at the table in docs/page/gm-screen.md).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CommandsQuery {
    /// The entity, by its id or key.
    #[serde(rename = "for")]
    pub(super) of: Option<String>,
    /// Only those which run on every character in a seat, for the GM's
    /// Party tab (see The GM at the table in docs/page/gm-screen.md).
    #[serde(default)]
    pub(super) party: bool,
    /// Only those the game offers on a creature in a fight, with whom of
    /// those taking part each is for (see The GM at the table in docs/page/gm-screen.md).
    #[serde(default)]
    pub(super) fight: bool,
    /// Those the commands' notes are read for, by id or key, separated by
    /// commas, for a dialog which says something of each (see `note` in
    /// Commands in docs/dsl/commands.md).
    pub(super) on: Option<String>,
}

pub(super) async fn commands(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Queried(query): Queried<CommandsQuery>,
) -> Answer<CommandList> {
    on_world(worlds, world, move |g| {
        let mut commands = g.commands();
        let mut asks = g.asks();
        let mut fits = BTreeMap::new();
        // Nothing is run once the scenario has ended (the tick refuses it),
        // so nothing is offered: the GM edits the world between chapters
        if g.world().ended.is_some() {
            commands.clear();
            asks.clear();
        }
        let mut asked_of = Vec::new();
        if let Some(named) = query.of {
            let of = found(g, Named::parse(&named))?;
            asked_of.push(of);
            if g.world().entity(of).is_none() {
                return Err(ApiError::not_found(format!("there is no entity {named}")));
            }
            commands.retain(|c| g.not_offered_on(&c.command, &[of]).is_empty());
            asks.retain(|a| g.left_out_of_ask(&a.ask, &[of]).is_empty());
        }
        if query.party {
            let party = g.world().played();
            if party.is_empty() {
                commands.clear();
                asks.clear();
            }
            // For the whole party where it is for all of them, and its `when`
            // holds of any one (a rest broken off is offered once one rests)
            commands.retain(|c| {
                g.left_out_of(&c.command, &party).is_empty()
                    && g.not_offered_on(&c.command, &party).len() < party.len()
            });
            asks.retain(|a| g.left_out_of_ask(&a.ask, &party).is_empty());
            for c in &commands {
                let fit: Vec<EntityId> = party
                    .iter()
                    .copied()
                    .filter(|id| g.not_offered_on(&c.command, &[*id]).is_empty())
                    .collect();
                fits.insert(c.command.clone(), fit);
            }
        }
        if let Some(named) = &query.on {
            let mut on = Vec::new();
            for n in named.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                on.push(found(g, Named::parse(n))?);
            }
            let mut notes = g.command_notes(&on);
            for c in &mut commands {
                c.notes = notes.remove(&c.command).unwrap_or_default();
            }
            asked_of = on;
        }
        // What a parameter which reads `self` offers, for those asked about
        // (see Commands in docs/dsl/commands.md)
        if !asked_of.is_empty() {
            for c in &mut commands {
                if c.params.iter().any(|p| p.reads_self)
                    && let Some(params) = g.command_params_on(&c.command, &asked_of)
                {
                    c.params = params;
                }
            }
        }
        if query.fight {
            commands.retain(|c| c.fight);
            asks.clear();
            let taking: Vec<EntityId> = g
                .world()
                .time
                .turns
                .as_ref()
                .map(|t| t.participants.iter().map(|(id, _)| *id).collect())
                .unwrap_or_default();
            for c in &commands {
                let left_out = g.not_offered_on(&c.command, &taking);
                let fit: Vec<EntityId> = taking
                    .iter()
                    .copied()
                    .filter(|id| !left_out.contains(id))
                    .collect();
                fits.insert(c.command.clone(), fit);
            }
        }
        Ok(Json(CommandList {
            commands,
            asks,
            fits,
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CommandRequest {
    command: String,
    on: Vec<Named>,
    #[serde(default)]
    values: BTreeMap<String, Value>,
    /// Whether the GM runs it secretly (see Secret rolls in docs/engine/visibility.md).
    #[serde(default)]
    secret: bool,
}

/// What running a command did, those it was not for, and those a
/// requirement skipped, with why.
#[derive(Serialize)]
pub(super) struct CommandAnswer {
    #[serde(flatten)]
    outcome: Outcome,
    left_out: Vec<EntityId>,
    skipped: Vec<Skipped>,
    /// What it said, every line of its tick's messages, in order, as the
    /// GM reads them: "Wren gets 50 gp.", "Brannoc gets 50 gp.".
    said: Vec<String>,
}

/// One a command's requirement skipped, and its reason, as the GM reads it.
#[derive(Serialize)]
pub(super) struct Skipped {
    entity: EntityId,
    reason: String,
}

/// The GM runs a command on the entities chosen.
pub(super) async fn command(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<CommandRequest>,
) -> Answer<CommandAnswer> {
    on_world(worlds, world, move |g| {
        let on = request
            .on
            .into_iter()
            .map(|n| found(g, n))
            .collect::<Result<Vec<_>, _>>()?;
        let left_out = g.left_out_of(&request.command, &on);
        let outcome = if request.secret {
            g.run_command_secretly(&request.command, &on, request.values)?
        } else {
            g.run_command(&request.command, &on, request.values)?
        };
        let skipped = match outcome {
            Outcome::Accepted { tick } => g
                .held_timeline()
                .iter()
                .filter(|e| e.tick == tick)
                .filter_map(|e| match (&e.kind, e.target) {
                    (EntryKind::CommandSkipped { reason, .. }, Some(entity)) => Some(Skipped {
                        entity,
                        reason: g.render(reason),
                    }),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let said = messages_of(g, &outcome);
        Ok(Json(CommandAnswer {
            outcome,
            left_out,
            skipped,
            said,
        }))
    })
    .await
}

/// What the GM can undo, newest first (see Undo in docs/engine/gm.md).
#[derive(Serialize)]
pub(super) struct UndoList {
    /// The last Timeline entry, which an undo can say it expects (see `expect`).
    last_entry: u64,
    undo: Vec<charming_rpg_engine::Undoable>,
}

pub(super) async fn undoable(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<UndoList> {
    on_world(worlds, world, |g| {
        Ok(Json(UndoList {
            last_entry: g.summary().last_entry,
            undo: g.undoable()?,
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UndoRequest {
    /// The earliest tick to undo, with every tick after it.
    to: u64,
    /// The last Timeline entry the client expects, if it says: a world which
    /// has moved since is refused, and nothing is undone.
    expect: Option<u64>,
}

/// The GM undoes a tick, and every tick after it.
pub(super) async fn undo(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<UndoRequest>,
) -> Answer<Outcome> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    on_world(worlds, world, move |g| {
        if let Some(expect) = request.expect {
            let last = g.summary().last_entry;
            if last != expect{
                return Err(ApiError::conflict(format!(
                    "the world has moved on since you looked: its last entry is {last}, not {expect}; look at what can be undone again"
                )));
            }
        }
        let outcome = g.undo(request.to)?;
        // What the undo put back in the seats, the library is held to.
        if matches!(outcome, Outcome::Accepted { .. }) {
            super::offers::settle(g, &w, &id)?;
        }
        Ok(Json(outcome))
    })
    .await
}

/// What deciding a roll offers, or why it cannot be done.
#[derive(Serialize)]
pub(super) struct Deciding {
    /// Whether the roll can be decided now.
    can: bool,
    /// Why not, in the table's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<String>,
    /// The grades to choose from, for a graded roll; none for success or
    /// failure.
    grades: Vec<charming_rpg_engine::DecidableGrade>,
}

/// Whether the GM can decide the roll at a Timeline entry (see Deciding a
/// roll in docs/engine/gm.md).
pub(super) async fn deciding(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, entry),
        ..
    }: WorldRole<Gm, (String, u64)>,
) -> Answer<Deciding> {
    on_world(worlds, world, move |g| {
        Ok(Json(match g.roll_deciding(entry)? {
            Ok(grades) => Deciding {
                can: true,
                why: None,
                grades,
            },
            Err(why) => Deciding {
                can: false,
                why: Some(why),
                grades: Vec::new(),
            },
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DecideRequest {
    /// Whether the roll succeeds, for a roll which is not graded.
    #[serde(default)]
    succeeded: bool,
    /// The grade, for a graded roll.
    grade: Option<String>,
}

/// The GM decides how the latest roll came out: its tick is undone, and the
/// action is taken again with the outcome chosen.
pub(super) async fn decide_roll(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, entry),
        ..
    }: WorldRole<Gm, (String, u64)>,
    Sent(request): Sent<DecideRequest>,
) -> Answer<Outcome> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    on_world(worlds, world, move |g| {
        let outcome = g.decide_roll(entry, request.succeeded, request.grade)?;
        if matches!(outcome, Outcome::Accepted { .. }) {
            super::offers::settle(g, &w, &id)?;
        }
        Ok(Json(outcome))
    })
    .await
}

/// An entity named by its id or its key, if `viewer` can see it.
pub(super) fn seen_entity(
    g: &Game<SqliteStorage>,
    entity: &str,
    viewer: Viewer,
) -> Option<EntityId> {
    named_entity(g, &Named::parse(entity))
        .filter(|id| g.world().entity(*id).is_some() && (viewer.gm || g.can_see(*id, viewer)))
}
