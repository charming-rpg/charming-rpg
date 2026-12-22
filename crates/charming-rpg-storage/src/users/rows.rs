//! Reading rows into the store's types, and the SQL and conversions its
//! methods share.

use std::collections::BTreeMap;

use charming_rpg_engine::draft::Draft;
use postgres::Row;
use postgres::types::Json;

use super::conn::{Run, Tx};

use super::types::*;

pub(super) const PLACEMENT: &str = "character, owner, world, seat, seated, chapter";

/// Makes a user a member of a world, keeping the greater role and `creator`.
pub(super) fn insert_member(
    c: &mut impl Run,
    world: &str,
    user: &str,
    role: Role,
    creator: bool,
) -> Result<Role, UsersError> {
    let row = c
        .query_one(
            "INSERT INTO members (world, member, role, creator)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (world, member) DO UPDATE SET
             role = CASE WHEN members.role = 'gm' THEN 'gm' ELSE EXCLUDED.role END,
             creator = members.creator OR EXCLUDED.creator
             RETURNING role",
            &[&world, &user, &role.text(), &creator],
        )
        .map_err(err)?;
    c.execute(
        "UPDATE users SET joined_world = TRUE WHERE id = $1 AND NOT joined_world",
        &[&user],
    )
    .map_err(err)?;
    Role::from_text(row.try_get("role").map_err(err)?)
}

/// That a character, `$2`, is in no world, for a write which must not change
/// one which is.
pub(super) const UNPLACED: &str = "NOT EXISTS (SELECT 1 FROM placements WHERE character = $2)";

/// Locks a character's row until the transaction ends, as placing it does by
/// referring to it, so whether it is placed cannot change before the write
/// which checks it.
pub(super) fn lock_character(tx: &mut Tx<'_>, owner: &str, id: &str) -> Result<(), UsersError> {
    tx.execute(
        "SELECT 1 FROM characters WHERE owner = $1 AND id = $2 FOR UPDATE",
        &[&owner, &id],
    )
    .map_err(err)?;
    Ok(())
}

/// Releases a world's placements which `which` picks, `$1` being the world.
/// A statement of its own, after the members are locked, so it sees an
/// offer written while it waited for them.
pub(super) fn release_placements(
    tx: &mut Tx<'_>,
    which: &str,
    params: &[&(dyn postgres::types::ToSql + Sync)],
) -> Result<(), UsersError> {
    tx.execute(
        &format!("DELETE FROM placements WHERE world = $1 AND {which}"),
        params,
    )
    .map_err(err)?;
    Ok(())
}

pub(super) fn to_placement(row: &Row) -> Result<Placement, UsersError> {
    Ok(Placement {
        character: row.try_get("character").map_err(err)?,
        owner: row.try_get("owner").map_err(err)?,
        world: row.try_get("world").map_err(err)?,
        seat: row.try_get("seat").map_err(err)?,
        seated: row.try_get("seated").map_err(err)?,
        chapter: read_time(row.try_get("chapter").map_err(err)?)?,
    })
}

/// An error, with what caused it: PostgreSQL's own words are in the
/// source of its "db error".
pub(super) fn err(e: impl std::error::Error) -> UsersError {
    let mut said = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        said = format!("{said}: {c}");
        cause = c.source();
    }
    UsersError(said)
}

/// A time as PostgreSQL's `BIGINT`, which is signed.
/// Adds a character, on a connection or in a transaction.
pub(super) fn insert_character(
    client: &mut impl Run,
    owner: &str,
    character: &Character,
) -> Result<(), UsersError> {
    let created = stored_time(character.created)?;
    let updated = stored_time(character.updated)?;
    let played = stored_time(character.edits_played)?;
    client
        .execute(
            INSERT_CHARACTER,
            &[
                &character.id,
                &owner,
                &character.system,
                &character.system_version,
                &character.name,
                &Json(&character.attributes),
                &created,
                &updated,
                &character.checked,
                &Json(&character.items),
                &character.entity_type,
                &character.made_from.as_ref().map(Json),
                &Json(&character.edits),
                &played,
                &character.sent_back.as_ref().map(Json),
                &character.shown_to_gms,
                &character.portrait,
            ],
        )
        .map_err(err)?;
    Ok(())
}

pub(super) fn stored_time(now: u64) -> Result<i64, UsersError> {
    i64::try_from(now).map_err(err)
}

pub(super) fn member_in(row: &Row) -> Result<Member, UsersError> {
    Ok(Member {
        id: row.try_get("id").map_err(err)?,
        email: row.try_get("email").map_err(err)?,
        name: row.try_get("name").map_err(err)?,
        role: Role::from_text(row.try_get("role").map_err(err)?)?,
        creator: row.try_get("creator").map_err(err)?,
        character: row.try_get("character").map_err(err)?,
    })
}

pub(super) fn read_time(time: i64) -> Result<u64, UsersError> {
    u64::try_from(time).map_err(err)
}

pub(super) const LIBRARY_COLUMNS: &str = "id, hash, kind, media, width, height, length_ms, size, label, \
    description, licence, credit, link, fetched, problem, created";

/// A library asset's numbers, as PostgreSQL stores them, which are signed.
pub(super) struct AssetNumbers {
    pub(super) width: Option<i64>,
    pub(super) height: Option<i64>,
    pub(super) length_ms: Option<i64>,
    pub(super) size: i64,
    pub(super) fetched: Option<i64>,
    pub(super) created: i64,
}

impl AssetNumbers {
    pub(super) fn of(a: &LibraryAsset) -> Result<Self, UsersError> {
        Ok(AssetNumbers {
            width: a.width.map(i64::from),
            height: a.height.map(i64::from),
            length_ms: a.length_ms.map(stored_time).transpose()?,
            size: stored_time(a.size)?,
            fetched: a.fetched.map(stored_time).transpose()?,
            created: stored_time(a.created)?,
        })
    }
}

pub(super) fn library_row(row: &postgres::Row) -> Result<LibraryAsset, UsersError> {
    let side = |name: &str| -> Result<Option<u32>, UsersError> {
        row.try_get::<_, Option<i64>>(name)
            .map_err(err)?
            .map(|n| u32::try_from(n).map_err(err))
            .transpose()
    };
    let time = |name: &str| -> Result<Option<u64>, UsersError> {
        row.try_get::<_, Option<i64>>(name)
            .map_err(err)?
            .map(read_time)
            .transpose()
    };
    Ok(LibraryAsset {
        id: row.try_get("id").map_err(err)?,
        hash: row.try_get("hash").map_err(err)?,
        kind: row.try_get("kind").map_err(err)?,
        media: row.try_get("media").map_err(err)?,
        width: side("width")?,
        height: side("height")?,
        length_ms: time("length_ms")?,
        size: read_time(row.try_get("size").map_err(err)?)?,
        label: row.try_get("label").map_err(err)?,
        description: row.try_get("description").map_err(err)?,
        licence: row.try_get("licence").map_err(err)?,
        credit: row.try_get("credit").map_err(err)?,
        link: row.try_get("link").map_err(err)?,
        fetched: time("fetched")?,
        problem: row.try_get("problem").map_err(err)?,
        created: read_time(row.try_get("created").map_err(err)?)?,
    })
}

pub(super) const COLUMNS: &str = "id, system, system_version, name, attributes, created, updated, checked, items, entity_type, made_from, edits, edits_played, sent_back, shown_to_gms, portrait";

pub(super) fn to_character(row: &Row) -> Result<Character, UsersError> {
    let Json(attributes) = row.try_get("attributes").map_err(err)?;
    Ok(Character {
        id: row.try_get("id").map_err(err)?,
        system: row.try_get("system").map_err(err)?,
        system_version: row.try_get("system_version").map_err(err)?,
        name: row.try_get("name").map_err(err)?,
        attributes,
        created: read_time(row.try_get("created").map_err(err)?)?,
        updated: read_time(row.try_get("updated").map_err(err)?)?,
        checked: row.try_get("checked").map_err(err)?,
        items: {
            let Json(items) = row.try_get("items").map_err(err)?;
            items
        },
        entity_type: row.try_get("entity_type").map_err(err)?,
        made_from: {
            let made: Option<Json<Draft>> = row.try_get("made_from").map_err(err)?;
            made.map(|Json(d)| d)
        },
        edits: {
            let Json(edits) = row.try_get("edits").map_err(err)?;
            edits
        },
        edits_played: read_time(row.try_get("edits_played").map_err(err)?)?,
        sent_back: {
            let back: Option<Json<SentBack>> = row.try_get("sent_back").map_err(err)?;
            back.map(|Json(b)| b)
        },
        shown_to_gms: row.try_get("shown_to_gms").map_err(err)?,
        portrait: row.try_get("portrait").map_err(err)?,
    })
}

pub(super) const INSERT_CHARACTER: &str = "INSERT INTO characters
    (id, owner, system, system_version, name, attributes, created, updated,
     checked, items, entity_type, made_from, edits, edits_played, sent_back, shown_to_gms, portrait)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)";

pub(super) fn to_draft(row: &Row) -> Result<StoredDraft, UsersError> {
    let Json(draft) = row.try_get("body").map_err(err)?;
    Ok(StoredDraft {
        id: row.try_get("id").map_err(err)?,
        draft,
        updated: read_time(row.try_get("updated").map_err(err)?)?,
    })
}

pub(super) fn stored_revision(revision: u64) -> Result<i64, UsersError> {
    i64::try_from(revision).map_err(err)
}

pub(super) fn read_revision(revision: i64) -> Result<u64, UsersError> {
    u64::try_from(revision).map_err(err)
}

pub(super) fn published_row(row: &Row) -> Result<Published, UsersError> {
    let Json(files) = row.try_get("published_files").map_err(err)?;
    Ok(Published {
        owner: row.try_get("owner").map_err(err)?,
        design: row.try_get("id").map_err(err)?,
        name: row.try_get("name").map_err(err)?,
        system: row.try_get("system").map_err(err)?,
        revision: read_revision(row.try_get("published").map_err(err)?)?,
        scenario: row.try_get("published_as").map_err(err)?,
        files,
    })
}

pub(super) fn to_design_version(row: &Row, with_files: bool) -> Result<DesignVersion, UsersError> {
    let Json(changed) = row.try_get("changed").map_err(err)?;
    let Json(lines) = row.try_get("lines").map_err(err)?;
    let files = if with_files {
        let Json(files) = row.try_get("files").map_err(err)?;
        files
    } else {
        BTreeMap::new()
    };
    Ok(DesignVersion {
        revision: read_revision(row.try_get("revision").map_err(err)?)?,
        saved: read_time(row.try_get("saved").map_err(err)?)?,
        changed,
        lines,
        name: row.try_get("name").map_err(err)?,
        files,
    })
}
