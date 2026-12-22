//! Pictures and sounds (see Assets in a world in docs/server/api-server.md): their files, by the addresses the
//! server signed for those who may have them.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Json;
use super::extract::{Gm, PathOf, Player, Queried, Session, WorldRole};
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use charming_rpg_engine::draft::ART_PREFIX;
use charming_rpg_engine::world::ShownTo;
use charming_rpg_engine::{Game, Outcome, Viewer};
use charming_rpg_storage::files::FileHash;
use charming_rpg_storage::{LibraryAsset, PortraitBack, SqliteStorage, UserStore, WorldAsset};
use serde::Deserialize;
use serde_json::{Value, json};

use super::library::new_character_id;
use super::play::Named;
use super::{
    Answer, ApiError, Sent, as_seat, bearer, blocking, maps, no_sign_in, on_world, play, viewer_of,
};
use crate::files::{self, Checked};
use crate::links;
use crate::notices::assets_notice;
use crate::pictures::asset_of;
use crate::served;
use crate::signin::User;
use crate::worlds::Worlds;

/// A file, by an address the server signed: `files/<hash>.<ending>`, with
/// `until` and `sign`. Needs no sign-in, as an `<img>` and an `<audio>`
/// send none; an address not signed, ended, or asked for where files are not
/// served, is not there.
pub(super) async fn file(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    name: Result<Path<String>, PathRejection>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    let gone = || StatusCode::NOT_FOUND.into_response();
    let Ok(Path(name)) = name else {
        return gone();
    };
    let served = Arc::clone(worlds.served());
    let now = worlds.now();
    let until = query.get("until").and_then(|u| u.parse::<u64>().ok());
    let (Some(until), Some(sign)) = (until, query.get("sign")) else {
        return gone();
    };
    if !served.is_for_files(&headers) || !served.signed(&name, until, sign, now) {
        return gone();
    }
    let Some((hash, media)) = name
        .split_once('.')
        .and_then(|(hash, ending)| Some((FileHash::parse(hash)?, files::media_of(ending)?)))
    else {
        return gone();
    };
    let store = Arc::clone(served.store());
    let bytes = match blocking(move || store.get(&hash).map_err(ApiError::file_store)).await {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return gone(),
        Err(e) => return e.into_response(),
    };
    let keep = until.saturating_sub(now / 1000);
    served::answer(media, bytes, keep, &headers)
}

/// What a library may hold, by who it is: a GM's more than a player's (see
/// Assets in a world in docs/server/api-server.md).
pub(super) fn library_limits(user: &User) -> (u64, u64) {
    if user.gm || user.admin {
        (1000, 1024 * 1024 * 1024)
    } else {
        (200, 200 * 1024 * 1024)
    }
}

/// Checks a file and keeps it in the file store, made smaller: decoded a
/// few at a time, as a large picture takes a good deal of memory.
pub(super) async fn keep_file(
    worlds: &Arc<Worlds>,
    bytes: Vec<u8>,
) -> Result<(Checked, FileHash), ApiError> {
    let turn = worlds.picture_work().turn().await;
    let checked = blocking(move || files::check(&bytes).map_err(ApiError::bad_request)).await?;
    drop(turn);
    let hash = FileHash::of(&checked.bytes);
    let store = Arc::clone(worlds.served().store());
    let kept = checked.bytes.clone();
    blocking(move || store.put(&hash, &kept).map_err(ApiError::file_store)).await?;
    Ok((checked, hash))
}

/// One of a library's as the API gives it: with its file's address, and a
/// link as its owner may be shown it.
/// The address a library picture's file is served from, signed.
pub(super) fn address_of(worlds: &Worlds, a: &LibraryAsset) -> Option<String> {
    let hash = FileHash::parse(&a.hash)?;
    let ending = files::ending_of(&a.media)?;
    Some(worlds.served().address(&hash, ending, worlds.now()))
}

pub(super) fn library_json(worlds: &Worlds, a: &LibraryAsset, now: u64) -> Value {
    let mut out = charming_rpg_dsl::wire::to_value(a).unwrap_or_default();
    if let Some(fields) = out.as_object_mut() {
        if let Some(link) = &a.link {
            fields.insert("link".into(), json!(links::shown(link)));
        }
        let hash = FileHash::parse(&a.hash);
        if let (Some(hash), Some(ending)) = (hash, files::ending_of(&a.media)) {
            fields.insert(
                "url".into(),
                json!(worlds.served().address(&hash, ending, now)),
            );
        }
    }
    out
}

/// The file of a game system's own picture a portrait names, `art:` and a
/// file's name, if there is one: the game ships it (see A character's
/// portrait in docs/engine/characters.md).
pub(super) fn game_picture(portrait: &str) -> Option<&str> {
    portrait.strip_prefix(ART_PREFIX)
}

/// Checks a portrait named for a character of `system`: one of the game's
/// own, which the game must ship, or one of `owner`'s library pictures.
pub(super) fn portrait_for(
    worlds: &Worlds,
    owner: &str,
    system: &str,
    portrait: &str,
) -> Result<(), ApiError> {
    match game_picture(portrait) {
        Some(file) => worlds.art(system, file).map(|_| ()).map_err(|_| {
            ApiError::bad_request(format!("the game does not ship a picture `{file}`"))
        }),
        None => own_picture(worlds, owner, portrait).map(|_| ()),
    }
}

/// A picture of `owner`'s library, which a draft or a character may have as
/// its portrait: refused, saying so, if it is not there or is a sound.
pub(super) fn own_picture(
    worlds: &Worlds,
    owner: &str,
    id: &str,
) -> Result<LibraryAsset, ApiError> {
    store_of(worlds)?
        .library_asset(owner, id)?
        .filter(|a| a.kind == "picture")
        .ok_or_else(|| {
            ApiError::bad_request(format!("you have no picture `{id}` to be a portrait"))
        })
}

/// A library character's portrait, brought into the world it is seated in
/// as the world's own copy of the picture, by its number and label, or none
/// if the library has lost it or the world has no room: a portrait is never
/// the reason a character is not seated (see A character's portrait in
/// docs/engine/characters.md). A copy of it which the world has already is the one used.
pub(super) fn portrait_into_world(
    g: &Game<SqliteStorage>,
    worlds: &Worlds,
    owner: &str,
    system: &str,
    portrait: &str,
    now: u64,
) -> Option<(u64, String)> {
    if let Some(file) = game_picture(portrait) {
        return game_portrait_into_world(g, worlds, owner, system, file, now);
    }
    let found = store_of(worlds)
        .ok()?
        .library_asset(owner, portrait)
        .ok()??;
    if found.kind != "picture" {
        return None;
    }
    let hash = FileHash::parse(&found.hash)?;
    let held = g.storage().assets().ok()?;
    if let Some(copy) = held
        .iter()
        .find(|a| a.hash == hash && a.kind == "picture" && a.source.as_deref() == Some(portrait))
    {
        return Some((copy.id, copy.label.clone()));
    }
    maps::room_for(g, found.size).ok()?;
    let asset = WorldAsset {
        id: 0,
        name: None,
        hash,
        kind: found.kind,
        media: found.media,
        width: found.width,
        height: found.height,
        length_ms: found.length_ms,
        size: found.size,
        label: found.label.clone(),
        description: found.description,
        licence: found.licence,
        credit: found.credit,
        source: Some(found.id),
        added_by: owner.to_string(),
        seat: None,
        added: now,
    };
    let id = g.storage().put_asset(&asset).ok()?;
    Some((id, found.label))
}

/// A game system's own picture as the world's copy, which costs the world
/// no room under its limits, as the game ships it, and no library room: its
/// file goes into the file store, once, whoever has it, and the world's
/// asset says in its `source` which picture of the game it is, `art:` and
/// its name. A copy the world has already is the one used.
fn game_portrait_into_world(
    g: &Game<SqliteStorage>,
    worlds: &Worlds,
    owner: &str,
    system: &str,
    file: &str,
    now: u64,
) -> Option<(u64, String)> {
    let source = format!("{ART_PREFIX}{file}");
    let held = g.storage().assets().ok()?;
    if let Some(copy) = held
        .iter()
        .find(|a| a.kind == "picture" && a.source.as_deref() == Some(source.as_str()))
    {
        return Some((copy.id, copy.label.clone()));
    }
    let (_, bytes) = worlds.art(system, file).ok()?;
    let checked = files::check(&bytes).ok()?;
    let hash = FileHash::of(&checked.bytes);
    worlds.served().store().put(&hash, &checked.bytes).ok()?;
    let label = label_of_art(file);
    let (width, height) = checked.size?;
    let asset = WorldAsset {
        id: 0,
        name: None,
        hash,
        kind: checked.kind.name().to_string(),
        media: checked.media.to_string(),
        width: Some(width),
        height: Some(height),
        length_ms: None,
        size: checked.bytes.len() as u64,
        label: label.clone(),
        description: String::new(),
        licence: String::new(),
        credit: String::new(),
        source: Some(source),
        added_by: owner.to_string(),
        seat: None,
        added: now,
    };
    let id = g.storage().put_asset(&asset).ok()?;
    Some((id, label))
}

/// What a game's picture is called as a world's: its file's name, as the
/// maker says it.
fn label_of_art(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let mut chars = stem
        .replace(['_', '-'], " ")
        .chars()
        .collect::<Vec<_>>()
        .into_iter();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What a library character's portrait is as it goes back to its library
/// from `world`'s picture number `portrait`, if the seat had one: the
/// library's own picture it came from, or one of the library's with the
/// same file, or a new one made of the world's copy, as a portrait the GM
/// set or a player uploaded there has none. Where the library has no room,
/// it keeps the portrait it had.
pub(super) fn portrait_back(
    g: &Game<SqliteStorage>,
    store: &dyn UserStore,
    owner: &str,
    portrait: Option<u64>,
    now: u64,
) -> Result<PortraitBack, ApiError> {
    let Some(number) = portrait else {
        return Ok(PortraitBack::Is(None));
    };
    let Some(copy) = g.storage().asset(number).map_err(ApiError::world_file)? else {
        return Ok(PortraitBack::Is(None));
    };
    if copy.kind != "picture" {
        return Ok(PortraitBack::Unchanged);
    }
    // One of the game system's own comes back as that picture, with no
    // library picture made of it
    if let Some(art) = copy.source.as_deref().filter(|s| game_picture(s).is_some()) {
        return Ok(PortraitBack::Is(Some(art.to_string())));
    }
    let hex = copy.hash.hex();
    let own = store.library_assets(owner)?;
    let same = |a: &&LibraryAsset| a.kind == "picture" && a.hash == hex;
    let from = copy
        .source
        .as_ref()
        .and_then(|id| own.iter().find(|a| &a.id == id).filter(same));
    if let Some(found) = from.or_else(|| own.iter().find(same)) {
        return Ok(PortraitBack::Is(Some(found.id.clone())));
    }
    // A new one, if the library has room: a player's limits, as this runs
    // for a player taken out too
    let (count, bytes) = store.library_held(owner)?;
    let (most, most_bytes) = (200, 200 * 1024 * 1024);
    if count >= most || bytes + copy.size > most_bytes {
        return Ok(PortraitBack::Unchanged);
    }
    let made = LibraryAsset {
        id: new_character_id()?,
        hash: hex,
        kind: copy.kind,
        media: copy.media,
        width: copy.width,
        height: copy.height,
        length_ms: copy.length_ms,
        size: copy.size,
        label: copy.label,
        description: copy.description,
        licence: copy.licence,
        credit: copy.credit,
        link: None,
        fetched: None,
        problem: None,
        created: now,
    };
    store.add_library_asset(owner, &made)?;
    Ok(PortraitBack::Is(Some(made.id)))
}

fn no_such_asset(id: &str) -> ApiError {
    ApiError::not_found(format!("you have no picture or sound `{id}`"))
}

fn store_of(worlds: &Worlds) -> Result<&dyn UserStore, ApiError> {
    Ok(worlds.sign_in().ok_or_else(no_sign_in)?.users())
}

/// Your pictures and sounds, the newest first, with what your library holds
/// and may hold.
pub(super) async fn library(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<Value> {
    blocking(move || {
        let store = store_of(&worlds)?;
        let now = worlds.now();
        let list: Vec<Value> = store
            .library_assets(&user.id)?
            .iter()
            .map(|a| library_json(&worlds, a, now))
            .collect();
        let (count, bytes) = store.library_held(&user.id)?;
        let (most, most_bytes) = library_limits(&user);
        Ok(Json(json!({
            "assets": list,
            "held": { "count": count, "bytes": bytes, "most": most, "most_bytes": most_bytes },
        })))
    })
    .await
}

/// Whether a library has room for a file of `size` bytes more.
fn library_room(worlds: &Worlds, user: &User, size: u64) -> Result<(), ApiError> {
    super::quotas::files_after_a_world(worlds, user)?;
    let store = store_of(worlds)?;
    let (count, bytes) = store.library_held(&user.id)?;
    let (most, most_bytes) = library_limits(user);
    if count >= most {
        return Err(ApiError::conflict(format!(
            "your library holds {count} pictures and sounds, as many as it can; remove one first"
        )));
    }
    if bytes + size > most_bytes {
        return Err(ApiError::conflict(format!(
            "your library holds {} MB of its {} MB, and this is {} MB more; remove something first",
            bytes / 1024 / 1024,
            most_bytes / 1024 / 1024,
            size.div_ceil(1024 * 1024)
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Naming {
    label: Option<String>,
}

/// What a library asset is, of a file just kept.
fn new_library_asset(
    checked: &Checked,
    hash: FileHash,
    label: String,
    now: u64,
) -> Result<LibraryAsset, ApiError> {
    Ok(LibraryAsset {
        id: new_character_id()?,
        hash: hash.hex(),
        kind: checked.kind.name().to_string(),
        media: checked.media.to_string(),
        width: checked.size.map(|s| s.0),
        height: checked.size.map(|s| s.1),
        length_ms: checked.length_ms,
        size: checked.bytes.len() as u64,
        label,
        description: String::new(),
        licence: String::new(),
        credit: String::new(),
        link: None,
        fetched: None,
        problem: None,
        created: now,
    })
}

/// Adds a picture or a sound to your library, its bytes the body.
pub(super) async fn add_to_library(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Queried(naming): Queried<Naming>,
    body: axum::body::Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    // Said before the file is read, where it cannot fit
    {
        let (worlds, user) = (Arc::clone(&worlds), user.clone());
        let size = body.len() as u64;
        blocking(move || library_room(&worlds, &user, size)).await?;
    }
    let (checked, hash) = keep_file(&worlds, body.to_vec()).await?;
    let label = maps::label_of(naming.label.as_deref(), checked.kind)?;
    let asset = new_library_asset(&checked, hash, label, worlds.now())?;
    let answer = blocking(move || {
        let store = store_of(&worlds)?;
        library_room(&worlds, &user, asset.size)?;
        store.add_library_asset(&user.id, &asset)?;
        Ok(library_json(&worlds, &asset, worlds.now()))
    })
    .await?;
    Ok((StatusCode::CREATED, Json(answer)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewLink {
    link: String,
    label: Option<String>,
}

/// The label a link's file is given when none is: the last part of its
/// path, e.g. `map.png`.
fn label_of_link(link: &str) -> Option<String> {
    let url = url::Url::parse(link).ok()?;
    let last = url.path_segments()?.rev().find(|s| !s.is_empty())?;
    let name = percent_decoded(last);
    maps::plain(&name, "a label", maps::MAX_LABEL)
        .ok()
        .map(str::to_string)
}

fn percent_decoded(text: &str) -> String {
    form_urlencoded::parse(format!("x={text}").as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| text.to_string())
}

/// Adds a picture or a sound to your library by its address, which the
/// server fetches and keeps.
pub(super) async fn link_to_library(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(new): Sent<NewLink>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let rules = worlds.served().links().clone();
    let url = links::check_address(&new.link, &rules).map_err(ApiError::bad_request)?;
    {
        let (worlds, user) = (Arc::clone(&worlds), user.clone());
        blocking(move || library_room(&worlds, &user, 0)).await?;
    }
    let address = url.to_string();
    let fetched = {
        let (address, rules) = (address.clone(), rules.clone());
        blocking(move || links::fetch(&address, &rules).map_err(ApiError::bad_request)).await?
    };
    let (checked, hash) = keep_file(&worlds, fetched).await?;
    let label = match new
        .label
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        Some(label) => maps::plain(label, "a label", maps::MAX_LABEL)?.to_string(),
        None => label_of_link(&address)
            .unwrap_or_else(|| maps::label_of(None, checked.kind).unwrap_or_default()),
    };
    let now = worlds.now();
    let mut asset = new_library_asset(&checked, hash, label, now)?;
    asset.link = Some(address);
    asset.fetched = Some(now);
    let answer = blocking(move || {
        let store = store_of(&worlds)?;
        library_room(&worlds, &user, asset.size)?;
        store.add_library_asset(&user.id, &asset)?;
        Ok(library_json(&worlds, &asset, worlds.now()))
    })
    .await?;
    Ok((StatusCode::CREATED, Json(answer)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    label: Option<String>,
    description: Option<String>,
    licence: Option<String>,
    credit: Option<String>,
}

/// The most a description can be, and a licence or credit.
pub(super) const MAX_DESCRIPTION: usize = 2000;
const MAX_CREDIT: usize = 200;

/// Changes what one of yours is called, its description, licence or credit.
pub(super) async fn change_in_library(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
    Sent(change): Sent<Change>,
) -> Answer<Value> {
    blocking(move || {
        let store = store_of(&worlds)?;
        let mut asset = store
            .library_asset(&user.id, &id)?
            .ok_or_else(|| no_such_asset(&id))?;
        if let Some(label) = change.label {
            let label = label.trim();
            if label.is_empty() {
                return Err(ApiError::bad_request("a label cannot be empty"));
            }
            asset.label = maps::plain(label, "a label", maps::MAX_LABEL)?.to_string();
        }
        if let Some(text) = change.description {
            asset.description =
                maps::plain(text.trim(), "a description", MAX_DESCRIPTION)?.to_string();
        }
        if let Some(text) = change.licence {
            asset.licence = maps::plain(text.trim(), "a licence", MAX_CREDIT)?.to_string();
        }
        if let Some(text) = change.credit {
            asset.credit = maps::plain(text.trim(), "a credit", MAX_CREDIT)?.to_string();
        }
        if !store.change_library_asset(&user.id, &asset)? {
            return Err(no_such_asset(&id));
        }
        Ok(Json(library_json(&worlds, &asset, worlds.now())))
    })
    .await
}

/// Fetches a linked one again, keeping what it was if the fetch fails, and
/// saying why.
pub(super) async fn fetch_again(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<Value> {
    let found = {
        let (worlds, user, id) = (Arc::clone(&worlds), user.clone(), id.clone());
        blocking(move || {
            store_of(&worlds)?
                .library_asset(&user.id, &id)?
                .ok_or_else(|| no_such_asset(&id))
        })
        .await?
    };
    let Some(link) = found.link.clone() else {
        return Err(ApiError::bad_request(format!(
            "`{id}` was uploaded, not linked, so there is nothing to fetch"
        )));
    };
    let rules = worlds.served().links().clone();
    let fetched = blocking(move || Ok(links::fetch(&link, &rules))).await?;
    let mut asset = found;
    let now = worlds.now();
    match fetched {
        Ok(bytes) => match keep_file(&worlds, bytes).await {
            Ok((checked, hash)) => {
                asset.hash = hash.hex();
                asset.kind = checked.kind.name().to_string();
                asset.media = checked.media.to_string();
                asset.width = checked.size.map(|s| s.0);
                asset.height = checked.size.map(|s| s.1);
                asset.length_ms = checked.length_ms;
                asset.size = checked.bytes.len() as u64;
                asset.fetched = Some(now);
                asset.problem = None;
            }
            Err(e) => asset.problem = Some(e.message),
        },
        Err(why) => asset.problem = Some(why),
    }
    blocking(move || {
        let store = store_of(&worlds)?;
        if !store.change_library_asset(&user.id, &asset)? {
            return Err(no_such_asset(&asset.id));
        }
        Ok(Json(library_json(&worlds, &asset, worlds.now())))
    })
    .await
}

/// Removes one of yours. Worlds which have it keep their copy.
pub(super) async fn remove_from_library(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Answer<Value> {
    blocking(move || {
        if !store_of(&worlds)?.remove_library_asset(&user.id, &id)? {
            return Err(no_such_asset(&id));
        }
        Ok(Json(json!({})))
    })
    .await
}

/// Whether a viewer may have one of the world's assets: the GM every one;
/// a player what is shown to them, the portrait of what they see, and what
/// they added, by their seat or who they are (see A world's assets in
/// Assets in a world in docs/server/api-server.md).
fn may_have(
    g: &Game<SqliteStorage>,
    asset: &WorldAsset,
    viewer: Viewer,
    user: Option<&str>,
) -> bool {
    if viewer.gm || g.may_have_asset(asset.id, viewer) {
        return true;
    }
    let seat = g.seat_of(viewer).map(|s| s.0);
    (asset.seat.is_some() && asset.seat == seat) || user.is_some_and(|u| u == asset.added_by)
}

/// A world's asset as a viewer is given it: with its file's address, what
/// it is the portrait of that they see, and, for the GM, who it is shown
/// to.
fn world_asset_json(
    worlds: &Worlds,
    g: &Game<SqliteStorage>,
    asset: &WorldAsset,
    viewer: Viewer,
    now: u64,
) -> Value {
    let mut out = maps::asset_json(worlds, asset, now);
    let portraits: Vec<u64> = g
        .portraits_seen(viewer)
        .into_iter()
        .filter(|(_, a)| *a == asset.id)
        .map(|(e, _)| e.0)
        .collect();
    if let Some(fields) = out.as_object_mut() {
        fields.insert("portrait_of".into(), json!(portraits));
        let shown = g.shown_to(viewer).into_iter().find(|(a, _)| *a == asset.id);
        let shown = shown.map(|(_, s)| match (&s.to, viewer.gm) {
            (ShownTo::Everyone, true) => json!("everyone"),
            (ShownTo::Seats(seats), true) => {
                json!(seats.iter().map(|s| s.0).collect::<Vec<_>>())
            }
            // A player is told it is shown to them, not who else sees it
            (_, false) => json!("you"),
        });
        if let Some(shown) = shown {
            fields.insert("shown_to".into(), shown);
        }
        if !viewer.gm {
            fields.remove("source");
        }
    }
    out
}

/// The world's pictures and sounds this viewer may have, in the order
/// added, and those shown to them, the newest first.
pub(super) async fn world_assets(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Value> {
    let user = bearer(&headers)
        .and_then(|t| worlds.session(t))
        .map(|u| u.id);
    let listing = Arc::clone(&worlds);
    as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let now = listing.now();
        let held = g.storage().assets().map_err(ApiError::world_file)?;
        let list: Vec<Value> = held
            .iter()
            .filter(|a| may_have(g, a, viewer, user.as_deref()))
            .map(|a| world_asset_json(&listing, g, a, viewer, now))
            .collect();
        let shown: Vec<u64> = g.shown_to(viewer).into_iter().map(|(a, _)| a).collect();
        Ok(Json(json!({ "assets": list, "shown": shown })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FromLibrary {
    from: String,
}

/// Brings one of your library's into the world, as its own copy: for the
/// GM, to show or use; for a player, as their own, which the GM sees too.
pub(super) async fn from_library(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    Session(user): Session,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(request): Sent<FromLibrary>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let found = {
        let (worlds, id) = (Arc::clone(&worlds), user.id.clone());
        let wanted = request.from.clone();
        blocking(move || {
            store_of(&worlds)?
                .library_asset(&id, &wanted)?
                .ok_or_else(|| no_such_asset(&wanted))
        })
        .await?
    };
    let hash = FileHash::parse(&found.hash)
        .ok_or_else(|| ApiError::failed(format!("`{}` names no file", found.id)))?;
    let listing = Arc::clone(&worlds);
    let now = worlds.now();
    let teller = Arc::clone(&worlds);
    let name = world.clone();
    let (answer, notice) = as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        maps::room_for(g, found.size)?;
        let asset = WorldAsset {
            id: 0,
            name: None,
            hash,
            kind: found.kind,
            media: found.media,
            width: found.width,
            height: found.height,
            length_ms: found.length_ms,
            size: found.size,
            label: found.label,
            description: found.description,
            licence: found.licence,
            credit: found.credit,
            source: Some(found.id),
            added_by: user.id,
            seat: if viewer.gm {
                None
            } else {
                g.seat_of(viewer).map(|s| s.0)
            },
            added: now,
        };
        let id = g
            .storage()
            .put_asset(&asset)
            .map_err(ApiError::world_file)?;
        let asset = WorldAsset { id, ..asset };
        let answer = world_asset_json(&listing, g, &asset, viewer, now);
        // The GM is told of what a player sent; nobody else is
        Ok((answer, assets_notice(g, true)))
    })
    .await?;
    teller.tell(&name, notice);
    Ok((StatusCode::CREATED, Json(answer)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WorldNaming {
    label: Option<String>,
    description: Option<String>,
}

/// Changes what one of the world's is called, for the GM. What it was shown
/// and set as keeps the label it had then.
pub(super) async fn name_world_asset(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Gm, (String, u64)>,
    Sent(naming): Sent<WorldNaming>,
) -> Answer<Value> {
    let listing = Arc::clone(&worlds);
    on_world(worlds, world, move |g| {
        let missing = || ApiError::not_found(format!("this world has no picture or sound {id}"));
        let mut asset = g
            .storage()
            .asset(id)
            .map_err(ApiError::world_file)?
            .ok_or_else(missing)?;
        if let Some(label) = naming.label {
            let label = label.trim();
            if label.is_empty() {
                return Err(ApiError::bad_request("a label cannot be empty"));
            }
            asset.label = maps::plain(label, "a label", maps::MAX_LABEL)?.to_string();
        }
        if let Some(text) = naming.description {
            asset.description =
                maps::plain(text.trim(), "a description", MAX_DESCRIPTION)?.to_string();
        }
        g.storage()
            .name_asset(id, &asset.label, &asset.description)
            .map_err(ApiError::world_file)?;
        Ok(Json(world_asset_json(
            &listing,
            g,
            &asset,
            Viewer::gm(None),
            listing.now(),
        )))
    })
    .await
}

/// What in the world still uses a picture or sound, as the GM is told it:
/// shown to players, a portrait, a map's layer, or playing on a channel. A
/// sound which has ended on its channel is not in use.
fn uses_of(g: &Game<SqliteStorage>, asset: &WorldAsset, now: u64) -> Result<Vec<String>, ApiError> {
    let id = asset.id;
    let mut uses = Vec::new();
    if g.world().shown.contains_key(&id) {
        uses.push("it is shown to players (hide it first)".to_string());
    }
    for (entity, portrait) in &g.world().portraits {
        if portrait.asset == id {
            let name = g.current_character(*entity).name;
            uses.push(format!(
                "it is the portrait of {name} (take the portrait off first)"
            ));
        }
    }
    for map in g.world().maps.keys() {
        let Ok(Some(model)) = g.map_for(*map, Viewer::gm(None)) else {
            continue;
        };
        for layer in &model.layers {
            let used = layer
                .picture
                .as_ref()
                .is_some_and(|p| asset_of(g, &p.source) == Some(id));
            if used {
                uses.push(format!(
                    "it is the picture of layer {} of the map {} (take it off the layer first)",
                    layer.name, model.name
                ));
            }
        }
    }
    for sound in g.storage().sounds().map_err(ApiError::world_file)? {
        let at = now.saturating_sub(sound.started);
        let playing = sound.again || asset.length_ms.is_none_or(|l| at < l);
        if sound.asset == id && playing {
            uses.push(format!(
                "it is playing on {} (stop it first)",
                sound.channel
            ));
        }
    }
    Ok(uses)
}

/// Takes one of the world's pictures or sounds away, for the GM, to make
/// room under its limit of 256 and 512 MB. One still in use is refused with
/// `409`, saying what uses it, and nothing else of the world changes. Its
/// file stays in the file store until `charming-rpg files sweep` (see Assets in
/// a world in docs/server/api-server.md).
pub(super) async fn remove_world_asset(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, id), ..
    }: WorldRole<Gm, (String, u64)>,
) -> Answer<Value> {
    let (teller, name, now) = (Arc::clone(&worlds), world.clone(), worlds.now());
    let notice = on_world(worlds, world, move |g| {
        let asset = g
            .storage()
            .asset(id)
            .map_err(ApiError::world_file)?
            .ok_or_else(|| {
                ApiError::not_found(format!("this world has no picture or sound {id}"))
            })?;
        let uses = uses_of(g, &asset, now)?;
        if !uses.is_empty() {
            return Err(ApiError::conflict(format!(
                "{} is still in use, so it was not removed: {}",
                asset.label,
                uses.join("; ")
            )));
        }
        g.storage().remove_asset(id).map_err(ApiError::world_file)?;
        Ok(assets_notice(g, false))
    })
    .await?;
    teller.tell(&name, notice);
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PortraitRequest {
    /// What it is of: the player's own character if left out.
    entity: Option<Named>,
    /// One of the world's pictures, or `0` to take it off.
    asset: u64,
}

/// A portrait, by the player of what it is of, or the GM (see Portraits in
/// Assets in a world in docs/server/api-server.md). A player may use a picture they may have.
pub(super) async fn set_portrait(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
    Sent(request): Sent<PortraitRequest>,
) -> Answer<Outcome> {
    let user = bearer(&headers)
        .and_then(|t| worlds.session(t))
        .map(|u| u.id);
    let (teller, name) = (Arc::clone(&worlds), world.clone());
    let (outcome, notice) = as_seat(worlds, world, &headers, role, move |g, seat| {
        let viewer = viewer_of(seat, role);
        let entity = match request.entity {
            Some(named) => play::found(g, named)?,
            None => viewer
                .character
                .ok_or_else(|| ApiError::bad_request("say whose portrait it is, as `entity`"))?,
        };
        let (asset, label) = match request.asset {
            0 => (None, String::new()),
            n => {
                let label = super::gm_edits::picture_label(g, n)?;
                let held = g.storage().asset(n).map_err(ApiError::world_file)?;
                if !held.is_some_and(|a| may_have(g, &a, viewer, user.as_deref())) {
                    return Err(ApiError::bad_request(format!(
                        "this world has no picture {n}"
                    )));
                }
                (Some(n), label)
            }
        };
        let outcome = g.set_portrait(entity, asset, label, viewer)?;
        Ok((outcome, assets_notice(g, false)))
    })
    .await?;
    // Everyone who sees them reads their portrait again
    teller.tell(&name, notice);
    Ok(Json(outcome))
}
