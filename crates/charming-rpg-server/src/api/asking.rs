//! Who a request is from, and what they may do: their token or session, their
//! role in a world, and the seat they play.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{Game, Viewer};
use charming_rpg_storage::{Role, SqliteStorage};

use crate::presence::Refused;
use crate::signin::{SignIn, SignInError, User};
use crate::worlds::{WorldError, Worlds};

use super::{ApiError, asker_is_gm, blocking, cookies, on_world};

/// The token in `Authorization: Bearer <token>`, if any.
pub(super) fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
}

/// What `token` makes its holder in `world`: a session by its member, any
/// other token by the world's own tokens. `None` if it is neither.
pub(super) async fn role_of(
    worlds: Arc<Worlds>,
    world: String,
    token: String,
) -> Result<Option<Role>, ApiError> {
    blocking(move || {
        Ok(match worlds.session(&token) {
            Some(user) => match worlds.member_role(&world, &user)? {
                Some(role) => Some(role),
                None => {
                    return Err(ApiError::forbidden(format!(
                            "you are not a member of world `{world}`; ask its GM for a token, and join with it"
                        ),
                    ));
                }
            },
            // A token which is no one's session for a world which is not
            // there is as wrong as for one which is, so it does not tell
            // whether a world exists
            None if !worlds.world_tokens() => {
                return Err(ApiError::unauthorized(
                    "this server does not take world tokens; sign in, and join the world with an invitation",
                ));
            }
            None => match worlds.role(&world, &token) {
                Err(WorldError::NoWorld(_)) => None,
                other => other?,
            },
        })
    })
    .await
}

/// Checks the request carries a token of `world` which may do what `needs`
/// may, and gives whose token it is (see Tokens on the server in docs/server/api-server.md).
pub(super) async fn authorise(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
    needs: Role,
) -> Result<Role, ApiError> {
    let Some(token) = bearer(headers).map(String::from) else {
        // The same for a world which does not exist, so it does not tell
        // whether one does to someone with no token
        return Err(ApiError::unauthorized(format!(
            "this needs one of world `{world}`'s tokens, as `Authorization: Bearer <token>`; they were given when the world was created"
        )));
    };
    match role_of(Arc::clone(worlds), world.to_string(), token).await? {
        None => Err(ApiError::unauthorized(format!(
            "that token is not one of world `{world}`'s tokens"
        ))),
        Some(role) if role < needs => Err(ApiError::forbidden(if worlds.sign_in().is_some() {
            "only the GM can do this; send the GM's token, or sign in as the GM"
        } else {
            "only the GM can do this; send the GM's token"
        })),
        Some(role) => {
            asker_is_gm(role);
            Ok(role)
        }
    }
}

/// The character a request plays, and who is playing it (see Players and seats in docs/engine/seats.md).
#[derive(Clone, Copy)]
pub(super) struct Seat {
    /// What the seat plays for now, which is usually the seat (see Swap and possession in docs/engine/seats.md).
    pub(super) character: EntityId,
    pub(super) by: Answerer,
    /// The seat plays nothing, so `character` is its own, to look from.
    pub(super) watching: bool,
}

pub(super) const NAMED_SEAT: &str = "charming-character";

/// Who plays with a world token, as the client makes up for itself, so two
/// holders of one token are told apart (see A player's world token in
/// SERVER.md).
pub(super) const TOKEN_HOLDER: &str = "charming-holder";

/// Which seat a request plays, of `seats`, in order, given `holders`, by the
/// character's key or id. `None` for a player with no seat yet (see Who plays which seat in docs/server/roles.md).
pub(super) fn pick_seat(
    seats: &[(String, EntityId)],
    holders: &BTreeMap<String, String>,
    named: Option<&str>,
    user: Option<&User>,
    role: Role,
) -> Result<Option<Seat>, ApiError> {
    let as_player = |character| Seat {
        character,
        by: Answerer::Player,
        watching: false,
    };
    let as_gm = |character| Seat {
        character,
        by: Answerer::Gm,
        watching: false,
    };
    let for_role = |character| match role {
        Role::Player => as_player(character),
        Role::Gm => as_gm(character),
    };
    let own = user.and_then(|u| {
        seats
            .iter()
            .find(|(key, _)| holders.get(key).is_some_and(|holder| *holder == u.id))
    });
    if let Some(key) = named {
        // By its key, or its character's id
        let by_id = key.parse::<u64>().ok().map(EntityId);
        let Some((key, id)) = seats
            .iter()
            .find(|(seat, id)| seat == key || by_id == Some(*id))
        else {
            return Err(ApiError::not_found(format!(
                "there is no seat `{key}` in this world; `seats` lists them"
            )));
        };
        let holder = holders.get(key);
        return if own.is_some_and(|(mine, _)| mine == key) {
            Ok(Some(as_player(*id)))
        } else if role == Role::Gm {
            Ok(Some(as_gm(*id)))
        } else if seats.len() == 1 || (user.is_none() && holder.is_none()) {
            Ok(Some(as_player(*id)))
        } else {
            Err(ApiError::forbidden(format!(
                "seat `{key}` is not yours; claim a free one"
            )))
        };
    }
    if let [(_, id)] = seats {
        return Ok(Some(for_role(*id)));
    }
    if let Some((_, id)) = own {
        return Ok(Some(as_player(*id)));
    }
    Ok(match (role, user) {
        (Role::Gm, _) => seats.first().map(|(_, id)| as_gm(*id)),
        (Role::Player, None) => seats
            .iter()
            .find(|(key, _)| !holders.contains_key(key))
            .map(|(_, id)| as_player(*id)),
        (Role::Player, Some(_)) => None,
    })
}

/// The seat a request plays, if any, as `as_seat` chooses it.
pub(super) async fn seat_of(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
    role: Role,
) -> Result<Option<Seat>, ApiError> {
    as_seat(
        Arc::clone(worlds),
        world.to_string(),
        headers,
        role,
        |_, seat| Ok(seat),
    )
    .await
}

/// The key of the seat a request plays, if any.
pub(super) async fn seat_key_of(
    worlds: Arc<Worlds>,
    world: String,
    headers: &HeaderMap,
    role: Role,
) -> Result<Option<String>, ApiError> {
    as_seat(worlds, world, headers, role, |g, seat| {
        Ok(seat.and_then(|seat| {
            seat_keys(g)
                .into_iter()
                .find_map(|(key, id)| (id == seat.character).then_some(key))
        }))
    })
    .await
}

/// Runs `f` on a world as the seat the request plays, chosen in the same
/// job, so a swap between the two cannot make it act as what the seat
/// played before (see Swap and possession in docs/engine/seats.md). A world with one seat, or none, needs one
/// job; one with several asks the database who holds each first, then
/// chooses and runs `f` in a second.
pub(super) async fn as_seat<R: Send + 'static, F>(
    worlds: Arc<Worlds>,
    world: String,
    headers: &HeaderMap,
    role: Role,
    f: F,
) -> Result<R, ApiError>
where
    F: FnOnce(&mut Game<SqliteStorage>, Option<Seat>) -> Result<R, ApiError> + Send + 'static,
{
    let named = headers
        .get(NAMED_SEAT)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let user = bearer(headers).and_then(|t| worlds.session(t));
    let holder = headers
        .get(TOKEN_HOLDER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    // The page names its seat once its holder has chosen: before, what it
    // reads plays no seat, as only the first free one is shown to it
    let noting = named.is_some() || !headers.contains_key(cookies::FROM_PAGE);
    let first_holder = holder.clone();
    let (first_named, first_user) = (named.clone(), user.clone());
    let (first_worlds, first_world) = (Arc::clone(&worlds), world.clone());
    let (second_worlds, world_again) = (Arc::clone(&worlds), world.clone());
    // The request's span says which character the seat plays
    let request = tracing::Span::current();
    let first_request = request.clone();
    let first = on_world(Arc::clone(&worlds), world.clone(), move |g| {
        let seats = seats_for(g, first_named.as_deref(), role);
        if seats.len() > 1 {
            return Ok(Err(f));
        }
        let none = BTreeMap::new();
        let seat = chosen(
            g,
            &seats,
            &none,
            first_named.as_deref(),
            first_user.as_ref(),
            role,
        )?;
        record_seat(&first_request, seat.as_ref());
        note_token(
            g,
            (&first_worlds, &first_world, &first_holder),
            first_user.as_ref(),
            role,
            seat.as_ref().filter(|_| noting),
            true,
        )?;
        f(g, seat).map(Ok)
    })
    .await?;
    let f = match first {
        Ok(answer) => return Ok(answer),
        Err(f) => f,
    };
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let held = blocking(move || Ok(w.held(&id)?)).await?;
    let mut held = held.seats.clone();
    if named.is_none() && user.is_none() && role == Role::Player {
        // The first free seat is not one another token holder plays
        for key in second_worlds
            .presence
            .token_seats_against(&world_again, &holder)
        {
            held.entry(key)
                .or_insert_with(|| "a world token".to_string());
        }
    }
    on_world(worlds, world, move |g| {
        let seats = seats_for(g, named.as_deref(), role);
        let seat = chosen(g, &seats, &held, named.as_deref(), user.as_ref(), role)?;
        record_seat(&request, seat.as_ref());
        note_token(
            g,
            (&second_worlds, &world_again, &holder),
            user.as_ref(),
            role,
            seat.as_ref().filter(|_| noting),
            false,
        )?;
        f(g, seat)
    })
    .await
}

/// A world token's holder plays this seat, which the GM's People says, as the token
/// has no account to say it (see A player's world token in SERVER.md). Another
/// holder's seat is refused, unless the world has the one seat, which is shared.
pub(super) fn note_token(
    g: &Game<SqliteStorage>,
    at: (&Worlds, &str, &str),
    user: Option<&User>,
    role: Role,
    seat: Option<&Seat>,
    shared: bool,
) -> Result<(), ApiError> {
    let (worlds, world, holder) = at;
    if user.is_some() || role != Role::Player {
        return Ok(());
    }
    let Some(seat) = seat else {
        return Ok(());
    };
    let Some((key, _)) = seat_keys(g)
        .into_iter()
        .find(|(_, id)| *id == seat.character)
    else {
        return Ok(());
    };
    worlds
        .presence
        .token_played(world, &key, holder, shared)
        .map_err(|refused| match refused {
            Refused::Held(last) => ApiError::conflict(format!(
                "seat `{key}` is played by someone else with a world token, last here {}; choose another, or ask the GM to free it in People",
                crate::presence::ago(last)
            )),
            Refused::Freed => ApiError::conflict(format!(
                "the GM freed seat `{key}` from you; choose another, or ask the GM"
            )),
        })
}

/// Records in the request's span which character its seat plays, if any.
pub(super) fn record_seat(request: &tracing::Span, seat: Option<&Seat>) {
    if let Some(seat) = seat {
        request.record("charming.seat", crate::telemetry::number(seat.character.0));
    }
}

/// The seats a request may play: each seat by its key, and for the GM,
/// anything else they name.
pub(super) fn seats_for(
    g: &Game<SqliteStorage>,
    named: Option<&str>,
    role: Role,
) -> Vec<(String, EntityId)> {
    let mut seats = seat_keys(g);
    // The GM can act for anything in the world, by its key or id.
    if let Some(key) = named.filter(|k| role == Role::Gm && !seats.iter().any(|s| s.0 == *k)) {
        let id = key.parse().ok().map(EntityId);
        let id = id.filter(|id| g.world().entity(*id).is_some());
        if let Some(id) = g.by_key(key).or(id) {
            seats.push((key.to_string(), id));
        }
    }
    seats
}

/// The seat chosen from `seats`, as it plays now.
pub(super) fn chosen(
    g: &Game<SqliteStorage>,
    seats: &[(String, EntityId)],
    holders: &BTreeMap<String, String>,
    named: Option<&str>,
    user: Option<&User>,
    role: Role,
) -> Result<Option<Seat>, ApiError> {
    let seat = pick_seat(seats, holders, named, user, role)?;
    // A seat set aside plays nothing for now, so its player watches (see A
    // seat set aside in docs/engine/seats.md)
    let plays: BTreeMap<EntityId, Option<EntityId>> = seats
        .iter()
        .map(|(_, id)| (*id, g.playing(*id).filter(|_| !g.world().aside(*id))))
        .collect();
    Ok(seat.map(|s| plays_as(s, &plays)))
}

/// A player's seat as it is for now: what it plays, if not itself. The GM
/// looks as what they name.
pub(super) fn plays_as(mut seat: Seat, plays: &BTreeMap<EntityId, Option<EntityId>>) -> Seat {
    if seat.by == Answerer::Player
        && let Some(playing) = plays.get(&seat.character)
    {
        match playing {
            Some(entity) => seat.character = *entity,
            None => seat.watching = true,
        }
    }
    seat
}

/// The seat with this key, if the world has one.
pub(super) fn seat_by_key(game: &Game<SqliteStorage>, key: &str) -> Option<EntityId> {
    seat_keys(game)
        .into_iter()
        .find_map(|(k, id)| (k == key).then_some(id))
}

/// The seat with this key, or the refusal which says there is none.
pub(super) fn seat_named(game: &Game<SqliteStorage>, key: &str) -> Result<EntityId, ApiError> {
    seat_by_key(game, key).ok_or_else(|| ApiError::not_found(format!("there is no seat `{key}`")))
}

/// Every seat of the world by its key, those set aside too, as their
/// players keep them.
pub(super) fn seat_keys(game: &Game<SqliteStorage>) -> Vec<(String, EntityId)> {
    game.all_seats()
        .into_iter()
        .filter_map(|id| Some((game.world().entity(id)?.key.clone()?, id)))
        .collect()
}

/// Who a request looks as (see Visibility in docs/engine/visibility.md). A GM sees everything, in their
/// own seat too.
pub(super) fn viewer_of(seat: Option<Seat>, role: Role) -> Viewer {
    let character = seat.map(|s| s.character);
    match role {
        Role::Player if seat.is_some_and(|s| s.watching) => Viewer::watching(character),
        Role::Player => Viewer::player(character),
        Role::Gm => Viewer::gm(character),
    }
}

/// The seat of something which acts, which a seat playing nothing cannot.
pub(super) fn acting(seat: Option<Seat>) -> Result<Seat, ApiError> {
    let seat = seated(seat)?;
    if seat.watching {
        return Err(ApiError::conflict(
            "your seat is playing nothing for now, so you can only watch",
        ));
    }
    Ok(seat)
}

/// The seat of something which needs one.
pub(super) fn seated(seat: Option<Seat>) -> Result<Seat, ApiError> {
    seat.ok_or_else(|| {
        ApiError::conflict("you have no character in this world yet; claim a free one from `seats`")
    })
}

/// Checks the request is from someone who looks after a world: its GM, or
/// the user who created it, as a world with an automatic GM has no other.
pub(super) async fn authorise_keeper(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
) -> Result<Role, ApiError> {
    if let Some(user) = bearer(headers).and_then(|t| worlds.session(t)) {
        let (w, id) = (Arc::clone(worlds), world.to_string());
        if blocking(move || Ok(w.is_creator(&id, &user)?)).await? {
            // A creator who is a player looks after the world, and is
            // still told no more than a player (see A world with an
            // automatic GM in docs/server/roles.md).
            return authorise(worlds, world, headers, Role::Player).await;
        }
    }
    authorise(worlds, world, headers, Role::Gm).await
}

/// Checks a keeper may do what is for a world's creator, or the server's
/// operator, alone: remove the world, replace its tokens, or remove another
/// GM (see Who is who in a world in docs/server/roles.md). Other GMs keep the rest.
/// Without sign-in no one is told apart, so any GM may. `what` finishes the
/// sentence which says why not, e.g. "remove it".
pub(super) async fn owner_only(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
    what: &str,
) -> Result<(), ApiError> {
    let Some(token) = bearer(headers) else {
        return Ok(());
    };
    if worlds.sign_in().is_none() || worlds.is_operator(token) {
        return Ok(());
    }
    if let Some(user) = worlds.session(token) {
        let (w, id) = (Arc::clone(worlds), world.to_string());
        if blocking(move || Ok(w.is_creator(&id, &user)?)).await? {
            return Ok(());
        }
    }
    Err(ApiError::forbidden(format!(
        "Only the GM who made this world, or the server's operator, can {what}"
    )))
}

/// Checks the request may create and list worlds (see `Worlds::server_access`).
pub(super) fn server_access(worlds: &Worlds, headers: &HeaderMap) -> Result<(), ApiError> {
    if worlds.server_access(bearer(headers)) {
        Ok(())
    } else if worlds.sign_in().is_some() {
        Err(ApiError::unauthorized(
            "this needs you to sign in, or the server's token, as `Authorization: Bearer <token>`",
        ))
    } else {
        Err(ApiError::unauthorized(
            "this needs the server's token, as `Authorization: Bearer <token>`; it was set when the server was started",
        ))
    }
}

/// The signed-in user making the request.
pub(super) fn signed_in(worlds: &Worlds, headers: &HeaderMap) -> Result<User, ApiError> {
    if worlds.sign_in().is_none() {
        return Err(no_sign_in());
    }
    bearer(headers)
        .and_then(|t| worlds.session(t))
        .ok_or_else(|| {
            ApiError::unauthorized("this needs you to sign in; send your session as `Authorization: Bearer <token>`, or refresh it if it has run out",
            )
        })
}

pub(super) fn no_sign_in() -> ApiError {
    ApiError::not_found("this server has no sign-in; it was started without `--oidc-issuer`")
}

/// The server's sign-in, shared with blocking work.
pub(super) fn sign_in(worlds: &Arc<Worlds>) -> Result<Arc<Worlds>, ApiError> {
    worlds
        .sign_in()
        .map(|_| Arc::clone(worlds))
        .ok_or_else(no_sign_in)
}

/// Runs `f` on the server's sign-in, which waits for the identity provider,
/// `SIGN_INS_AT_ONCE` at a time in the whole server, so those who send
/// sign-ins cannot take the threads the rest need (see Limits in docs/server/api-server.md).
pub(super) async fn with_sign_in<R: Send + 'static>(
    worlds: Arc<Worlds>,
    f: impl FnOnce(&SignIn, u64) -> Result<R, SignInError> + Send + 'static,
) -> Result<R, ApiError> {
    let worlds = sign_in(&worlds)?;
    let Some(turn) = worlds.sign_in_turn() else {
        return Err(ApiError::unavailable(
            "the server is busy signing others in; try again in a moment",
        ));
    };
    blocking(move || {
        let _turn = turn;
        let provider = worlds.sign_in().ok_or_else(no_sign_in)?;
        Ok(f(provider, worlds.now())?)
    })
    .await
}
