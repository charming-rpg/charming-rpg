//! The users' store in PostgreSQL: connecting, bringing the layout up to
//! date, and `UserStore` for it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

use charming_rpg_engine::draft::Draft;
use charming_rpg_engine::world::Value;
use postgres::Config;
use postgres::error::SqlState;
use postgres::types::Json;
use r2d2_postgres::PostgresConnectionManager;

use super::UserStore;
use super::conn::{Conn, Manager, Run};
use super::rows::*;
use super::schema::MIGRATIONS;
use super::types::*;
use crate::tls::Rustls;

/// Connections, enough for requests on several worlds at once. Session
/// requests read the database, so one slow query must not hold up the rest.
const POOL_SIZE: u32 = 8;
/// How long a request waits for a connection, also when none can be made.
const WAIT: Duration = Duration::from_secs(5);
/// How long PostgreSQL gives a statement, including waiting for locks.
const STATEMENT_MS: u32 = 5000;
/// How long bringing the layout up to date may take, waiting included.
const MIGRATION_MS: u32 = 120_000;
/// How long sent data may go unacknowledged, for a database which has gone
/// from the network, which PostgreSQL's own timeouts cannot notice.
const NETWORK_SILENCE: Duration = Duration::from_secs(10);

/// Any value, so two servers sharing a database migrate one at a time.
const MIGRATION_LOCK: i64 = 0x0063_6861_726d;

pub struct PostgresUsers {
    /// Each connection is tested as it is taken, so one which died, e.g. as
    /// the database restarted, is replaced and the request is not refused.
    /// `None` once closed (see `close`), when no call has one again.
    pool: RwLock<Option<r2d2::Pool<Manager>>>,
    /// Requests waiting for a connection now, and which gave up.
    waiting: AtomicU32,
    timeouts: AtomicU64,
}

impl PostgresUsers {
    /// Connects, and brings the database up to the current layout.
    pub fn open(url: &str) -> Result<Self, UsersError> {
        let cannot = |e: &dyn std::fmt::Display| {
            UsersError(format!("cannot connect to the users' database: {e}"))
        };
        let mut config: Config = url.parse().map_err(|e| cannot(&e))?;
        // `sslmode` in the address says whether TLS is asked for: the postgres
        // crate decides that, and this is what it does it with.
        let tls = Rustls::new().map_err(|e| cannot(&e))?;
        let options = format!(
            "{} -c statement_timeout={STATEMENT_MS}",
            config.get_options().unwrap_or_default()
        );
        config
            .options(options.trim())
            .connect_timeout(WAIT)
            .tcp_user_timeout(NETWORK_SILENCE);
        let pool = r2d2::Pool::builder()
            .max_size(POOL_SIZE)
            .min_idle(Some(1))
            .connection_timeout(WAIT)
            .build(Manager(PostgresConnectionManager::new(config, tls)))
            .map_err(|e| cannot(&e))?;
        let mut client = pool.get().map_err(|e| cannot(&e))?;
        Self::migrate(client.client())
            .map_err(|e| UsersError(format!("cannot prepare the users' database: {}", e.0)))?;
        drop(client);
        Ok(PostgresUsers {
            pool: RwLock::new(Some(pool)),
            waiting: AtomicU32::new(0),
            timeouts: AtomicU64::new(0),
        })
    }

    fn migrate(client: &mut postgres::Client) -> Result<(), UsersError> {
        let mut tx = client.transaction().map_err(err)?;
        // Changing the layout, or waiting for another server which is, may
        // take longer than a request is given.
        tx.batch_execute(&format!("SET LOCAL statement_timeout = {MIGRATION_MS}"))
            .map_err(err)?;
        tx.execute("SELECT pg_advisory_xact_lock($1)", &[&MIGRATION_LOCK])
            .map_err(err)?;
        tx.batch_execute("CREATE TABLE IF NOT EXISTS schema_version (version BIGINT NOT NULL)")
            .map_err(err)?;
        let found: Option<i64> = tx
            .query_one("SELECT max(version) FROM schema_version", &[])
            .and_then(|row| row.try_get(0))
            .map_err(err)?;
        let done = usize::try_from(found.unwrap_or(0)).map_err(err)?;
        if done > MIGRATIONS.len() {
            return Err(UsersError(format!(
                "it has layout {done}, and this charming knows only up to {}; use a newer charming",
                MIGRATIONS.len()
            )));
        }
        for step in &MIGRATIONS[done..] {
            tx.batch_execute(step).map_err(err)?;
        }
        let version = i64::try_from(MIGRATIONS.len()).map_err(err)?;
        tx.execute("DELETE FROM schema_version", &[]).map_err(err)?;
        tx.execute("INSERT INTO schema_version VALUES ($1)", &[&version])
            .map_err(err)?;
        tx.commit().map_err(err)
    }

    fn with<R>(&self, f: impl FnOnce(&mut Conn) -> Result<R, UsersError>) -> Result<R, UsersError> {
        // Waiting for a connection is its own span, as a pool used up is
        // time no statement accounts for
        // Counted before the pool is looked at, so `close` waits for it
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let Some(pool) = self.pool() else {
            self.waiting.fetch_sub(1, Ordering::SeqCst);
            return Err(UsersError(
                "the users' database is closed, as the server is stopping".into(),
            ));
        };
        let got = tracing::info_span!("postgres connection").in_scope(|| pool.get());
        self.waiting.fetch_sub(1, Ordering::SeqCst);
        let mut client = got.map_err(|e| {
            self.timeouts.fetch_add(1, Ordering::Relaxed);
            err(e)
        })?;
        f(&mut client)
    }

    fn pool(&self) -> Option<r2d2::Pool<Manager>> {
        self.pool
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// How often a store being closed looks whether its connections are free.
const CLOSING_LOOK: Duration = Duration::from_millis(10);

impl UserStore for PostgresUsers {
    fn close(&self, within: Duration) -> bool {
        let taken = self
            .pool
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(pool) = taken else {
            return true;
        };
        let start = Instant::now();
        // The pool is let go of as this returns, which closes each connection
        // in it, telling PostgreSQL so, and each in use as it is given back
        loop {
            let state = pool.state();
            if self.waiting.load(Ordering::SeqCst) == 0
                && state.connections == state.idle_connections
            {
                return true;
            }
            if start.elapsed() >= within {
                return false;
            }
            std::thread::sleep(CLOSING_LOOK);
        }
    }

    fn pool_state(&self) -> Option<PoolState> {
        let state = self.pool()?.state();
        Some(PoolState {
            most: POOL_SIZE,
            open: state.connections,
            idle: state.idle_connections,
            waiting: self.waiting.load(Ordering::Relaxed),
            timeouts: self.timeouts.load(Ordering::Relaxed),
        })
    }

    fn save_user(&self, user: &UserRecord, now: u64) -> Result<(), UsersError> {
        let now = stored_time(now)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO users (id, email, name, first_seen, last_seen)
                 VALUES ($1, $2, $3, $4, $4)
                 ON CONFLICT (id) DO UPDATE
                 SET email = $2, name = $3, last_seen = $4",
                &[&user.id, &user.email, &user.name, &now],
            )
            .map_err(err)?;
            Ok(())
        })
    }

    fn add_character(&self, owner: &str, character: &Character) -> Result<(), UsersError> {
        self.with(|c| insert_character(c, owner, character))
    }

    fn characters(&self, owner: &str) -> Result<Vec<Character>, UsersError> {
        // `C` compares bytes, as Rust does, whatever the database's locale.
        let query = format!(
            "SELECT {COLUMNS} FROM characters WHERE owner = $1
             ORDER BY system COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\""
        );
        self.with(|c| {
            c.query(&query, &[&owner])
                .map_err(err)?
                .iter()
                .map(to_character)
                .collect()
        })
    }

    fn count_characters(&self, owner: &str) -> Result<usize, UsersError> {
        self.with(|c| {
            let held: i64 = c
                .query_one(
                    "SELECT count(*) FROM characters WHERE owner = $1",
                    &[&owner],
                )
                .and_then(|row| row.try_get(0))
                .map_err(err)?;
            Ok(usize::try_from(held).unwrap_or(usize::MAX))
        })
    }

    fn worlds_made(&self, user: &str) -> Result<usize, UsersError> {
        self.with(|c| {
            let made: i64 = c
                .query_one(
                    "SELECT count(*) FROM members WHERE member = $1 AND creator",
                    &[&user],
                )
                .and_then(|row| row.try_get(0))
                .map_err(err)?;
            Ok(usize::try_from(made).unwrap_or(usize::MAX))
        })
    }

    fn character(&self, owner: &str, id: &str) -> Result<Option<Character>, UsersError> {
        let query = format!("SELECT {COLUMNS} FROM characters WHERE owner = $1 AND id = $2");
        self.with(|c| {
            c.query_opt(&query, &[&owner, &id])
                .map_err(err)?
                .as_ref()
                .map(to_character)
                .transpose()
        })
    }

    fn update_character(
        &self,
        owner: &str,
        id: &str,
        name: &str,
        attributes: &BTreeMap<String, Value>,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let now = stored_time(now)?;
        let query = format!(
            "UPDATE characters SET name = $3, attributes = $4, updated = $5, checked = NULL
             WHERE owner = $1 AND id = $2 AND {UNPLACED} RETURNING {COLUMNS}"
        );
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            lock_character(&mut tx, owner, id)?;
            let changed = tx
                .query_opt(&query, &[&owner, &id, &name, &Json(attributes), &now])
                .map_err(err)?
                .as_ref()
                .map(to_character)
                .transpose()?;
            tx.commit().map_err(err)?;
            Ok(changed)
        })
    }

    fn write_character_attribute(
        &self,
        owner: &str,
        id: &str,
        attribute: &str,
        value: &Value,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let now = stored_time(now)?;
        let query = format!(
            "UPDATE characters SET attributes = attributes || jsonb_build_object($3::text, $4::jsonb),
             updated = $5
             WHERE owner = $1 AND id = $2 AND {UNPLACED} RETURNING {COLUMNS}"
        );
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            lock_character(&mut tx, owner, id)?;
            let changed = tx
                .query_opt(&query, &[&owner, &id, &attribute, &Json(value), &now])
                .map_err(err)?
                .as_ref()
                .map(to_character)
                .transpose()?;
            tx.commit().map_err(err)?;
            Ok(changed)
        })
    }

    fn set_character_portrait(
        &self,
        owner: &str,
        id: &str,
        portrait: Option<&str>,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let now = stored_time(now)?;
        let query = format!(
            "UPDATE characters SET portrait = $3, updated = $4
             WHERE owner = $1 AND id = $2 AND {UNPLACED}
             AND ($3::text IS NULL OR $3 LIKE 'art:%' OR EXISTS
                 (SELECT 1 FROM assets WHERE owner = $1 AND id = $3 AND kind = 'picture'))
             RETURNING {COLUMNS}"
        );
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            lock_character(&mut tx, owner, id)?;
            let changed = tx
                .query_opt(&query, &[&owner, &id, &portrait, &now])
                .map_err(err)?
                .as_ref()
                .map(to_character)
                .transpose()?;
            tx.commit().map_err(err)?;
            Ok(changed)
        })
    }

    fn remove_character(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        let query = format!("DELETE FROM characters WHERE owner = $1 AND id = $2 AND {UNPLACED}");
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            lock_character(&mut tx, owner, id)?;
            let removed = tx.execute(&query, &[&owner, &id]).map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(removed > 0)
        })
    }

    fn show_character(
        &self,
        owner: &str,
        id: &str,
        shown: bool,
    ) -> Result<Option<Character>, UsersError> {
        let query = format!(
            "UPDATE characters SET shown_to_gms = $3 WHERE owner = $1 AND id = $2 RETURNING {COLUMNS}"
        );
        self.with(|c| {
            c.query_opt(&query, &[&owner, &id, &shown])
                .map_err(err)?
                .as_ref()
                .map(to_character)
                .transpose()
        })
    }

    fn add_draft(&self, owner: &str, id: &str, draft: &Draft, now: u64) -> Result<(), UsersError> {
        let now = stored_time(now)?;
        let revision = stored_revision(draft.revision)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO drafts (id, owner, system, revision, body, created, updated)
                 VALUES ($1, $2, $3, $4, $5, $6, $6)",
                &[&id, &owner, &draft.system, &revision, &Json(draft), &now],
            )
            .map_err(err)?;
            Ok(())
        })
    }

    fn add_draft_within(
        &self,
        owner: &str,
        id: &str,
        draft: &Draft,
        now: u64,
        limit: usize,
    ) -> Result<bool, UsersError> {
        let now = stored_time(now)?;
        let revision = stored_revision(draft.revision)?;
        let design = draft.design.as_ref().map(|d| d.design.as_str());
        let limit = i64::try_from(limit).map_err(err)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            // One owner's drafts are counted and written by one at a time.
            tx.execute(
                "SELECT pg_advisory_xact_lock(hashtextextended('drafts:' || $1, 0))",
                &[&owner],
            )
            .map_err(err)?;
            let held: i64 = tx
                .query_one(
                    "SELECT count(*) FROM drafts
                     WHERE owner = $1 AND (body #>> '{design,design}') IS NOT DISTINCT FROM $2",
                    &[&owner, &design],
                )
                .and_then(|row| row.try_get(0))
                .map_err(err)?;
            if held >= limit {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO drafts (id, owner, system, revision, body, created, updated)
                 VALUES ($1, $2, $3, $4, $5, $6, $6)",
                &[&id, &owner, &draft.system, &revision, &Json(draft), &now],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(true)
        })
    }

    fn requested_edits(&self, world: &str) -> Result<Vec<(Member, StoredDraft)>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT users.id, email, name, role, creator, character,
                        drafts.id AS draft, body, updated
                 FROM members
                 JOIN users ON users.id = members.member
                 JOIN drafts ON drafts.owner = members.member
                 WHERE members.world = $1
                   AND (body #>> '{editing,requested}') = 'true'
                   AND (body #>> '{editing,world}') = $1
                 ORDER BY users.id COLLATE \"C\", drafts.system COLLATE \"C\",
                          drafts.id COLLATE \"C\"",
                &[&world],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                let member = member_in(row)?;
                let body: Json<Draft> = row.try_get("body").map_err(err)?;
                let stored = StoredDraft {
                    id: row.try_get("draft").map_err(err)?,
                    draft: body.0,
                    updated: read_time(row.try_get("updated").map_err(err)?)?,
                };
                Ok((member, stored))
            })
            .collect()
        })
    }

    fn clear_old(&self, now: u64) -> Result<Cleared, UsersError> {
        let invites_before = stored_time(now.saturating_sub(INVITE_KEPT_AFTER_EXPIRY))?;
        let drafts_before = stored_time(now.saturating_sub(DRAFT_KEPT_IDLE))?;
        self.with(|c| {
            let invites = c
                .execute("DELETE FROM invites WHERE expires < $1", &[&invites_before])
                .map_err(err)?;
            let drafts = c
                .execute(
                    "DELETE FROM drafts WHERE updated < $1
                     AND COALESCE(body #>> '{editing,requested}', 'false') <> 'true'",
                    &[&drafts_before],
                )
                .map_err(err)?;
            Ok(Cleared { invites, drafts })
        })
    }

    fn drafts(&self, owner: &str) -> Result<Vec<StoredDraft>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT id, body, updated FROM drafts WHERE owner = $1
                 ORDER BY system COLLATE \"C\", id COLLATE \"C\"",
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(to_draft)
            .collect()
        })
    }

    fn draft_count(&self, owner: &str) -> Result<usize, UsersError> {
        let held: i64 = self.with(|c| {
            c.query_one("SELECT count(*) FROM drafts WHERE owner = $1", &[&owner])
                .map_err(err)
                .map(|row| row.get(0))
        })?;
        usize::try_from(held).map_err(err)
    }

    fn draft(&self, owner: &str, id: &str) -> Result<Option<StoredDraft>, UsersError> {
        self.with(|c| {
            c.query_opt(
                "SELECT id, body, updated FROM drafts WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map_err(err)?
            .as_ref()
            .map(to_draft)
            .transpose()
        })
    }

    fn save_draft(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        draft: &Draft,
        now: u64,
    ) -> Result<bool, UsersError> {
        let now = stored_time(now)?;
        let from = stored_revision(from_revision)?;
        let revision = stored_revision(draft.revision)?;
        self.with(|c| {
            c.execute(
                "UPDATE drafts SET revision = $4, body = $5, updated = $6
                 WHERE owner = $1 AND id = $2 AND revision = $3",
                &[&owner, &id, &from, &revision, &Json(draft), &now],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn take_draft(&self, owner: &str, id: &str, from_revision: u64) -> Result<bool, UsersError> {
        let from = stored_revision(from_revision)?;
        self.with(|c| {
            c.execute(
                "DELETE FROM drafts WHERE owner = $1 AND id = $2 AND revision = $3",
                &[&owner, &id, &from],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn remove_draft(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM drafts WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn clear_unheld_edits(&self, world: &str, owner: Option<&str>) -> Result<u64, UsersError> {
        // Not one waiting for the GM, which the GM sends back or applies, as
        // `clear_old` does not clear it either. Held, as the server's
        // `holds_seat` says: seated in that seat, and, if the edit names its
        // library character, that one.
        self.with(|c| {
            c.execute(
                "DELETE FROM drafts d
                 WHERE (d.body #>> '{editing,world}') = $1
                   AND (d.body #>> '{editing,requested}') IS DISTINCT FROM 'true'
                   AND ($2::text IS NULL OR d.owner = $2)
                   AND NOT EXISTS (
                       SELECT 1 FROM placements p
                       WHERE p.world = $1 AND p.owner = d.owner AND p.seated
                         AND p.seat = (d.body #>> '{editing,character}')
                         AND ((d.body #>> '{editing,library}') IS NULL
                              OR p.character = (d.body #>> '{editing,library}')))",
                &[&world, &owner],
            )
            .map_err(err)
        })
    }

    fn finish_draft(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        character: &Character,
    ) -> Result<bool, UsersError> {
        let from = stored_revision(from_revision)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            let removed = tx
                .execute(
                    "DELETE FROM drafts WHERE owner = $1 AND id = $2 AND revision = $3",
                    &[&owner, &id, &from],
                )
                .map_err(err)?;
            if removed == 0 {
                return Ok(false);
            }
            insert_character(&mut tx, owner, character)?;
            tx.commit().map_err(err)?;
            Ok(true)
        })
    }

    fn finish_edit(
        &self,
        owner: &str,
        draft: &str,
        from_revision: u64,
        character: &Character,
    ) -> Result<bool, UsersError> {
        let from = stored_revision(from_revision)?;
        let updated = stored_time(character.updated)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            let removed = tx
                .execute(
                    "DELETE FROM drafts WHERE owner = $1 AND id = $2 AND revision = $3",
                    &[&owner, &draft, &from],
                )
                .map_err(err)?;
            if removed == 0 {
                return Ok(false);
            }
            lock_character(&mut tx, owner, &character.id)?;
            let changed = tx
                .execute(
                    "UPDATE characters SET name = $3, attributes = $4, system_version = $5,
                         updated = $6, checked = $7, items = $8, made_from = $9, edits = $10
                     WHERE id = $1 AND owner = $2
                         AND NOT EXISTS (SELECT 1 FROM placements WHERE character = $1)",
                    &[
                        &character.id,
                        &owner,
                        &character.name,
                        &Json(&character.attributes),
                        &character.system_version,
                        &updated,
                        &character.checked,
                        &Json(&character.items),
                        &character.made_from.as_ref().map(Json),
                        &Json(&character.edits),
                    ],
                )
                .map_err(err)?;
            if changed == 0 {
                return Ok(false);
            }
            tx.commit().map_err(err)?;
            Ok(true)
        })
    }

    fn add_member(
        &self,
        world: &str,
        user: &str,
        role: Role,
        creator: bool,
    ) -> Result<Role, UsersError> {
        self.with(|c| insert_member(c, world, user, role, creator))
    }

    fn joined_world(&self, user: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            Ok(
                c.query_opt("SELECT joined_world FROM users WHERE id = $1", &[&user])
                    .map_err(err)?
                    .map(|row| row.try_get("joined_world").map_err(err))
                    .transpose()?
                    .unwrap_or(false),
            )
        })
    }

    fn member_role(&self, world: &str, user: &str) -> Result<Option<Role>, UsersError> {
        self.with(|c| {
            c.query_opt(
                "SELECT role FROM members WHERE world = $1 AND member = $2",
                &[&world, &user],
            )
            .map_err(err)?
            .map(|row| Role::from_text(row.try_get("role").map_err(err)?))
            .transpose()
        })
    }

    fn worlds_of(&self, user: &str) -> Result<Vec<WorldRole>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT world, role, character, creator FROM members WHERE member = $1 ORDER BY world COLLATE \"C\"",
                &[&user],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(WorldRole {
                    id: row.try_get("world").map_err(err)?,
                    role: Role::from_text(row.try_get("role").map_err(err)?)?,
                    seat: row.try_get("character").map_err(err)?,
                    creator: row.try_get("creator").map_err(err)?,
                })
            })
            .collect()
        })
    }

    fn members(&self, world: &str) -> Result<Vec<Member>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT users.id, email, name, role, creator, character
                 FROM members JOIN users ON users.id = member
                 WHERE world = $1 ORDER BY users.id COLLATE \"C\"",
                &[&world],
            )
            .map_err(err)?
            .iter()
            .map(member_in)
            .collect()
        })
    }

    fn remove_member(&self, world: &str, user: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            let gone = tx
                .execute(
                    "SELECT 1 FROM members WHERE world = $1 AND member = $2 FOR UPDATE",
                    &[&world, &user],
                )
                .map_err(err)?;
            release_placements(&mut tx, "owner = $2", &[&world, &user])?;
            tx.execute(
                "DELETE FROM members WHERE world = $1 AND member = $2",
                &[&world, &user],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(gone > 0)
        })
    }

    fn keep_creator(&self, world: &str) -> Result<(), UsersError> {
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            tx.execute(
                "SELECT 1 FROM members WHERE world = $1 AND NOT creator FOR UPDATE",
                &[&world],
            )
            .map_err(err)?;
            let others = "owner NOT IN (SELECT member FROM members WHERE world = $1 AND creator)";
            release_placements(&mut tx, others, &[&world])?;
            tx.execute(
                "DELETE FROM members WHERE world = $1 AND NOT creator",
                &[&world],
            )
            .map_err(err)?;
            tx.execute("DELETE FROM invites WHERE world = $1", &[&world])
                .map_err(err)?;
            tx.commit().map_err(err)
        })
    }

    fn forget_world(&self, world: &str) -> Result<(), UsersError> {
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            tx.execute(
                "SELECT 1 FROM members WHERE world = $1 FOR UPDATE",
                &[&world],
            )
            .map_err(err)?;
            release_placements(&mut tx, "true", &[&world])?;
            for table in ["members", "invites", "design_worlds", "agreements"] {
                tx.execute(&format!("DELETE FROM {table} WHERE world = $1"), &[&world])
                    .map_err(err)?;
            }
            tx.commit().map_err(err)
        })
    }

    fn add_invite(&self, world: &str, invite: &Invite, code_hash: &str) -> Result<(), UsersError> {
        let expires = stored_time(invite.expires)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO invites (id, world, code_hash, role, expires, seat)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &invite.id,
                    &world,
                    &code_hash,
                    &invite.role.text(),
                    &expires,
                    &invite.seat,
                ],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn join_by_invite(
        &self,
        world: &str,
        user: &str,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<Role>, UsersError> {
        let now = stored_time(now)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            let Some(row) = tx
                .query_opt(
                    "DELETE FROM invites WHERE world = $1 AND code_hash = $2 AND expires > $3
                     RETURNING role",
                    &[&world, &code_hash, &now],
                )
                .map_err(err)?
            else {
                return Ok(None);
            };
            let given = Role::from_text(row.try_get("role").map_err(err)?)?;
            let role = insert_member(&mut tx, world, user, given, false)?;
            if role == Role::Gm {
                // A GM has no seat. The member's row is locked by the
                // insert, so nothing claims one meanwhile.
                tx.execute(
                    "DELETE FROM placements p USING members m
                     WHERE m.world = $1 AND m.member = $2
                     AND p.world = m.world AND p.seat = m.character AND p.seated",
                    &[&world, &user],
                )
                .map_err(err)?;
                tx.execute(
                    "UPDATE members SET character = NULL WHERE world = $1 AND member = $2",
                    &[&world, &user],
                )
                .map_err(err)?;
            }
            tx.commit().map_err(err)?;
            Ok(Some(role))
        })
    }

    fn invitation(
        &self,
        code_hash: &str,
        now: u64,
    ) -> Result<Option<(String, Role, Option<String>)>, UsersError> {
        let now = stored_time(now)?;
        self.with(|c| {
            c.query_opt(
                "SELECT world, role, seat FROM invites WHERE code_hash = $1 AND expires > $2",
                &[&code_hash, &now],
            )
            .map_err(err)?
            .map(|row| {
                let world = row.try_get("world").map_err(err)?;
                let seat = row.try_get("seat").map_err(err)?;
                Ok((
                    world,
                    Role::from_text(row.try_get("role").map_err(err)?)?,
                    seat,
                ))
            })
            .transpose()
        })
    }

    fn invites(&self, world: &str, now: u64) -> Result<Vec<Invite>, UsersError> {
        let now = stored_time(now)?;
        self.with(|c| {
            c.query(
                "SELECT id, role, expires, seat FROM invites WHERE world = $1 AND expires > $2
                 ORDER BY id COLLATE \"C\"",
                &[&world, &now],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(Invite {
                    id: row.try_get("id").map_err(err)?,
                    role: Role::from_text(row.try_get("role").map_err(err)?)?,
                    expires: read_time(row.try_get("expires").map_err(err)?)?,
                    seat: row.try_get("seat").map_err(err)?,
                })
            })
            .collect()
        })
    }

    fn remove_invite(&self, world: &str, id: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM invites WHERE world = $1 AND id = $2",
                &[&world, &id],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn claim_seat(&self, world: &str, user: &str, character: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            let claimed = c.execute(
                "UPDATE members SET character = $3 WHERE world = $1 AND member = $2",
                &[&world, &user, &character],
            );
            match claimed {
                Ok(n) => Ok(n > 0),
                // Someone else holds it, however closely they got there.
                Err(e) if e.code() == Some(&SqlState::UNIQUE_VIOLATION) => Ok(false),
                Err(e) => Err(err(e)),
            }
        })
    }

    fn free_seat(&self, world: &str, character: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "WITH released AS (
                     DELETE FROM placements WHERE world = $1 AND seat = $2 AND seated
                 )
                 UPDATE members SET character = NULL WHERE world = $1 AND character = $2",
                &[&world, &character],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn place_character(&self, placement: &Placement) -> Result<bool, UsersError> {
        let chapter = stored_time(placement.chapter)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            // Held until the offer is written, so removing the member waits
            // for it, and then releases it too.
            let member = tx
                .query_opt(
                    "SELECT 1 FROM members WHERE world = $1 AND member = $2 FOR SHARE",
                    &[&placement.world, &placement.owner],
                )
                .map_err(err)?;
            if member.is_none() {
                return Ok(false);
            }
            let placed = tx
                .execute(
                    "INSERT INTO placements (character, owner, world, seat, seated, chapter)
                     SELECT $1, $2, $3, $4, $5, $6
                     WHERE EXISTS (SELECT 1 FROM characters WHERE id = $1 AND owner = $2)
                     ON CONFLICT (character) DO NOTHING",
                    &[
                        &placement.character,
                        &placement.owner,
                        &placement.world,
                        &placement.seat,
                        &placement.seated,
                        &chapter,
                    ],
                )
                .map_err(err)?;
            if placed > 0 {
                // Offered again, so what was said of the last offer is old.
                tx.execute(
                    "UPDATE characters SET sent_back = NULL WHERE id = $1",
                    &[&placement.character],
                )
                .map_err(err)?;
            }
            tx.commit().map_err(err)?;
            Ok(placed > 0)
        })
    }

    fn send_back(&self, character: &str, reason: &SentBack) -> Result<bool, UsersError> {
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            let released = tx
                .execute(
                    "DELETE FROM placements WHERE character = $1 AND NOT seated",
                    &[&character],
                )
                .map_err(err)?;
            if released == 0 {
                return Ok(false);
            }
            tx.execute(
                "UPDATE characters SET sent_back = $2 WHERE id = $1",
                &[&character, &Json(reason)],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(true)
        })
    }

    fn placement(&self, character: &str) -> Result<Option<Placement>, UsersError> {
        let query = format!("SELECT {PLACEMENT} FROM placements WHERE character = $1");
        self.with(|c| {
            c.query_opt(&query, &[&character])
                .map_err(err)?
                .as_ref()
                .map(to_placement)
                .transpose()
        })
    }

    fn placements(&self, world: &str) -> Result<Vec<Placement>, UsersError> {
        let query = format!(
            "SELECT {PLACEMENT} FROM placements WHERE world = $1
             ORDER BY seat COLLATE \"C\", character COLLATE \"C\""
        );
        self.with(|c| {
            c.query(&query, &[&world])
                .map_err(err)?
                .iter()
                .map(to_placement)
                .collect()
        })
    }

    fn placed_characters(&self, world: &str) -> Result<Vec<(Placement, Character)>, UsersError> {
        let prefixed = |table: &str, columns: &str| {
            columns
                .split(", ")
                .map(|c| format!("{table}.{c}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let query = format!(
            "SELECT {}, {} FROM placements p
             JOIN characters c ON c.id = p.character AND c.owner = p.owner
             WHERE p.world = $1
             ORDER BY p.seat COLLATE \"C\", p.character COLLATE \"C\"",
            prefixed("p", PLACEMENT),
            prefixed("c", COLUMNS)
        );
        self.with(|c| {
            c.query(&query, &[&world])
                .map_err(err)?
                .iter()
                .map(|row| Ok((to_placement(row)?, to_character(row)?)))
                .collect()
        })
    }

    fn placements_of(&self, owner: &str) -> Result<Vec<Placement>, UsersError> {
        let query = format!(
            "SELECT {PLACEMENT} FROM placements WHERE owner = $1
             ORDER BY world COLLATE \"C\", seat COLLATE \"C\", character COLLATE \"C\""
        );
        self.with(|c| {
            c.query(&query, &[&owner])
                .map_err(err)?
                .iter()
                .map(to_placement)
                .collect()
        })
    }

    fn seat_placement(&self, character: &str, chapter: u64) -> Result<bool, UsersError> {
        let chapter = stored_time(chapter)?;
        self.with(|c| {
            let seated = c.execute(
                "UPDATE placements SET seated = true, chapter = $2 WHERE character = $1",
                &[&character, &chapter],
            );
            match seated {
                Ok(n) => Ok(n > 0),
                Err(e) if e.code() == Some(&SqlState::UNIQUE_VIOLATION) => Ok(false),
                Err(e) => Err(err(e)),
            }
        })
    }

    fn take_back(
        &self,
        place: &Placement,
        changed: &TakenBack,
        now: u64,
    ) -> Result<Option<Character>, UsersError> {
        let now = stored_time(now)?;
        let query = format!(
            "WITH released AS (
                 DELETE FROM placements WHERE character = $1 AND owner = $2 AND seated
                 RETURNING world, seat
             ), freed AS (
                 UPDATE members SET character = NULL FROM released
                 WHERE members.world = released.world AND members.member = $2
                 AND members.character = released.seat
             )
             UPDATE characters SET name = $3, attributes = $4, system_version = $5, updated = $6,
                 items = $7, made_from = COALESCE($8, made_from), edits = edits || $9,
                 edits_played = jsonb_array_length(edits || $9),
                 portrait = CASE WHEN $10 THEN $11 ELSE portrait END
             FROM released WHERE id = $1 AND owner = $2 RETURNING {COLUMNS}"
        );
        let attributes = Json(&changed.attributes);
        self.with(|c| {
            c.query_opt(
                &query,
                &[
                    &place.character,
                    &place.owner,
                    &changed.name,
                    &attributes,
                    &changed.system_version,
                    &now,
                    &Json(&changed.items),
                    &changed.made_from.as_ref().map(Json),
                    &Json(&changed.edits),
                    &matches!(changed.portrait, PortraitBack::Is(_)),
                    &match &changed.portrait {
                        PortraitBack::Is(portrait) => portrait.clone(),
                        PortraitBack::Unchanged => None,
                    },
                ],
            )
            .map_err(err)?
            .as_ref()
            .map(to_character)
            .transpose()
        })
    }

    fn withdraw_offer(&self, world: &str, character: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM placements WHERE character = $1 AND world = $2 AND NOT seated",
                &[&character, &world],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }
    fn add_design(&self, owner: &str, design: &Design) -> Result<(), UsersError> {
        let revision = stored_revision(design.revision)?;
        let created = stored_time(design.created)?;
        let updated = stored_time(design.updated)?;
        let changed: Vec<String> = design.files.keys().cloned().collect();
        let lines = lines_changed(&BTreeMap::new(), &design.files, &changed);
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            tx.execute(
                "INSERT INTO designs (id, owner, name, system, revision, files, created, updated)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                &[
                    &design.id,
                    &owner,
                    &design.name,
                    &design.system,
                    &revision,
                    &Json(&design.files),
                    &created,
                    &updated,
                ],
            )
            .map_err(err)?;
            tx.execute(
                "INSERT INTO design_versions (design, revision, saved, changed, files, lines)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &design.id,
                    &revision,
                    &updated,
                    &Json(&changed),
                    &Json(&design.files),
                    &Json(&lines),
                ],
            )
            .map_err(err)?;
            tx.commit().map_err(err)
        })
    }

    fn designs(&self, owner: &str) -> Result<Vec<DesignSummary>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT id, name, system, revision, updated,
                        (SELECT count(*) FROM jsonb_object_keys(files)) AS file_count
                 FROM designs WHERE owner = $1
                 ORDER BY name COLLATE \"C\", id COLLATE \"C\"",
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                let count: i64 = row.try_get("file_count").map_err(err)?;
                Ok(DesignSummary {
                    id: row.try_get("id").map_err(err)?,
                    name: row.try_get("name").map_err(err)?,
                    system: row.try_get("system").map_err(err)?,
                    revision: read_revision(row.try_get("revision").map_err(err)?)?,
                    updated: read_time(row.try_get("updated").map_err(err)?)?,
                    files: usize::try_from(count).map_err(err)?,
                })
            })
            .collect()
        })
    }

    fn design(&self, owner: &str, id: &str) -> Result<Option<Design>, UsersError> {
        self.with(|c| {
            c.query_opt(
                "SELECT id, name, system, revision, files, created, updated
                 FROM designs WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map_err(err)?
            .map(|row| {
                let Json(files) = row.try_get("files").map_err(err)?;
                Ok(Design {
                    id: row.try_get("id").map_err(err)?,
                    name: row.try_get("name").map_err(err)?,
                    system: row.try_get("system").map_err(err)?,
                    revision: read_revision(row.try_get("revision").map_err(err)?)?,
                    files,
                    created: read_time(row.try_get("created").map_err(err)?)?,
                    updated: read_time(row.try_get("updated").map_err(err)?)?,
                })
            })
            .transpose()
        })
    }

    fn save_design(
        &self,
        owner: &str,
        id: &str,
        from_revision: u64,
        files: &BTreeMap<String, String>,
        changed: &BTreeMap<String, Lines>,
        now: u64,
    ) -> Result<Option<u64>, UsersError> {
        let lines = changed;
        let changed: Vec<&String> = changed.keys().collect();
        let from = stored_revision(from_revision)?;
        let now = stored_time(now)?;
        let kept = stored_revision(DESIGN_VERSIONS_KEPT)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            let Some(row) = tx
                .query_opt(
                    "UPDATE designs SET files = $4, revision = revision + 1, updated = $5
                     WHERE owner = $1 AND id = $2 AND revision = $3
                     RETURNING revision",
                    &[&owner, &id, &from, &Json(files), &now],
                )
                .map_err(err)?
            else {
                return Ok(None);
            };
            let revision: i64 = row.try_get("revision").map_err(err)?;
            tx.execute(
                "INSERT INTO design_versions (design, revision, saved, changed, files, lines)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[&id, &revision, &now, &Json(&changed), &Json(files), &Json(lines)],
            )
            .map_err(err)?;
            // Those with a name are kept
            tx.execute(
                "DELETE FROM design_versions WHERE design = $1 AND revision <= $2::BIGINT - $3::BIGINT
                 AND name IS NULL",
                &[&id, &revision, &kept],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            read_revision(revision).map(Some)
        })
    }

    fn design_versions(&self, owner: &str, id: &str) -> Result<Vec<DesignVersion>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT v.revision, v.saved, v.changed, v.lines, v.name FROM design_versions v
                 JOIN designs d ON d.id = v.design
                 WHERE d.owner = $1 AND d.id = $2
                 ORDER BY v.revision DESC",
                &[&owner, &id],
            )
            .map_err(err)?
            .iter()
            .map(|row| to_design_version(row, false))
            .collect()
        })
    }

    fn design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
    ) -> Result<Option<DesignVersion>, UsersError> {
        let revision = stored_revision(revision)?;
        self.with(|c| {
            c.query_opt(
                "SELECT v.revision, v.saved, v.changed, v.lines, v.name, v.files FROM design_versions v
                 JOIN designs d ON d.id = v.design
                 WHERE d.owner = $1 AND d.id = $2 AND v.revision = $3",
                &[&owner, &id, &revision],
            )
            .map_err(err)?
            .as_ref()
            .map(|row| to_design_version(row, true))
            .transpose()
        })
    }

    fn name_design_version(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        name: Option<&str>,
    ) -> Result<bool, UsersError> {
        let revision = stored_revision(revision)?;
        self.with(|c| {
            c.execute(
                "UPDATE design_versions v SET name = $4 FROM designs d
                 WHERE d.id = v.design AND d.owner = $1 AND d.id = $2 AND v.revision = $3",
                &[&owner, &id, &revision, &name],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn remove_design(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM designs WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn design_party(&self, owner: &str, id: &str) -> Result<Option<serde_json::Value>, UsersError> {
        self.with(|c| {
            let row = c
                .query_opt(
                    "SELECT party FROM designs WHERE owner = $1 AND id = $2",
                    &[&owner, &id],
                )
                .map_err(err)?;
            Ok(row.and_then(|r| r.get::<_, Option<serde_json::Value>>(0)))
        })
    }

    fn set_design_party(
        &self,
        owner: &str,
        id: &str,
        party: &serde_json::Value,
    ) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE designs SET party = $3 WHERE owner = $1 AND id = $2",
                &[&owner, &id, party],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn publish_design(
        &self,
        owner: &str,
        id: &str,
        revision: u64,
        scenario: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<Publishing, UsersError> {
        let revision = stored_revision(revision)?;
        let files = Json(files);
        self.with(|c| {
            let taken: Option<String> = c
                .query_opt(
                    "SELECT id FROM designs WHERE published_as = $1 AND id <> $2",
                    &[&scenario, &id],
                )
                .map_err(err)?
                .map(|row| row.try_get("id"))
                .transpose()
                .map_err(err)?;
            if taken.is_some() {
                return Ok(Publishing::Taken);
            }
            // The index holds two publishing one id at once to one
            match c.execute(
                "UPDATE designs SET published = $3, published_as = $4, published_files = $5
                 WHERE owner = $1 AND id = $2",
                &[&owner, &id, &revision, &scenario, &files],
            ) {
                Ok(0) => Ok(Publishing::NoDesign),
                Ok(_) => Ok(Publishing::Published),
                Err(e) if e.code() == Some(&postgres::error::SqlState::UNIQUE_VIOLATION) => {
                    Ok(Publishing::Taken)
                }
                Err(e) => Err(err(e)),
            }
        })
    }

    fn design_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError> {
        self.with(|c| {
            Ok(c.query_opt(
                "SELECT lineage FROM designs WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map_err(err)?
            .map(|row| row.try_get::<_, Option<String>>("lineage"))
            .transpose()
            .map_err(err)?
            .flatten())
        })
    }

    fn set_design_lineage(&self, owner: &str, id: &str, lineage: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE designs SET lineage = $3 WHERE owner = $1 AND id = $2",
                &[&owner, &id, &lineage],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn character_lineage(&self, owner: &str, id: &str) -> Result<Option<String>, UsersError> {
        self.with(|c| {
            Ok(c.query_opt(
                "SELECT lineage FROM characters WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map_err(err)?
            .map(|row| row.try_get::<_, Option<String>>("lineage"))
            .transpose()
            .map_err(err)?
            .flatten())
        })
    }

    fn set_character_lineage(
        &self,
        owner: &str,
        id: &str,
        lineage: &str,
    ) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE characters SET lineage = $3 WHERE owner = $1 AND id = $2",
                &[&owner, &id, &lineage],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn design_of_lineage(&self, owner: &str, lineage: &str) -> Result<Option<String>, UsersError> {
        self.with(|c| {
            c.query_opt(
                "SELECT id FROM designs WHERE owner = $1 AND lineage = $2
                 ORDER BY id COLLATE \"C\" LIMIT 1",
                &[&owner, &lineage],
            )
            .map_err(err)?
            .map(|row| row.try_get("id"))
            .transpose()
            .map_err(err)
        })
    }

    fn unpublish_design(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE designs SET published = NULL, published_as = NULL, published_files = NULL
                 WHERE owner = $1 AND id = $2 AND published_as IS NOT NULL",
                &[&owner, &id],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn published(&self, owner: &str) -> Result<Vec<Published>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT owner, id, name, system, published, published_as, published_files
                 FROM designs WHERE owner = $1 AND published_as IS NOT NULL
                 ORDER BY published_as COLLATE \"C\"",
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(published_row)
            .collect()
        })
    }

    fn published_as(&self, scenario: &str) -> Result<Option<Published>, UsersError> {
        self.with(|c| {
            c.query_opt(
                "SELECT owner, id, name, system, published, published_as, published_files
                 FROM designs WHERE published_as = $1",
                &[&scenario],
            )
            .map_err(err)?
            .as_ref()
            .map(published_row)
            .transpose()
        })
    }

    fn add_design_world(
        &self,
        owner: &str,
        design: &str,
        world: &str,
        made: u64,
        kind: TestKind,
    ) -> Result<(), UsersError> {
        let made = stored_time(made)?;
        let kind = kind.as_str();
        self.with(|c| {
            c.execute(
                "INSERT INTO design_worlds (world, design, owner, made, kind) VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (world) DO UPDATE SET design = EXCLUDED.design,
                 owner = EXCLUDED.owner, made = EXCLUDED.made, kind = EXCLUDED.kind",
                &[&world, &design, &owner, &made, &kind],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn design_worlds(&self, owner: &str) -> Result<Vec<DesignWorld>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT w.world, w.design, d.name, w.made, w.kind FROM design_worlds w
                 JOIN designs d ON d.id = w.design
                 WHERE w.owner = $1
                 ORDER BY w.design COLLATE \"C\", w.made, w.world COLLATE \"C\"",
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(DesignWorld {
                    world: row.try_get("world").map_err(err)?,
                    design: row.try_get("design").map_err(err)?,
                    name: row.try_get("name").map_err(err)?,
                    made: read_time(row.try_get("made").map_err(err)?)?,
                    kind: TestKind::stored(row.try_get("kind").map_err(err)?),
                })
            })
            .collect()
        })
    }

    fn add_pool(&self, owner: &str, pool: &SavedPool) -> Result<(), UsersError> {
        let created = stored_time(pool.created)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO pools (id, owner, system, name, dice, created)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &pool.id,
                    &owner,
                    &pool.system,
                    &pool.name,
                    &pool.dice,
                    &created,
                ],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn pools(&self, owner: &str) -> Result<Vec<SavedPool>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT id, system, name, dice, created FROM pools WHERE owner = $1
                 ORDER BY system COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\"",
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(SavedPool {
                    id: row.try_get("id").map_err(err)?,
                    system: row.try_get("system").map_err(err)?,
                    name: row.try_get("name").map_err(err)?,
                    dice: row.try_get("dice").map_err(err)?,
                    created: read_time(row.try_get("created").map_err(err)?)?,
                })
            })
            .collect()
        })
    }

    fn rename_pool(&self, owner: &str, id: &str, name: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE pools SET name = $3 WHERE owner = $1 AND id = $2",
                &[&owner, &id, &name],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn remove_pool(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM pools WHERE owner = $1 AND id = $2",
                &[&owner, &id],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn add_library_asset(&self, owner: &str, a: &LibraryAsset) -> Result<(), UsersError> {
        let numbers = AssetNumbers::of(a)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO assets (id, owner, hash, kind, media, width, height, length_ms, size,
                 label, description, licence, credit, link, fetched, problem, created)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
                &[
                    &a.id,
                    &owner,
                    &a.hash,
                    &a.kind,
                    &a.media,
                    &numbers.width,
                    &numbers.height,
                    &numbers.length_ms,
                    &numbers.size,
                    &a.label,
                    &a.description,
                    &a.licence,
                    &a.credit,
                    &a.link,
                    &numbers.fetched,
                    &a.problem,
                    &numbers.created,
                ],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn library_assets(&self, owner: &str) -> Result<Vec<LibraryAsset>, UsersError> {
        self.with(|c| {
            c.query(
                &format!(
                    "SELECT {LIBRARY_COLUMNS} FROM assets WHERE owner = $1
                     ORDER BY created DESC, id COLLATE \"C\""
                ),
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(library_row)
            .collect()
        })
    }

    fn library_asset(&self, owner: &str, id: &str) -> Result<Option<LibraryAsset>, UsersError> {
        self.with(|c| {
            c.query_opt(
                &format!("SELECT {LIBRARY_COLUMNS} FROM assets WHERE owner = $1 AND id = $2"),
                &[&owner, &id],
            )
            .map_err(err)?
            .as_ref()
            .map(library_row)
            .transpose()
        })
    }

    fn change_library_asset(&self, owner: &str, a: &LibraryAsset) -> Result<bool, UsersError> {
        let numbers = AssetNumbers::of(a)?;
        self.with(|c| {
            c.execute(
                "UPDATE assets SET hash = $3, kind = $4, media = $5, width = $6, height = $7,
                 length_ms = $8, size = $9, label = $10, description = $11, licence = $12,
                 credit = $13, link = $14, fetched = $15, problem = $16
                 WHERE owner = $1 AND id = $2",
                &[
                    &owner,
                    &a.id,
                    &a.hash,
                    &a.kind,
                    &a.media,
                    &numbers.width,
                    &numbers.height,
                    &numbers.length_ms,
                    &numbers.size,
                    &a.label,
                    &a.description,
                    &a.licence,
                    &a.credit,
                    &a.link,
                    &numbers.fetched,
                    &a.problem,
                ],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn remove_library_asset(&self, owner: &str, id: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            // A portrait of it is gone with it: a world's copy stays
            tx.execute(
                "UPDATE characters SET portrait = NULL WHERE owner = $1 AND portrait = $2",
                &[&owner, &id],
            )
            .map_err(err)?;
            let removed = tx
                .execute(
                    "DELETE FROM assets WHERE owner = $1 AND id = $2",
                    &[&owner, &id],
                )
                .map(|n| n > 0)
                .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(removed)
        })
    }

    fn library_held(&self, owner: &str) -> Result<(u64, u64), UsersError> {
        self.with(|c| {
            let row = c
                .query_one(
                    "SELECT COUNT(*), COALESCE(SUM(size), 0)::BIGINT FROM assets WHERE owner = $1",
                    &[&owner],
                )
                .map_err(err)?;
            let count: i64 = row.try_get(0).map_err(err)?;
            let bytes: i64 = row.try_get(1).map_err(err)?;
            Ok((read_time(count)?, read_time(bytes)?))
        })
    }

    fn library_hashes(&self) -> Result<BTreeSet<String>, UsersError> {
        self.with(|c| {
            c.query("SELECT DISTINCT hash FROM assets", &[])
                .map_err(err)?
                .iter()
                .map(|row| row.try_get(0).map_err(err))
                .collect()
        })
    }

    fn users(&self) -> Result<Vec<UserSummary>, UsersError> {
        self.with(|c| {
            let mut worlds: BTreeMap<String, Vec<WorldRole>> = BTreeMap::new();
            for row in c
                .query(
                    "SELECT member, world, role, creator FROM members
                     ORDER BY member COLLATE \"C\", world COLLATE \"C\"",
                    &[],
                )
                .map_err(err)?
            {
                worlds
                    .entry(row.try_get("member").map_err(err)?)
                    .or_default()
                    .push(WorldRole {
                        id: row.try_get("world").map_err(err)?,
                        role: Role::from_text(row.try_get("role").map_err(err)?)?,
                        seat: None,
                        creator: row.try_get("creator").map_err(err)?,
                    });
            }
            c.query(
                "SELECT id, email, name, first_seen, last_seen, gm, blocked,
                        welcome_read ->> 'version' AS welcome_version, removal_asked FROM users
                 ORDER BY id COLLATE \"C\"",
                &[],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                let id: String = row.try_get("id").map_err(err)?;
                Ok(UserSummary {
                    worlds: worlds.remove(&id).unwrap_or_default(),
                    id,
                    email: row.try_get("email").map_err(err)?,
                    name: row.try_get("name").map_err(err)?,
                    first_seen: read_time(row.try_get("first_seen").map_err(err)?)?,
                    last_seen: read_time(row.try_get("last_seen").map_err(err)?)?,
                    gm: row.try_get("gm").map_err(err)?,
                    blocked: row.try_get("blocked").map_err(err)?,
                    welcome_version: row.try_get("welcome_version").map_err(err)?,
                    removal_asked: row
                        .try_get::<_, Option<i64>>("removal_asked")
                        .map_err(err)?
                        .map(read_time)
                        .transpose()?,
                })
            })
            .collect()
        })
    }

    fn standing(&self) -> Result<Standing, UsersError> {
        self.with(|c| {
            let mut standing = Standing::default();
            for row in c
                .query(
                    "SELECT id, gm, blocked, sessions_from FROM users
                     WHERE gm OR blocked OR sessions_from IS NOT NULL",
                    &[],
                )
                .map_err(err)?
            {
                let id: String = row.try_get("id").map_err(err)?;
                if row.try_get("gm").map_err(err)? {
                    standing.gms.insert(id.clone());
                }
                if row.try_get("blocked").map_err(err)? {
                    standing.blocked.insert(id.clone());
                }
                if let Some(from) = row
                    .try_get::<_, Option<i64>>("sessions_from")
                    .map_err(err)?
                {
                    standing.sessions_from.insert(id, read_time(from)?);
                }
            }
            Ok(standing)
        })
    }

    fn set_gm(&self, user: &str, gm: bool) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute("UPDATE users SET gm = $2 WHERE id = $1", &[&user, &gm])
                .map(|n| n > 0)
                .map_err(err)
        })
    }

    fn set_blocked(&self, user: &str, blocked: bool) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE users SET blocked = $2 WHERE id = $1",
                &[&user, &blocked],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn end_sessions(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        let at = stored_time(at)?;
        self.with(|c| {
            c.execute(
                "UPDATE users SET sessions_from = GREATEST(sessions_from, $2),
                                  provider_token = NULL
                 WHERE id = $1",
                &[&user, &at],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn keep_provider_token(&self, user: &str, token: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE users SET provider_token = $2, renewing_until = NULL WHERE id = $1",
                &[&user, &token],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn claim_renewal(&self, user: &str, now: u64, until: u64) -> Result<RenewalTurn, UsersError> {
        let (now, until) = (stored_time(now)?, stored_time(until)?);
        self.with(|c| {
            // One statement, so of two at once the second waits for the
            // first's row, and then finds the turn taken
            let given = c
                .query_opt(
                    "UPDATE users SET renewing_until = $3
                     WHERE id = $1 AND (renewing_until IS NULL OR renewing_until <= $2)
                     RETURNING provider_token",
                    &[&user, &now, &until],
                )
                .map_err(err)?;
            if let Some(row) = given {
                let token = row.try_get("provider_token").map_err(err)?;
                return Ok(RenewalTurn::Given(token));
            }
            let recorded = c
                .query_opt("SELECT id FROM users WHERE id = $1", &[&user])
                .map_err(err)?
                .is_some();
            Ok(if recorded {
                RenewalTurn::Taken
            } else {
                RenewalTurn::Given(None)
            })
        })
    }

    fn finish_renewal(
        &self,
        user: &str,
        until: u64,
        read: Option<&str>,
        next: Option<&str>,
    ) -> Result<(), UsersError> {
        let until = stored_time(until)?;
        self.with(|c| {
            c.execute(
                "UPDATE users SET
                     provider_token = CASE
                         WHEN $4::TEXT IS NOT NULL AND provider_token IS NOT DISTINCT FROM $3::TEXT
                         THEN $4::TEXT ELSE provider_token END,
                     renewing_until = NULLIF(renewing_until, $2)
                 WHERE id = $1",
                &[&user, &until, &read, &next],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn remove_user(&self, user: &str) -> Result<bool, UsersError> {
        // Every table which names a user removes its rows with them; each
        // agreement they signed counts them first, so the table still sees
        // someone signed it (see Agreements recorded and signed in MVP62.md)
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            tx.execute(
                "UPDATE agreements SET removed_signers = removed_signers + 1
                 WHERE id IN (SELECT agreement FROM signatures
                              WHERE signer = $1 AND countersigns IS NULL)",
                &[&user],
            )
            .map_err(err)?;
            // Nor does an agreement they added go on naming them
            tx.execute(
                "UPDATE agreements SET added_by = NULL WHERE added_by = $1",
                &[&user],
            )
            .map_err(err)?;
            let removed = tx
                .execute("DELETE FROM users WHERE id = $1", &[&user])
                .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(removed > 0)
        })
    }

    fn record_act(&self, act: &OperatorAct) -> Result<(), UsersError> {
        let at = stored_time(act.at)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO operator_acts (at, operator, operator_name, act, subject, said)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &at,
                    &act.operator,
                    &act.operator_name,
                    &act.act,
                    &act.subject,
                    &act.said,
                ],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn acts(&self, limit: u32) -> Result<Vec<OperatorAct>, UsersError> {
        let limit = i64::from(limit);
        self.with(|c| {
            c.query(
                "SELECT at, operator, operator_name, act, subject, said FROM operator_acts
                 ORDER BY id DESC LIMIT $1",
                &[&limit],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(OperatorAct {
                    at: read_time(row.try_get("at").map_err(err)?)?,
                    operator: row.try_get("operator").map_err(err)?,
                    operator_name: row.try_get("operator_name").map_err(err)?,
                    act: row.try_get("act").map_err(err)?,
                    subject: row.try_get("subject").map_err(err)?,
                    said: row.try_get("said").map_err(err)?,
                })
            })
            .collect()
        })
    }

    fn welcome_words(&self) -> Result<WelcomeWords, UsersError> {
        self.with(|c| {
            let Some(row) = c
                .query_opt(
                    "SELECT words, min_age, contact FROM welcome WHERE id = 1",
                    &[],
                )
                .map_err(err)?
            else {
                return Ok(WelcomeWords::default());
            };
            let words: serde_json::Value = row.try_get("words").map_err(err)?;
            let min_age: Option<i32> = row.try_get("min_age").map_err(err)?;
            Ok(WelcomeWords {
                words: serde_json::from_value(words).map_err(err)?,
                min_age: min_age.map(u8::try_from).transpose().map_err(err)?,
                contact: row.try_get("contact").map_err(err)?,
            })
        })
    }

    fn set_welcome_words(
        &self,
        before: &WelcomeWords,
        words: &WelcomeWords,
    ) -> Result<bool, UsersError> {
        let kept = serde_json::to_value(&words.words).map_err(err)?;
        let min_age = words.min_age.map(i32::from);
        let was = serde_json::to_value(&before.words).map_err(err)?;
        let was_age = before.min_age.map(i32::from);
        let contact = words.contact.clone();
        let was_contact = before.contact.clone();
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            // The row is there to lock, as the words may never have been said
            tx.execute(
                "INSERT INTO welcome (id, words, min_age) VALUES (1, '{}', NULL)
                 ON CONFLICT (id) DO NOTHING",
                &[],
            )
            .map_err(err)?;
            let changed = tx
                .execute(
                    "UPDATE welcome SET words = $1, min_age = $2, contact = $5
                     WHERE id = 1 AND words = $3 AND min_age IS NOT DISTINCT FROM $4
                       AND contact IS NOT DISTINCT FROM $6",
                    &[&kept, &min_age, &was, &was_age, &contact, &was_contact],
                )
                .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(changed > 0)
        })
    }

    fn welcome_read(&self, user: &str) -> Result<Option<WelcomeRead>, UsersError> {
        self.with(|c| {
            let Some(row) = c
                .query_opt("SELECT welcome_read FROM users WHERE id = $1", &[&user])
                .map_err(err)?
            else {
                return Ok(None);
            };
            row.try_get::<_, Option<serde_json::Value>>(0)
                .map_err(err)?
                .map(|read| serde_json::from_value(read).map_err(err))
                .transpose()
        })
    }

    fn add_key(&self, owner: &str, key: &UserKey) -> Result<(), UsersError> {
        let added = stored_time(key.added)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO user_keys (id, owner, label, public_key, added) VALUES ($1, $2, $3, $4, $5)",
                &[&key.id, &owner, &key.label, &key.public_key, &added],
            )
            .map(|_| ())
            .map_err(err)
        })
    }

    fn keys(&self, owner: &str) -> Result<Vec<UserKey>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT id, label, public_key, added, removed FROM user_keys
                 WHERE owner = $1 ORDER BY added, id COLLATE \"C\"",
                &[&owner],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(UserKey {
                    id: row.try_get("id").map_err(err)?,
                    label: row.try_get("label").map_err(err)?,
                    public_key: row.try_get("public_key").map_err(err)?,
                    added: read_time(row.try_get("added").map_err(err)?)?,
                    removed: row
                        .try_get::<_, Option<i64>>("removed")
                        .map_err(err)?
                        .map(read_time)
                        .transpose()?,
                })
            })
            .collect()
        })
    }

    fn remove_key(&self, owner: &str, id: &str, at: u64) -> Result<bool, UsersError> {
        let at = stored_time(at)?;
        self.with(|c| {
            c.execute(
                "UPDATE user_keys SET removed = $3 WHERE owner = $1 AND id = $2 AND removed IS NULL",
                &[&owner, &id, &at],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn add_agreement(&self, agreement: &Agreement, most: usize) -> Result<bool, UsersError> {
        let added = stored_time(agreement.added)?;
        let most = i64::try_from(most).map_err(err)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            // One world's agreements are added one at a time, so the count
            // is of those there are
            tx.execute(
                "SELECT pg_advisory_xact_lock(hashtext($1))",
                &[&format!("agreements of {}", agreement.world)],
            )
            .map_err(err)?;
            let held: i64 = tx
                .query_one(
                    "SELECT count(*) FROM agreements WHERE world = $1",
                    &[&agreement.world],
                )
                .and_then(|row| row.try_get(0))
                .map_err(err)?;
            if held >= most {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO agreements (id, world, title, text, sha256, added_by, added)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
                &[
                    &agreement.id,
                    &agreement.world,
                    &agreement.title,
                    &agreement.text,
                    &agreement.sha256,
                    &agreement.added_by,
                    &added,
                ],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(true)
        })
    }

    fn agreements(&self, world: &str) -> Result<Vec<Agreement>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT id, world, title, text, sha256, added_by, added, retired, removed_signers
                 FROM agreements WHERE world = $1 ORDER BY added, id COLLATE \"C\"",
                &[&world],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(Agreement {
                    id: row.try_get("id").map_err(err)?,
                    world: row.try_get("world").map_err(err)?,
                    title: row.try_get("title").map_err(err)?,
                    text: row.try_get("text").map_err(err)?,
                    sha256: row.try_get("sha256").map_err(err)?,
                    added_by: row.try_get("added_by").map_err(err)?,
                    added: read_time(row.try_get("added").map_err(err)?)?,
                    retired: row
                        .try_get::<_, Option<i64>>("retired")
                        .map_err(err)?
                        .map(read_time)
                        .transpose()?,
                    removed_signers: read_time(row.try_get("removed_signers").map_err(err)?)?,
                })
            })
            .collect()
        })
    }

    fn retire_agreement(&self, world: &str, id: &str, at: u64) -> Result<bool, UsersError> {
        let at = stored_time(at)?;
        self.with(|c| {
            c.execute(
                "UPDATE agreements SET retired = $3 WHERE world = $1 AND id = $2 AND retired IS NULL",
                &[&world, &id, &at],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn add_signature(&self, signature: &AgreementSignature) -> Result<SignatureKept, UsersError> {
        let signed = stored_time(signature.signed)?;
        self.with(|c| {
            let mut tx = c.transaction().map_err(err)?;
            // Each row the signature rests on is locked until it is kept, so
            // retiring, removing a key or a user waits, rather than slipping
            // between the check and the insert
            let retired = tx
                .query_opt(
                    "SELECT retired FROM agreements WHERE id = $1 FOR SHARE",
                    &[&signature.agreement],
                )
                .map_err(err)?;
            match retired {
                Some(row) if row.try_get::<_, Option<i64>>(0).map_err(err)?.is_none() => {}
                _ => return Ok(SignatureKept::Retired),
            }
            let key = tx
                .query_opt(
                    "SELECT removed FROM user_keys WHERE id = $1 AND owner = $2 FOR SHARE",
                    &[&signature.key, &signature.signer],
                )
                .map_err(err)?;
            match key {
                Some(row) if row.try_get::<_, Option<i64>>(0).map_err(err)?.is_none() => {}
                _ => return Ok(SignatureKept::KeyGone),
            }
            if let Some(theirs) = &signature.countersigns {
                let found = tx
                    .query_opt(
                        "SELECT 1 FROM signatures WHERE id = $1 AND agreement = $2 FOR SHARE",
                        &[theirs, &signature.agreement],
                    )
                    .map_err(err)?;
                if found.is_none() {
                    return Ok(SignatureKept::SignatureGone);
                }
            }
            let kept = tx
                .execute(
                    "INSERT INTO signatures (id, agreement, signer, key, statement, signature, signed, countersigns)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT DO NOTHING",
                    &[
                        &signature.id,
                        &signature.agreement,
                        &signature.signer,
                        &signature.key,
                        &signature.statement,
                        &signature.signature,
                        &signed,
                        &signature.countersigns,
                    ],
                )
                .map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(if kept > 0 {
                SignatureKept::Kept
            } else {
                SignatureKept::Twice
            })
        })
    }

    fn signatures(&self, world: &str) -> Result<Vec<AgreementSignature>, UsersError> {
        self.with(|c| {
            c.query(
                "SELECT s.id, s.agreement, s.signer, s.key, s.statement, s.signature, s.signed, s.countersigns
                 FROM signatures s JOIN agreements a ON a.id = s.agreement
                 WHERE a.world = $1 ORDER BY s.signed, s.id COLLATE \"C\"",
                &[&world],
            )
            .map_err(err)?
            .iter()
            .map(|row| {
                Ok(AgreementSignature {
                    id: row.try_get("id").map_err(err)?,
                    agreement: row.try_get("agreement").map_err(err)?,
                    signer: row.try_get("signer").map_err(err)?,
                    key: row.try_get("key").map_err(err)?,
                    statement: row.try_get("statement").map_err(err)?,
                    signature: row.try_get("signature").map_err(err)?,
                    signed: read_time(row.try_get("signed").map_err(err)?)?,
                    countersigns: row.try_get("countersigns").map_err(err)?,
                })
            })
            .collect()
        })
    }

    fn removal_ask(&self, user: &str) -> Result<RemovalAsk, UsersError> {
        self.with(|c| {
            let Some(row) = c
                .query_opt(
                    "SELECT removal_asked, removal_turned_down FROM users WHERE id = $1",
                    &[&user],
                )
                .map_err(err)?
            else {
                return Ok(RemovalAsk::default());
            };
            let time = |name: &str| -> Result<Option<u64>, UsersError> {
                row.try_get::<_, Option<i64>>(name)
                    .map_err(err)?
                    .map(read_time)
                    .transpose()
            };
            Ok(RemovalAsk {
                asked: time("removal_asked")?,
                turned_down: time("removal_turned_down")?,
            })
        })
    }

    fn ask_removal(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        let at = stored_time(at)?;
        self.with(|c| {
            c.execute(
                "UPDATE users SET removal_asked = COALESCE(removal_asked, $2),
                                  removal_turned_down = NULL
                 WHERE id = $1",
                &[&user, &at],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn withdraw_removal(&self, user: &str) -> Result<bool, UsersError> {
        self.with(|c| {
            c.execute(
                "UPDATE users SET removal_asked = NULL, removal_turned_down = NULL
                 WHERE id = $1",
                &[&user],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn turn_down_removal(&self, user: &str, at: u64) -> Result<bool, UsersError> {
        let at = stored_time(at)?;
        self.with(|c| {
            c.execute(
                "UPDATE users SET removal_asked = NULL, removal_turned_down = $2
                 WHERE id = $1 AND removal_asked IS NOT NULL",
                &[&user, &at],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }

    fn read_welcome(&self, user: &str, read: &WelcomeRead) -> Result<bool, UsersError> {
        let kept = serde_json::to_value(read).map_err(err)?;
        self.with(|c| {
            c.execute(
                "UPDATE users SET welcome_read = $2 WHERE id = $1",
                &[&user, &kept],
            )
            .map(|n| n > 0)
            .map_err(err)
        })
    }
}
