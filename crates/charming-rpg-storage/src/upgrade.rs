//! A world file of an older layout upgraded as it opens (see Old worlds in
//! docs/engine/worlds.md): a step for each version, from `OLDEST` up to
//! `SCHEMA_VERSION`, each writing in what its version added, and the new
//! version, in the one transaction, so a file is upgraded whole or not at
//! all.

use std::io::Read;

use charming_rpg_dsl::model::GameDefinition;
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::Value as Json;

use crate::{SCHEMA_VERSION, StorageError, TITLE, err, read_definitions, set_value, write_set};

/// The oldest layout a world file is upgraded from. One older is refused.
pub(crate) const OLDEST: i64 = 9;

/// Whether a world file of `version` is upgraded as it opens.
pub(crate) fn upgradable(version: i64) -> bool {
    (OLDEST..SCHEMA_VERSION).contains(&version)
}

/// Upgrades a world file of layout `from` to `SCHEMA_VERSION`, step by
/// step. A raise of `SCHEMA_VERSION` with no step for the version before
/// it is an error, which `tests/old_worlds.rs` finds.
pub(crate) fn upgrade(tx: &Transaction<'_>, from: i64) -> Result<(), StorageError> {
    for version in from..SCHEMA_VERSION {
        match version {
            // 10 keeps the library character in each seat, `library`, which
            // 9 did not: none is written, so the server seats one again
            // from its library as the world opens, as 9 did after an undo
            9 => {}
            // 11: a recipe's `make` may have a name, and none had
            10 => {}
            // 12: a barrier as a fog group last saw it says whether it was
            // locked; none was drawn locked before
            11 => in_every_world(tx, seen_barriers_unlocked)?,
            // 13: the definitions are kept compressed, once, in sets
            12 => definitions_in_sets(tx)?,
            // 14: a scenario may say its `content_notes`, and none did
            13 => {}
            // 15: a status an effect starts or ends is named or given, as
            // `StatusRef` says, in place of `status` and `status_from`
            14 => status_refs_in_sets(tx)?,
            // 16: an `on_edit` line may be "raise", and none was
            15 => {}
            // 17: an attribute's `logged` may be a condition, kept as
            // `logged_to` beside it, and none was: nothing is written
            16 => {}
            // 18: a game system's `time` may name larger units, and none did
            17 => {}
            // 19: a command may be offered for the whole party, `party`,
            // and none was: it is left out when false
            18 => {}
            // 20: an action may be `downtime`, a world in a session, and a
            // character counted sessions played, and none was: each is left
            // out when false, none or 0 (see Sessions in docs/engine/seats.md)
            19 => {}
            // 21: a request for time may keep who asked, `asked_by`, and
            // none did: it is left out when empty
            20 => {}
            // 22: a map may have sites, and what each fog group has found
            // of them, a world who came in by which, a walk companions, and
            // none had any: each is left out when empty (see Sites in
            // DSL.md)
            21 => {}
            // 23: a path input may say what its cost counts, and none did:
            // it is left out when it does not say (see Inputs from a
            // client in docs/dsl/actions.md)
            22 => {}
            // 24: a table may be a random table, with `dice`, `label` and
            // `said`, a roll may roll on one, and none did: each is left out
            // when it has none (see Random tables in docs/dsl/tables.md)
            23 => {}
            // 25: an encounter's creature may have a `count`, and the GM's
            // start the GM's `counts`, and none did: each is left out when
            // it has none (see The `encounter` block in MVP44.md)
            24 => {}
            // 26: a table's column may be of type `encounter`, and none was
            // (see Random tables in docs/dsl/tables.md)
            25 => {}
            // 27: a slot, a container and a view may have a `label`, and
            // none had (see Entity Types in DSL.md)
            26 => {}
            // 28: a scenario may say the least age it suits, `min_age`,
            // and none did: it is left out when it does not say (see
            // Content notes in docs/dsl/scenarios.md)
            27 => {}
            // 29: a game system may say what it is for, `kind`, and none
            // did: it is a game when it does not say (see DSL.md)
            28 => {}
            // 30: an attribute may say what a cost of it says when it
            // cannot be paid, `unpaid`; a refill may name `recovery` and
            // `by`; and an event may say `on`; and none did: each is left
            // out when it does not say (see Costs, and An event heard as
            // several, in DSL.md)
            29 => {}
            // 31: a `text` step may take several lines, `multiline`, and
            // none did: it is left out when false (see Choice processes in
            // DSL.md)
            30 => {}
            // 32: a message may hold words for the GM alone, `Segment::Gm`
            // (see Log messages in docs/dsl/text-templates.md), and none did: none is written
            31 => {}
            // 33: a game or scenario may ask the GM as a session starts,
            // `session_questions`, and none did: it is left out when empty
            // (see Session questions in docs/dsl/session-questions.md)
            32 => {}
            // 34: a command's number may be shared between those it runs
            // on, `share`, and an ask may `require`, and none did: each is
            // left out when false or empty (see Commands in docs/dsl/commands.md)
            33 => {}
            // 35: a `roll` may have a `label`, what a player reads it as,
            // and none did: it is left out when empty (see A roll's label
            // in DSL.md)
            34 => {}
            // 36: an entity type may give attributes it inherits defaults
            // of its own, `defaults`, and none did: it is left out when
            // empty (see Defaults of a type's own in docs/dsl/entity-types.md)
            35 => {}
            // 37: a game may say how the workshop's Editor lists its kinds,
            // `workshops`, and none did: it is left out when empty (see The
            // workshop block in docs/dsl/workshop.md)
            36 => {}
            // 38: a workshop's kind may hold kinds within it, `kinds`, each
            // with what it `narrows` by, and none did: each is left out when
            // empty (see The workshop block in docs/dsl/workshop.md)
            37 => {}
            // 39: a world has a name its GM chooses, in a table of its own
            // (see A world's name in SERVER.md). A world which had none is
            // named for its scenario, as a world made now is by default
            38 => named_for_its_scenario(tx)?,
            // 40: an `area` input may `ask` a question of who it catches
            // before it is taken, and none did: it is left out when it says
            // nothing (see Inputs from a client in docs/dsl/actions.md)
            39 => {}
            // 41: a message may hold words for the GM and one player alone,
            // `Segment::Told`, and a container may name its `discard`, and
            // none did: neither is written (see The GM's own asks in
            // docs/engine/gm.md, and Decks in docs/dsl/containers.md)
            40 => {}
            // 42: a scenario may say which it `follows`, a world the ending
            // its chapter follows from, and a chapter's start the ending it
            // follows and the one reached, and none did: each is left out
            // when there is none (see Endings in docs/dsl/scenarios.md)
            41 => {}
            // 43: a world keeps its own seats, `seats`, beside the
            // scenario's `players`, which every world had as its own: each
            // is written from the scenario's, in its order (see Seats in
            // docs/engine/seats.md)
            42 => seats_from_scenario(tx)?,
            // 44: a type may be the party's store, `party_store`, and a
            // command may say `help`, `note` and `party_at`, and none did:
            // each is left out when it says nothing (see Commands in docs/dsl/commands.md)
            43 => {}
            // 45: a world keeps the prepared encounters which made up the
            // fight which ended last, `last_encounter`, and each fight those
            // which began it, `prepared`, and none did: each is left out
            // when there is none (see Commands in docs/dsl/commands.md)
            44 => {}
            // 46: a request for time keeps each request it is made of,
            // `asks`, and a scheduled event the `key` it is cancelled by,
            // and none did: a request stored without its asks is the one
            // request it says, as the engine reads it as another is added,
            // and an event has no key (see `unschedule` in docs/dsl/effects.md)
            45 => {}
            // 47: a session's attendance says which GMs ran it, `ran`, and
            // a session started says so too, and none did: each is left out
            // when none is said (see Attendance in docs/engine/seats.md)
            46 => {}
            // 48: an ending's `read_aloud`, `notes` and `rewards`, and an
            // encounter's `read_aloud`, `notes` and `treasure`, are templates,
            // each an expression, where they were text (see Words read as
            // they are shown in docs/dsl/text-templates.md): each is kept as the text it was
            47 => change_sets(tx, words_as_expressions)?,
            // 49: a choice step may be a `forget` step, kept as `forget`
            // on the step, and none was: it is left out when false (see
            // Choice processes in docs/dsl/choice-processes.md)
            48 => {}
            // 50: an attribute and a column may be `folded`, and a column's
            // default may be `key`, `own_key`, for the editor's form: none
            // was, and each is left out when false (see DSL.md)
            49 => {}
            // 51: a slot or container may be a `record`, holding what an
            // entity was made by (see Slots and containers in DSL.md): none
            // was, and it is left out when false
            50 => {}
            // 52: a definition may say `image_focus`, how far down its
            // picture its subject is (see Definitions in docs/dsl/definitions.md): none
            // did, and it is left out when none is said
            51 => {}
            // 53: an entity type may say its `label`, `short` and `help`
            // (see Entity types and attributes in docs/dsl/entity-types.md): none did, and
            // each is left out when none is said
            52 => {}
            // 54: a column may say `not_copied`, that a copy of its row
            // leaves it empty (see DSL.md): none did, and it is left out
            // when false
            53 => {}
            // 55: a command may say `when`, whether it is offered on an
            // entity (see Commands in docs/dsl/commands.md): none did, and it is left out
            // when none is said
            54 => {}
            // 56: each Timeline entry says who it was on another map from
            // as it was recorded, `apart`, and who was there, `present` (see Visibility in docs/engine/visibility.md). An
            // older entry has none, and is read by where its subject and the
            // viewer are now, as before
            55 => {
                // A test makes a world of today's layout and says it is
                // older, which has the columns already
                for column in ["apart", "present"] {
                    let has: i64 = tx
                        .query_row(
                            "SELECT count(*) FROM pragma_table_info('timeline') WHERE name = ?1",
                            [column],
                            |r| r.get(0),
                        )
                        .map_err(err)?;
                    if has == 0 {
                        tx.execute_batch(&format!("ALTER TABLE timeline ADD COLUMN {column} TEXT"))
                            .map_err(err)?;
                    }
                }
            }
            // 57: a prepared encounter may have `rewards` and `effect`s, and
            // a world keeps the encounters whose treasure was given,
            // `treasure_given`, as does the `treasure asked` entry (see An
            // encounter's treasure in docs/dsl/content-layers.md): none did, and each is left
            // out when there is none
            56 => {}
            // 58: an ask may say `players_may_ask`, and a world keeps the
            // requests players have made of the GM, `ask_requests`, and
            // none did: each is left out when empty (see Asks a player may
            // ask for in docs/dsl/asks.md)
            57 => {}
            // 59: an action may have `instead` blocks, other ways to pay for
            // it, and an action or an ability `announces`, with the effect
            // `stop_act`, and none did: each is left out when not used (see
            // Costs in docs/dsl/abilities.md, and Stopping an act in docs/dsl/rolls.md)
            58 => {}
            // 60: a reaction may say `announces` and `source`, and none
            // did: each is left out when not used (see Reactions in docs/dsl/rolls.md)
            59 => {}
            // 61: a creation step may be of kind `picture` (see A `picture`
            // step in DSL.md), and none was: nothing is written
            60 => {}
            // 62: a roll modifier may `maximise` the dice of a roll (see A
            // roll's dice maximised in docs/dsl/rolls.md), and a status may declare
            // `param`s which the effect starting it gives (see A status's own
            // params in docs/dsl/statuses.md), and none did: nothing is written
            61 => {}
            // 63: a `picture` step may name the game system's own pictures
            // to offer, `art` and `of` (see The game's own pictures in
            // docs/dsl/choice-processes.md), and a world's picture may have one for its `source`,
            // `art:` and a file's name: none did, and a definition's new
            // fields have defaults: nothing is written
            62 => {}
            // 64: a status's instance may keep a param which is null, as a
            // condition a spell did not give has no `level` (see A status's
            // own params in docs/dsl/statuses.md): nothing is written
            63 => {}
            // 65: a container may count by `size`, and be filled past its
            // `capacity` (`overfill`), a slot may fill others (`spans`), and
            // a world keeps which others each entity fills, `spans`; none did,
            // and each is left out when empty (see Sizes in docs/dsl/containers.md)
            64 => {}
            // 66: the turns may `rank` and say why (`rank_says`), a slot
            // keeps its `rank` and `ranked`, and the Timeline a `Ranked`
            // turn entry, and none did: each is left out when empty
            65 => {}
            // 67: an entity type may be a `companion`, a `choose` step may
            // make companions, and a `roll` step may be `on` one, and none
            // was: each is left out when it is not so (see Companions in
            // docs/dsl/choice-processes.md)
            66 => {}
            // 68: a status may `pin` its target where it is, and be carried
            // by an item (`carried_by`, `carried_in`), and a move on the
            // Timeline says it was `forced`; none did, and each is left out
            // when empty (see Held in place in docs/dsl/statuses.md)
            67 => {}
            // 69: a `roll` step may name `also` attributes and keep its totals
            // `in_order`, and none did: each is left out when empty or false
            // (see Choice processes in docs/dsl/choice-processes.md)
            68 => {}
            // 70: a command may run on `one` entity alone, and none did: it
            // is left out when false (see Commands in docs/dsl/commands.md)
            69 => {}
            // 71: a param of a command, ask, event or offered procedure may
            // have an `option_label`, and none did: it is left out when
            // absent (see Asks in docs/dsl/asks.md)
            70 => {}
            // 72: a game's `space` may declare `larger` units of distance,
            // and none did: it is left out when empty (see Maps in
            // docs/dsl/maps.md)
            71 => {}
            // 73: a status may say `stops_acting`, and an action `unable`,
            // and none did: each is left out when false (see Who cannot act
            // in docs/dsl/entity-types.md)
            72 => {}
            // 74: a `token` may say its `height`, and none did: it is left
            // out when absent (see Height in docs/engine/maps.md)
            73 => {}
            // 75: a random table may say which command its roll runs,
            // `rolled_by`, and none did: it is left out when absent (see
            // Random tables in docs/dsl/tables.md)
            74 => {}
            // 76: a `choose` step may hold a scenario's `character_rule`s,
            // and a scenario say its `starting_level`, and none did: each is
            // left out when empty or none (see Characters fitting a
            // scenario in docs/dsl/scenarios.md)
            75 => {}
            // 77: an action may say `in_sight`, and none did: it is left out
            // when absent (see Actions in docs/dsl/actions.md)
            76 => {}
            // 78: a `reaction` may be `required`, its Prompt not to be
            // answered no, and none was: it is left out when false (see
            // Required reactions in docs/dsl/rolls.md)
            77 => {}
            // 79: a sheet's `track` may say `bands`, a `page` its `visible`,
            // a `map` its `free_move`, and an effect may be `remind`, and
            // none did: each is left out when false or absent (see Tracks
            // in docs/dsl/sheets.md, Maps in docs/dsl/maps.md and Effects
            // in docs/dsl/effects.md)
            78 => {}
            // 80: an action keeps which of its `let` values are worked out
            // before it is paid for, `early`, and a `status` or a `create`
            // when its `sustain` holds, `sustain_when`, and none did: each
            // is left out when there is none (see Let values before and
            // after rolls in docs/dsl/actions.md, and Sustaining in
            // docs/dsl/statuses.md)
            79 => {}
            // 81: a token gives several lights, `lights`, where it gave one,
            // `light`: each set of definitions has the one made a list of one
            // (see Senses and light in docs/engine/maps.md)
            80 => change_sets(tx, light_as_lights)?,
            // 82: a choice process which creates may say which attribute is
            // its character's `level`, and none did: it is left out when
            // there is none (see Choice processes in docs/dsl/choice-processes.md)
            81 => {}
            // 83: an area an action asks for may say what it is `blocked_by`,
            // and none did: it is left out when empty (see Inputs from a
            // client in docs/dsl/actions.md)
            82 => {}
            // 84: a square area may say where it starts, `start`, and none
            // did: it is left out where there is none (see Maps in
            // docs/dsl/maps.md)
            83 => {}
            _ => {
                return Err(StorageError(format!(
                    "Charming has no step to upgrade a world file from layout {version}"
                )));
            }
        }
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)
        .map_err(err)
}

/// Changes the world as stored, its `maps`, and each world kept for undo,
/// by `change`.
fn in_every_world(tx: &Transaction<'_>, change: fn(&mut Json) -> bool) -> Result<(), StorageError> {
    let maps: Option<String> = tx
        .query_row("SELECT value FROM world WHERE key = 'maps'", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    if let Some(text) = maps {
        let mut maps: Json = serde_json::from_str(&text).map_err(err)?;
        if change(&mut maps) {
            let text = serde_json::to_string(&maps).map_err(err)?;
            tx.execute("UPDATE world SET value = ?1 WHERE key = 'maps'", [text])
                .map_err(err)?;
        }
    }
    let kept: Vec<(i64, String)> = {
        let mut query = tx.prepare("SELECT tick, world FROM kept").map_err(err)?;
        let rows = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)?
    };
    for (tick, text) in kept {
        let mut world: Json = serde_json::from_str(&text).map_err(err)?;
        let changed = world.get_mut("maps").is_some_and(change);
        if changed {
            let text = serde_json::to_string(&world).map_err(err)?;
            tx.execute(
                "UPDATE kept SET world = ?1 WHERE tick = ?2",
                params![text, tick],
            )
            .map_err(err)?;
        }
    }
    Ok(())
}

/// Each barrier a fog group remembers, in each map's `fog.barriers`, by
/// group and then by entity, given `locked: false` where it has none.
/// Whether any was.
fn seen_barriers_unlocked(maps: &mut Json) -> bool {
    let mut changed = false;
    let Some(maps) = maps.as_object_mut() else {
        return false;
    };
    for map in maps.values_mut() {
        let groups = map
            .pointer_mut("/fog/barriers")
            .and_then(Json::as_object_mut);
        for group in groups.into_iter().flat_map(|g| g.values_mut()) {
            let seen = group.as_object_mut();
            for barrier in seen.into_iter().flat_map(|s| s.values_mut()) {
                if let Some(barrier) = barrier.as_object_mut()
                    && !barrier.contains_key("locked")
                {
                    barrier.insert("locked".into(), Json::Bool(false));
                    changed = true;
                }
            }
        }
    }
    changed
}

/// Layout 43 keeps a world's own seats, `seats`, which were the scenario's:
/// in the world, its chapter's start and each world kept for undo, each
/// written as the scenario's seats, by their keys, in its order. Those
/// copies are all of the chapter in hand, as a chapter's start forgets what
/// was kept, so the definitions in use are theirs.
fn seats_from_scenario(tx: &Transaction<'_>) -> Result<(), StorageError> {
    let game = read_definitions(tx)?;
    let keys = game.scenario.seats();
    let seats = |of: &dyn Fn(&str) -> Option<i64>| -> Json {
        let found = keys.iter().filter_map(|k| of(k));
        Json::Array(
            found
                .map(|id| serde_json::json!({ "entity": id }))
                .collect(),
        )
    };
    let in_file = seats(&|key| {
        tx.query_row("SELECT id FROM entities WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()
        .ok()
        .flatten()
    });
    set_value(tx, "seats", &in_file.to_string())?;
    let in_copy = |world: &mut Json| {
        let entities = world.get("entities").and_then(Json::as_array);
        let of = |key: &str| {
            let mut all = entities.into_iter().flatten();
            let found = all.find(|e| e.get("key").and_then(Json::as_str) == Some(key));
            found.and_then(|e| e.get("id")).and_then(Json::as_i64)
        };
        let list = seats(&of);
        if let Some(world) = world.as_object_mut() {
            world.insert("seats".into(), list);
        }
    };
    if let Some(text) = crate::read_value(tx, "chapter_start")? {
        let mut start: Json = serde_json::from_str(&text).map_err(err)?;
        in_copy(&mut start);
        set_value(tx, "chapter_start", &start.to_string())?;
    }
    let kept: Vec<(i64, String)> = {
        let mut query = tx.prepare("SELECT tick, world FROM kept").map_err(err)?;
        let rows = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)?
    };
    for (tick, text) in kept {
        let mut world: Json = serde_json::from_str(&text).map_err(err)?;
        in_copy(&mut world);
        let text = serde_json::to_string(&world).map_err(err)?;
        tx.execute(
            "UPDATE kept SET world = ?1 WHERE tick = ?2",
            params![text, tick],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// Layout 39 gives a world a name, in the table `title`. A world of an older
/// layout is named for its scenario, as a world made without a name is. A
/// world whose definitions cannot be read here is left with no name, and
/// the page shows its id, as it did.
fn named_for_its_scenario(tx: &Transaction<'_>) -> Result<(), StorageError> {
    tx.execute_batch(TITLE).map_err(err)?;
    if let Ok(game) = read_definitions(tx) {
        tx.execute(
            "INSERT OR IGNORE INTO title (id, name) VALUES (1, ?1)",
            [game.scenario.name],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// Layout 13 keeps the definitions in `definition_sets`, compressed and
/// once each, in place of a row for each item in `definitions`. The rows
/// are read as layout 12 read them, each effect's status made a `StatusRef`
/// as 15's step does, as they are read as today's definitions (a world of
/// layout 9 to 12 could not be opened until 2026-12-02 for want of it),
/// and written as a set, the world's key
/// `definitions` names it, and each whole copy a chapter or a change of
/// house rules kept in `world` becomes the hash of its set. The old table is
/// dropped.
fn definitions_in_sets(tx: &Transaction<'_>) -> Result<(), StorageError> {
    tx.execute_batch("CREATE TABLE definition_sets (hash TEXT PRIMARY KEY, data BLOB NOT NULL)")
        .map_err(err)?;
    let game = read_rows(tx)?;
    let hash = write_set(tx, &game)?;
    set_value(tx, "definitions", &hash)?;
    let copies: Vec<(String, String)> = {
        let mut query = tx
            .prepare("SELECT key, value FROM world WHERE key LIKE 'definitions.%' ORDER BY key")
            .map_err(err)?;
        let rows = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)?
    };
    for (key, text) in copies {
        let mut json: Json = charming_rpg_dsl::from_json(&text).map_err(err)?;
        status_as_ref(&mut json);
        let copy: GameDefinition = serde_json::from_value(json)
            .map_err(|e| StorageError(format!("the definitions kept as `{key}`: {e}")))?;
        let hash = write_set(tx, &copy)?;
        set_value(tx, &key, &hash)?;
    }
    tx.execute_batch("DROP TABLE definitions").map_err(err)
}

/// Layout 15 keeps the status of a `status` or `end_status` effect as a
/// `StatusRef`, `{"Named": name}` or `{"Given": expression}`, where 14 kept
/// `status`, a name or empty, and `status_from`, the expression, if any.
/// Each set of definitions is read as JSON, changed, and kept again, and
/// the world's keys which name sets, `definitions` and each chapter's and
/// change's copy, name the new ones.
fn status_refs_in_sets(tx: &Transaction<'_>) -> Result<(), StorageError> {
    change_sets(tx, status_as_ref)
}

/// Each set of definitions the world keeps, read as JSON, changed by
/// `change` and kept again, and the world's keys naming sets, named for the
/// new ones.
fn change_sets(tx: &Transaction<'_>, change: fn(&mut Json)) -> Result<(), StorageError> {
    let keys: Vec<(String, String)> = {
        let mut query = tx
            .prepare(
                "SELECT key, value FROM world
                 WHERE key = 'definitions' OR key LIKE 'definitions.%' ORDER BY key",
            )
            .map_err(err)?;
        let rows = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)?
    };
    for (key, hash) in keys {
        let data: Vec<u8> = tx
            .query_row(
                "SELECT data FROM definition_sets WHERE hash = ?1",
                [&hash],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(data.as_slice())
            .read_to_string(&mut text)
            .map_err(|e| StorageError(format!("the definitions {hash} cannot be unpacked: {e}")))?;
        let mut json: Json = serde_json::from_str(&text).map_err(err)?;
        change(&mut json);
        let game: GameDefinition = serde_json::from_value(json)
            .map_err(|e| StorageError(format!("the definitions kept as `{key}`: {e}")))?;
        let hash = write_set(tx, &game)?;
        set_value(tx, &key, &hash)?;
    }
    Ok(())
}

/// An ending's and a prepared encounter's words, as text, each as the
/// expression which is that text.
fn words_as_expressions(json: &mut Json) {
    for (list, keys) in [
        ("endings", ["read_aloud", "notes", "rewards"]),
        ("encounters", ["read_aloud", "notes", "treasure"]),
    ] {
        let Some(Json::Array(items)) = json.get_mut(list) else {
            continue;
        };
        for item in items {
            for key in keys {
                if let Some(words) = item.get_mut(key)
                    && let Json::String(text) = words
                {
                    *words = serde_json::json!({ "kind": { "String": text } });
                }
            }
        }
    }
}

/// Each token's `light` anywhere in `json`, one block, made `lights`, a list
/// of that one (a sense's `light` is a flag, not a block, and is left as it is).
fn light_as_lights(json: &mut Json) {
    match json {
        Json::Object(object) => {
            if object.get("light").is_some_and(Json::is_object)
                && let Some(light) = object.remove("light")
            {
                object.insert("lights".into(), Json::Array(vec![light]));
            }
            object.values_mut().for_each(light_as_lights);
        }
        Json::Array(items) => items.iter_mut().for_each(light_as_lights),
        _ => {}
    }
}

/// Each `StartStatus` and `EndStatus` effect anywhere in `json` given its
/// status as a `StatusRef`.
fn status_as_ref(json: &mut Json) {
    match json {
        Json::Object(object) => {
            for (name, value) in object.iter_mut() {
                if matches!(name.as_str(), "StartStatus" | "EndStatus")
                    && let Some(effect) = value.as_object_mut()
                {
                    status_ref(effect);
                }
                status_as_ref(value);
            }
        }
        Json::Array(items) => items.iter_mut().for_each(status_as_ref),
        _ => {}
    }
}

/// One such effect's fields: `status` a name, or `status_from` an
/// expression.
fn status_ref(effect: &mut serde_json::Map<String, Json>) {
    let given = effect.remove("status_from");
    match (effect.get("status"), given) {
        (Some(Json::String(_)), None) => {
            if let Some(name) = effect.remove("status") {
                effect.insert("status".into(), serde_json::json!({ "Named": name }));
            }
        }
        (Some(Json::String(_)), Some(expression)) => {
            effect.insert("status".into(), serde_json::json!({ "Given": expression }));
        }
        _ => {}
    }
}

/// The definitions as layout 12 kept them: each item of a list such as
/// `actions` one row of that kind, in order, and each single value such as
/// the scenario one row.
fn read_rows(tx: &Transaction<'_>) -> Result<GameDefinition, StorageError> {
    let mut stmt = tx
        .prepare("SELECT kind, definition FROM definitions ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?;
    let mut object = serde_json::Map::new();
    // An empty list had no rows.
    for list in [
        "entity_types",
        "definitions",
        "events",
        "actions",
        "rules",
        "watchers",
        "roll_modifiers",
        "statuses",
        "functions",
        "procedures",
        "reactions",
        "panels",
        "views",
        "entities",
    ] {
        object.insert(list.into(), Json::Array(Vec::new()));
    }
    for row in rows {
        let (kind, text) = row.map_err(err)?;
        let value: Json = charming_rpg_dsl::from_json(&text).map_err(err)?;
        match kind.strip_suffix("[]") {
            Some(list) => {
                if let Some(Json::Array(items)) = object.get_mut(list) {
                    items.push(value);
                } else {
                    object.insert(list.into(), Json::Array(vec![value]));
                }
            }
            None => {
                object.insert(kind, value);
            }
        }
    }
    // Read as today's definitions, whose effects name their status as 15
    // does: the step to 15 comes later, and finds them done
    let mut json = Json::Object(object);
    status_as_ref(&mut json);
    serde_json::from_value(json)
        .map_err(|e| StorageError(format!("cannot read the stored definitions: {e}")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::status_as_ref;

    #[test]
    fn a_status_by_name_or_given_becomes_a_status_ref() {
        let mut json = json!({"effects": [
            {"kind": {"StartStatus": {"status": "poisoned", "target": 1}}},
            {"kind": {"EndStatus": {"status": "", "status_from": {"x": 2}, "target": 1}}},
            {"kind": {"Set": {"status": "left alone"}}},
        ]});
        status_as_ref(&mut json);
        assert_eq!(
            json,
            json!({"effects": [
                {"kind": {"StartStatus": {"status": {"Named": "poisoned"}, "target": 1}}},
                {"kind": {"EndStatus": {"status": {"Given": {"x": 2}}, "target": 1}}},
                {"kind": {"Set": {"status": "left alone"}}},
            ]})
        );
        // Run again, it changes nothing
        let again = json.clone();
        status_as_ref(&mut json);
        assert_eq!(json, again);
    }
}
