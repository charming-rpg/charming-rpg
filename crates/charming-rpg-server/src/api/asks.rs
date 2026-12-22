//! Asks: the GM asks for a roll, and whoever plays each entity asked
//! answers it, with the computer's dice or their own (see Asks in docs/dsl/asks.md).

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Player, Queried, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use charming_rpg_engine::timeline::{Answerer, Segment};
use charming_rpg_engine::world::{EntityId, Inputs, Value};
use charming_rpg_engine::{
    AskFor, AskRequestModel, AskRequestOffer, AskedLately, DeckOffer, Game, MAX_LATELY, NextInput,
    OpenAskModel, Outcome, SeenBy, Viewer,
};
use charming_rpg_storage::{Role, SqliteStorage};

use super::play::{Named, found};
use super::{Answer, ApiError, Seat, Sent, as_seat, on_world, viewer_of};
use crate::worlds::Worlds;

/// The open asks the asker may answer: every one, for the GM.
#[derive(Serialize)]
pub(super) struct OpenAsks {
    open: Vec<OpenAskModel>,
}

pub(super) async fn open_asks(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<OpenAsks> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        Ok(Json(OpenAsks {
            open: g.open_asks(viewer_of(seat, role)),
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AskRequest {
    ask: String,
    on: Vec<Named>,
    #[serde(default)]
    values: BTreeMap<String, Value>,
    /// Whether it is asked secretly; where content's Secret box starts,
    /// if not given.
    #[serde(default)]
    secret: Option<bool>,
    /// For a secret ask, the GM's choices for any of those asked, by id or
    /// key. The rest are answered with the first options.
    #[serde(default)]
    inputs: BTreeMap<String, Inputs>,
}

/// What asking did, and those it was not for.
#[derive(Serialize)]
pub(super) struct AskAnswer {
    #[serde(flatten)]
    outcome: Outcome,
    left_out: Vec<EntityId>,
}

/// The GM asks the entities chosen.
pub(super) async fn ask(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<AskRequest>,
) -> Answer<AskAnswer> {
    on_world(worlds, world, move |g| {
        let on = request
            .on
            .into_iter()
            .map(|n| found(g, n))
            .collect::<Result<Vec<_>, _>>()?;
        let secret = request
            .secret
            .unwrap_or_else(|| g.asks().iter().any(|a| a.ask == request.ask && a.secret));
        if !secret && !request.inputs.is_empty() {
            return Err(ApiError::bad_request(
                "`inputs` are only for a secret ask; a player chooses their own",
            ));
        }
        let left_out = g.left_out_of_ask(&request.ask, &on);
        let outcome = if secret {
            let inputs = request
                .inputs
                .into_iter()
                .map(|(named, inputs)| Ok((found(g, named_of(named))?, inputs)))
                .collect::<Result<BTreeMap<_, _>, ApiError>>()?;
            g.ask_secretly(&request.ask, &on, request.values, &inputs)?
        } else {
            g.ask(&request.ask, &on, request.values)?
        };
        Ok(Json(AskAnswer { outcome, left_out }))
    })
    .await
}

/// An entity named in a map's key: its id, or its key.
fn named_of(text: String) -> Named {
    match text.parse::<u64>() {
        Ok(id) => Named::Id(id),
        Err(_) => Named::Key(text),
    }
}

/// Who does what is done for `entity`: whoever sits in its seat, or the GM
/// for anyone whose seat is not their own.
fn answerer(g: &Game<SqliteStorage>, seat: Option<Seat>, role: Role, entity: EntityId) -> Answerer {
    let own = seat
        .filter(|s| !s.watching)
        .is_some_and(|s| g.may_act_for(s.character, entity));
    match (role, seat) {
        (Role::Gm, _) if !own => Answerer::Gm,
        (_, Some(s)) => s.by,
        _ => Answerer::Player,
    }
}

/// The open ask `id` names, as `viewer` was told it, and who answers it: a
/// player for what their seat plays, the GM for anyone.
fn answering(
    g: &Game<SqliteStorage>,
    id: u64,
    seat: Option<Seat>,
    role: Role,
) -> Result<(u64, EntityId, Answerer, Viewer), ApiError> {
    let viewer = viewer_of(seat, role);
    let (asked, entity) = g.open_ask_named(id, viewer).ok_or_else(|| {
        ApiError::not_found(format!(
            "nothing is asked as {id}, or it is answered already"
        ))
    })?;
    if !g.may_answer(viewer, entity) {
        let who = g.render_for(&vec![Segment::Entity(entity)], viewer);
        return Err(ApiError::forbidden(format!("this is {who}'s to answer")));
    }
    let by = answerer(g, seat, role, entity);
    Ok((asked, entity, by, viewer))
}

/// How an answer's dice are rolled.
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum DiceBy {
    /// By the world's generator: "Roll for me".
    #[default]
    Generator,
    /// With the player's own dice, each throw asking for its faces.
    Own,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AnswerAsk {
    #[serde(default)]
    inputs: Inputs,
    #[serde(default)]
    dice: DiceBy,
}

/// Answers an open ask, by its player or the GM for them.
pub(super) async fn answer_ask(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, id),
        role,
        ..
    }: WorldRole<Player, (String, u64)>,
    Sent(body): Sent<AnswerAsk>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let (asked, entity, by, viewer) = answering(g, id, seat, role)?;
        let outcome = match body.dice {
            DiceBy::Generator => g.answer_ask(asked, entity, &body.inputs, by)?,
            DiceBy::Own => g.answer_ask_by_hand(asked, entity, &body.inputs, by)?,
        };
        Ok(Json(g.outcome_as(outcome, viewer)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AskChoices {
    #[serde(default)]
    inputs: Inputs,
}

/// What is chosen so far for an answer, and the next input to choose.
#[derive(Serialize)]
pub(super) struct AskChoosing {
    /// The next input, with its options; null once all are chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<NextInput>,
    /// Why what is chosen so far does not fit, if it does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<String>,
}

/// The next input of an answer, from what is chosen so far. It changes
/// nothing.
pub(super) async fn ask_choices(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, id),
        role,
        ..
    }: WorldRole<Player, (String, u64)>,
    Sent(body): Sent<AskChoices>,
) -> Answer<AskChoosing> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let (asked, entity, _, _) = answering(g, id, seat, role)?;
        Ok(Json(match g.answering(asked, entity, &body.inputs)? {
            Ok(next) => AskChoosing {
                next,
                refused: None,
            },
            Err(reason) => AskChoosing {
                next: None,
                refused: Some(reason),
            },
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SecretChoices {
    ask: String,
    entity: Named,
    #[serde(default)]
    values: BTreeMap<String, Value>,
    #[serde(default)]
    inputs: Inputs,
}

/// The next input of one entity's answer to a secret ask, which the GM
/// chooses before asking, from the values given and what is chosen so far
/// (see Secret rolls in docs/engine/visibility.md). It changes nothing.
pub(super) async fn secret_choices(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(body): Sent<SecretChoices>,
) -> Answer<AskChoosing> {
    on_world(worlds, world, move |g| {
        let entity = found(g, body.entity)?;
        Ok(Json(
            match g.choosing_secretly(&body.ask, entity, &body.values, &body.inputs)? {
                Ok(next) => AskChoosing {
                    next,
                    refused: None,
                },
                Err(reason) => AskChoosing {
                    next: None,
                    refused: Some(reason),
                },
            },
        ))
    })
    .await
}

/// The GM withdraws an open ask.
pub(super) async fn withdraw_ask(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Gm, (String, u64)>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        let (asked, entity) = g.open_ask_named(id, Viewer::gm(None)).ok_or_else(|| {
            ApiError::not_found(format!(
                "nothing is asked as {id}, or it is answered already"
            ))
        })?;
        Ok(Json(g.withdraw_ask(asked, entity)?))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AskForRequest {
    on: Vec<Named>,
    /// What is asked for: dice, or a roll on a random table.
    what: AskFor,
    /// What the player reads, e.g. "Fate: how does the ferryman take you?"
    #[serde(default)]
    reason: String,
    /// Who sees what came of it: everyone, the player and the GM, or the
    /// GM alone, asked secretly.
    #[serde(default)]
    seen: SeenBy,
}

/// The GM's own ask of the entities chosen: a die or a roll on a random
/// table, chosen as the GM asks (see The GM's own asks in docs/engine/gm.md).
pub(super) async fn ask_for(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(request): Sent<AskForRequest>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        let on = request
            .on
            .into_iter()
            .map(|n| found(g, n))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Json(g.ask_for(
            &request.what,
            &request.reason,
            request.seen,
            &on,
        )?))
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct LatelyQuery {
    #[serde(default)]
    limit: Option<usize>,
}

/// Who answered the GM's own asks lately, newest first.
#[derive(Serialize)]
pub(super) struct Lately {
    lately: Vec<AskedLately>,
}

/// The answers to the GM's own asks lately, newest first: every one, for
/// the GM; for a player, those whose outcome they may see.
pub(super) async fn asked_lately(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Queried(query): Queried<LatelyQuery>,
) -> Answer<Lately> {
    let limit = query.limit.unwrap_or(MAX_LATELY).min(MAX_LATELY);
    as_seat(worlds, world, &headers, role, move |g, seat| {
        Ok(Json(Lately {
            lately: g.asked_lately(viewer_of(seat, role), limit)?,
        }))
    })
    .await
}

/// The decks the GM may ask a player to draw from.
#[derive(Serialize)]
pub(super) struct Decks {
    decks: Vec<DeckOffer>,
}

/// The decks the GM may ask a player to draw from, in entity order: every
/// ordered container which declares its `discard` (see Decks in docs/dsl/containers.md).
pub(super) async fn decks(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<Decks> {
    on_world(worlds, world, |g| Ok(Json(Decks { decks: g.decks() }))).await
}

/// What a player may ask the GM for, and the requests waiting: every one,
/// for the GM, and a player's own.
#[derive(Serialize)]
pub(super) struct AskRequests {
    offers: Vec<AskRequestOffer>,
    requests: Vec<AskRequestModel>,
}

pub(super) async fn ask_requests(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<AskRequests> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        Ok(Json(AskRequests {
            offers: g.ask_request_offers(None),
            requests: g.ask_requests(viewer_of(seat, role)),
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RequestAsk {
    ask: String,
    /// Who is to be asked; the seat's character, if not given.
    #[serde(default)]
    on: Option<Named>,
    /// What the player chose of what the ask lets them.
    #[serde(default)]
    values: BTreeMap<String, Value>,
    /// What it is for, e.g. who it is about.
    #[serde(default)]
    note: String,
}

/// A player asks the GM to ask their character for a roll of their choosing
/// (see Asks a player may ask for in docs/dsl/asks.md).
pub(super) async fn request_ask(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(body): Sent<RequestAsk>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let entity = match (body.on, seat) {
            (Some(named), _) => found(g, named)?,
            (None, Some(s)) if !s.watching => s.character,
            _ => {
                return Err(ApiError::bad_request(
                    "say who is to be asked, with `on`: there is no character of yours",
                ));
            }
        };
        if !g.may_answer(viewer, entity) {
            let who = g.render_for(&vec![Segment::Entity(entity)], viewer);
            return Err(ApiError::forbidden(format!("this is {who}'s to ask for")));
        }
        let by = answerer(g, seat, role, entity);
        let outcome = g.request_ask(&body.ask, entity, body.values, &body.note, by)?;
        Ok(Json(g.outcome_as(outcome, viewer)))
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct ApproveAsk {
    /// The GM's values for the ask, over what the player chose.
    #[serde(default)]
    values: BTreeMap<String, Value>,
}

/// The GM approves a player's request, asking their character with the
/// values the GM gives over the player's.
pub(super) async fn approve_ask_request(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Gm, (String, u64)>,
    Sent(body): Sent<ApproveAsk>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        let request = g.ask_request_named(id, Viewer::gm(None)).ok_or_else(|| {
            ApiError::not_found(format!(
                "nothing is asked of the GM as {id}, or it is answered already"
            ))
        })?;
        Ok(Json(g.approve_ask_request(request, body.values)?))
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct RefuseAsk {
    /// Why, which the player is told.
    #[serde(default)]
    reason: String,
}

/// The GM refuses a player's request.
pub(super) async fn refuse_ask_request(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Gm, (String, u64)>,
    Sent(body): Sent<RefuseAsk>,
) -> Answer<Outcome> {
    on_world(worlds, world, move |g| {
        let request = g.ask_request_named(id, Viewer::gm(None)).ok_or_else(|| {
            ApiError::not_found(format!(
                "nothing is asked of the GM as {id}, or it is answered already"
            ))
        })?;
        Ok(Json(g.refuse_ask_request(request, &body.reason)?))
    })
    .await
}
