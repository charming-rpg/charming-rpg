//! Reading maps (see Maps in docs/API.md). Each answer is worked out in the
//! engine from what the viewer may know, and none of them changes anything.

use charming_rpg_dsl::wire::Wire;
use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Player, Queried, WorldRole};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::json;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::geometry::api::Sent as SentPoint;
use charming_rpg_engine::maps::Drawing;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{At, Game, Place, ReachModel, Viewer};
use charming_rpg_storage::files::FileHash;
use charming_rpg_storage::{Role, SqliteStorage};

use super::play::{Named, found, found_as};
use super::{Answer, ApiError, Seat, Sent, acting, as_seat, bearer, blocking, on_world, viewer_of};
use crate::files;
use crate::notices::{Ping, drawing_notice, ping_notice, reminders_notice};
use crate::pictures::{self, asset_of};
use crate::worlds::Worlds;

fn no_map(map: impl std::fmt::Display) -> ApiError {
    ApiError::not_found(format!(
        "there is no map {map} you know of; `maps` lists them"
    ))
}

/// Who a request looks as, and checks they know of the map.
fn looking(
    g: &Game<SqliteStorage>,
    map: u64,
    seat: Option<Seat>,
    role: Role,
) -> Result<(EntityId, Viewer), ApiError> {
    let viewer = viewer_of(seat, role);
    let id = EntityId(map);
    if g.knows_map(id, viewer) {
        Ok((id, viewer))
    } else {
        Err(no_map(map))
    }
}

/// The map a path names, by its id or key, as its id. A key of a map the
/// asker does not know of is not found, as its id would not be, and the
/// refusal names the key, not the map.
fn map_named(g: &Game<SqliteStorage>, map: &str, viewer: Viewer) -> Result<u64, ApiError> {
    match Named::parse(map) {
        Named::Id(id) => Ok(id),
        Named::Key(key) => g
            .by_key(&key)
            .filter(|id| g.knows_map(*id, viewer))
            .map(|id| id.0)
            .ok_or_else(|| no_map(format!("`{key}`"))),
    }
}

/// The maps the person asking knows of.
pub(super) async fn list_maps(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<serde_json::Value> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        Ok(Json(json!({ "maps": g.maps_for(viewer) })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MapQuery {
    /// The GM, looking as this character does.
    #[serde(rename = "as")]
    pub(super) looking_as: Option<String>,
}

/// One map, as the person asking may see it.
/// A map as it is now, written as a `map` block, for the GM to take into a
/// scenario (see Exporting a map in docs/engine/maps.md).
pub(super) async fn map_hcl(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, map), ..
    }: WorldRole<Gm, (String, String)>,
) -> Result<impl IntoResponse, ApiError> {
    let text = on_world(worlds, world, move |g| {
        let map = map_named(g, &map, Viewer::gm(None))?;
        g.map_hcl(EntityId(map)).ok_or_else(|| no_map(map))
    })
    .await?;
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text))
}

pub(super) async fn read_map(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Queried(query): Queried<MapQuery>,
) -> Answer<charming_rpg_engine::MapModel> {
    if query.looking_as.is_some() && role != Role::Gm {
        return Err(ApiError::forbidden("only the GM can look as a character"));
    }
    // Which seats are played, for the GM's map to tell from the free ones
    let played = if role == charming_rpg_storage::Role::Gm {
        let (w, id) = (Arc::clone(&worlds), world.clone());
        let holders = blocking(move || Ok(w.seat_holders(&id)?)).await?;
        let keys: Vec<String> = holders.into_keys().collect();
        let presence = Arc::clone(&worlds.presence);
        let named = world.clone();
        Some((keys, presence, named))
    } else {
        None
    };
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        let viewer = match query.looking_as {
            Some(character) => {
                let named = match character.parse() {
                    Ok(id) => Named::Id(id),
                    Err(_) => Named::Key(character),
                };
                Viewer::gm_as(Some(found(g, named)?))
            }
            None => viewer_of(seat, role),
        };
        let model = g
            .map_for(EntityId(map), viewer)
            .map_err(|e| ApiError::bad_request(g.error_text(&e)))?;
        let mut model = model.ok_or_else(|| no_map(map))?;
        find_pictures(g, &mut model, viewer);
        if let Some((keys, presence, named)) = &played {
            for token in &mut model.tokens {
                token.seated = g.world().entity(token.id).is_some_and(|e| {
                    e.key.as_ref().is_some_and(|k| {
                        keys.contains(k) || presence.token_last(named, k).is_some()
                    })
                });
            }
        }
        Ok(Json(model))
    })
    .await
}

/// Says which of the world's pictures each layer's is, and tells the GM of
/// one which is not there.
fn find_pictures(
    g: &Game<SqliteStorage>,
    model: &mut charming_rpg_engine::MapModel,
    viewer: Viewer,
) {
    let mut missing = Vec::new();
    for layer in &mut model.layers {
        let Some(picture) = &mut layer.picture else {
            continue;
        };
        picture.asset = asset_of(g, &picture.source);
        if picture.asset.is_none() {
            missing.push(picture.source.clone());
            layer.picture = None;
        }
    }
    if viewer.gm {
        model.warnings.extend(
            missing
                .iter()
                .map(|name| format!("The picture {name} could not be read.")),
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OverlayQuery {
    /// Adds what each of this character's senses finds, by its id or key.
    senses: Option<String>,
}

/// What the GM's overlay draws. Nobody else is sent any of it.
pub(super) async fn overlay(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, map), ..
    }: WorldRole<Gm, (String, String)>,
    Queried(query): Queried<OverlayQuery>,
) -> Answer<charming_rpg_engine::OverlayModel> {
    on_world(worlds, world, move |g| {
        let map = map_named(g, &map, Viewer::gm(None))?;
        let model = g
            .overlay_for(
                EntityId(map),
                query
                    .senses
                    .map(|named| found(g, Named::parse(&named)))
                    .transpose()?,
            )
            .map_err(|e| ApiError::bad_request(g.error_text(&e)))?;
        model.map(Json).ok_or_else(|| no_map(map))
    })
    .await
}

/// Checks the one asking plays `entity`, or is the GM.
fn controls(
    g: &Game<SqliteStorage>,
    entity: EntityId,
    seat: Option<Seat>,
    role: Role,
) -> Result<Viewer, ApiError> {
    if role == Role::Gm {
        return Ok(Viewer::gm(Some(entity)));
    }
    // Its own character, or what it commands (see Zones in docs/dsl/maps.md).
    if seat.is_some_and(|s| {
        s.by == Answerer::Player && !s.watching && g.may_act_for(s.character, entity)
    }) {
        return Ok(Viewer::player(Some(entity)));
    }
    Err(ApiError::forbidden(format!("{} is not yours to move", {
        let seen = viewer_of(seat, role);
        if g.can_see(entity, seen) {
            g.name(entity)
        } else {
            "That".to_string()
        }
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReachQuery {
    /// What would take the action, by its id or key.
    entity: String,
    action: String,
}

/// Every cell reachable by an action, with its cost and the way there.
pub(super) async fn reach(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Queried(query): Queried<ReachQuery>,
) -> Answer<ReachModel> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        looking(g, map, seat, role)?;
        let entity = found_as(g, Named::parse(&query.entity), viewer_of(seat, role))?;
        let viewer = controls(g, entity, seat, role)?;
        let on = g.world().map_of(g.definition(), entity);
        let model = g
            .reach_for(entity, &query.action, viewer)
            .map_err(|e| ApiError::bad_request(g.error_text(&e)))?;
        match model.filter(|_| on == Some(EntityId(map))) {
            Some(model) => Ok(Json(model)),
            None => Err(ApiError::not_found(format!(
                "`{}` is not an action of something standing on this map which asks for a path",
                query.action
            ))),
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChoicesQuery {
    /// What would take the action, by its id or key.
    entity: String,
    action: String,
    /// The inputs chosen before it, as JSON, as `POST /actions` is given
    /// them: what an area's `shape` and `range` may read (see Inputs from a
    /// client in docs/dsl/actions.md).
    inputs: Option<String>,
}

/// Every cell an action wanting a point or an area can be aimed at.
pub(super) async fn choices(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Queried(query): Queried<ChoicesQuery>,
) -> Answer<serde_json::Value> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        looking(g, map, seat, role)?;
        let entity = found_as(g, Named::parse(&query.entity), viewer_of(seat, role))?;
        let viewer = controls(g, entity, seat, role)?;
        let on = g.world().map_of(g.definition(), entity);
        let inputs: charming_rpg_engine::world::Inputs = match &query.inputs {
            Some(text) => {
                charming_rpg_dsl::wire::wire(|| serde_json::from_str(text)).map_err(|e| {
                    ApiError::bad_request(format!("`inputs` is not the inputs of an action: {e}"))
                })?
            }
            None => Default::default(),
        };
        let cells = g
            .choices(entity, &query.action, viewer, &inputs)
            .map_err(|e| ApiError::bad_request(g.error_text(&e)))?;
        match cells.filter(|_| on == Some(EntityId(map))) {
            Some(cells) => {
                let cells: Vec<At> = cells.into_iter().map(At).collect();
                Ok(Json(json!({ "cells": cells })))
            }
            None => Err(ApiError::not_found(format!(
                "`{}` is not an action of something on this map which asks for a point or an area",
                query.action
            ))),
        }
    })
    .await
}

/// A place given in a query: `3,4` for a point, and an entity's id.
fn place(text: &str) -> Result<Place, ApiError> {
    let wrong = || {
        ApiError::bad_request(format!(
            "`{text}` is not a place: give a point as `3,4`, or an entity's id"
        ))
    };
    match text.split_once(',') {
        Some((x, y)) => {
            let number = |n: &str| Decimal::parse(n.trim()).map_err(|_| wrong());
            Ok(Place::At(At(Point::new(number(x)?, number(y)?))))
        }
        None => text
            .parse()
            .map(|id| Place::Entity(EntityId(id)))
            .map_err(|_| wrong()),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MeasureQuery {
    from: String,
    to: String,
    /// Corners on the way, `;` between them, for a ruler.
    via: Option<String>,
}

/// The most corners a ruler may turn on the way: each leg is measured, so
/// the number is held to what a person draws.
const MAX_CORNERS: usize = 32;

/// The distance between two places, by the game's rules.
pub(super) async fn measure(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Queried(query): Queried<MeasureQuery>,
) -> Answer<charming_rpg_engine::Measured> {
    let corners: Vec<&str> = query.via.iter().flat_map(|v| v.split(';')).collect();
    if corners.len() > MAX_CORNERS {
        return Err(ApiError::bad_request(format!(
            "a ruler has at most {MAX_CORNERS} corners between its ends, and `via` gives {}",
            corners.len()
        )));
    }
    let mut places = vec![place(&query.from)?];
    for corner in corners {
        places.push(place(corner)?);
    }
    places.push(place(&query.to)?);
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        let (id, viewer) = looking(g, map, seat, role)?;
        let measured = g
            .measure_for(id, &places, viewer)
            .map_err(|e| ApiError::bad_request(g.error_text(&e)))?;
        measured.map(Json).ok_or_else(|| {
            ApiError::not_found(
                "one of those is not on this map, or not there to measure from; give a point on it, or something you can see",
            )
        })
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AreaRequest {
    /// What would take the action, by its id or key.
    entity: Named,
    action: String,
    at: SentPoint,
    /// The inputs chosen before it, as `POST /actions` is given them.
    #[serde(default)]
    inputs: charming_rpg_engine::world::Inputs,
}

/// What an area would cover, with a point chosen. It changes nothing.
pub(super) async fn area(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<AreaRequest>,
) -> Answer<charming_rpg_engine::AreaModel> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        looking(g, map, seat, role)?;
        let entity = found_as(g, request.entity, viewer_of(seat, role))?;
        let viewer = controls(g, entity, seat, role)?;
        let on = g.world().map_of(g.definition(), entity);
        let model = g
            .area_for(
                entity,
                &request.action,
                request.at.0,
                viewer,
                &request.inputs,
            )
            .map_err(|e| ApiError::bad_request(g.error_text(&e)))?;
        match model.filter(|_| on == Some(EntityId(map))) {
            Some(model) => Ok(Json(model)),
            None => Err(ApiError::not_found(format!(
                "`{}` is not an action of something on this map which asks for an area",
                request.action
            ))),
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PingRequest {
    at: SentPoint,
    /// The GM also moves everyone's view there.
    #[serde(default)]
    view: bool,
    /// Only the GM's own windows are told, as Show on map asks.
    #[serde(default)]
    gm: bool,
}

/// Flashes a point for everyone who knows of the map. It changes nothing, and
/// is not on the Timeline.
pub(super) async fn ping(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<PingRequest>,
) -> Answer<serde_json::Value> {
    if request.view && role != Role::Gm {
        return Err(ApiError::forbidden("only the GM can move everyone's view"));
    }
    if request.gm && role != Role::Gm {
        return Err(ApiError::forbidden(
            "only the GM can ping their own windows",
        ));
    }
    // Kept by who it is, so a session renewed each hour does not start the
    // limit again, nor does signing in again; by the token for a world's own
    let token = bearer(&headers).unwrap_or_default();
    let token = worlds
        .session(token)
        .map_or_else(|| token.to_string(), |user| format!("user {}", user.id));
    let teller = Arc::clone(&worlds);
    let limiter = Arc::clone(&worlds);
    let name = world.clone();
    let notice = as_seat(worlds, world.clone(), &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        // Each seat has its own pings, though players may share a token.
        let character = seat.map(|s| s.character.0.to_string()).unwrap_or_default();
        if !limiter.may_ping(&format!("{name}/{token}/{character}")) {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "that is more than 2 pings a second; wait a moment",
            ));
        }
        let (id, _) = looking(g, map, seat, role)?;
        let known = g.world().maps.get(&id);
        if !known.is_some_and(|m| m.def.grid.contains(request.at.0)) {
            return Err(ApiError::bad_request("that point is not on this map"));
        }
        let ping = Ping {
            map: id,
            at: At(request.at.0),
            view: request.view,
            gm: request.gm,
        };
        Ok(ping_notice(g, ping))
    })
    .await?;
    teller.tell(&world, notice);
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FreeMoveRequest {
    /// What moves, by its id or key.
    entity: Named,
    at: SentPoint,
    /// Only asks what the rules would say, and moves nothing.
    #[serde(default)]
    check: bool,
}

/// A player drags their own token, with no action (see Free move in docs/engine/maps.md).
pub(super) async fn free_move(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<FreeMoveRequest>,
) -> Result<axum::response::Response, ApiError> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        looking(g, map, seat, role)?;
        let entity = found_as(g, request.entity, viewer_of(seat, role))?;
        let mine =
            seat.is_some_and(|s| s.character == entity && s.by == Answerer::Player && !s.watching);
        if !mine {
            return Err(ApiError::forbidden(
                "a free move is for the character's own player; the GM uses `place`",
            ));
        }
        if !g.free_move_on(EntityId(map)) {
            return Err(ApiError::conflict("free move is off"));
        }
        if g.world().map_of(g.definition(), entity) != Some(EntityId(map)) {
            return Err(no_map(map));
        }
        let viewer = Viewer::player(Some(entity));
        let wrong = |e| ApiError::bad_request(g.error_text(&e));
        if request.check {
            let refused = g
                .free_move_refused(entity, request.at.0, viewer)
                .map_err(wrong)?;
            let warnings = g
                .free_move_warnings(entity, request.at.0, viewer)
                .map_err(wrong)?;
            return Ok(Json(super::no_nulls(
                json!({ "refused": refused, "warnings": warnings }),
            ))
            .into_response());
        }
        let outcome = g.free_move(entity, request.at.0, Answerer::Player)?;
        Ok(Json(g.outcome_as(outcome, viewer)).into_response())
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DrawRequest {
    kind: String,
    points: Vec<SentPoint>,
    text: Option<String>,
    color: Option<String>,
    /// For the GM alone.
    #[serde(default)]
    secret: bool,
}

/// Adds a drawing, which is not on the Timeline.
pub(super) async fn add_drawing(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<DrawRequest>,
) -> Answer<serde_json::Value> {
    let teller = Arc::clone(&worlds);
    let name = world.clone();
    let (id, notice) = as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        let (at, viewer) = looking(g, map, seat, role)?;
        let color = request.color.filter(|c| {
            c.len() == 7 && c.starts_with('#') && c.chars().skip(1).all(|d| d.is_ascii_hexdigit())
        });
        let secret = request.secret;
        let drawing = Drawing {
            id: 0,
            author: None,
            kind: request.kind,
            points: request.points.iter().map(|p| At(p.0)).collect(),
            text: request.text,
            color,
            secret,
        };
        let id = g
            .draw(at, drawing, viewer)?
            .map_err(ApiError::bad_request)?;
        Ok((id, drawing_notice(g, at, secret)))
    })
    .await?;
    teller.tell(&name, notice);
    Ok(Json(json!({ "id": id })))
}

/// Removes a drawing, for its author or the GM.
pub(super) async fn remove_drawing(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map, id),
        role,
        ..
    }: WorldRole<Player, (String, u64, u64)>,
) -> Answer<serde_json::Value> {
    let teller = Arc::clone(&worlds);
    let name = world.clone();
    let notice = as_seat(worlds, world, &headers, role, move |g, seat| {
        let (at, viewer) = looking(g, map, seat, role)?;
        let secret = g
            .world()
            .maps
            .get(&at)
            .is_some_and(|m| m.drawings.iter().any(|d| d.shown_id() == id && d.secret));
        match g.rub_out(at, id, viewer)? {
            Some(true) => Ok(drawing_notice(g, at, secret)),
            Some(false) => Err(ApiError::forbidden(
                "only whoever drew it, or the GM, can remove a drawing",
            )),
            None => Err(ApiError::not_found(format!("there is no drawing {id}"))),
        }
    })
    .await?;
    teller.tell(&name, notice);
    Ok(Json(json!({})))
}

fn picture_answer(media: &str, bytes: Vec<u8>) -> axum::response::Response {
    let headers = [
        (header::CONTENT_TYPE, media.to_string()),
        (header::CACHE_CONTROL, "no-store".to_string()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
        (
            header::CONTENT_SECURITY_POLICY,
            crate::web::CONTENT_POLICY.to_string(),
        ),
    ];
    (headers, bytes).into_response()
}

/// Who adds something to a world: a signed-in user by their id, or the role
/// of a world opened by its token.
pub(super) fn adder(worlds: &Worlds, headers: &HeaderMap, role: Role) -> String {
    bearer(headers)
        .and_then(|token| worlds.session(token))
        .map(|user| user.id)
        .unwrap_or_else(|| match role {
            Role::Gm => "gm".to_string(),
            Role::Player => "player".to_string(),
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Naming {
    label: Option<String>,
    /// `picture` for a picture alone, as a layer's is.
    kind: Option<String>,
}

/// Stores a picture or a sound, for the GM: its file in the file store, made
/// smaller, and what the world knows of it in its world file. Its bytes are
/// the body, and what it is comes from them, not from what it says.
pub(super) async fn add_asset(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Gm>,
    Queried(naming): Queried<Naming>,
    body: axum::body::Body,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    // Read only once the GM is known, so a player cannot have the server
    // take in a file only to refuse it
    let body = axum::body::to_bytes(body, crate::files::MAX_SOUND + 1)
        .await
        .map_err(|_| ApiError::too_large())?;
    let added_by = adder(&worlds, &headers, role);
    // Decoded a few at a time, as a large picture takes a good deal of memory.
    let turn = worlds.picture_work().turn().await;
    let picture = match naming.kind.as_deref() {
        None => false,
        Some("picture") => true,
        Some(other) => {
            return Err(ApiError::bad_request(format!(
                "`kind` is `picture` or left out, not `{other}`"
            )));
        }
    };
    let checked = blocking(move || {
        if picture {
            files::check_picture(&body)
        } else {
            files::check(&body)
        }
        .map_err(ApiError::bad_request)
    })
    .await?;
    drop(turn);
    let hash = FileHash::of(&checked.bytes);
    let now = worlds.now();
    let mut asset = pictures::world_asset(&checked, hash, &added_by, now);
    asset.label = label_of(naming.label.as_deref(), checked.kind)?;
    // Counted before the file is kept, so a full world keeps nothing
    let size = asset.size;
    on_world(Arc::clone(&worlds), world.clone(), move |g| {
        room_for(g, size)
    })
    .await?;
    let store = Arc::clone(worlds.served().store());
    blocking(move || {
        store
            .put(&hash, &checked.bytes)
            .map_err(ApiError::file_store)
    })
    .await?;
    let answer = on_world(worlds, world, move |g| {
        room_for(g, asset.size)?;
        let id = g
            .storage()
            .put_asset(&asset)
            .map_err(ApiError::world_file)?;
        // A sound has no size, so it is left out, as anything missing is
        // (see How answers look in docs/API.md)
        let mut answer = json!({ "id": id });
        if let (Some(width), Some(height)) = (asset.width, asset.height) {
            answer["width"] = json!(width);
            answer["height"] = json!(height);
        }
        Ok(answer)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(answer)))
}

/// The most a label can be, in characters.
pub(super) const MAX_LABEL: usize = 100;

/// A label as given, plain and not too long, or what the kind is called.
pub(super) fn label_of(given: Option<&str>, kind: files::Kind) -> Result<String, ApiError> {
    let label = given.map(str::trim).filter(|l| !l.is_empty());
    match label {
        None => Ok(match kind {
            files::Kind::Picture => "A picture".to_string(),
            files::Kind::Sound => "A sound".to_string(),
        }),
        Some(l) => plain(l, "a label", MAX_LABEL).map(str::to_string),
    }
}

/// Text a user gives, refused with markup or a control character, or too
/// long (see What players send in BACKLOG.md).
pub(super) fn plain<'a>(text: &'a str, what: &str, most: usize) -> Result<&'a str, ApiError> {
    if text.chars().count() > most {
        return Err(ApiError::bad_request(format!(
            "{what} can be at most {most} characters"
        )));
    }
    if text.contains(['<', '>']) || text.chars().any(char::is_control) {
        return Err(ApiError::bad_request(format!(
            "{what} is plain text, with no `<`, `>` or new lines"
        )));
    }
    Ok(text)
}

/// Text a user gives which may run over lines, such as a reason or a note
/// on a map: plain, with no markup, and not too long.
pub(super) fn plain_lines(text: &str, what: &str, most: usize) -> Result<String, ApiError> {
    charming_rpg_engine::written::plain_text_within(text, what, most).map_err(ApiError::bad_request)
}

/// `plain_lines` of what is given, if anything.
pub(super) fn plain_lines_of(
    text: Option<String>,
    what: &str,
    most: usize,
) -> Result<Option<String>, ApiError> {
    text.map(|t| plain_lines(&t, what, most)).transpose()
}

/// The longest reason, label or note which the GM gives an edit.
pub(super) const MAX_EDIT_TEXT: usize = 500;

/// One of a world's assets as the API gives it, with the address of its file.
pub(super) fn asset_json(
    worlds: &Worlds,
    a: &charming_rpg_storage::WorldAsset,
    now: u64,
) -> serde_json::Value {
    let mut out = charming_rpg_dsl::wire::to_value(a).unwrap_or_default();
    if let Some(fields) = out.as_object_mut() {
        // What the world called it and who added it are the world's own
        fields.remove("added_by");
        fields.remove("name");
        if let Some(ending) = files::ending_of(&a.media) {
            fields.insert(
                "url".into(),
                json!(worlds.served().address(&a.hash, ending, now)),
            );
        }
    }
    out
}

/// Whether a world has room for an asset of `size` bytes more.
pub(super) fn room_for(g: &Game<SqliteStorage>, size: u64) -> Result<(), ApiError> {
    let (count, total) = g.storage().assets_held().map_err(ApiError::world_file)?;
    if count >= pictures::MAX_IN_WORLD {
        return Err(ApiError::conflict(format!(
            "a world can hold at most {} pictures and sounds",
            pictures::MAX_IN_WORLD
        )));
    }
    if total + size > pictures::MAX_BYTES_IN_WORLD {
        return Err(ApiError::conflict(format!(
            "this world's pictures and sounds have reached their limit of {} MB",
            pictures::MAX_BYTES_IN_WORLD / 1024 / 1024
        )));
    }
    Ok(())
}

/// A whole picture, for the GM, and for those who may see a layer using it
/// and know all of its map. Under fog a player has tiles, or they would hold
/// what is under it. Otherwise it is not there.
pub(super) async fn asset(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, id),
        role,
        ..
    }: WorldRole<Player, (String, u64)>,
) -> Result<axum::response::Response, ApiError> {
    let missing = move || ApiError::not_found(format!("there is no picture {id}"));
    let found = as_seat(
        Arc::clone(&worlds),
        world,
        &headers,
        role,
        move |g, seat| {
            let viewer = viewer_of(seat, role);
            if !g.may_have_picture(viewer, |source| asset_of(g, source) == Some(id)) {
                return Err(missing());
            }
            g.storage()
                .asset(id)
                .map_err(ApiError::world_file)?
                .ok_or_else(missing)
        },
    )
    .await?;
    let bytes = kept_file(&worlds, found.hash).await?;
    Ok(picture_answer(&found.media, bytes))
}

/// A file a world holds, from the file store. One which has gone is the
/// server's to put right, not the asker's.
pub(super) async fn kept_file(worlds: &Arc<Worlds>, hash: FileHash) -> Result<Vec<u8>, ApiError> {
    let store = Arc::clone(worlds.served().store());
    blocking(move || {
        store.get(&hash).map_err(ApiError::file_store)?.ok_or_else(|| {
            ApiError::failed(format!("the file {hash} is not in the file store, though a world holds it; the server's operator can put it back from a backup"),
            )
        })
    })
    .await
}

/// One tile of a layer's picture, once a cell in it is known to the viewer by
/// that layer's sense. Otherwise it is not there.
pub(super) async fn tile(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map, layer, number),
        role,
        ..
    }: WorldRole<Player, (String, u64, String, u32)>,
) -> Result<axum::response::Response, ApiError> {
    let gone = || ApiError::not_found("there is no such tile");
    let (id, grid) = {
        let (world, layer) = (world.clone(), layer.clone());
        as_seat(
            Arc::clone(&worlds),
            world,
            &headers,
            role,
            move |g, seat| {
                let (map, viewer) = looking(g, map, seat, role)?;
                let picture = g.tile_for(map, &layer, number, viewer).ok_or_else(gone)?;
                let id = asset_of(g, &picture.source).ok_or_else(gone)?;
                Ok((id, (picture.across, picture.down)))
            },
        )
        .await?
    };
    let kept = || {
        on_world(Arc::clone(&worlds), world.clone(), move |g| {
            g.storage()
                .tile(id, grid, number)
                .map_err(ApiError::world_file)
        })
    };
    if let Some(tile) = kept().await? {
        return Ok(picture_answer("image/webp", tile));
    }
    // Not cut yet. A picture is cut once: whoever asks for another of its
    // tiles meanwhile waits, and finds them kept. Only a few pictures are
    // cut at once, as a large one takes a second and a good deal of memory.
    let _cutting = worlds.picture_work().cutting(&world, id).await;
    if let Some(tile) = kept().await? {
        return Ok(picture_answer("image/webp", tile));
    }
    let _turn = worlds.picture_work().turn().await;
    let found = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        g.storage().asset(id).map_err(ApiError::world_file)
    })
    .await?
    .ok_or_else(gone)?;
    // Cut here, as a large picture must not hold up the world. It was a
    // good picture when it was kept, so a failure is the server's.
    let whole = kept_file(&worlds, found.hash).await?;
    worlds.picture_work().cut();
    let tiles = blocking(move || {
        pictures::cut(&whole, grid.0, grid.1).map_err(|e| {
            ApiError::failed(format!(
                "a picture in the file store could not be cut into tiles: {e}"
            ))
        })
    })
    .await?;
    let bytes = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        g.storage()
            .put_tiles(id, grid, &tiles)
            .map_err(ApiError::world_file)?;
        g.storage()
            .tile(id, grid, number)
            .map_err(ApiError::world_file)?
            .ok_or_else(gone)
    })
    .await?;
    Ok(picture_answer("image/webp", bytes))
}

/// The notes waiting for the GM, oldest first.
pub(super) async fn reminders(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, move |g| {
        Ok(Json(json!({ "reminders": g.world().reminders })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum ReminderRequest {
    /// It has been read.
    Done,
    /// It has been read, and its trigger is set back.
    Again,
}

/// Clears a note, for every GM.
pub(super) async fn reminder(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Gm, (String, u64)>,
    Sent(request): Sent<ReminderRequest>,
) -> Answer<serde_json::Value> {
    let teller = Arc::clone(&worlds);
    let name = world.clone();
    let (answer, notice) = on_world(worlds, world, move |g| {
        let missing = || ApiError::not_found(format!("there is no reminder {id}"));
        let answer = match request {
            ReminderRequest::Done => {
                if !g.clear_reminder(id)? {
                    return Err(missing());
                }
                json!({})
            }
            ReminderRequest::Again => {
                let outcome = g.remind_again(id)?.ok_or_else(missing)?;
                charming_rpg_dsl::wire::to_value(outcome).unwrap_or_default()
            }
        };
        Ok((answer, reminders_notice(g)))
    })
    .await?;
    teller.tell(&name, notice);
    Ok(Json(answer))
}

/// The triggers on a map, for the GM, and what Add a trigger offers.
pub(super) async fn triggers(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, map), ..
    }: WorldRole<Gm, (String, String)>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, move |g| {
        let map = map_named(g, &map, Viewer::gm(None))?;
        let list = g.triggers_on(EntityId(map)).ok_or_else(|| no_map(map))?;
        let zones = g.zone_triggers_on(EntityId(map)).unwrap_or_default();
        Ok(Json(json!({
            "triggers": Wire(&list),
            "zone_triggers": Wire(&zones),
            "offers": Wire(g.trigger_offers()),
        })))
    })
    .await
}

/// Who goes into a site or comes out: for the GM, a character, and for a
/// player, their own, which they need not name (see Sites in docs/API.md).
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct SiteRequest {
    #[serde(default)]
    character: Option<Named>,
}

/// Goes into a site of a map: a player's character, with the characters in
/// seats on its cell; or the GM's choice, with everyone on its cell, or
/// everyone on the site with no character named.
pub(super) async fn enter_site(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map, site),
        role,
        ..
    }: WorldRole<Player, (String, String, String)>,
    Sent(request): Sent<SiteRequest>,
) -> Answer<charming_rpg_engine::Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        let (id, _) = looking(g, map, seat, role)?;
        let outcome = match role {
            Role::Gm => {
                let character = request.character.map(|n| found(g, n)).transpose()?;
                g.go_in(id, &site, character, Answerer::Gm)?
            }
            Role::Player => {
                let seat = acting(seat)?;
                g.go_in(id, &site, Some(seat.character), Answerer::Player)?
            }
        };
        Ok(Json(outcome))
    })
    .await
}

/// Comes out of a map a site leads to, onto the site's cell: a player's
/// character standing on an `entry` of it, or any character the GM names.
pub(super) async fn leave_map(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, map),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<SiteRequest>,
) -> Answer<charming_rpg_engine::Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let map = map_named(g, &map, viewer_of(seat, role))?;
        let (id, _) = looking(g, map, seat, role)?;
        let (character, by) = match role {
            Role::Gm => {
                let named = request
                    .character
                    .ok_or_else(|| ApiError::bad_request("name the `character` to come out"))?;
                (found(g, named)?, Answerer::Gm)
            }
            Role::Player => (acting(seat)?.character, Answerer::Player),
        };
        if g.world().map_of(g.definition(), character) != Some(id) {
            return Err(ApiError::conflict(format!(
                "{} is not on this map",
                g.name(character)
            )));
        }
        Ok(Json(g.come_out(character, by)?))
    })
    .await
}
