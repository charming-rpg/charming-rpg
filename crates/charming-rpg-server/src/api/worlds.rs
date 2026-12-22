//! Content, and creating and removing worlds (see The API server in docs/server/api-server.md).

use std::sync::Arc;

use super::Json;
use super::extract::{Gm, PathOf, ServerAccess, WorldRole};
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::json;

use super::{Answer, ApiError, Sent, authorise_keeper, bearer, blocking, on_world, owner_only};
use crate::signin::User;
use crate::worlds::{Tokens, Worlds};
use charming_rpg_storage::Role;

pub(super) async fn content(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    ServerAccess: ServerAccess,
) -> Answer<crate::worlds::Content> {
    let user = bearer(&headers).and_then(|t| worlds.session(t));
    blocking(move || {
        let mut content = worlds.content();
        // A GM's own layers and published designs, made in the workshop,
        // beside the server's
        if let Some(user) = user.filter(|u| u.gm) {
            content.layers.extend(worlds.own_layers(&user)?);
            content.scenarios.extend(worlds.own_scenarios(&user)?);
        }
        Ok(Json(content))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CheckRequest {
    pub(super) system: String,
    pub(super) scenario: String,
}

pub(super) async fn check(
    State(worlds): State<Arc<Worlds>>,
    ServerAccess: ServerAccess,
    Sent(body): Sent<CheckRequest>,
) -> Answer<crate::worlds::CheckReport> {
    // Each check loads a scenario and its game system from disk, a fifth edition game's
    // taking seconds, so it takes one of the places a design's check has, and
    // there is no time limit: a caller waits as long as the check takes
    let Some(turn) = worlds.try_design_check() else {
        return Err(ApiError::unavailable(
            "the server is busy checking other content; try again in a moment",
        ));
    };
    blocking(move || {
        let _turn = turn;
        Ok(Json(worlds.check(&body.system, &body.scenario)?))
    })
    .await
}

pub(super) async fn list_worlds(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    ServerAccess: ServerAccess,
) -> Answer<serde_json::Value> {
    // A signed-in user is told only of the worlds they belong to, as `GET
    // /api/v1/me` tells them; the server's token and its operators, of all
    let token = bearer(&headers).map(String::from);
    blocking(move || {
        let member = token
            .as_deref()
            .filter(|t| !worlds.is_operator(t))
            .and_then(|t| worlds.session(t));
        let listed = match member {
            Some(user) => worlds.worlds_of(&user)?.into_iter().map(|w| w.id).collect(),
            None => worlds.list()?,
        };
        // Those known not to open, as `GET /api/v1/me` marks them
        let unopened: Vec<&String> = listed.iter().filter(|id| !worlds.opens(id)).collect();
        let mut answer = json!({ "worlds": listed });
        // What each is called, for those which are called anything: read
        // from their files, which are not opened
        let names: std::collections::BTreeMap<&String, String> = listed
            .iter()
            .filter_map(|id| Some((id, worlds.name_of(id)?)))
            .collect();
        if !names.is_empty() {
            answer["names"] = json!(names);
        }
        if !unopened.is_empty() {
            answer["unopened"] = json!(unopened);
        }
        Ok(Json(answer))
    })
    .await
}

/// A seed is text, since JavaScript cannot hold every 64-bit number, but a
/// JSON number is accepted too.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Seed {
    Number(u64),
    Text(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateWorld {
    pub(super) id: String,
    /// What the page calls it, where it would show the id: up to 60
    /// characters of one line. The scenario's title where none is given
    /// (see A world's name in SERVER.md).
    #[serde(default)]
    pub(super) name: Option<String>,
    pub(super) system: String,
    pub(super) scenario: String,
    pub(super) seed: Option<Seed>,
    /// What its signed-in creator is, `gm` or `player`, where the
    /// scenario's GM would say otherwise (see A world with an automatic GM in
    /// docs/server/roles.md).
    #[serde(default)]
    pub(super) role: Option<CreatorRole>,
    /// Content Layers under the scenario, by id, in order (see Content
    /// Layers in docs/dsl/content-layers.md).
    #[serde(default)]
    pub(super) under: Vec<String>,
    /// Content Layers over it.
    #[serde(default)]
    pub(super) over: Vec<String>,
}

/// The role a world's creator chooses.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum CreatorRole {
    Gm,
    Player,
}

/// A seed given as a number or as text, if one is given.
pub(super) fn seed_of(seed: Option<Seed>) -> Result<Option<u64>, ApiError> {
    Ok(match seed {
        None => None,
        Some(Seed::Number(n)) => Some(n),
        Some(Seed::Text(t)) => Some(t.parse::<u64>().map_err(|_| {
            ApiError::bad_request(format!(
                "the seed `{t}` must be a whole number from 0 to 18446744073709551615, e.g. \"42\""
            ))
        })?),
    })
}

pub(super) async fn create_world(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    ServerAccess: ServerAccess,
    Sent(body): Sent<CreateWorld>,
) -> Result<impl IntoResponse, ApiError> {
    let seed = seed_of(body.seed)?;
    let id = body.id.clone();
    let title = body
        .name
        .as_deref()
        .map(crate::worlds::check_title)
        .transpose()
        .map_err(ApiError::bad_request)?;
    let creator = bearer(&headers).and_then(|t| worlds.session(t));
    // Making worlds is for the server's GMs, when it keeps a list of them;
    // the server's token may always
    if creator.as_ref().is_some_and(|u| !u.gm) {
        return Err(ApiError::forbidden(
            "making worlds is for this server's GMs, and you are not one of them. Ask whoever runs it to add you",
        ));
    }
    let created = Arc::clone(&worlds);
    let tokens = blocking(move || {
        let limits = tracing::info_span!("world limits").entered();
        if let Some(user) = &creator {
            super::quotas::not_too_fast(&created, user)?;
            super::quotas::room_for_a_world(&created, user)?;
        }
        drop(limits);
        let layers = crate::worlds::LayerIds {
            under: body.under.clone(),
            over: body.over.clone(),
        };
        // A GM's own, made in the workshop, kept to be loaded by its id
        let allowed = tracing::info_span!("world allowed").entered();
        created.resolve_layers(creator.as_ref(), layers.under.iter().chain(&layers.over))?;
        created.may_use_scenario(creator.as_ref(), &body.scenario)?;
        drop(allowed);
        let tokens = created.create_titled(
            &body.id,
            &body.system,
            &body.scenario,
            &layers,
            seed,
            creator.as_ref(),
            body.role.map(|r| match r {
                CreatorRole::Gm => Role::Gm,
                CreatorRole::Player => Role::Player,
            }),
            title.as_deref(),
        )?;
        // A creator who is a player is told no secrets, which the GM's
        // token would open (see A world with an automatic GM in docs/server/roles.md).
        let player = match &creator {
            Some(user) => created.member_role(&body.id, user)? == Some(Role::Player),
            None => false,
        };
        Ok(shown(tokens, !player))
    })
    .await?;
    let (summary, name) = on_world(worlds, id.clone(), |g| {
        Ok((g.summary(), g.storage().name().ok().flatten()))
    })
    .await?;
    // The only time the tokens are shown: the server keeps only their hashes.
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "name": name, "summary": summary, "tokens": tokens })),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RenameWorld {
    pub(super) name: String,
}

/// Changes what the page calls a world, for its GM. The id stays what it
/// was, as it is in the URLs, and the name is not on the Timeline, as no
/// game reads it (see A world's name in SERVER.md).
pub(super) async fn rename_world(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(body): Sent<RenameWorld>,
) -> Answer<serde_json::Value> {
    let name = crate::worlds::check_title(&body.name).map_err(ApiError::bad_request)?;
    on_world(worlds, world.clone(), move |g| {
        g.storage().set_name(&name).map_err(ApiError::world_file)?;
        Ok(Json(json!({ "id": world, "name": name })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NextSession {
    pub(super) link: String,
}

/// Keeps the link to where the group says when it next meets, for its GM:
/// its calendar or its next event, which members open from the first screen
/// and the world. The server never fetches it (see When the group next
/// meets in docs/server/api-server.md).
pub(super) async fn set_next_session(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Sent(body): Sent<NextSession>,
) -> Answer<serde_json::Value> {
    let link = crate::links::opened_link(&body.link).map_err(ApiError::bad_request)?;
    on_world(worlds, world, move |g| {
        let storage = g.storage();
        storage
            .set_next_session(Some(&link))
            .map_err(ApiError::world_file)?;
        Ok(Json(json!({ "next_session": link })))
    })
    .await
}

/// Takes the link off, for its GM, answering `{}`.
pub(super) async fn remove_next_session(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, move |g| {
        let storage = g.storage();
        storage
            .set_next_session(None)
            .map_err(ApiError::world_file)?;
        Ok(Json(json!({})))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TokensQuery {
    /// Keeps the members, so one person can be turned out for good.
    #[serde(default)]
    pub(super) keep_members: bool,
}

/// Replaces a world's tokens, e.g. when they are lost or leaked: its creator,
/// or the server's operator, who is all a world with no tokens has.
pub(super) async fn reset_tokens(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    world: Result<Path<String>, PathRejection>,
    query: Result<Query<TokensQuery>, QueryRejection>,
) -> Answer<serde_json::Value> {
    let Path(world) = world?;
    let Query(query) = query?;
    let operator = as_operator(&worlds, &headers);
    let gm = if operator.is_some() {
        true
    } else {
        let role = authorise_keeper(&worlds, &world, &headers).await?;
        owner_only(&worlds, &world, &headers, "replace its tokens").await?;
        role == Role::Gm
    };
    if !query.keep_members {
        // What everyone but the creator brought goes back to their library
        // first, with what it gained, as they are turned out.
        let (w, id) = (Arc::clone(&worlds), world.clone());
        let creators = blocking(move || {
            let members = w.members(&id)?;
            let creators = members.into_iter().filter(|m| m.creator);
            Ok(creators.map(|m| m.id).collect::<Vec<_>>())
        })
        .await?;
        let others = move |p: &charming_rpg_storage::Placement| !creators.contains(&p.owner);
        super::offers::take_back_where(&worlds, &world, others).await?;
    }
    let tokens = blocking(move || {
        let tokens = worlds.reset_tokens(&world, query.keep_members)?;
        if let Some(by) = operator {
            let said = format!("Replaced the tokens of {world}");
            super::users::record(&worlds, by.user(), "replaced_tokens", &world, said)?;
        }
        Ok(tokens)
    })
    .await?;
    Ok(Json(shown(tokens, gm)))
}

/// A world's tokens as they may be shown: the GM's only to a GM or the
/// server's operator. A keeper who is a player gets the players' alone, and
/// the GM's is still replaced, so nobody holds an old one.
pub(super) fn shown(tokens: Tokens, gm: bool) -> serde_json::Value {
    if gm {
        json!({ "player": tokens.player, "gm": tokens.gm })
    } else {
        json!({ "player": tokens.player })
    }
}

/// Removes a world for good: its creator, or the server's operator (any GM, with no sign-in).
pub(super) async fn remove_world(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    PathOf(world): PathOf<String>,
) -> Answer<serde_json::Value> {
    let operator = as_operator(&worlds, &headers);
    if operator.is_none() {
        authorise_keeper(&worlds, &world, &headers).await?;
        owner_only(&worlds, &world, &headers, "remove it").await?;
    }
    blocking(move || {
        worlds.remove(&world)?;
        if let Some(by) = operator {
            let said = format!("Removed the world {world}");
            super::users::record(&worlds, by.user(), "removed_world", &world, said)?;
        }
        Ok(Json(json!({ "removed": world })))
    })
    .await
}

/// Who a request speaks for, when it is the server's operator: a signed-in
/// operator, or the server's token, so what they do is recorded (see The
/// server's users in docs/server/signing-in.md).
enum Operator {
    Signed(User),
    Token,
}

impl Operator {
    fn user(&self) -> Option<&User> {
        match self {
            Self::Signed(user) => Some(user),
            Self::Token => None,
        }
    }
}

fn as_operator(worlds: &Worlds, headers: &HeaderMap) -> Option<Operator> {
    let token = bearer(headers).filter(|t| worlds.is_operator(t))?;
    Some(
        worlds
            .session(token)
            .map_or(Operator::Token, Operator::Signed),
    )
}
