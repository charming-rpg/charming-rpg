//! SQLite implementation of the engine's storage interface (see Worlds in docs/engine/worlds.md,
//! Database). One file holds one game world.
//!
//! Things the engine relies on are real columns, and anything defined by a
//! game system is JSON, so adding an attribute in the DSL needs no migration.

pub mod archive;
pub mod backup;
pub mod files;
pub mod hidden;
#[cfg(feature = "memory")]
mod memory;
mod tls;
mod upgrade;
mod users;

use std::collections::BTreeMap;
use std::fs::TryLockError;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::storage::{Storage, StorageError, UNDO_LIMIT, Undo};
use charming_rpg_engine::timeline::Entry;
use charming_rpg_engine::world::{self, Entity, EntityId, Location, World};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde_json::Value as Json;

#[cfg(feature = "memory")]
pub use memory::MemoryUsers;
pub use users::{
    Agreement, AgreementSignature, AppliedEdit, Character, Cleared, DESIGN_VERSIONS_KEPT,
    DESIGN_VERSIONS_NAMED, DRAFT_KEPT_IDLE, Design, DesignSummary, DesignVersion, DesignWorld,
    INVITE_KEPT_AFTER_EXPIRY, Invite, LibraryAsset, Lines, Member, OperatorAct, Placement,
    PoolState, PortraitBack, PostgresUsers, Published, Publishing, RemovalAsk, RenewalTurn, Role,
    SavedPool, SentBack, SignatureKept, Standing, StoredDraft, TakenBack, TestKind, UserKey,
    UserRecord, UserStore, UserSummary, UsersError, WelcomeRead, WelcomeWords, WorldRole,
    lines_changed,
};

/// The version of the database layout, recorded in SQLite's `user_version`.
/// Rises when what is stored changes, with a step in `upgrade` for a world
/// of the version before, which is upgraded as it opens (see Old worlds in
/// docs/engine/worlds.md, and Instances in ENGINE.md).
pub const SCHEMA_VERSION: i64 = 83;

/// What a world knows of its pictures and sounds (see A world's assets in
/// Assets in a world in docs/server/api-server.md), whose files are in the file store (see `files`). They are off
/// the Timeline, as nothing in a game reads them. Tiles are cut from a
/// picture, and kept here, as they can be made again.
const ASSETS: &str = "
CREATE TABLE IF NOT EXISTS assets (
    id INTEGER PRIMARY KEY,
    name TEXT,
    hash TEXT NOT NULL,
    kind TEXT NOT NULL,
    media TEXT NOT NULL,
    width INTEGER,
    height INTEGER,
    length_ms INTEGER,
    size INTEGER NOT NULL,
    label TEXT NOT NULL,
    description TEXT NOT NULL,
    licence TEXT NOT NULL,
    credit TEXT NOT NULL,
    source TEXT,
    added_by TEXT NOT NULL,
    seat INTEGER,
    added INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS tiles (
    asset INTEGER NOT NULL,
    across INTEGER NOT NULL,
    down INTEGER NOT NULL,
    number INTEGER NOT NULL,
    bytes BLOB NOT NULL,
    PRIMARY KEY (asset, across, down, number)
);
";

/// What a world knows of one of its pictures or sounds: its file, by hash,
/// and what it is called and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WorldAsset {
    pub id: u64,
    /// The path a scenario gave it, for one stored from a scenario's maps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub hash: files::FileHash,
    /// `picture` or `sound`.
    pub kind: String,
    pub media: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_ms: Option<u64>,
    /// Its file's size, in bytes.
    pub size: u64,
    pub label: String,
    pub description: String,
    pub licence: String,
    pub credit: String,
    /// The library asset it came from, by id, or one of the game system's
    /// own pictures, `art:` and its file's name (see A character's portrait
    /// in docs/engine/characters.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Who added it: a user's id, or `gm` or `player` for a world opened by
    /// a token.
    pub added_by: String,
    /// The seat which added it, for a player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<u64>,
    /// When, in milliseconds since 1970.
    pub added: u64,
}

const ASSET_COLUMNS: &str = "id, name, hash, kind, media, width, height, length_ms, size, label, \
    description, licence, credit, source, added_by, seat, added";

fn asset_row(row: &rusqlite::Row) -> rusqlite::Result<WorldAsset> {
    let hash: String = row.get(2)?;
    let number = |i: usize| -> rusqlite::Result<u64> {
        u64::try_from(row.get::<_, i64>(i)?).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                i,
                rusqlite::types::Type::Integer,
                Box::new(e),
            )
        })
    };
    let maybe = |i: usize| -> rusqlite::Result<Option<u64>> {
        row.get::<_, Option<i64>>(i)?
            .map(|n| {
                u64::try_from(n).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        i,
                        rusqlite::types::Type::Integer,
                        Box::new(e),
                    )
                })
            })
            .transpose()
    };
    Ok(WorldAsset {
        id: number(0)?,
        name: row.get(1)?,
        hash: files::FileHash::parse(&hash).ok_or_else(|| {
            rusqlite::Error::FromSqlConversionFailure(
                2,
                rusqlite::types::Type::Text,
                format!("`{hash}` is not a file's hash").into(),
            )
        })?,
        kind: row.get(3)?,
        media: row.get(4)?,
        width: row.get(5)?,
        height: row.get(6)?,
        length_ms: maybe(7)?,
        size: number(8)?,
        label: row.get(9)?,
        description: row.get(10)?,
        licence: row.get(11)?,
        credit: row.get(12)?,
        source: row.get(13)?,
        added_by: row.get(14)?,
        seat: maybe(15)?,
        added: number(16)?,
    })
}

/// The world before each of the last few ticks, for undo (see Undo in
/// docs/engine/gm.md). A world made before it gains it as it opens.
const KEPT: &str = "
CREATE TABLE IF NOT EXISTS kept (
    tick INTEGER PRIMARY KEY,
    world TEXT NOT NULL
);
";

/// Each member's layout of the page's windows (see Where a layout is kept
/// in docs/page/gm-screen.md), by who they are: off the Timeline, not undone, and not
/// put back by a restart or a chapter, as nothing in a game reads it. A
/// world made before it gains it as it opens.
const LAYOUTS: &str = "
CREATE TABLE IF NOT EXISTS layouts (
    owner TEXT PRIMARY KEY,
    layout TEXT NOT NULL
);
";

/// The world's name, which its GM chooses and the page shows where it
/// would show the id (see A world's name in SERVER.md): one row, off the
/// Timeline and not undone, and not put back by a restart or a chapter, as
/// nothing in a game reads it. It is a table of its own, as the `world`
/// table is written whole with the game's state. A world made before it
/// gains it as it opens, with no name until its GM gives it one, or until
/// layout 39's upgrade writes its scenario's title.
const TITLE: &str = "
CREATE TABLE IF NOT EXISTS title (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL
);
";

/// Where the group says when it next meets: a link to its calendar or its
/// next event, which its GM sets (see When the group next meets in
/// docs/server/api-server.md). One row, off the Timeline, not undone, and not put back by a
/// restart or a chapter, as nothing in a game reads it. A world made before
/// it gains it as it opens, with none.
const NEXT_SESSION: &str = "
CREATE TABLE IF NOT EXISTS next_session (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    link TEXT NOT NULL
);
";

/// What each channel of sound plays (see Assets in a world in docs/server/api-server.md):
/// off the Timeline, not undone, and not put back by a restart or carried
/// by a chapter, as nothing in a game reads it, and when it started is the
/// server's real time. A world made before it gains it as it opens.
const SOUNDS: &str = "
CREATE TABLE IF NOT EXISTS sounds (
    channel TEXT PRIMARY KEY,
    asset INTEGER NOT NULL,
    again INTEGER NOT NULL,
    volume INTEGER NOT NULL,
    started INTEGER NOT NULL
);
";

/// A sound playing on a channel for the table.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PlayingSound {
    pub channel: String,
    /// One of the world's assets, by its number.
    pub asset: u64,
    /// Played again and again, or once.
    pub again: bool,
    /// From 0 to 100.
    pub volume: u8,
    /// When it started, in milliseconds since 1970, by the server's clock.
    pub started: u64,
}

const SCHEMA: &str = "
CREATE TABLE definition_sets (
    hash TEXT PRIMARY KEY,
    data BLOB NOT NULL
);
CREATE TABLE entities (
    id INTEGER PRIMARY KEY,
    key TEXT,
    type TEXT NOT NULL,
    definition TEXT,
    location_id INTEGER,
    location_holder TEXT,
    owner TEXT,
    attributes TEXT NOT NULL,
    text TEXT NOT NULL
);
CREATE TABLE timeline (
    id INTEGER PRIMARY KEY,
    tick INTEGER NOT NULL,
    pass INTEGER NOT NULL,
    sequence INTEGER NOT NULL,
    time INTEGER NOT NULL,
    kind TEXT NOT NULL,
    actor TEXT NOT NULL,
    cause INTEGER,
    target INTEGER,
    payload TEXT NOT NULL,
    apart TEXT,
    present TEXT
);
CREATE TABLE world (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// What a world file says of the world without opening it (see
/// `SqliteStorage::glance`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glance {
    /// The hash of the definitions it uses now, which change with a chapter
    /// or a change of house rules.
    pub definitions: String,
    /// The name its GM gave it, if it has one (see `SqliteStorage::name`).
    pub name: Option<String>,
    /// When its last entry which is not a resume was made, in milliseconds
    /// since 1970, if it has one.
    pub last_played: Option<u64>,
    /// The name of the character of the seat asked for, if it has one.
    pub character: Option<String>,
    /// The session being played, or the last one ended, as `(number,
    /// open)`, if the GM has started one (see Sessions in docs/engine/seats.md).
    pub session: Option<(u64, bool)>,
    /// The link to where the group says when it next meets, if its GM
    /// gave one (see `SqliteStorage::next_session`).
    pub next_session: Option<String>,
}

/// The names a world's definitions give it: its scenario's name, and its
/// game system's key and name (see `SqliteStorage::scenario_name`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The scenario's name.
    pub scenario: String,
    /// The game system's key, if the definitions say it.
    pub system: Option<String>,
    /// The game system's name, if the definitions say it.
    pub system_name: Option<String>,
}

pub struct SqliteStorage {
    conn: Connection,
    /// The world file's lock, held while it is open (see `hold`); none for
    /// a world in memory.
    _held: Option<std::fs::File>,
    /// What the file holds of the world's entities and values, as last
    /// written, so a tick writes only what it changed. None until the world
    /// has been written whole once by this connection.
    written: Option<Written>,
}

/// The rows of the world as they are stored: each entity's columns, and each
/// value of the `world` table but for the keys which are not the world's own.
#[derive(Debug, Clone, Default)]
struct Written {
    entities: BTreeMap<i64, EntityRow>,
    values: BTreeMap<String, String>,
}

/// The columns of an entity's row but its id.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EntityRow {
    key: Option<String>,
    entity_type: String,
    definition: Option<String>,
    location: Option<i64>,
    holder: Option<String>,
    attributes: String,
    text: String,
}

fn err(e: impl std::fmt::Display) -> StorageError {
    StorageError(e.to_string())
}

/// A whole number as SQLite stores it, which is signed.
fn stored(n: impl TryInto<i64>) -> Result<i64, StorageError> {
    n.try_into()
        .map_err(|_| StorageError("a number is too large to store".into()))
}

/// A whole number read back, which is never negative.
fn unsigned(n: i64) -> Result<u64, StorageError> {
    u64::try_from(n).map_err(|_| StorageError(format!("the stored number {n} is negative")))
}

impl SqliteStorage {
    /// Keeps what a world knows of an asset, and gives its number; its
    /// `id` is not read.
    pub fn put_asset(&self, asset: &WorldAsset) -> Result<u64, StorageError> {
        self.conn
            .execute(
                "INSERT INTO assets (name, hash, kind, media, width, height, length_ms, size, \
                 label, description, licence, credit, source, added_by, seat, added) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    asset.name,
                    asset.hash.hex(),
                    asset.kind,
                    asset.media,
                    asset.width,
                    asset.height,
                    asset.length_ms.map(stored).transpose()?,
                    stored(asset.size)?,
                    asset.label,
                    asset.description,
                    asset.licence,
                    asset.credit,
                    asset.source,
                    asset.added_by,
                    asset.seat.map(stored).transpose()?,
                    stored(asset.added)?,
                ],
            )
            .map_err(err)?;
        u64::try_from(self.conn.last_insert_rowid()).map_err(err)
    }

    /// What the world knows of an asset.
    pub fn asset(&self, id: u64) -> Result<Option<WorldAsset>, StorageError> {
        self.conn
            .query_row(
                &format!("SELECT {ASSET_COLUMNS} FROM assets WHERE id = ?"),
                params![stored(id)?],
                asset_row,
            )
            .optional()
            .map_err(err)
    }

    /// Every asset of the world's, by number.
    pub fn assets(&self) -> Result<Vec<WorldAsset>, StorageError> {
        let mut query = self
            .conn
            .prepare(&format!("SELECT {ASSET_COLUMNS} FROM assets ORDER BY id"))
            .map_err(err)?;
        let rows = query.query_map([], asset_row).map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }

    /// Changes an asset's label and description.
    pub fn name_asset(
        &self,
        id: u64,
        label: &str,
        description: &str,
    ) -> Result<bool, StorageError> {
        self.conn
            .execute(
                "UPDATE assets SET label = ?, description = ? WHERE id = ?",
                params![label, description, stored(id)?],
            )
            .map(|n| n > 0)
            .map_err(err)
    }

    /// Takes an asset away, with the tiles cut from it and what a channel
    /// was last playing of it. False if the world has none by that number.
    /// Its file is left in the file store, for `charming-rpg files sweep`.
    pub fn remove_asset(&self, id: u64) -> Result<bool, StorageError> {
        let id = stored(id)?;
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        tx.execute("DELETE FROM tiles WHERE asset = ?", params![id])
            .map_err(err)?;
        tx.execute("DELETE FROM sounds WHERE asset = ?", params![id])
            .map_err(err)?;
        let removed = tx
            .execute("DELETE FROM assets WHERE id = ?", params![id])
            .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(removed > 0)
    }

    /// The picture stored under the path a scenario gave it.
    pub fn asset_named(&self, name: &str) -> Result<Option<u64>, StorageError> {
        self.conn
            .query_row(
                "SELECT id FROM assets WHERE name = ? ORDER BY id LIMIT 1",
                params![name],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(err)?
            .map(|id| u64::try_from(id).map_err(err))
            .transpose()
    }

    /// How many assets there are, and how many bytes their files come to.
    pub fn assets_held(&self) -> Result<(u64, u64), StorageError> {
        let (count, bytes): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(size), 0) FROM assets",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(err)?;
        Ok((count.unsigned_abs(), bytes.unsigned_abs()))
    }

    /// What each channel plays, by channel.
    pub fn sounds(&self) -> Result<Vec<PlayingSound>, StorageError> {
        let mut query = self
            .conn
            .prepare("SELECT channel, asset, again, volume, started FROM sounds ORDER BY channel")
            .map_err(err)?;
        let rows = query
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, bool>(2)?,
                    row.get::<_, u8>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(err)?;
        let mut out = Vec::new();
        for row in rows {
            let (channel, asset, again, volume, started) = row.map_err(err)?;
            out.push(PlayingSound {
                channel,
                asset: unsigned(asset)?,
                again,
                volume,
                started: unsigned(started)?,
            });
        }
        Ok(out)
    }

    /// Plays a sound on its channel, in place of what played there.
    pub fn play_sound(&self, sound: &PlayingSound) -> Result<(), StorageError> {
        self.conn
            .execute(
                "INSERT INTO sounds (channel, asset, again, volume, started) VALUES (?, ?, ?, ?, ?) \
                 ON CONFLICT (channel) DO UPDATE SET asset = excluded.asset, again = excluded.again, \
                 volume = excluded.volume, started = excluded.started",
                params![
                    sound.channel,
                    stored(sound.asset)?,
                    sound.again,
                    sound.volume,
                    stored(sound.started)?
                ],
            )
            .map(|_| ())
            .map_err(err)
    }

    /// Stops a channel, or every one; whether anything was playing.
    pub fn stop_sound(&self, channel: Option<&str>) -> Result<bool, StorageError> {
        let stopped = match channel {
            Some(channel) => self
                .conn
                .execute("DELETE FROM sounds WHERE channel = ?", params![channel]),
            None => self.conn.execute("DELETE FROM sounds", []),
        };
        stopped.map(|n| n > 0).map_err(err)
    }

    /// The name the world file at `path` keeps, read without opening the
    /// world, if it has one: none for a file of an older layout, or one
    /// which cannot be read.
    pub fn name_of(path: &Path) -> Option<String> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Connection::open_with_flags(path, flags)
            .ok()?
            .query_row("SELECT name FROM title WHERE id = 1", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    /// The name its GM gave the world, if one was given.
    pub fn name(&self) -> Result<Option<String>, StorageError> {
        self.conn
            .query_row("SELECT name FROM title WHERE id = 1", [], |row| row.get(0))
            .optional()
            .map_err(err)
    }

    /// Keeps the world's name, in place of the one before. The caller has
    /// checked it (see `charming_rpg_server`'s `check_title`).
    pub fn set_name(&self, name: &str) -> Result<(), StorageError> {
        self.conn
            .execute(
                "INSERT INTO title (id, name) VALUES (1, ?) \
                 ON CONFLICT (id) DO UPDATE SET name = excluded.name",
                params![name],
            )
            .map(|_| ())
            .map_err(err)
    }

    /// The link to where the group says when it next meets, if its GM
    /// gave one.
    pub fn next_session(&self) -> Result<Option<String>, StorageError> {
        self.conn
            .query_row("SELECT link FROM next_session WHERE id = 1", [], |row| {
                row.get(0)
            })
            .optional()
            .map_err(err)
    }

    /// Keeps the link to where the group says when it next meets, in place
    /// of the one before, or takes it off. The caller has checked it (see
    /// `charming_rpg_server`'s `opened_link`).
    pub fn set_next_session(&self, link: Option<&str>) -> Result<(), StorageError> {
        let done = match link {
            Some(link) => self.conn.execute(
                "INSERT INTO next_session (id, link) VALUES (1, ?) \
                 ON CONFLICT (id) DO UPDATE SET link = excluded.link",
                params![link],
            ),
            None => self.conn.execute("DELETE FROM next_session", []),
        };
        done.map(|_| ()).map_err(err)
    }

    /// The layout `owner` keeps, as the JSON it was kept as.
    pub fn layout(&self, owner: &str) -> Result<Option<String>, StorageError> {
        self.conn
            .query_row(
                "SELECT layout FROM layouts WHERE owner = ?",
                params![owner],
                |row| row.get(0),
            )
            .optional()
            .map_err(err)
    }

    /// Keeps `owner`'s layout, in place of what they kept before.
    pub fn put_layout(&self, owner: &str, layout: &str) -> Result<(), StorageError> {
        self.conn
            .execute(
                "INSERT INTO layouts (owner, layout) VALUES (?, ?) \
                 ON CONFLICT (owner) DO UPDATE SET layout = excluded.layout",
                params![owner, layout],
            )
            .map(|_| ())
            .map_err(err)
    }

    /// One tile of a picture cut `across` by `down`, if it has been cut so.
    pub fn tile(
        &self,
        asset: u64,
        (across, down): (u32, u32),
        number: u32,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        self.conn
            .query_row(
                "SELECT bytes FROM tiles WHERE asset = ? AND across = ? AND down = ? AND number = ?",
                params![i64::try_from(asset).map_err(err)?, across, down, number],
                |row| row.get(0),
            )
            .optional()
            .map_err(err)
    }

    /// Keeps all the tiles of a picture cut `across` by `down`.
    pub fn put_tiles(
        &self,
        asset: u64,
        (across, down): (u32, u32),
        tiles: &[Vec<u8>],
    ) -> Result<(), StorageError> {
        let asset_id = i64::try_from(asset).map_err(err)?;
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        for (number, bytes) in tiles.iter().enumerate() {
            tx.execute(
                "INSERT OR IGNORE INTO tiles (asset, across, down, number, bytes) VALUES (?, ?, ?, ?, ?)",
                params![asset_id, across, down, i64::try_from(number).map_err(err)?, bytes],
            )
            .map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    /// Creates a new, empty world file. An existing file is never
    /// overwritten: the file is made first, and only if nothing is there, so
    /// two made at once cannot both get it. It stays empty until the world
    /// is stored (`create`), which lays it out in the same transaction, so
    /// a crash leaves an empty file, which says it was never made, not one
    /// half made.
    pub fn create_file(path: &Path) -> Result<Self, StorageError> {
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path);
        match made {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(StorageError(format!("{} already exists", path.display())));
            }
            Err(e) => return Err(err(e)),
        }
        let held = hold(path)?;
        let conn = Connection::open(path).map_err(err)?;
        Ok(SqliteStorage {
            conn,
            _held: Some(held),
            written: None,
        })
    }

    /// Whether another holds the world file at `path` open, e.g. a server
    /// or `charming-rpg play`, so a world which will not open can say why.
    pub fn is_in_use(path: &Path) -> bool {
        std::fs::File::open(lock_path(path))
            .is_ok_and(|lock| matches!(lock.try_lock(), Err(TryLockError::WouldBlock)))
    }

    /// Whether the file at `path` is a world file of another layout than
    /// this version of Charming reads or upgrades (see Old worlds in
    /// docs/engine/worlds.md), so a world which will not open can say why. `false` for a
    /// file which cannot be read at all, is not SQLite, or was never made
    /// whole.
    pub fn is_other_layout(path: &Path) -> bool {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Connection::open_with_flags(path, flags)
            .and_then(|conn| conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)))
            .is_ok_and(|version| {
                version != 0 && version != SCHEMA_VERSION && !upgrade::upgradable(version)
            })
    }

    /// What the world file at `path` says of the world without opening it,
    /// by a read-only look: which definitions it uses, when it was last
    /// played, and the name of the character of seat `seat`, if given. A
    /// resume is no play, so it is not counted. `None` for a file which
    /// cannot be read, e.g. while another writes it, or is not a world's.
    pub fn glance(path: &Path, seat: Option<&str>) -> Option<Glance> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags).ok()?;
        let definitions = read_value(&conn, "definitions").ok()??;
        let last_played = conn
            .query_row(
                "SELECT time FROM timeline
                 WHERE kind <> 'lifecycle' OR payload NOT LIKE '%GameResumed%'
                 ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .ok()?
            .and_then(|t| u64::try_from(t).ok());
        let character = seat.and_then(|seat| {
            let text: String = conn
                .query_row(
                    "SELECT text FROM entities WHERE key = ?1 ORDER BY id LIMIT 1",
                    [seat],
                    |r| r.get(0),
                )
                .optional()
                .ok()??;
            let text: Json = serde_json::from_str(&text).ok()?;
            // Plain text only: a name worked out by the rules is not read here
            Some(
                text.get("name")?
                    .get("kind")?
                    .get("String")?
                    .as_str()?
                    .to_string(),
            )
        });
        let session = read_value(&conn, "session")
            .ok()
            .flatten()
            .and_then(|text| {
                let text: Json = serde_json::from_str(&text).ok()?;
                Some((text.get("number")?.as_u64()?, text.get("open")?.as_bool()?))
            });
        // A world of an older layout has no table of it, and no name
        let name = conn
            .query_row("SELECT name FROM title WHERE id = 1", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten();
        // Nor one not opened since it came, and no link
        let next_session = conn
            .query_row("SELECT link FROM next_session WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten();
        Some(Glance {
            definitions,
            name,
            next_session,
            last_played,
            character,
            session,
        })
    }

    /// The names in the definitions kept as `definitions` in the world file
    /// at `path`: the scenario's, and the game system's key and name, which
    /// are unpacked to read: the slow part of a glance, so it is kept by
    /// whoever asks, for as long as the definitions are the same. A set which
    /// does not name its game system still gives its scenario.
    pub fn scenario_name(path: &Path, definitions: &str) -> Option<Named> {
        #[derive(serde::Deserialize)]
        struct Read {
            scenario: Scenario,
            #[serde(default)]
            system: Option<System>,
        }
        #[derive(serde::Deserialize)]
        struct Scenario {
            name: String,
        }
        #[derive(serde::Deserialize)]
        struct System {
            id: String,
            name: String,
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags).ok()?;
        let data: Vec<u8> = conn
            .query_row(
                "SELECT data FROM definition_sets WHERE hash = ?1",
                [definitions],
                |r| r.get(0),
            )
            .optional()
            .ok()??;
        let mut json = String::new();
        flate2::read::DeflateDecoder::new(data.as_slice())
            .read_to_string(&mut json)
            .ok()?;
        let read: Read = serde_json::from_str(&json).ok()?;
        Some(Named {
            scenario: read.scenario.name,
            system: read.system.as_ref().map(|s| s.id.clone()),
            system_name: read.system.map(|s| s.name),
        })
    }

    /// Whether the world file at `path` is damaged, as SQLite finds it, so a
    /// world which will not open can say why. `false` for one which cannot
    /// be read at all.
    pub fn is_damaged(path: &Path) -> bool {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        match Connection::open_with_flags(path, flags).and_then(|conn| whole(&conn)) {
            Ok(problems) => !problems.is_empty(),
            Err(e) => corrupt(&e),
        }
    }

    /// Writes a whole, consistent copy of the world to `to`, a file which
    /// is not there yet, as it is at one moment, by SQLite's `VACUUM INTO`
    /// (as `charming-rpg backup` does), and checks the copy is whole and of the
    /// layout the world is. It is for the world's own worker to call, so a
    /// tick is never half written in it.
    pub fn copy_to(&self, to: &Path) -> Result<(), StorageError> {
        let target = to.to_str().ok_or_else(|| {
            StorageError(format!(
                "{} is not a name SQLite can write to",
                to.display()
            ))
        })?;
        self.conn.execute("VACUUM INTO ?1", [target]).map_err(err)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let copy = Connection::open_with_flags(to, flags).map_err(err)?;
        if let Some(first) = whole(&copy).map_err(err)?.first() {
            return Err(StorageError(format!("the copy is damaged: {first}")));
        }
        let layout: i64 = copy
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(err)?;
        if layout != SCHEMA_VERSION {
            return Err(StorageError(format!(
                "the copy says layout {layout}, where this Charming's worlds are layout {SCHEMA_VERSION}"
            )));
        }
        Ok(())
    }

    /// Opens an existing world file. It is never made here: a world removed
    /// while it is being opened is gone, not an empty file in its place.
    pub fn open_file(path: &Path) -> Result<Self, StorageError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mut conn = Connection::open_with_flags(path, flags).map_err(|e| {
            if path.exists() {
                err(e)
            } else {
                StorageError(format!("{} does not exist", path.display()))
            }
        })?;
        let held = hold(path)?;
        let opening = |e: rusqlite::Error| {
            if corrupt(&e) {
                damaged(path, &e.to_string())
            } else {
                err(e)
            }
        };
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(opening)?;
        if version == 0 && !has_tables(&conn)? {
            return Err(StorageError(format!(
                "{} was never finished: Charming stopped before its world was stored. Remove it, and make the world again",
                path.display()
            )));
        }
        if version != SCHEMA_VERSION && !upgrade::upgradable(version) {
            return Err(StorageError(format!(
                "{} is not a Charming world file, or was made by a different version of Charming",
                path.display()
            )));
        }
        let problems = whole(&conn).map_err(opening)?;
        if let Some(first) = problems.first() {
            return Err(damaged(path, first));
        }
        if version != SCHEMA_VERSION {
            conn.execute_batch(KEPT).map_err(err)?;
            let tx = conn.transaction().map_err(err)?;
            upgrade::upgrade(&tx, version).map_err(|e| {
                StorageError(format!(
                    "{} is of layout {version}, and could not be upgraded: {e}",
                    path.display()
                ))
            })?;
            tx.commit().map_err(err)?;
            // Layout 13 keeps the definitions compressed, so the space the
            // old ones took is given back. VACUUM cannot run in a
            // transaction. A file which cannot be vacuumed is upgraded all
            // the same, and only larger than it need be.
            let _ = conn.execute_batch("VACUUM");
        }
        conn.execute_batch(ASSETS).map_err(err)?;
        conn.execute_batch(KEPT).map_err(err)?;
        conn.execute_batch(LAYOUTS).map_err(err)?;
        conn.execute_batch(SOUNDS).map_err(err)?;
        conn.execute_batch(TITLE).map_err(err)?;
        conn.execute_batch(NEXT_SESSION).map_err(err)?;
        Ok(SqliteStorage {
            conn,
            _held: Some(held),
            written: None,
        })
    }

    /// A new world in memory, for tests, laid out already.
    pub fn in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory().map_err(err)?;
        let tx = conn.transaction().map_err(err)?;
        lay_out(&tx)?;
        tx.commit().map_err(err)?;
        Ok(SqliteStorage {
            conn,
            _held: None,
            written: None,
        })
    }
}

/// How long opening a world file waits for another to let it go, e.g. a
/// server's worker closing a world as a request opens it again.
const OPEN_WAIT: Duration = Duration::from_secs(1);

/// The lock file beside a world file, `world.db-lock` for `world.db`, as
/// SQLite names its journal. It is left when the world closes, as removing
/// it could let two hold it, and is removed with the world.
pub fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push("-lock");
    PathBuf::from(name)
}

/// Holds a world file alone for as long as it is open, by a lock on the
/// file beside it, so no other server or `charming-rpg play` opens it and
/// writes over what this one does. The system's own lock is used, which
/// it lets go as the process ends, however it ends. It is taken on the
/// file beside the world, not the world's own, as SQLite keeps its own
/// locks there, and a lock on Windows would stop SQLite's reads and writes
/// too. A program which reads the world with SQLite alone, such as
/// `sqlite3`, is not stopped.
fn hold(path: &Path) -> Result<std::fs::File, StorageError> {
    let lock = lock_path(path);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock)
        .map_err(|e| StorageError(format!("cannot open {}: {e}", lock.display())))?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if start.elapsed() < OPEN_WAIT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(StorageError(format!(
                    "{} is open in another program, such as a Charming server or `charming-rpg play`: close it there, and open it again",
                    path.display()
                )));
            }
            Err(TryLockError::Error(e)) => {
                return Err(StorageError(format!("cannot lock {}: {e}", lock.display())));
            }
        }
    }
}

/// Makes the tables of an empty world file, and says which layout it has,
/// in the transaction which stores its world.
fn lay_out(tx: &Transaction<'_>) -> Result<(), StorageError> {
    tx.execute_batch(SCHEMA).map_err(err)?;
    tx.execute_batch(ASSETS).map_err(err)?;
    tx.execute_batch(KEPT).map_err(err)?;
    tx.execute_batch(LAYOUTS).map_err(err)?;
    tx.execute_batch(SOUNDS).map_err(err)?;
    tx.execute_batch(TITLE).map_err(err)?;
    tx.execute_batch(NEXT_SESSION).map_err(err)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(err)
}

/// The layout a world file says it has, 0 for one which says nothing.
fn layout_version(conn: &Connection) -> Result<i64, StorageError> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)
}

/// What SQLite finds wrong with a world file, by `quick_check`, which reads
/// every page: nothing for a file which is whole.
pub(crate) fn whole(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut query = conn.prepare("PRAGMA quick_check")?;
    let rows = query.query_map([], |r| r.get::<_, String>(0))?;
    let found = rows.collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(found.into_iter().filter(|line| line != "ok").collect())
}

/// Whether SQLite found a file damaged, or not a database at all.
pub(crate) fn corrupt(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
    )
}

/// A world file which is damaged, as a disc or a copy made while it was
/// written can leave it, saying what to do.
fn damaged(path: &Path, problem: &str) -> StorageError {
    StorageError(format!(
        "{} is damaged ({problem}), so it is not opened, and nothing is written to it. Restore it from a backup (see Backing up in docs/server/stack.md)",
        path.display()
    ))
}

/// Whether a file has any tables at all.
fn has_tables(conn: &Connection) -> Result<bool, StorageError> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table')",
        [],
        |r| r.get(0),
    )
    .map_err(err)
}

/// A count as a span holds it: signed, as OpenTelemetry's numbers are, so a
/// collector can compare it (see Traces, logs and metrics in docs/server/api-server.md).
fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// What a tick does to the worlds kept for undo, as its span says.
fn undo_kind(undo: &Undo<'_>) -> &'static str {
    match undo {
        Undo::Same => "same",
        Undo::Keep(..) => "keep",
        Undo::KeepEach(..) => "keep each",
        Undo::ForgetFrom(..) => "forget",
    }
}

impl Storage for SqliteStorage {
    #[tracing::instrument(
        level = "info",
        name = "sqlite create",
        skip_all,
        fields(db.system.name = "sqlite", charming.entries = count(entries.len()))
    )]
    fn create(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction().map_err(err)?;
        // A new file is laid out with its world, so it is never half made.
        if layout_version(&tx)? == 0 {
            lay_out(&tx)?;
        }
        use_definitions(&tx, game)?;
        let written = write_world(&tx, world, self.written.as_ref())?;
        write_entries(&tx, entries)?;
        tx.commit().map_err(err)?;
        self.written = Some(written);
        Ok(())
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite commit",
        skip_all,
        fields(db.system.name = "sqlite", charming.entries = count(entries.len()), charming.undo = undo_kind(&undo))
    )]
    fn commit_tick(
        &mut self,
        world: &World,
        entries: &[Entry],
        undo: Undo<'_>,
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction().map_err(err)?;
        let written = write_world(&tx, world, self.written.as_ref())?;
        write_entries(&tx, entries)?;
        match undo {
            Undo::Same => {}
            Undo::Keep(tick, before) => keep_before(&tx, tick, before)?,
            Undo::KeepEach(kept) => {
                for (tick, before) in kept {
                    keep_before(&tx, *tick, before)?;
                }
            }
            Undo::ForgetFrom(tick) => forget_from(&tx, tick)?,
        }
        tx.commit().map_err(err)?;
        self.written = Some(written);
        Ok(())
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite append",
        skip_all,
        fields(db.system.name = "sqlite", charming.entries = count(entries.len()))
    )]
    fn append(&mut self, entries: &[Entry]) -> Result<(), StorageError> {
        let tx = self.conn.transaction().map_err(err)?;
        write_entries(&tx, entries)?;
        tx.commit().map_err(err)
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite load",
        skip_all,
        fields(db.system.name = "sqlite")
    )]
    fn load_world(&mut self) -> Result<(GameDefinition, World), StorageError> {
        let game = read_definitions(&self.conn)?;
        let mut world = read_world(&self.conn)?;
        world.settle_locations(&game);
        Ok((game, world))
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite timeline",
        skip_all,
        fields(db.system.name = "sqlite")
    )]
    fn each_entry(&self, each: &mut dyn FnMut(Entry)) -> Result<(), StorageError> {
        read_entries(&self.conn, "ORDER BY id", [], each)
    }

    fn entries(&self, from: u64, to: u64) -> Result<Vec<Entry>, StorageError> {
        let mut entries = Vec::new();
        read_entries(
            &self.conn,
            "WHERE id BETWEEN ?1 AND ?2 ORDER BY id",
            [stored(from)?, i64::try_from(to).unwrap_or(i64::MAX)],
            &mut |e| entries.push(e),
        )?;
        Ok(entries)
    }

    fn entries_of(
        &self,
        targets: Option<&[EntityId]>,
        kind: Option<&str>,
        before: u64,
        limit: usize,
    ) -> Result<Vec<Entry>, StorageError> {
        // The ids are numbers, so written into the statement
        let targets = targets.map(|t| {
            t.iter()
                .map(|id| id.0.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        });
        let mut clauses = vec!["id < ?1".to_string()];
        if let Some(targets) = &targets {
            clauses.push(format!("target IN ({targets})"));
        }
        if kind.is_some() {
            clauses.push("kind = ?3".into());
        }
        let tail = format!("WHERE {} ORDER BY id DESC LIMIT ?2", clauses.join(" AND "));
        let before = i64::try_from(before).unwrap_or(i64::MAX);
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut entries = Vec::new();
        let mut push = |e| entries.push(e);
        match kind {
            Some(kind) => read_entries(&self.conn, &tail, params![before, limit, kind], &mut push)?,
            None => read_entries(&self.conn, &tail, params![before, limit], &mut push)?,
        }
        Ok(entries)
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite chapter",
        skip_all,
        fields(db.system.name = "sqlite", charming.entries = count(entries.len()))
    )]
    fn start_chapter(
        &mut self,
        game: &GameDefinition,
        world: &World,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction().map_err(err)?;
        // The chapter ending is the one in the file, not the one in `world`.
        let ending: u64 = required(&tx, "chapter")?.parse().map_err(err)?;
        let old = required(&tx, "definitions")?;
        set_value(&tx, &format!("definitions.{ending}"), &old)?;
        use_definitions(&tx, game)?;
        let written = write_world(&tx, world, self.written.as_ref())?;
        set_value(
            &tx,
            "chapter_start",
            &serde_json::to_string(world).map_err(err)?,
        )?;
        write_entries(&tx, entries)?;
        forget_from(&tx, 0)?;
        tx.commit().map_err(err)?;
        self.written = Some(written);
        Ok(())
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite definitions",
        skip_all,
        fields(db.system.name = "sqlite", charming.entries = count(entries.len()))
    )]
    fn change_definitions(
        &mut self,
        game: &GameDefinition,
        world: &World,
        start: Option<&World>,
        entries: &[Entry],
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction().map_err(err)?;
        // The definitions before, kept by the chapter and the tick they
        // served until, as a chapter's are by the chapter
        let chapter: u64 = required(&tx, "chapter")?.parse().map_err(err)?;
        let old = required(&tx, "definitions")?;
        set_value(
            &tx,
            &format!("definitions.{chapter}.before.{}", world.tick),
            &old,
        )?;
        use_definitions(&tx, game)?;
        let written = write_world(&tx, world, self.written.as_ref())?;
        if let Some(start) = start {
            set_value(
                &tx,
                "chapter_start",
                &serde_json::to_string(start).map_err(err)?,
            )?;
        }
        write_entries(&tx, entries)?;
        forget_from(&tx, 0)?;
        tx.commit().map_err(err)?;
        self.written = Some(written);
        Ok(())
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite chapter_start",
        skip_all,
        fields(db.system.name = "sqlite")
    )]
    fn chapter_start(&mut self) -> Result<Option<World>, StorageError> {
        let Some(text) = read_value(&self.conn, "chapter_start")? else {
            return Ok(None);
        };
        let mut world: World = charming_rpg_dsl::from_json(&text).map_err(err)?;
        world.settle_locations(&read_definitions(&self.conn)?);
        Ok(Some(world))
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite chapter_definitions",
        skip_all,
        fields(db.system.name = "sqlite")
    )]
    fn chapter_definitions(
        &mut self,
        chapter: u64,
    ) -> Result<Option<GameDefinition>, StorageError> {
        read_value(&self.conn, &format!("definitions.{chapter}"))?
            .map(|hash| read_set(&self.conn, &hash))
            .transpose()
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite kept_ticks",
        skip_all,
        fields(db.system.name = "sqlite")
    )]
    fn kept_ticks(&mut self) -> Result<Vec<u64>, StorageError> {
        let mut query = self
            .conn
            .prepare("SELECT tick FROM kept ORDER BY tick")
            .map_err(err)?;
        let rows = query.query_map([], |r| r.get::<_, i64>(0)).map_err(err)?;
        rows.map(|r| r.map_err(err).and_then(unsigned)).collect()
    }

    #[tracing::instrument(
        level = "info",
        name = "sqlite kept_before",
        skip_all,
        fields(db.system.name = "sqlite")
    )]
    fn kept_before(&mut self, tick: u64) -> Result<Option<World>, StorageError> {
        let text: Option<String> = self
            .conn
            .query_row(
                "SELECT world FROM kept WHERE tick = ?1",
                [stored(tick)?],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let Some(text) = text else {
            return Ok(None);
        };
        let mut world: World = charming_rpg_dsl::from_json(&text).map_err(err)?;
        world.settle_locations(&read_definitions(&self.conn)?);
        Ok(Some(world))
    }
}

/// Keeps the world as it was before tick `tick`, for undo. Any kept for a
/// later tick is forgotten, as no undo goes back to it from here, e.g. one
/// left by a restart which a crash stopped in a version of Charming which
/// stored it apart, and then all but the last `UNDO_LIMIT`.
fn keep_before(tx: &Transaction<'_>, tick: u64, world: &World) -> Result<(), StorageError> {
    let text = serde_json::to_string(world).map_err(err)?;
    forget_from(tx, tick)?;
    tx.execute(
        "INSERT INTO kept (tick, world) VALUES (?1, ?2)",
        params![stored(tick)?, text],
    )
    .map_err(err)?;
    tx.execute(
        "DELETE FROM kept WHERE tick NOT IN (SELECT tick FROM kept ORDER BY tick DESC LIMIT ?1)",
        [stored(UNDO_LIMIT)?],
    )
    .map_err(err)?;
    Ok(())
}

/// Forgets what is kept for undo for `tick` and every tick after it.
fn forget_from(tx: &Transaction<'_>, tick: u64) -> Result<(), StorageError> {
    tx.execute("DELETE FROM kept WHERE tick >= ?1", [stored(tick)?])
        .map(|_| ())
        .map_err(err)
}

/// Keeps a set of definitions, once, by the SHA-256 of its JSON, and says
/// it is the one in use (see Old worlds in docs/engine/worlds.md). The JSON is
/// compressed with DEFLATE, which only shrinks what is stored: what is
/// read back is the same, byte for byte.
fn use_definitions(tx: &Transaction<'_>, game: &GameDefinition) -> Result<(), StorageError> {
    let hash = write_set(tx, game)?;
    set_value(tx, "definitions", &hash)
}

/// Keeps a set of definitions if it is not kept already, and returns its
/// hash: the lower case hex of the SHA-256 of its JSON.
fn write_set(tx: &Transaction<'_>, game: &GameDefinition) -> Result<String, StorageError> {
    let json = serde_json::to_string(game).map_err(err)?;
    let hash = files::FileHash::of(json.as_bytes()).hex();
    let data = compressed_set(&hash, &json)?;
    tx.execute(
        "INSERT OR IGNORE INTO definition_sets (hash, data) VALUES (?1, ?2)",
        params![hash, data.as_slice()],
    )
    .map_err(err)?;
    Ok(hash)
}

/// How many compressed sets are kept for the next world made of the same
/// game: a fifth edition game's is 1.9 MB.
const SETS_KEPT: usize = 4;

/// A set of definitions compressed, as its hash says it is `json`. Squeezing
/// A fifth edition game's takes 0.3 seconds at DEFLATE's best, nearly all the time a world
/// takes to make, and what is made is the same bytes for the same JSON, so
/// the last few are kept, the newest last, by hash (see What the performance
/// data of a session found in BACKLOG.md).
fn compressed_set(hash: &str, json: &str) -> Result<Arc<Vec<u8>>, StorageError> {
    static KEPT: Mutex<Vec<(String, Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
    let lock = || KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    {
        let mut kept = lock();
        if let Some(at) = kept.iter().position(|(h, _)| h == hash) {
            let found = kept.remove(at);
            let data = Arc::clone(&found.1);
            kept.push(found);
            return Ok(data);
        }
    }
    let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(json.as_bytes()).map_err(err)?;
    let data = Arc::new(encoder.finish().map_err(err)?);
    let mut kept = lock();
    if kept.len() >= SETS_KEPT {
        kept.remove(0);
    }
    kept.push((hash.to_string(), Arc::clone(&data)));
    Ok(data)
}

/// The set of definitions kept under `hash`.
fn read_set(conn: &Connection, hash: &str) -> Result<GameDefinition, StorageError> {
    let data: Vec<u8> = conn
        .query_row(
            "SELECT data FROM definition_sets WHERE hash = ?1",
            [hash],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| StorageError(format!("the world file has no definitions kept as {hash}")))?;
    let mut json = String::new();
    flate2::read::DeflateDecoder::new(data.as_slice())
        .read_to_string(&mut json)
        .map_err(|e| StorageError(format!("the definitions {hash} cannot be unpacked: {e}")))?;
    charming_rpg_dsl::from_json(&json)
        .map_err(|e| StorageError(format!("cannot read the stored definitions: {e}")))
}

/// The definitions the world uses now.
fn read_definitions(conn: &Connection) -> Result<GameDefinition, StorageError> {
    read_set(conn, &required(conn, "definitions")?)
}

/// A value in the `world` table, which holds whatever is not an entity or a
/// Timeline entry, so what it holds can grow with no change to the layout.
pub(crate) fn read_value(conn: &Connection, key: &str) -> Result<Option<String>, StorageError> {
    conn.query_row("SELECT value FROM world WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
    .map_err(err)
}

fn set_value(tx: &Transaction<'_>, key: &str, value: &str) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO world (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map(|_| ())
    .map_err(err)
}

/// Writes the world's entities and values, and returns what the file then
/// holds of them. With what it held before, only what differs is written;
/// with none known, the rows are all written again, so a world never keeps
/// what is not in it. The caller keeps what is returned once the transaction
/// commits, and not before.
fn write_world(
    tx: &Transaction<'_>,
    world: &World,
    before: Option<&Written>,
) -> Result<Written, StorageError> {
    let mut written = Written::default();
    for e in &world.entities {
        let mut text =
            serde_json::json!({ "name": e.name, "description": e.description, "number": e.number });
        // Kept only once counted, so a world which never starts a session
        // is stored as it was (see Sessions in docs/engine/seats.md)
        if e.sessions > 0 {
            text["sessions"] = e.sessions.into();
        }
        written.entities.insert(
            stored(e.id.0)?,
            EntityRow {
                key: e.key.clone(),
                entity_type: e.entity_type.clone(),
                definition: e.definition.clone(),
                location: e
                    .location
                    .as_ref()
                    .map(|l| stored(l.parent().0))
                    .transpose()?,
                holder: e
                    .location
                    .as_ref()
                    .and_then(|l| l.holder().map(String::from)),
                attributes: serde_json::to_string(&e.stored).map_err(err)?,
                text: text.to_string(),
            },
        );
    }
    // A position is kept beside the location columns.
    let placements: BTreeMap<u64, &world::Placement> = world
        .entities
        .iter()
        .filter_map(|e| Some((e.id.0, e.location.as_ref()?.placement()?)))
        .collect();
    written.values.insert(
        "placements".to_string(),
        serde_json::to_string(&placements).map_err(err)?,
    );
    // Every field of the world but its entities, under its own name, so a
    // field added to `World` is kept with no change here.
    // Read back as raw text, which is cheaper than building a value of the
    // whole world, entities and all.
    let text = serde_json::to_string(world).map_err(err)?;
    let fields: BTreeMap<String, Box<serde_json::value::RawValue>> =
        serde_json::from_str(&text).map_err(err)?;
    for (key, value) in fields {
        if key != "entities" {
            written.values.insert(key, value.get().to_string());
        }
    }
    let Some(before) = before else {
        tx.execute("DELETE FROM entities", []).map_err(err)?;
        tx.execute(
            "DELETE FROM world WHERE key NOT IN ('chapter_start', 'definitions')
             AND key NOT LIKE 'definitions.%'",
            [],
        )
        .map_err(err)?;
        let before = Written::default();
        return write_changes(tx, &before, written);
    };
    write_changes(tx, before, written)
}

/// Writes what `now` has which `before` does not, and removes what it has
/// no more, and returns `now`.
fn write_changes(
    tx: &Transaction<'_>,
    before: &Written,
    now: Written,
) -> Result<Written, StorageError> {
    let mut delete = tx
        .prepare_cached("DELETE FROM entities WHERE id = ?1")
        .map_err(err)?;
    for id in before.entities.keys() {
        if !now.entities.contains_key(id) {
            delete.execute([id]).map_err(err)?;
        }
    }
    let mut upsert = tx
        .prepare_cached(
            "INSERT INTO entities (id, key, type, definition, location_id, location_holder, owner, attributes, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET key = excluded.key, type = excluded.type,
                 definition = excluded.definition, location_id = excluded.location_id,
                 location_holder = excluded.location_holder, attributes = excluded.attributes,
                 text = excluded.text",
        )
        .map_err(err)?;
    for (id, row) in &now.entities {
        if before.entities.get(id) == Some(row) {
            continue;
        }
        upsert
            .execute(params![
                id,
                row.key,
                row.entity_type,
                row.definition,
                row.location,
                row.holder,
                row.attributes,
                row.text,
            ])
            .map_err(err)?;
    }
    for key in before.values.keys() {
        if !now.values.contains_key(key) {
            tx.execute("DELETE FROM world WHERE key = ?1", [key])
                .map_err(err)?;
        }
    }
    for (key, value) in &now.values {
        if before.values.get(key) != Some(value) {
            set_value(tx, key, value)?;
        }
    }
    Ok(now)
}

fn read_world(conn: &Connection) -> Result<World, StorageError> {
    let placements: BTreeMap<u64, world::Placement> = read_json(conn, "placements")?;
    let mut stmt = conn
        .prepare(
            "SELECT key, value FROM world
             WHERE key NOT IN ('placements', 'chapter_start', 'definitions')
             AND key NOT LIKE 'definitions.%'",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?;
    let mut fields = serde_json::Map::new();
    for row in rows {
        let (key, text) = row.map_err(err)?;
        let value = charming_rpg_dsl::from_json(&text)
            .map_err(|e| StorageError(format!("the world file's `{key}` cannot be read: {e}")))?;
        fields.insert(key, value);
    }
    fields.insert("entities".to_string(), Json::Array(Vec::new()));
    let mut world: World = serde_json::from_value(Json::Object(fields))
        .map_err(|e| StorageError(format!("the world file cannot be read: {e}")))?;
    world.entities = read_entities(conn, &placements)?.into();
    Ok(world)
}

fn required(conn: &Connection, key: &str) -> Result<String, StorageError> {
    read_value(conn, key)?.ok_or_else(|| StorageError(format!("the world file has no `{key}`")))
}

fn read_json<T: serde::de::DeserializeOwned>(
    conn: &Connection,
    key: &str,
) -> Result<T, StorageError> {
    charming_rpg_dsl::from_json(&required(conn, key)?).map_err(err)
}

fn read_entities(
    conn: &Connection,
    placements: &BTreeMap<u64, world::Placement>,
) -> Result<Vec<Entity>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT id, key, type, definition, location_id, location_holder, attributes, text FROM entities ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(err)?;
    let mut entities = Vec::new();
    for row in rows {
        let (id, key, entity_type, definition, location, holder, attributes, text) =
            row.map_err(err)?;
        let text: Json = charming_rpg_dsl::from_json(&text).map_err(err)?;
        entities.push(Entity {
            id: EntityId(unsigned(id)?),
            key,
            entity_type,
            definition,
            location: location
                .map(|parent| {
                    let parent = EntityId(unsigned(parent)?);
                    Ok::<_, StorageError>(match placements.get(&unsigned(id)?) {
                        Some(at) => Location::Map {
                            map: parent,
                            at: Some(at.clone()),
                        },
                        None => Location::Held { parent, holder },
                    })
                })
                .transpose()?,
            stored: charming_rpg_dsl::from_json(&attributes).map_err(err)?,
            name: serde_json::from_value(text.get("name").cloned().unwrap_or(Json::Null))
                .map_err(err)?,
            description: serde_json::from_value(
                text.get("description").cloned().unwrap_or(Json::Null),
            )
            .map_err(err)?,
            number: serde_json::from_value(text.get("number").cloned().unwrap_or(Json::Null))
                .map_err(err)?,
            sessions: match text.get("sessions") {
                None | Some(Json::Null) => 0,
                Some(n) => serde_json::from_value(n.clone()).map_err(err)?,
            },
        });
    }
    Ok(entities)
}

/// Entity ids as text, with commas.
fn ids_text(ids: &[EntityId]) -> String {
    ids.iter()
        .map(|id| id.0.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Entity ids from `ids_text`.
fn ids_from(text: &str) -> Result<Vec<EntityId>, StorageError> {
    text.split(',')
        .filter(|id| !id.is_empty())
        .map(|id| id.parse().map(EntityId).map_err(err))
        .collect()
}

fn write_entries(tx: &Transaction<'_>, entries: &[Entry]) -> Result<(), StorageError> {
    let mut insert = tx
        .prepare(
            "INSERT INTO timeline (id, tick, pass, sequence, time, kind, actor, cause, target, payload, apart, present)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )
        .map_err(err)?;
    for e in entries {
        insert
            .execute(params![
                stored(e.id)?,
                stored(e.tick)?,
                e.pass,
                e.sequence,
                stored(e.time)?,
                e.kind.name(),
                e.actor,
                e.cause.map(stored).transpose()?,
                e.target.map(|t| stored(t.0)).transpose()?,
                serde_json::to_string(&e.kind).map_err(err)?,
                // NULL for an entry recorded before it was kept, else the
                // ids with commas, empty for none
                e.apart.as_ref().map(|apart| ids_text(apart)),
                e.apart.as_ref().map(|_| ids_text(&e.present)),
            ])
            .map_err(err)?;
    }
    Ok(())
}

/// Reads the Timeline's entries which `tail` picks, the end of a `SELECT`
/// with its `WHERE` and `ORDER BY`, giving each to `each` as it is read.
fn read_entries(
    conn: &Connection,
    tail: &str,
    params: impl rusqlite::Params,
    each: &mut dyn FnMut(Entry),
) -> Result<(), StorageError> {
    let mut stmt = conn
        .prepare_cached(&format!(
            "SELECT id, tick, pass, sequence, time, actor, cause, target, payload, apart, present FROM timeline {tail}"
        ))
        .map_err(err)?;
    let mut rows = stmt.query(params).map_err(err)?;
    while let Some(r) = rows.next().map_err(err)? {
        let payload = r.get_ref(8).map_err(err)?.as_str().map_err(err)?;
        each(Entry {
            id: unsigned(r.get(0).map_err(err)?)?,
            tick: unsigned(r.get(1).map_err(err)?)?,
            pass: r.get(2).map_err(err)?,
            sequence: r.get(3).map_err(err)?,
            time: unsigned(r.get(4).map_err(err)?)?,
            actor: r.get(5).map_err(err)?,
            cause: r
                .get::<_, Option<i64>>(6)
                .map_err(err)?
                .map(unsigned)
                .transpose()?,
            target: r
                .get::<_, Option<i64>>(7)
                .map_err(err)?
                .map(unsigned)
                .transpose()?
                .map(EntityId),
            apart: r
                .get::<_, Option<String>>(9)
                .map_err(err)?
                .map(|ids| ids_from(&ids))
                .transpose()?,
            present: r
                .get::<_, Option<String>>(10)
                .map_err(err)?
                .map(|ids| ids_from(&ids))
                .transpose()?
                .unwrap_or_default(),
            kind: charming_rpg_dsl::from_json(payload).map_err(err)?,
        });
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)
mod tests {
    use super::*;

    /// A set of definitions made for a second world is the one kept, not
    /// squeezed again (a fifth edition game's takes 0.3 seconds), and the oldest of several
    /// is let go.
    #[test]
    fn a_set_of_definitions_is_compressed_once() {
        let first = compressed_set("test-set-0", "{\"a\":1}").unwrap();
        let again = compressed_set("test-set-0", "{\"a\":1}").unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        let mut inflated = String::new();
        flate2::read::DeflateDecoder::new(first.as_slice())
            .read_to_string(&mut inflated)
            .unwrap();
        assert_eq!(inflated, "{\"a\":1}");
        for n in 1..=SETS_KEPT {
            compressed_set(&format!("test-set-{n}"), "{}").unwrap();
        }
        let later = compressed_set("test-set-0", "{\"a\":1}").unwrap();
        assert!(!Arc::ptr_eq(&first, &later));
    }
}
