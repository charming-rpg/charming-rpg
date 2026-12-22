//! A library character as an archive, out and in (see Archives in
//! docs/server/api-server.md): `character/character.json` holds what the game's rules make
//! of it, with nothing of this server's, and what comes in is checked again
//! by the game, as a character made on the page is.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use charming_rpg_engine::draft::{self, Draft, HeldItem};
use charming_rpg_engine::world::Value;
use charming_rpg_storage::Character;
use charming_rpg_storage::archive::{self, Archive, Kind, LayerNeed, Made, Manifest, Need, Needs};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::archives::{by, needs_seen, read_any};
use super::designs::scenario_id;
use super::extract::{PathOf, Session};
use super::library::{
    check_attributes, check_character_name, check_library_value, new_character_id,
    no_such_character, storable,
};
use super::{ApiError, Json, blocking, no_sign_in};
use crate::signin::User;
use crate::worlds::Worlds;

/// The most `character.json` may be. A character is a few thousand bytes,
/// and a long one's choices some hundreds of thousands.
const MAX_CHARACTER_FILE: usize = 2 * 1024 * 1024;

/// The file a character is in, inside `character/`.
const FILE: &str = "character.json";

/// What a library character is, without what is the server's: not its
/// owner, its id, where it is placed, whom it is shown to, nor when it was
/// made. Values are the engine's own, exact, as a world stores them.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Portable {
    system: String,
    system_version: String,
    name: String,
    attributes: BTreeMap<String, Value>,
    #[serde(default)]
    items: Vec<HeldItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entity_type: Option<String>,
    /// The choices it was made from, which the rules make it again from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made_from: Option<Draft>,
}

/// The owner's library character as an archive, and the name of its file.
fn character_archive(
    worlds: &Worlds,
    user: &User,
    character: &Character,
) -> Result<(Vec<u8>, String), ApiError> {
    let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
    // Made the first time it goes out, and kept, so a later one is known
    let lineage = match store.character_lineage(&user.id, &character.id)? {
        Some(lineage) => lineage,
        None => {
            let lineage = new_character_id()?;
            store.set_character_lineage(&user.id, &character.id, &lineage)?;
            lineage
        }
    };
    let portable = Portable {
        system: character.system.clone(),
        system_version: character.system_version.clone(),
        name: character.name.clone(),
        attributes: character.attributes.clone(),
        items: character.items.clone(),
        entity_type: character.entity_type.clone(),
        made_from: character.made_from.clone().map(|mut d| {
            // What is this server's alone stays here
            d.design = None;
            d.editing = None;
            d
        }),
    };
    let text = serde_json::to_vec_pretty(&portable)
        .map_err(|e| ApiError::failed(format!("the character could not be written: {e}")))?;
    let id = scenario_id(&character.name);
    let manifest = Manifest {
        format: archive::FORMAT,
        kind: Kind::Character,
        id: id.clone(),
        name: character.name.clone(),
        version: None,
        lineage,
        needs: Needs {
            system: Some(Need {
                id: character.system.clone(),
                version: Some(character.system_version.clone()).filter(|v| !v.is_empty()),
            }),
            scenario: None,
            layers: portable
                .made_from
                .iter()
                .flat_map(|d| d.layers.iter())
                .map(|id| LayerNeed {
                    id: id.clone(),
                    version: None,
                    carried: false,
                })
                .collect(),
            ..Needs::default()
        },
        made: Made {
            at: character.updated,
            by: by(),
            revision: None,
        },
        authors: user
            .name
            .iter()
            .filter(|n| !n.trim().is_empty())
            .map(|n| n.trim().to_string())
            .collect(),
        licence: None,
        attribution: None,
        files: Vec::new(),
    };
    let files = BTreeMap::from([(format!("{}/{FILE}", Kind::Character.folder()), text)]);
    let bytes = archive::write(manifest, &files, &BTreeMap::new()).map_err(ApiError::failed)?;
    Ok((bytes, format!("{id}.charm")))
}

/// The character as an archive, for its owner alone (see Character library
/// in docs/API.md).
pub(super) async fn download(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    let (bytes, file) = blocking(move || {
        let store = worlds.sign_in().ok_or_else(no_sign_in)?.users();
        let character = store
            .character(&user.id, &id)?
            .ok_or_else(|| no_such_character(&id))?;
        character_archive(&worlds, &user, &character)
    })
    .await?;
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/zip".to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file}\""),
            ),
        ],
        bytes,
    ))
}

/// What Import says a character archive becomes.
pub(super) fn becomes() -> serde_json::Value {
    json!({ "character": "a character in your library" })
}

/// The character in an archive of one, as it says it is.
fn portable_of(archive: &Archive) -> Result<Portable, ApiError> {
    let own = archive.own();
    let Some(bytes) = own.get(FILE) else {
        return Err(ApiError::bad_request(format!(
            "this archive has no `character/{FILE}`, so it holds no character"
        )));
    };
    if let Some(other) = own.keys().find(|p| p.as_str() != FILE) {
        return Err(ApiError::bad_request(format!(
            "`character/{other}` has no place in a character's archive, which holds `{FILE}` alone"
        )));
    }
    if bytes.len() > MAX_CHARACTER_FILE {
        return Err(ApiError::bad_request(format!(
            "`{FILE}` is larger than a character may be, {} KB",
            MAX_CHARACTER_FILE / 1024
        )));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| ApiError::bad_request(format!("`{FILE}` is not text")))?;
    // PostgreSQL's JSON refuses the NUL character, wherever it is
    if text.contains("\\u0000") {
        return Err(ApiError::bad_request(format!(
            "`{FILE}` has a NUL character, which cannot be stored"
        )));
    }
    serde_json::from_str(text).map_err(|e| {
        ApiError::bad_request(format!(
            "`{FILE}` is not a character as Charming writes one: {e}"
        ))
    })
}

/// Why the game's rules do not make the character from what it is made
/// from, if they do not. `Ok` if they do, and it is checked.
fn recheck(worlds: &Worlds, portable: &Portable) -> Result<(), String> {
    let Some(made_from) = &portable.made_from else {
        return Err(
            "it was written by hand, not made by the game's choices, so the rules have nothing to make it again from"
                .to_string(),
        );
    };
    if made_from.system != portable.system {
        return Err(format!(
            "its choices are for the game system `{}`, not `{}`",
            made_from.system, portable.system
        ));
    }
    let game = worlds
        .draft_definitions(&portable.system, &made_from.layers)
        .map_err(|e| format!("this server cannot load what it was made with: {e}"))?;
    let made = draft::finish(&game, made_from)
        .map_err(|e| format!("the game's rules do not accept the choices it was made from: {e}"))?;
    let mut differs: Vec<String> = Vec::new();
    if made.name != portable.name {
        differs.push(format!(
            "its name is {}, where its choices make {}",
            portable.name, made.name
        ));
    }
    if portable.entity_type.as_deref() != Some(made.entity_type.as_str()) {
        differs.push("what it is is not what its choices make".to_string());
    }
    // Only what it has: an attribute the game has gained since it was made,
    // or lost, says only that it is older than its game, not that it was
    // changed (a play-test, 2026-11-30)
    for (name, has) in &portable.attributes {
        let Some(makes) = made.attributes.get(name) else {
            continue;
        };
        if makes != has {
            let label = game
                .attribute(&made.entity_type, name)
                .and_then(|a| a.label.clone())
                .unwrap_or_else(|| name.clone());
            differs.push(format!(
                "{label} is {}, where its choices make {}",
                words_of(has),
                words_of(makes)
            ));
        }
    }
    let same_items = made.items.len() == portable.items.len()
        && made.items.iter().all(|i| portable.items.contains(i));
    if !same_items {
        differs.push("what it holds is not what its choices give".to_string());
    }
    if differs.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the game's rules do not make it as it is: {}",
            differs.join("; ")
        ))
    }
}

/// A library character's value in words: no entity is in one, as the
/// library refuses them.
fn words_of(value: &Value) -> String {
    match value {
        Value::Null => "nothing".into(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::List(items) if items.is_empty() => "none".into(),
        Value::List(items) => items.iter().map(words_of).collect::<Vec<_>>().join(", "),
        Value::Block { name, .. } => name.rsplit('.').next().unwrap_or(name).replace('_', " "),
        _ => "(values)".into(),
    }
}

/// Takes a character archive in as a new character of the user's library,
/// checked again by its game's rules. One which does not fit is taken, and
/// marked not checked, with why.
pub(super) async fn import(
    worlds: Arc<Worlds>,
    user: User,
    body: axum::body::Bytes,
) -> Result<axum::response::Response, ApiError> {
    let (character, why) = blocking(move || {
        super::quotas::not_too_fast(&worlds, &user)?;
        super::quotas::room_for_a_character(&worlds, &user, true)?;
        let archive = read_any(&body)?;
        if archive.manifest.kind != Kind::Character {
            return Err(ApiError::bad_request(format!(
                "this archive is {}, not a character, and `as` is `character` for a character alone",
                archive.manifest.kind.words()
            )));
        }
        let needs = needs_seen(&worlds, &user, &archive.manifest.needs);
        if let Some(missing) = needs.iter().find(|n| n.what == "game system" && !n.found) {
            return Err(ApiError::unprocessable(format!("{}.", missing.said)));
        }
        let mut portable = portable_of(&archive)?;
        let named = archive
            .manifest
            .needs
            .system
            .as_ref()
            .map(|s| s.id.as_str());
        if named != Some(portable.system.as_str()) {
            return Err(ApiError::bad_request(format!(
                "the manifest names {} as its game system, and `{FILE}` names `{}`",
                named.map_or("none".to_string(), |n| format!("`{n}`")),
                portable.system
            )));
        }
        check_character_name(&portable.name)?;
        check_attributes(&portable.attributes)?;
        let every_item: Vec<&HeldItem> = portable
            .items
            .iter()
            .flat_map(HeldItem::with_inside)
            .collect();
        let bad_item = every_item.iter().any(|item| {
            [Some(&item.definition), Some(&item.holder)]
                .into_iter()
                .flatten()
                .chain(item.from.iter())
                .chain(item.from_item.iter())
                .chain(item.from_name.iter())
                .any(|t| !storable(t))
        });
        if bad_item {
            return Err(ApiError::bad_request(
                "an item has a NUL character, which cannot be stored",
            ));
        }
        for item in every_item {
            let named = item.values.keys().chain(item.of_holder.iter());
            if named.clone().any(|n| !storable(n)) {
                return Err(ApiError::bad_request(
                    "an item has a value named with a NUL character, which cannot be stored",
                ));
            }
            for (name, value) in &item.values {
                check_library_value(name, value)?;
            }
        }
        if let Some(d) = &mut portable.made_from {
            // What belongs to the server it came from
            d.design = None;
            d.editing = None;
        }
        let verdict = recheck(&worlds, &portable);
        let version = worlds
            .system(&portable.system)?
            .version
            .unwrap_or_default();
        let now = worlds.now();
        let (checked, system_version) = match &verdict {
            Ok(()) => (Some(version.clone()), version),
            Err(_) => (None, portable.system_version.clone()),
        };
        let character = Character {
            id: new_character_id()?,
            system: portable.system,
            system_version,
            name: portable.name,
            attributes: portable.attributes,
            created: now,
            updated: now,
            checked,
            items: portable.items,
            entity_type: portable.entity_type,
            // A library's picture means nothing in another: no portrait
            made_from: portable.made_from.map(Draft::without_pictures),
            edits: Vec::new(),
            edits_played: 0,
            sent_back: None,
            shown_to_gms: false,
            portrait: None,
        };
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        sign_in
            .remember(&user, now)
            .map_err(|e| ApiError::from(charming_rpg_storage::UsersError(e)))?;
        let store = sign_in.users();
        store.add_character(&user.id, &character)?;
        store.set_character_lineage(&user.id, &character.id, &archive.manifest.lineage)?;
        Ok((character, verdict.err()))
    })
    .await?;
    let character =
        charming_rpg_dsl::wire::to_value(character).map_err(|e| ApiError::failed(e.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(super::no_nulls(json!({
            "character": character,
            "checked": why.is_none(),
            "not_checked": why,
        }))),
    )
        .into_response())
}
