//! Who is in a world: seats, invitations and members (see Players and seats in docs/engine/seats.md and
//! Who is who in a world in docs/server/roles.md).

use std::sync::Arc;

use super::Json;
use super::extract::{Keeper, PathOf, Player, Session, WorldRole};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::json;

use charming_rpg_dsl::model::PlaceName;
use charming_rpg_engine::Outcome;
use charming_rpg_engine::sheet::Place;
use charming_rpg_storage::Role;

use super::library::SeatInfo;
use super::offers::{offer, seated_here, take_back_where};
use super::{
    Answer, ApiError, Sent, as_seat, authorise, authorise_keeper, bearer, blocking, on_world,
    owner_only, seat_keys, seat_named, sign_in, viewer_of,
};
use crate::notices::seat_notice;
use crate::worlds::Worlds;

/// The seats of a world, and who has them (see Players and seats in docs/engine/seats.md).
pub(super) async fn seats(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Vec<SeatInfo>> {
    let me = bearer(&headers).and_then(|t| worlds.session(t));
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let holders = blocking(move || Ok(w.seat_holders(&id)?)).await?;
    let presence = Arc::clone(&worlds.presence);
    let named = world.clone();
    // Seats others play with a world token are taken to a token's holder, as
    // they are closed to them (see A player's world token in SERVER.md)
    let against = if me.is_none() && role == Role::Player {
        let holder = headers
            .get(super::TOKEN_HOLDER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        presence.token_seats_against(&named, holder)
    } else {
        Vec::new()
    };
    as_seat(worlds, world, &headers, role, move |g, seat| {
        // What is told of a seat is as its asker may read it: a seat may
        // play what they cannot see, and mistakes in the rules are the GM's
        let viewer = viewer_of(seat, role);
        let list = seat_keys(g).into_iter().map(|(character, id)| {
            let holder = holders.get(&character);
            let seen = holder
                .filter(|_| role == Role::Gm)
                .map(|h| presence.seen(&named, &h.id));
            let made = g
                .seat_choices(id)
                .map(|c| &c.made_from)
                .filter(|_| g.definition().advancement.is_some());
            let due = made.map(|_| g.level_due(id).map_err(|e| g.error_text(&e)));
            SeatInfo {
                advances: made.is_some(),
                levels: made
                    .map(|m| charming_rpg_engine::edit::levels_gained(g.definition(), m))
                    .unwrap_or_default(),
                level_due: matches!(due, Some(Ok(true))),
                errors: due
                    .and_then(Result::err)
                    .filter(|_| viewer.gm)
                    .into_iter()
                    .collect(),
                name: g.name(id),
                // The game's own words for it, as the party's card says it
                summary: g
                    .form_of(id, Place::at(PlaceName::Party), viewer)
                    .ok()
                    .and_then(|f| f.summary)
                    .filter(|s| !s.is_empty()),
                // The scenario's words on it, for a player choosing who to
                // play (see Choosing who to play in PAGE.md)
                description: Some(g.description(id)).filter(|d| !d.is_empty()),
                taken: holder.is_some() || against.contains(&character),
                yours: holder.is_some_and(|h| me.as_ref().is_some_and(|m| m.id == h.id)),
                held_by: holder
                    .filter(|_| role == Role::Gm)
                    .map(|h| h.email.clone().unwrap_or_else(|| h.id.clone())),
                online: seen.is_some_and(|s| s.online),
                last_here: seen.and_then(|s| s.last_here),
                playing: g
                    .playing(id)
                    .filter(|e| viewer.gm || g.can_see(*e, viewer))
                    .map(|e| g.name(e)),
                own_dice: g.world().own_dice.contains(&id),
                aside: g.world().aside(id),
                token_last: presence
                    .token_last(&named, &character)
                    .filter(|_| role == Role::Gm),
                character,
                id,
            }
        });
        Ok(Json(list.collect()))
    })
    .await
}

/// A seat's own dice, on or off.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OwnDice {
    on: bool,
}

/// Turns a seat's own dice on or off (see Own dice in docs/engine/randomness.md), for its
/// player or the GM.
pub(super) async fn set_own_dice(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, key),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(body): Sent<OwnDice>,
) -> Answer<Outcome> {
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let id = seat_named(g, &key)?;
        let viewer = viewer_of(seat, role);
        let outcome = g.set_own_dice(id, body.on, viewer)?;
        Ok(Json(g.outcome_as(outcome, viewer)))
    })
    .await
}

/// What a member brings to a seat: a character from their library, or none.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Claim {
    library: Option<String>,
}

/// A member takes a free seat, in place of any they hold, or offers a
/// character for it.
pub(super) async fn claim_seat(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    WorldRole {
        path: (world, character),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    body: Bytes,
) -> Answer<serde_json::Value> {
    let claim: Claim = if body.is_empty() {
        Claim::default()
    } else {
        super::read_body(&body)?
    };
    if role == Role::Gm {
        return Err(ApiError::forbidden(
            "a GM runs the world, and cannot also play in it; a player in one world can be the GM of another",
        ));
    }
    let keys = on_world(Arc::clone(&worlds), world.clone(), |g| Ok(seat_keys(g))).await?;
    if !keys.iter().any(|(key, _)| *key == character) {
        return Err(ApiError::not_found(format!(
            "there is no seat `{character}` in world `{world}`"
        )));
    }
    // A lone seat can still take a library character, which is how someone
    // plays a character of their own alone. It is shared like any other.
    if let Some(library) = claim.library {
        return offer(&worlds, world, character, user, library).await;
    }
    if keys.len() == 1 {
        return Err(ApiError::conflict(
            "this world's one character is shared, so there is no seat to claim",
        ));
    }
    let (w, id, seat) = (Arc::clone(&worlds), world.clone(), character.clone());
    blocking(move || {
        if seated_here(&worlds, &world, &user.id)?.is_some() {
            return Err(ApiError::conflict(
                "you have a library character in this world; take it back first",
            ));
        }
        if worlds.claim_seat(&world, &user, &character)? {
            Ok(())
        } else {
            Err(ApiError::conflict(format!(
                "someone else holds seat `{character}`"
            )))
        }
    })
    .await?;
    tell_seats(&w, &id).await?;
    Ok(Json(json!({ "world": id, "character": seat })))
}

/// Tells the world's streams that who holds a seat changed, which is not on
/// the Timeline.
pub(super) async fn tell_seats(worlds: &Arc<Worlds>, world: &str) -> Result<(), ApiError> {
    let notice = on_world(Arc::clone(worlds), world.to_string(), |g| {
        Ok(seat_notice(g))
    })
    .await?;
    worlds.tell(world, notice);
    Ok(())
}

/// Frees a seat: its holder, or the GM. A library character in it goes back
/// to its library first, with what it gained.
pub(super) async fn free_seat(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, character),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
) -> Answer<serde_json::Value> {
    let me = bearer(&headers).and_then(|t| worlds.session(t));
    let (w, id, key) = (Arc::clone(&worlds), world.clone(), character.clone());
    let presence = Arc::clone(&worlds.presence);
    let by_token = blocking(move || {
        let holders = w.seat_holders(&id)?;
        let Some(holder) = holders.get(&key) else {
            // A seat a world token's holder plays: the GM's to free
            if role == Role::Gm && presence.token_freed(&id, &key) {
                return Ok(true);
            }
            return Err(ApiError::not_found(format!(
                "nobody holds seat `{key}` in world `{id}`"
            )));
        };
        if role != Role::Gm && me.is_none_or(|m| m.id != holder.id) {
            return Err(ApiError::forbidden(
                "only the GM can free someone else's seat",
            ));
        }
        Ok(false)
    })
    .await?;
    if by_token {
        tell_seats(&worlds, &world).await?;
        return Ok(Json(json!({ "world": world, "freed": character })));
    }
    let seat = character.clone();
    take_back_where(&worlds, &world, move |p| p.seat == seat).await?;
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let freed = character.clone();
    blocking(move || Ok(w.free_seat(&id, &freed)?)).await?;
    tell_seats(&worlds, &world).await?;
    Ok(Json(json!({ "world": world, "freed": character })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JoinRequest {
    /// The code of an invitation from the world's GM.
    pub(super) code: String,
}

/// A signed-in user joins a world with an invitation, which is how its GM
/// says they may (see Who is who in a world in docs/server/roles.md).
pub(super) async fn join(
    State(worlds): State<Arc<Worlds>>,
    PathOf(world): PathOf<String>,
    Session(user): Session,
    Sent(body): Sent<JoinRequest>,
) -> Answer<serde_json::Value> {
    let given_up = give_up_seat(&worlds, &world, &user.id, &body.code).await?;
    let (w, code, me) = (Arc::clone(&worlds), body.code.clone(), user.clone());
    let named = blocking(move || Ok(w.invited_to(&code)?.and_then(|(_, _, seat)| seat))).await?;
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let role = blocking(move || match w.join(&id, &user, &body.code)? {
        Some(role) => Ok(role),
        None => Err(ApiError::forbidden(format!(
                "that is not a good invitation to world `{id}`: it may have been used, or run out; ask its GM for another"
            ),
        )),
    })
    .await?;
    if given_up && role == Role::Gm {
        tell_seats(&worlds, &world).await?;
    }
    let seat = take_named_seat(&worlds, &world, &me, role, named).await?;
    Ok(Json(joined(&world, role, seat)))
}

/// What joining tells: the world and the role, and the seat taken if the
/// invitation named one which was free.
fn joined(world: &str, role: Role, seat: Option<String>) -> serde_json::Value {
    let mut told = json!({ "world": world, "role": role });
    if let Some(seat) = seat {
        told["seat"] = json!(seat);
    }
    told
}

/// The seat an invitation named, taken for whoever joined with it if it is
/// free: the key of the seat they now hold, or `null` where it named none,
/// or someone else has it, and they choose as any newcomer does.
async fn take_named_seat(
    worlds: &Arc<Worlds>,
    world: &str,
    user: &crate::signin::User,
    role: Role,
    named: Option<String>,
) -> Result<Option<String>, ApiError> {
    let Some(seat) = named.filter(|_| role == Role::Player) else {
        return Ok(None);
    };
    let (w, id, me, key) = (
        Arc::clone(worlds),
        world.to_string(),
        user.clone(),
        seat.clone(),
    );
    let got = blocking(move || Ok(w.claim_seat(&id, &me, &key)?)).await?;
    if got {
        tell_seats(worlds, world).await?;
    }
    Ok(got.then_some(seat))
}

/// Someone an invitation makes GM gives up their seat as they join, so a
/// library character in it goes back to its library first, with what it
/// gained, as freeing the seat does; while it cannot, the invitation is not
/// used, and they are told why (see Leaving a world in docs/engine/statuses.md). Whether
/// they hold a seat to give up.
async fn give_up_seat(
    worlds: &Arc<Worlds>,
    world: &str,
    user: &str,
    code: &str,
) -> Result<bool, ApiError> {
    let (w, id, me, code) = (
        Arc::clone(worlds),
        world.to_string(),
        user.to_string(),
        code.to_string(),
    );
    let held = blocking(move || {
        if w.invited_to(&code)?.map(|(world, role, _)| (world, role))
            != Some((id.clone(), Role::Gm))
        {
            return Ok(None);
        }
        let member = w.members(&id)?.into_iter().find(|m| m.id == me);
        Ok(member.and_then(|m| m.character))
    })
    .await?;
    let Some(seat) = held else {
        return Ok(false);
    };
    take_back_where(worlds, world, move |p| p.seat == seat).await?;
    Ok(true)
}

/// Which world an invitation is to, by its name, and the role it gives,
/// for one signed in who holds its code, before they use it: the page asks
/// whether to join it by name (see Invitations in SERVER.md). It
/// uses nothing up. A code which would not join is refused as joining
/// would refuse it, so only the holder of a good code learns the name.
pub(super) async fn check_invitation(
    State(worlds): State<Arc<Worlds>>,
    Session(_): Session,
    Sent(body): Sent<JoinRequest>,
) -> Answer<serde_json::Value> {
    let w = Arc::clone(&worlds);
    let (world, role, name, seat) = blocking(move || {
        let (world, role, seat) = w.invited_to(&body.code)?.ok_or_else(|| {
            ApiError::forbidden(
                "that is not a good invitation: it may have been used, or run out; ask the GM for another",
            )
        })?;
        let name = w.name_of(&world).unwrap_or_else(|| world.clone());
        Ok((world, role, name, seat))
    })
    .await?;
    // The seat it names, by its character's name, so whoever holds the code
    // is told whom they are to play
    let seat_name = match &seat {
        Some(key) => {
            let key = key.clone();
            on_world(Arc::clone(&worlds), world.clone(), move |g| {
                Ok(seat_keys(g)
                    .into_iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, id)| g.name(id)))
            })
            .await?
        }
        None => None,
    };
    let mut told = json!({ "world": world, "name": name, "role": role });
    if let (Some(key), Some(named)) = (seat, seat_name) {
        told["seat"] = json!(key);
        told["seat_name"] = json!(named);
    }
    Ok(Json(told))
}

/// The same, by the code alone, as someone invited may not know the world.
pub(super) async fn join_by_code(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(body): Sent<JoinRequest>,
) -> Answer<serde_json::Value> {
    let refused = || {
        ApiError::forbidden(
            "that is not a good invitation: it may have been used, or run out; ask the GM for another",
        )
    };
    let w = Arc::clone(&worlds);
    let code = body.code.clone();
    let (world, _, named) = blocking(move || w.invited_to(&code)?.ok_or_else(refused)).await?;
    let given_up = give_up_seat(&worlds, &world, &user.id, &body.code).await?;
    let (w, id, me) = (Arc::clone(&worlds), world.clone(), user.clone());
    let role = blocking(move || w.join(&id, &user, &body.code)?.ok_or_else(refused)).await?;
    if given_up && role == Role::Gm {
        tell_seats(&worlds, &world).await?;
    }
    let seat = take_named_seat(&worlds, &world, &me, role, named).await?;
    Ok(Json(joined(&world, role, seat)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InviteRequest {
    /// Player, unless it says.
    pub(super) role: Option<Role>,
    /// The key of the seat it is for, a player's only: whoever joins with it
    /// takes the seat if it is free.
    pub(super) seat: Option<String>,
}

/// Makes an invitation. Only a GM can invite a GM.
pub(super) async fn invite(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole { path: world, .. }: WorldRole<Keeper>,
    Sent(body): Sent<InviteRequest>,
) -> Result<impl IntoResponse, ApiError> {
    sign_in(&worlds)?;
    let role = body.role.unwrap_or(Role::Player);
    if role == Role::Gm {
        authorise(&worlds, &world, &headers, Role::Gm).await?;
    }
    if let Some(seat) = &body.seat {
        if role == Role::Gm {
            return Err(ApiError::bad_request(
                "a GM holds no seat, so an invitation for a GM cannot name one",
            ));
        }
        let key = seat.clone();
        let (w, id) = (Arc::clone(&worlds), world.clone());
        let held = blocking(move || Ok(w.seat_holders(&id)?.contains_key(&key))).await?;
        let keys = on_world(Arc::clone(&worlds), world.clone(), |g| Ok(seat_keys(g))).await?;
        if !keys.iter().any(|(k, _)| k == seat) {
            return Err(ApiError::not_found(format!(
                "there is no seat `{seat}` in world `{world}`"
            )));
        }
        if keys.len() == 1 {
            return Err(ApiError::conflict(
                "this world's one character is shared, so there is no seat to name",
            ));
        }
        if held {
            return Err(ApiError::conflict(format!(
                "someone already plays seat `{seat}`; free it first, or invite without a seat"
            )));
        }
    }
    let seat = body.seat;
    let (invite, code) = blocking(move || Ok(worlds.invite(&world, role, seat)?)).await?;
    // The only time the code is shown: the server keeps only its hash.
    Ok((
        StatusCode::CREATED,
        Json(json!({ "invite": invite, "code": code })),
    ))
}

pub(super) async fn invites(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Keeper>,
) -> Answer<Vec<charming_rpg_storage::Invite>> {
    sign_in(&worlds)?;
    blocking(move || Ok(Json(worlds.invites(&world)?))).await
}

/// Takes an invitation back, before it is used.
pub(super) async fn remove_invite(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Keeper, (String, String)>,
) -> Answer<serde_json::Value> {
    sign_in(&worlds)?;
    blocking(move || {
        if worlds.remove_invite(&world, &id)? {
            Ok(Json(json!({ "world": world, "removed": id })))
        } else {
            Err(ApiError::not_found(format!("no invitation `{id}`")))
        }
    })
    .await
}

/// Who belongs to a world, for its GM (see Members in docs/server/roles.md).
pub(super) async fn members(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Keeper>,
) -> Answer<Vec<serde_json::Value>> {
    sign_in(&worlds)?;
    blocking(move || {
        // Each with whether they have the world open now, or when they last
        // did since the server started (see Who is online in docs/server/roles.md)
        let list = worlds.members(&world)?.into_iter().map(|m| {
            let seen = worlds.presence.seen(&world, &m.id);
            let mut one = serde_json::to_value(&m).unwrap_or_default();
            if let Some(fields) = one.as_object_mut() {
                fields.insert("online".into(), json!(seen.online));
                if let Some(at) = seen.last_here {
                    fields.insert("last_here".into(), json!(at));
                }
            }
            one
        });
        Ok(Json(list.collect()))
    })
    .await
}

/// Takes someone out of a world: the GM anyone, a member themselves.
pub(super) async fn remove_member(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, user),
        ..
    }: WorldRole<Player, (String, String)>,
) -> Answer<serde_json::Value> {
    sign_in(&worlds)?;
    let leaving = bearer(&headers)
        .and_then(|t| worlds.session(t))
        .is_some_and(|me| me.id == user);
    if leaving {
    } else {
        authorise_keeper(&worlds, &world, &headers).await?;
    }
    // What they brought goes back to their library first, with what it
    // gained, unless they cannot be taken out.
    let (w, id, who) = (Arc::clone(&worlds), world.clone(), user.clone());
    let (creator, role) = blocking(move || {
        let members = w.members(&id)?;
        let them = members.iter().find(|m| m.id == who);
        Ok((them.is_some_and(|m| m.creator), them.map(|m| m.role)))
    })
    .await?;
    // Another GM goes at the creator's word alone
    if !leaving && role == Some(Role::Gm) {
        owner_only(&worlds, &world, &headers, "remove another GM").await?;
    }
    if !creator {
        let owner = user.clone();
        take_back_where(&worlds, &world, move |p| p.owner == owner).await?;
    }
    let (w, id, gone) = (Arc::clone(&worlds), world.clone(), user.clone());
    let removed = blocking(move || Ok(w.remove_member(&id, &gone)?)).await?;
    if !removed {
        return Err(ApiError::not_found(format!(
            "`{user}` is not a member of world `{world}`"
        )));
    }
    // Their open windows are told at once: a stream ends before a notice its
    // token no longer gives it, so theirs ends here, and its client finds it
    // is shut out, rather than at its next request. Whoever holds a seat in
    // the world, and the GM's People, read who holds what again.
    tell_seats(&worlds, &world).await?;
    Ok(Json(json!({ "world": world, "removed": user })))
}
