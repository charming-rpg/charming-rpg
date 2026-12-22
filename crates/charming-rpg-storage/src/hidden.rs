//! A copy of a world file with the server's ids for people taken out, for a
//! world's archive (see What an archive carries in SERVER.md).
//!
//! A world file names members by the sign-in provider's own id for them, in
//! its attendance, in who ran a session, in the `session started` and
//! `edited` entries of its Timeline and in each world kept for undo, and a
//! library character by its id in the users' store. In an archive each is
//! replaced, in the copy alone, by a hash salted for that archive: the same
//! person has the same hash all through one archive, and a different one in
//! another, so nothing in it names them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{Connection, OpenFlags, params};
use serde_json::Value as Json;

use crate::files::FileHash;
use crate::{StorageError, err};

/// What a hash stands in for an id with, as many hex digits as keep two
/// people from sharing one.
const DIGITS: usize = 24;

/// The id `id` is hidden as, under `salt`: the same for the same two, and
/// not otherwise.
fn hashed(salt: &str, id: &str) -> String {
    let text = format!("{salt}\u{0}{id}");
    format!("hidden-{}", &FileHash::of(text.as_bytes()).hex()[..DIGITS])
}

/// Whether `id` is one of ours: long enough that it cannot be a word of the
/// game which happens to be spelt alike.
fn worth_hiding(id: &str) -> bool {
    id.chars().count() >= 3
}

/// What the ids of people are found as, by where a world file puts them.
fn collect(value: &Json, found: &mut BTreeSet<String>) {
    match value {
        Json::Object(map) => {
            // A member said at a session: `{"member": "...", "here": ...}`
            if map.contains_key("here")
                && let Some(Json::String(id)) = map.get("member")
            {
                found.insert(id.clone());
            }
            // Who covers a seat: `{"member": {"member": "..."}}`
            if let Some(Json::Object(inner)) = map.get("member")
                && let Some(Json::String(id)) = inner.get("member")
            {
                found.insert(id.clone());
            }
            // Who ran a session
            if let Some(Json::Array(ran)) = map.get("ran") {
                found.extend(ran.iter().filter_map(|r| r.as_str().map(String::from)));
            }
            // The library character in a seat: a map of seats, or one id
            match map.get("library") {
                Some(Json::String(id)) => {
                    found.insert(id.clone());
                }
                Some(Json::Object(seats)) => {
                    found.extend(seats.values().filter_map(|v| v.as_str().map(String::from)));
                }
                _ => {}
            }
            for inner in map.values() {
                collect(inner, found);
            }
        }
        Json::Array(items) => {
            for inner in items {
                collect(inner, found);
            }
        }
        _ => {}
    }
}

/// Replaces each string equal to a hidden id by its hash, anywhere in the
/// value but in object keys. Whether anything changed.
fn replace(value: &mut Json, by: &BTreeMap<String, String>) -> bool {
    match value {
        Json::String(text) => match by.get(text.as_str()) {
            Some(hash) => {
                *text = hash.clone();
                true
            }
            None => false,
        },
        Json::Array(items) => items.iter_mut().fold(false, |any, v| replace(v, by) | any),
        Json::Object(map) => map.values_mut().fold(false, |any, v| replace(v, by) | any),
        _ => false,
    }
}

/// The JSON columns of a world file which may hold an id.
const COLUMNS: [(&str, &str, &str); 4] = [
    ("timeline", "id", "payload"),
    ("world", "key", "value"),
    ("kept", "tick", "world"),
    ("entities", "id", "attributes"),
];

/// A table, its key and its JSON column, with each row's key and text.
type Column<'a> = (
    &'a str,
    &'a str,
    &'a str,
    Vec<(rusqlite::types::Value, String)>,
);

/// Hides every id of a person in the world file at `path`, a copy which is
/// nobody's world, by a hash salted with `salt`, which is not kept: those
/// found in it as members and library characters, and `also`, which the
/// server knows. Each is taken out of every row, and the file is then
/// written whole again, so no page of it holds one. Says how many it hid.
///
/// The salt is the server's own randomness and not the world's generator:
/// it changes the archive's copy and no game result, as Determinism in
/// AGENTS.md allows. The world itself is never changed: its Timeline is
/// append-only, and this is a copy.
pub fn hide_people(path: &Path, also: &[String], salt: &str) -> Result<usize, StorageError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut conn = Connection::open_with_flags(path, flags).map_err(err)?;
    let mut rows: Vec<Column> = Vec::new();
    for (table, key, column) in COLUMNS {
        let mut query = conn
            .prepare(&format!("SELECT {key}, {column} FROM {table}"))
            .map_err(err)?;
        let found = query
            .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        rows.push((table, key, column, found));
    }
    let mut ids: BTreeSet<String> = also.iter().cloned().collect();
    for (_, _, _, found) in &rows {
        for (_, text) in found {
            if let Ok(json) = serde_json::from_str::<Json>(text) {
                collect(&json, &mut ids);
            }
        }
    }
    ids.retain(|id| worth_hiding(id));
    let by: BTreeMap<String, String> = ids
        .iter()
        .map(|id| (id.clone(), hashed(salt, id)))
        .collect();
    let tx = conn.transaction().map_err(err)?;
    for (table, key, column, found) in &rows {
        let mut update = tx
            .prepare(&format!(
                "UPDATE {table} SET {column} = ?1 WHERE {key} = ?2"
            ))
            .map_err(err)?;
        for (at, text) in found {
            let Ok(mut json) = serde_json::from_str::<Json>(text) else {
                continue;
            };
            if replace(&mut json, &by) {
                let changed = serde_json::to_string(&json).map_err(err)?;
                update.execute(params![changed, at]).map_err(err)?;
            }
        }
    }
    // A layout is kept for `user <id>`
    let owners: Vec<String> = {
        let mut query = tx.prepare("SELECT owner FROM layouts").map_err(err)?;
        query
            .query_map([], |r| r.get(0))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?
    };
    for owner in owners {
        if let Some(id) = owner.strip_prefix("user ") {
            let to = format!(
                "user {}",
                by.get(id).cloned().unwrap_or_else(|| hashed(salt, id))
            );
            tx.execute(
                "UPDATE layouts SET owner = ?1 WHERE owner = ?2",
                params![to, owner],
            )
            .map_err(err)?;
        }
    }
    tx.commit().map_err(err)?;
    // The pages the old ids were on are written again
    conn.execute_batch("VACUUM").map_err(err)?;
    Ok(by.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn members_and_library_characters_are_found_where_a_world_file_puts_them() {
        let world = json!({
            "library": {"3": "lib-char-0001"},
            "attendance": [{"session": 1, "ran": ["gm-id-0001"], "people": [
                {"member": "pl-id-0001", "here": "away",
                 "covered": {"member": {"member": "pl-id-0002"}}},
            ]}],
            "editing": {"library": "lib-char-0002", "character": "x"},
        });
        let mut found = BTreeSet::new();
        collect(&world, &mut found);
        let found: Vec<&str> = found.iter().map(String::as_str).collect();
        assert_eq!(
            found,
            [
                "gm-id-0001",
                "lib-char-0001",
                "lib-char-0002",
                "pl-id-0001",
                "pl-id-0002"
            ]
        );
    }

    #[test]
    fn a_hash_is_the_same_for_one_salt_and_not_for_another() {
        assert_eq!(hashed("a", "id-0001"), hashed("a", "id-0001"));
        assert_ne!(hashed("a", "id-0001"), hashed("b", "id-0001"));
        assert_ne!(hashed("a", "id-0001"), hashed("a", "id-0002"));
        assert!(!hashed("a", "id-0001").contains("id-0001"));
    }

    #[test]
    fn every_string_equal_to_an_id_is_replaced_and_no_key_is() {
        let by: BTreeMap<String, String> =
            [("who-0001".to_string(), "hidden-x".to_string())].into();
        let mut value = json!({"who-0001": 1, "a": ["who-0001", "other"], "b": {"c": "who-0001"}});
        assert!(replace(&mut value, &by));
        assert_eq!(
            value,
            json!({"who-0001": 1, "a": ["hidden-x", "other"], "b": {"c": "hidden-x"}})
        );
        assert!(!replace(&mut value, &by));
    }
}
