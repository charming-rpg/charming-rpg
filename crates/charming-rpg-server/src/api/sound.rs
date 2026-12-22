//! Sound for the table (see Assets in a world in docs/server/api-server.md): what each of
//! three channels plays, kept beside the world, off the Timeline, with when
//! it started by the server's clock, so every page plays it from the same
//! point.

use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Player, WorldRole};
use axum::extract::State;
use axum::http::HeaderMap;
use charming_rpg_engine::Game;
use charming_rpg_storage::{PlayingSound, Role, SqliteStorage};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answer, ApiError, Sent, as_seat, bearer, on_world, viewer_of};
use crate::files;
use crate::notices::sound_notice;
use crate::worlds::Worlds;

/// The channels, by name and label.
pub(super) const CHANNELS: [(&str, &str); 3] = [
    ("music", "Music"),
    ("ambience", "Ambience"),
    ("effects", "Effects"),
];

/// What plays, as everyone is told it: each sound with its file's address
/// and how far in it is, `at`, worked out as it is answered, so a page's own
/// clock does not matter. A sound played once which has ended is left out.
fn playing(worlds: &Worlds, g: &Game<SqliteStorage>, now: u64) -> Result<Vec<Value>, ApiError> {
    let mut out = Vec::new();
    for sound in g.storage().sounds().map_err(ApiError::world_file)? {
        let Some(asset) = g
            .storage()
            .asset(sound.asset)
            .map_err(ApiError::world_file)?
        else {
            continue;
        };
        let at = now.saturating_sub(sound.started);
        if !sound.again && asset.length_ms.is_some_and(|l| at >= l) {
            continue;
        }
        let url =
            files::ending_of(&asset.media).map(|e| worlds.served().address(&asset.hash, e, now));
        out.push(json!({
            "channel": sound.channel,
            "asset": asset.id,
            "label": asset.label,
            "url": url,
            "again": sound.again,
            "volume": sound.volume,
            "at": at,
            "length_ms": asset.length_ms,
        }));
    }
    Ok(out)
}

/// What each channel plays, for anyone in the world; for the GM, who has
/// said whether their sound is on.
pub(super) async fn sound(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Value> {
    let listening = worlds.listening(&world);
    let worlds2 = Arc::clone(&worlds);
    on_world(worlds, world, move |g| {
        let now = worlds2.now();
        let channels: Vec<Value> = CHANNELS
            .iter()
            .map(|(name, label)| json!({ "channel": name, "label": label }))
            .collect();
        let mut out = json!({ "channels": channels, "playing": playing(&worlds2, g, now)? });
        if role == Role::Gm {
            let heard: Vec<Value> = listening
                .iter()
                .map(|(who, on)| json!({ "who": who, "on": on }))
                .collect();
            out["listening"] = json!(heard);
        }
        Ok(Json(out))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Play {
    asset: u64,
    #[serde(default)]
    again: bool,
    volume: Option<u8>,
}

fn channel_of(channel: &str) -> Result<&'static str, ApiError> {
    CHANNELS
        .iter()
        .map(|(name, _)| *name)
        .find(|name| *name == channel)
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "there is no channel `{channel}`: there are music, ambience and effects"
            ))
        })
}

/// Plays one of the world's sounds on a channel, for the GM, in place of
/// what played there.
pub(super) async fn play_sound(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, channel),
        ..
    }: WorldRole<Gm, (String, String)>,
    Sent(play): Sent<Play>,
) -> Answer<Value> {
    let channel = channel_of(&channel)?;
    let volume = play.volume.unwrap_or(80);
    if volume > 100 {
        return Err(ApiError::bad_request("a volume is from 0 to 100"));
    }
    let now = worlds.now();
    let (teller, name) = (Arc::clone(&worlds), world.clone());
    let worlds2 = Arc::clone(&worlds);
    let (answer, notice) = on_world(worlds, world, move |g| {
        match g
            .storage()
            .asset(play.asset)
            .map_err(ApiError::world_file)?
        {
            Some(a) if a.kind == "sound" => {}
            Some(_) => {
                return Err(ApiError::bad_request(format!(
                    "{} is a picture, and only a sound can be played",
                    play.asset
                )));
            }
            None => {
                return Err(ApiError::bad_request(format!(
                    "this world has no sound {}",
                    play.asset
                )));
            }
        }
        let sound = PlayingSound {
            channel: channel.to_string(),
            asset: play.asset,
            again: play.again,
            volume,
            started: now,
        };
        g.storage()
            .play_sound(&sound)
            .map_err(ApiError::world_file)?;
        Ok((
            json!({ "playing": playing(&worlds2, g, now)? }),
            sound_notice(g, false),
        ))
    })
    .await?;
    teller.tell(&name, notice);
    Ok(Json(answer))
}

/// Stops a channel, or every one with no channel, for the GM.
pub(super) async fn stop_sound(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, channel),
        ..
    }: WorldRole<Gm, (String, String)>,
) -> Answer<Value> {
    let channel = channel_of(&channel)?;
    stop(worlds, world, Some(channel)).await
}

pub(super) async fn stop_all_sound(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<Value> {
    stop(worlds, world, None).await
}

async fn stop(worlds: Arc<Worlds>, world: String, channel: Option<&'static str>) -> Answer<Value> {
    let (teller, name) = (Arc::clone(&worlds), world.clone());
    let (answer, notice) = on_world(worlds, world, move |g| {
        let stopped = g
            .storage()
            .stop_sound(channel)
            .map_err(ApiError::world_file)?;
        Ok((
            json!({ "stopped": stopped }),
            stopped.then(|| sound_notice(g, false)),
        ))
    })
    .await?;
    if let Some(notice) = notice {
        teller.tell(&name, notice);
    }
    Ok(Json(answer))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Listening {
    on: bool,
}

/// A page says whether its sound is on, so the GM can see who hears it. It
/// holds two minutes, so a page says it again while it is open. A player is
/// named by their seat's character, as the table knows them, and the GM,
/// who is not listed, is not recorded.
pub(super) async fn listening(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(listening): Sent<Listening>,
) -> Answer<Value> {
    if role == Role::Gm {
        return Ok(Json(json!({})));
    }
    let id = world.clone();
    let seated = as_seat(Arc::clone(&worlds), id, &headers, role, move |g, seat| {
        Ok(viewer_of(seat, role).character.map(|c| g.name(c)))
    })
    .await?;
    let user = bearer(&headers).and_then(|t| worlds.session(t));
    let who = seated
        .or_else(|| user.and_then(|u| u.name.or(u.email)))
        .unwrap_or_else(|| "Someone".to_string());
    // The GM's tab says who hears it, so the GM is told when that changes
    if worlds.listen(&world, &who, listening.on) {
        let teller = Arc::clone(&worlds);
        let name = world.clone();
        let notice = on_world(worlds, world, move |g| Ok(sound_notice(g, true))).await?;
        teller.tell(&name, notice);
    }
    Ok(Json(json!({})))
}
