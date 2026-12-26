//! A world's Discord channels (see Discord in docs/server/api-server.md): the players' and
//! the GMs', posted to by webhook, and the voice channel, known by its link.
//! Not game state: kept beside the world's tokens, and off the Timeline.

use std::sync::Arc;

use super::Json;
use super::extract::{Player, WorldRole};
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::Instrument;

use super::{
    Answer, ApiError, Body, Sent, authorise, authorise_keeper, blocking, on_world, read_world,
};
use crate::discord::{Asked, Channel, ChannelInfo, DiscordInfo, LinkError, voice_link, webhook};
use crate::notices::discord_notice;
use crate::worlds::Worlds;
use charming_rpg_storage::Role;

/// What a channel is linked to: a text channel's webhook, or the voice
/// channel's link.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LinkRequest {
    #[serde(default)]
    webhook: Option<String>,
    #[serde(default)]
    link: Option<String>,
}

/// Which of a world's Discord channels a path names.
enum Which {
    Text(Channel),
    Voice,
}

fn which(name: &str) -> Result<Which, ApiError> {
    match name {
        "voice" => Ok(Which::Voice),
        _ => Channel::parse(name).map(Which::Text).ok_or_else(|| {
            ApiError::not_found(format!(
                "there is no Discord channel `{name}`; they are players, gms and voice"
            ))
        }),
    }
}

/// Who may change `which`: the GM, or the keeper of a world with an
/// automatic GM, but the GMs' channel, which tells every secret, the GM
/// alone.
async fn authorise_for(
    worlds: &Arc<Worlds>,
    world: &str,
    headers: &HeaderMap,
    which: &Which,
) -> Result<Role, ApiError> {
    match which {
        Which::Text(Channel::Gms) => authorise(worlds, world, headers, Role::Gm).await,
        _ => authorise_keeper(worlds, world, headers).await,
    }
}

/// What a world is linked to, as `role` is told it: a player is given the
/// players' channel's link and the voice channel's, and nothing of the GMs'
/// channel, not even whether there is one.
fn told(info: DiscordInfo, role: Role) -> Value {
    if role == Role::Gm {
        return charming_rpg_dsl::wire::to_value(info).unwrap_or_default();
    }
    super::no_nulls(json!({
        "unavailable": info.unavailable,
        "players": info.players.map(|p| json!({ "link": p.link })),
        "voice": info.voice,
    }))
}

/// Counts the lines waiting for `channel` now, while Discord cannot be
/// reached: its poster counts them only as a post fails, and more may have
/// been recorded since. If the world cannot be read, the poster's count
/// stands.
async fn count_waiting(
    worlds: &Arc<Worlds>,
    world: &str,
    channel: Channel,
    told: Option<&mut ChannelInfo>,
) {
    let Some(told) = told.filter(|t| t.unreachable) else {
        return;
    };
    let after = told.posted_to;
    let lines = read_world(worlds, world, move |g| {
        Ok(g.event_log_after_for(after, channel.viewer()).len())
    })
    .await;
    if let Ok(lines) = lines {
        told.waiting = lines as u64;
    }
}

async fn info_for(worlds: &Arc<Worlds>, world: &str, role: Role) -> Answer<Value> {
    let (w, id) = (Arc::clone(worlds), world.to_string());
    let mut info = blocking(move || Ok(w.discord().info(&id)?)).await?;
    if role == Role::Gm {
        count_waiting(worlds, world, Channel::Players, info.players.as_mut()).await;
        count_waiting(worlds, world, Channel::Gms, info.gms.as_mut()).await;
    }
    Ok(Json(told(info, role)))
}

/// Tells everyone a link changed, but the GMs' channel, which only the GM
/// hears of.
async fn tell(worlds: &Arc<Worlds>, world: &str, which: &Which) -> Result<(), ApiError> {
    let secret = matches!(which, Which::Text(Channel::Gms));
    let notice = on_world(Arc::clone(worlds), world.to_string(), move |g| {
        Ok(discord_notice(g, secret))
    })
    .await?;
    worlds.tell(world, notice);
    Ok(())
}

pub(super) async fn read_discord(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Value> {
    info_for(&worlds, &world, role).await
}

pub(super) async fn link_discord(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    path: Result<Path<(String, String)>, PathRejection>,
    body: Body<LinkRequest>,
) -> Answer<Value> {
    let Path((world, name)) = path?;
    let which = which(&name)?;
    let role = authorise_for(&worlds, &world, &headers, &which).await?;
    let Sent(request) = body?;
    let channel = match which {
        Which::Voice => {
            let link = request.link.ok_or_else(|| {
                ApiError::bad_request(
                    "this needs `link`, the voice channel's link, from Copy Link on it in Discord",
                )
            })?;
            let link = voice_link(&link).map_err(ApiError::bad_request)?;
            let (w, id) = (Arc::clone(&worlds), world.clone());
            blocking(move || Ok(w.discord().set_voice(&id, Some(link))?)).await?;
            tell(&worlds, &world, &which).await?;
            return info_for(&worlds, &world, role).await;
        }
        Which::Text(channel) => channel,
    };
    let address = request.webhook.ok_or_else(|| {
        ApiError::bad_request("this needs `webhook`, the address of a webhook of the channel")
    })?;
    // Checked before anything is asked of anyone.
    let hook = webhook(&address).map_err(ApiError::bad_request)?;
    let client = worlds
        .discord()
        .client()
        .ok_or_else(|| ApiError::conflict(worlds.discord().unavailable().unwrap_or_default()))?;
    // A span of Charming's own: the library's holds the webhook's token
    let span = tracing::info_span!(
        "discord ask",
        charming.world = %world,
        charming.discord.webhook = hook.id,
    );
    let found = match client.ask(&hook).instrument(span).await {
        Asked::Known(found) => found,
        Asked::Unknown => {
            return Err(ApiError::bad_request(
                "Discord does not know that webhook. It may have been deleted; make another and paste it here.",
            ));
        }
        Asked::Unreachable => {
            return Err(ApiError::bad_gateway(
                "Discord could not be reached to check that webhook; try again in a moment",
            ));
        }
    };
    let last = on_world(Arc::clone(&worlds), world.clone(), |g| Ok(g.last_entry())).await?;
    let (w, id) = (Arc::clone(&worlds), world.clone());
    blocking(
        move || match w.discord().link(&id, channel, hook, &found, last) {
            Ok(()) => Ok(()),
            Err(LinkError::Clash(why)) => Err(ApiError::bad_request(why)),
            Err(LinkError::Storage(e)) => Err(e.into()),
        },
    )
    .await?;
    tell(&worlds, &world, &which).await?;
    info_for(&worlds, &world, role).await
}

pub(super) async fn unlink_discord(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Answer<Value> {
    let Path((world, name)) = path?;
    let which = which(&name)?;
    let role = authorise_for(&worlds, &world, &headers, &which).await?;
    let (w, id) = (Arc::clone(&worlds), world.clone());
    let unlinked = match which {
        Which::Voice => None,
        Which::Text(channel) => Some(channel),
    };
    blocking(move || {
        match unlinked {
            None => w.discord().set_voice(&id, None)?,
            Some(channel) => w.discord().unlink(&id, channel)?,
        }
        Ok(())
    })
    .await?;
    tell(&worlds, &world, &which).await?;
    info_for(&worlds, &world, role).await
}
