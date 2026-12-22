//! The table's safety tools (see Safety tools in docs/server/api-server.md): a world's lines
//! and veils, its scenario's content notes beside them, and the X-card and
//! the pause, which the GM hears with no name, or, where the GM is
//! automatic, everyone does. Not game state: kept beside the world's
//! tokens, and off the Timeline.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Player, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Answer, ApiError, Sent, bearer, blocking, on_world};
use crate::notices::safety_notice;
use crate::safety::{DISCORD_MIN_AGE, ItemInfo, Kind, SafetyError, Signal, meets};
use crate::welcome::AGES;
use crate::worlds::Worlds;
use charming_rpg_dsl::model::GmMode;
use charming_rpg_storage::Role;

/// A line or veil added.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AddRequest {
    kind: Kind,
    text: String,
    /// Kept with no name, so not even the GM knows who added it.
    #[serde(default)]
    anonymous: bool,
}

/// The X-card or the pause, tapped.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SignalRequest {
    kind: Signal,
}

/// A content note of the world's scenario, and the line or veil it meets,
/// if it meets one.
#[derive(Serialize)]
pub(super) struct Note {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    meets: Option<Kind>,
}

impl From<SafetyError> for ApiError {
    fn from(e: SafetyError) -> Self {
        match e {
            SafetyError::Refused(why) => ApiError::bad_request(why),
            SafetyError::NotYours => ApiError::forbidden(
                "only the GM, or the one who added it under their name, can take it away",
            ),
            SafetyError::NoItem(id) => ApiError::not_found(format!(
                "there is no line or veil {id} in this world; it may have been taken away"
            )),
            SafetyError::World(e) => e.into(),
        }
    }
}

/// The signed-in user asking, by id, if they are signed in. A world's
/// token names nobody.
pub(super) fn user_of(worlds: &Worlds, headers: &HeaderMap) -> Option<String> {
    bearer(headers)
        .and_then(|t| worlds.session(t))
        .map(|u| u.id)
}

/// Content notes, each with the line or veil of the world it meets, if it
/// meets one: a line before a veil, as it says more. The one way a note is
/// matched, in the Safety setting and in the scenarios a next chapter may
/// be.
pub(super) fn marked(notes: Vec<String>, items: &[ItemInfo]) -> Vec<Note> {
    notes
        .into_iter()
        .map(|text| {
            let meets = items
                .iter()
                .filter(|i| meets(&text, &i.text))
                .map(|i| i.kind)
                .min();
            Note { text, meets }
        })
        .collect()
}

/// Whether world `world` has an automatic GM now, so nobody is there to hear
/// the X-card, and the table does (see A world with an automatic GM in
/// docs/server/roles.md).
async fn automatic(worlds: &Arc<Worlds>, world: &str) -> Result<bool, ApiError> {
    on_world(Arc::clone(worlds), world.to_string(), |g| {
        Ok(charming_rpg_engine::gm_mode(g.definition(), g.world()) == GmMode::Auto)
    })
    .await
}

/// The world's lines and veils, its scenario's content notes, who added
/// each under their name, for the GM, and the signals not yet seen, for the
/// GM, or for everyone where the GM is automatic.
async fn told(
    worlds: &Arc<Worlds>,
    world: &str,
    role: Role,
    user: Option<String>,
) -> Answer<Value> {
    let (w, id) = (Arc::clone(worlds), world.to_string());
    let gm = role == Role::Gm;
    let open = automatic(worlds, world).await?;
    let hears = gm || open;
    let (items, names, signals) = blocking(move || {
        let items = w.safety().items(&id, user.as_deref())?;
        // Each member's name, to say who added what, for the GM alone
        let names: BTreeMap<String, String> = if gm && items.iter().any(|i| i.by.is_some()) {
            w.members(&id)?
                .into_iter()
                .map(|m| {
                    let name = m.name.or(m.email).unwrap_or_else(|| "a member".into());
                    (m.id, name)
                })
                .collect()
        } else {
            BTreeMap::new()
        };
        let signals = if hears {
            w.safety().signals(&id)?
        } else {
            Vec::new()
        };
        Ok((items, names, signals))
    })
    .await?;
    let (notes, scenario_age) = on_world(Arc::clone(worlds), world.to_string(), |g| {
        let scenario = &g.definition().scenario;
        Ok((scenario.content_notes.clone(), scenario.min_age))
    })
    .await?;
    let notes = marked(notes, &items);
    let age = ages(worlds, world, scenario_age).await?;
    let items: Vec<Value> = items
        .into_iter()
        .map(|i| {
            let mut item = json!(i);
            if gm
                && let Some(by) = &i.by
                && let Some(map) = item.as_object_mut()
            {
                let name = names
                    .get(by)
                    .cloned()
                    .unwrap_or_else(|| "a member who has left".into());
                map.insert("by".into(), json!(name));
            }
            item
        })
        .collect();
    let mut answer = json!({ "items": items, "notes": notes });
    if let Some(age) = age
        && let Some(map) = answer.as_object_mut()
    {
        map.insert("age".into(), json!(age));
    }
    if open && let Some(map) = answer.as_object_mut() {
        map.insert("automatic".into(), json!(true));
    }
    if hears && let Some(map) = answer.as_object_mut() {
        map.insert("signals".into(), json!(signals));
    }
    Ok(Json(answer))
}

/// Who a world is for: the least ages which bear on it, and the one which
/// counts, the highest of them (see Age in MVP62.md).
#[derive(Serialize)]
pub(super) struct Ages {
    /// The highest of the world's, the server's and, where the world is
    /// linked to Discord, Discord's.
    counts: u8,
    /// The world's: its GM's, or else its scenario's.
    #[serde(skip_serializing_if = "Option::is_none")]
    world: Option<u8>,
    /// Whether the GM set the world's, in place of its scenario's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    set: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    scenario: Option<u8>,
    /// The server's, which the operator set.
    #[serde(skip_serializing_if = "Option::is_none")]
    server: Option<u8>,
    /// Discord's, where the world is linked to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    discord: Option<u8>,
}

/// The least age the server's operator set, if any.
fn server_age(worlds: &Worlds) -> Result<Option<u8>, ApiError> {
    match worlds.sign_in() {
        Some(sign_in) => Ok(sign_in.users().welcome_words()?.min_age),
        None => Ok(None),
    }
}

/// The least ages which bear on world `world`, or none if none does.
async fn ages(
    worlds: &Arc<Worlds>,
    world: &str,
    scenario: Option<u8>,
) -> Result<Option<Ages>, ApiError> {
    let (w, id) = (Arc::clone(worlds), world.to_string());
    blocking(move || {
        let set = w.safety().min_age(&id)?;
        let server = server_age(&w)?;
        let linked = w.discord().info(&id)?;
        let discord = (linked.players.is_some() || linked.gms.is_some() || linked.voice.is_some())
            .then_some(DISCORD_MIN_AGE);
        let world = set.or(scenario);
        let Some(counts) = [world, server, discord].into_iter().flatten().max() else {
            return Ok(None);
        };
        Ok(Some(Ages {
            counts,
            world,
            set: set.is_some(),
            scenario,
            server,
            discord,
        }))
    })
    .await
}

/// A world's least age, as its GM sets it: none gives it back to its
/// scenario's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AgeRequest {
    #[serde(default)]
    min_age: Option<Value>,
}

/// A least age as sent (`what` says which age): a whole number from `AGES`. Any other number, however
/// large or small, is refused in the same words, and not in serde's.
pub(super) fn age_sent(sent: &Value, what: &str) -> Result<u8, ApiError> {
    sent.as_i64()
        .and_then(|age| u8::try_from(age).ok())
        .filter(|age| AGES.contains(age))
        .ok_or_else(|| {
            ApiError::bad_request(format!(
                "{what} is from {} to {}, and this is {sent}",
                AGES.start(),
                AGES.end()
            ))
        })
}

/// Sets the world's least age, for its GM: never below the server's, and
/// told to everyone in the world.
pub(super) async fn set_age(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Gm>,
    Sent(request): Sent<AgeRequest>,
) -> Answer<Value> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    blocking(move || {
        let min_age = request
            .min_age
            .as_ref()
            .map(|a| age_sent(a, "a least age"))
            .transpose()?;
        if let Some(age) = min_age
            && let Some(server) = server_age(&w)?
            && age < server
        {
            return Err(ApiError::bad_request(format!(
                "This server is for {server} and older, so its worlds are too."
            )));
        }
        Ok(w.safety().set_min_age(&id, min_age)?)
    })
    .await?;
    tell(&worlds, &world, false).await?;
    told(&worlds, &world, role, user_of(&worlds, &headers)).await
}

/// Tells everyone the lines and veils changed, or the GM alone of a signal.
pub(super) async fn tell(worlds: &Arc<Worlds>, world: &str, secret: bool) -> Result<(), ApiError> {
    let notice = on_world(Arc::clone(worlds), world.to_string(), move |g| {
        Ok(safety_notice(g, secret))
    })
    .await?;
    worlds.tell(world, notice);
    Ok(())
}

pub(super) async fn read_safety(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Value> {
    told(&worlds, &world, role, user_of(&worlds, &headers)).await
}

pub(super) async fn add_item(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(request): Sent<AddRequest>,
) -> Answer<Value> {
    let user = user_of(&worlds, &headers);
    let by = if request.anonymous {
        None
    } else {
        user.clone()
    };
    let (w, id) = (Arc::clone(&worlds), world.clone());
    blocking(move || Ok(w.safety().add(&id, request.kind, &request.text, by)?)).await?;
    tell(&worlds, &world, false).await?;
    told(&worlds, &world, role, user).await
}

pub(super) async fn remove_item(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, item),
        role,
        ..
    }: WorldRole<Player, (String, u64)>,
) -> Answer<Value> {
    let user = user_of(&worlds, &headers);
    let (w, id, mine) = (Arc::clone(&worlds), world.clone(), user.clone());
    blocking(move || {
        Ok(w.safety()
            .remove(&id, item, role == Role::Gm, mine.as_deref())?)
    })
    .await?;
    tell(&worlds, &world, false).await?;
    told(&worlds, &world, role, user).await
}

/// The X-card or the pause: the GM hears of it at once, with no name, or
/// everyone does where the GM is automatic. Who sent it is never passed on
/// from here, so nothing can keep it. The GMs' Discord channel is told too,
/// if the world has one.
pub(super) async fn signal(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Player>,
    Sent(request): Sent<SignalRequest>,
) -> Answer<Value> {
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let news = blocking(move || Ok(w.safety().signal(&id, request.kind, w.now())?)).await?;
    let open = automatic(&worlds, &world).await?;
    tell(&worlds, &world, !open).await?;
    if news {
        worlds.discord().announce(&world, request.kind.told());
    }
    Ok(Json(json!({ "heard": request.kind })))
}

/// The signals have been seen, and are forgotten: by the GM, or by anyone
/// where the GM is automatic, as there is no one else to clear them.
pub(super) async fn seen_signals(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Value> {
    let open = automatic(&worlds, &world).await?;
    if role != Role::Gm && !open {
        return Err(ApiError::forbidden(
            "only the GM can say the X-card and Pause have been seen",
        ));
    }
    let (w, id) = (Arc::clone(&worlds), world.clone());
    blocking(move || Ok(w.safety().seen(&id)?)).await?;
    tell(&worlds, &world, !open).await?;
    told(&worlds, &world, role, user_of(&worlds, &headers)).await
}
