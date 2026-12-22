//! What a world file stores, kept in step with `SCHEMA_VERSION` (see Old
//! worlds in docs/engine/worlds.md). The layout version must rise when what is stored
//! changes, or a world made before the change fails to open with a serde
//! error instead of being refused. This test finds every game system and
//! scenario in `content/` and `web-tests/content/`, and in `tests/layout/content/`,
//! which is the engine's own game for what no other content uses,
//! plays a little of each into a world file, and lists the shape of
//! everything stored: the definitions, the world and the Timeline's entries,
//! and the tables they are kept in. The list is kept in
//! `tests/layout/v<version>.txt`; a different list needs a new version.
//!
//! The shape is taken as serde writes the values. Each line is a slot, where
//! a value is kept, and what is kept there: a plain value's kind, or the name
//! of a struct or an enum's variant. A struct's fields are `Struct.field`,
//! `[]` is a list's items and `.*` a map's values. A map's keys are data, such
//! as an attribute's name, so they are never said; a struct's fields are
//! names, which is what a change of layout is. What is left out when empty,
//! or is an enum variant no content uses, is not seen, and a flattened
//! struct's fields are seen as a map's.
//! Fields which only some content uses, and which the engine leaves out when
//! empty (e.g. `held_from`, `due` and an origin's `source`), are given a value
//! on purpose, so the list does not lose them as content changes.
//!
//! To write the list again: `CHARMING_WRITE_LAYOUT=1 cargo test -p
//! charming-rpg-storage --test layout`.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use charming_rpg_engine::Game;
use charming_rpg_engine::storage::FixedClock;
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Attending, Cover, Edit, Here, SeatChange};
use charming_rpg_storage::{SCHEMA_VERSION, SqliteStorage};
use serde::ser::{self, Serialize};

#[derive(Debug)]
struct Never(String);

impl fmt::Display for Never {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Never {}

impl ser::Error for Never {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Never(message.to_string())
    }
}

/// Writes the shape of what it is given into `out`, one line for each place
/// a value is kept (its slot) and what is kept there: a plain value's kind,
/// or the name of the struct or enum variant. A struct's fields are the
/// slots `Struct.field`, so a type which holds itself is told once.
struct Walk<'a> {
    out: &'a RefCell<BTreeSet<String>>,
    slot: String,
}

impl<'a> Walk<'a> {
    fn slot(&self, slot: String) -> Walk<'a> {
        Walk {
            out: self.out,
            slot,
        }
    }

    /// Says what is kept here.
    fn says(&self, what: &str) {
        self.out
            .borrow_mut()
            .insert(format!("{}: {what}", self.slot));
    }

    fn leaf(self, kind: &str) -> Result<(), Never> {
        self.says(kind);
        Ok(())
    }

    /// The same slot, for the items of a list.
    fn same(&self) -> Walk<'a> {
        self.slot(self.slot.clone())
    }

    fn field(&self, key: &str) -> Walk<'a> {
        self.slot(format!("{}.{key}", self.slot))
    }
}

impl<'a> ser::Serializer for Walk<'a> {
    type Ok = ();
    type Error = Never;
    type SerializeSeq = Walk<'a>;
    type SerializeTuple = Walk<'a>;
    type SerializeTupleStruct = Walk<'a>;
    type SerializeTupleVariant = Walk<'a>;
    type SerializeMap = Walk<'a>;
    type SerializeStruct = Walk<'a>;
    type SerializeStructVariant = Walk<'a>;

    fn serialize_bool(self, _: bool) -> Result<(), Never> {
        self.leaf("bool")
    }
    fn serialize_i8(self, _: i8) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_i16(self, _: i16) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_i32(self, _: i32) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_i64(self, _: i64) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_u8(self, _: u8) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_u16(self, _: u16) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_u32(self, _: u32) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_u64(self, _: u64) -> Result<(), Never> {
        self.leaf("number")
    }
    fn serialize_f32(self, _: f32) -> Result<(), Never> {
        self.leaf("float")
    }
    fn serialize_f64(self, _: f64) -> Result<(), Never> {
        self.leaf("float")
    }
    fn serialize_char(self, _: char) -> Result<(), Never> {
        self.leaf("text")
    }
    fn serialize_str(self, _: &str) -> Result<(), Never> {
        self.leaf("text")
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<(), Never> {
        self.leaf("bytes")
    }
    // A value which is not there says nothing, as which are left out is the
    // content's choice.
    fn serialize_none(self) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), Never> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Never> {
        self.leaf("unit")
    }
    fn serialize_unit_struct(self, name: &'static str) -> Result<(), Never> {
        self.leaf(name)
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), Never> {
        self.leaf(&format!("{name}::{variant}"))
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Never> {
        self.says(name);
        value.serialize(self.slot(format!("{name}.0")))
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Never> {
        self.says(&format!("{name}::{variant}"));
        value.serialize(self.slot(format!("{name}::{variant}")))
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Walk<'a>, Never> {
        self.says("list");
        Ok(self.slot(format!("{}[]", self.slot)))
    }
    fn serialize_tuple(self, _: usize) -> Result<Walk<'a>, Never> {
        self.says("tuple");
        Ok(self.slot(format!("{}[]", self.slot)))
    }
    fn serialize_tuple_struct(self, name: &'static str, _: usize) -> Result<Walk<'a>, Never> {
        self.says(name);
        Ok(self.slot(format!("{name}[]")))
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Walk<'a>, Never> {
        self.says(&format!("{name}::{variant}"));
        Ok(self.slot(format!("{name}::{variant}[]")))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Walk<'a>, Never> {
        self.says("map");
        Ok(self.slot(format!("{}.*", self.slot)))
    }
    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Walk<'a>, Never> {
        self.says(name);
        Ok(self.slot(name.to_string()))
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Walk<'a>, Never> {
        self.says(&format!("{name}::{variant}"));
        Ok(self.slot(format!("{name}::{variant}")))
    }
}

impl ser::SerializeSeq for Walk<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Never> {
        value.serialize(self.same())
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

impl ser::SerializeTuple for Walk<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Never> {
        value.serialize(self.same())
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

impl ser::SerializeTupleStruct for Walk<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Never> {
        value.serialize(self.same())
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

impl ser::SerializeTupleVariant for Walk<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Never> {
        value.serialize(self.same())
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

impl ser::SerializeMap for Walk<'_> {
    type Ok = ();
    type Error = Never;
    // The keys are data, so say nothing of them.
    fn serialize_key<T: ?Sized + Serialize>(&mut self, _: &T) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Never> {
        value.serialize(self.same())
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

impl ser::SerializeStruct for Walk<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Never> {
        value.serialize(self.field(key))
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

impl ser::SerializeStructVariant for Walk<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Never> {
        value.serialize(self.field(key))
    }
    fn end(self) -> Result<(), Never> {
        Ok(())
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each scenario under `base`, with the game system it names, as the two
/// directories to load (as `scripts/check-content.sh` pairs them).
fn games(base: &Path) -> Vec<(PathBuf, PathBuf)> {
    let list = |dir: &str| -> Vec<PathBuf> {
        let Ok(read) = std::fs::read_dir(base.join(dir)) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = read.map(|e| e.unwrap().path()).collect();
        found.sort();
        found
    };
    let systems: Vec<(String, PathBuf)> = list("systems")
        .into_iter()
        .filter_map(|dir| {
            let text = std::fs::read_to_string(dir.join("system.charmrpg")).ok()?;
            let name = text.lines().find_map(|l| {
                let rest = l.strip_prefix("system \"")?;
                Some(rest.split('"').next()?.to_string())
            })?;
            Some((name, dir))
        })
        .collect();
    let mut pairs = Vec::new();
    for scenario in list("scenarios") {
        let Ok(text) = std::fs::read_to_string(scenario.join("scenario.charmrpg")) else {
            continue;
        };
        let named = text.lines().find_map(|l| {
            let rest = l
                .trim()
                .strip_prefix("system")?
                .trim_start()
                .strip_prefix('=')?;
            Some(rest.trim().trim_matches('"').to_string())
        });
        if let Some((_, system)) = systems.iter().find(|(n, _)| Some(n) == named.as_ref()) {
            pairs.push((system.clone(), scenario));
        }
    }
    pairs
}

/// Each Content Layer under `base`, with a game to play it in: over the
/// scenario it names, or else under the first scenario on its game system.
fn layered(
    base: &Path,
    games: &[(PathBuf, PathBuf)],
) -> Vec<(PathBuf, PathBuf, charming_rpg_dsl::Layers)> {
    let Ok(read) = std::fs::read_dir(base.join("layers")) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = read.map(|e| e.unwrap().path()).collect();
    dirs.sort();
    let value = |text: &str, key: &str| {
        text.lines().find_map(|l| {
            let rest = l.trim().strip_prefix(key)?.trim_start().strip_prefix('=')?;
            Some(rest.trim().trim_matches('"').to_string())
        })
    };
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(text) = std::fs::read_to_string(dir.join("layer.charmrpg")) else {
            continue;
        };
        let system = value(&text, "system");
        let scenario = value(&text, "scenario");
        let named = |path: &Path, file: &str, key: &str| {
            std::fs::read_to_string(path.join(file)).ok().and_then(|t| {
                t.lines()
                    .find_map(|l| Some(l.strip_prefix(key)?.split('"').next()?.to_string()))
            })
        };
        let game = games.iter().find(|(s, sc)| {
            named(s, "system.charmrpg", "system \"") == system
                && scenario.as_ref().is_none_or(|want| {
                    named(sc, "scenario.charmrpg", "scenario \"").as_ref() == Some(want)
                })
        });
        if let Some((s, sc)) = game {
            let layers = if scenario.is_some() {
                charming_rpg_dsl::Layers {
                    under: Vec::new(),
                    over: vec![dir],
                }
            } else {
                charming_rpg_dsl::Layers {
                    under: vec![dir],
                    over: Vec::new(),
                }
            };
            out.push((s.clone(), sc.clone(), layers));
        }
    }
    out
}

/// What is left out when empty and no play reaches, given a value: who came
/// to a session, and a seat set aside (see Attendance and A seat set aside
/// in docs/engine/seats.md).
fn seen_once(game: &mut Game<SqliteStorage>) {
    let Some(seat) = game.all_seats().last().copied() else {
        return;
    };
    let came = Attending {
        member: "m".to_string(),
        here: Here::Away,
        seat: Some(seat),
        covered: Some(Cover::Gm),
    };
    let _ = game.start_session_run_by(vec![came], vec!["gm".to_string()]);
    let change = SeatChange::Aside;
    let _ = game.edit(
        Edit::Seat {
            entity: seat,
            change,
        },
        None,
    );
}

/// Plays `steps` inputs, as a table might, taking what is offered and
/// answering what waits, with now and then an edit or an undo, so what is
/// stored is varied. What a game refuses is no matter here.
fn play(game: &mut Game<SqliteStorage>, steps: usize) {
    for step in 0..steps {
        if game.world().ended.is_some() {
            return;
        }
        if step % 9 == 8 {
            let undoable = game.undoable().unwrap_or_default();
            if let Some(last) = undoable.first() {
                let _ = game.undo(last.tick);
                continue;
            }
        }
        if step % 6 == 5 && game.waiting().is_none() {
            let seats = game.played();
            if let Some(seat) = seats.first().copied() {
                let edit = Edit::Rename {
                    entity: seat,
                    name: format!("Renamed at {step}"),
                };
                let _ = game.edit(edit, Some("to see it stored".to_string()));
            }
            continue;
        }
        if let Some(prompt) = game.prompt().cloned() {
            let id = game.prompt_id().unwrap();
            let _ = if !prompt.dice.is_empty() {
                game.roll_by_generator(id, Answerer::Player)
            } else {
                let by = if prompt.gm {
                    Answerer::Gm
                } else {
                    Answerer::Player
                };
                game.answer(true, by)
            };
            continue;
        }
        if game.time_request().is_some() {
            let _ = game.approve_time();
            continue;
        }
        let seats = game.played();
        let Some(seat) = seats.get(step % seats.len().max(1)).copied() else {
            return;
        };
        let options: Vec<_> = game
            .actions_for(seat)
            .into_iter()
            .filter(|o| o.wants.is_empty())
            .collect();
        if let Some(option) = options.get((step * 7) % options.len().max(1)) {
            let _ = game.submit_as(Some(seat), &option.action, &option.inputs, Answerer::Player);
        }
    }
}

/// Plays one game, each way its GM may run (see below), and gives the shape
/// of what was stored and how many worlds were played.
fn play_one(
    system: &Path,
    scenario: &Path,
    layers: &charming_rpg_dsl::Layers,
) -> (BTreeSet<String>, usize) {
    let out = RefCell::new(BTreeSet::new());
    let mut played = 0;
    let defs = charming_rpg_dsl::load_game_with(system, scenario, layers)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    // Each game as its scenario starts it, and a game with a
    // manual GM again with an automatic one, which answers its
    // requests for time as they come, as the table's GM stands in
    // for in the tests, so what that stores is seen as well
    let manual = defs.scenario.gm == charming_rpg_dsl::model::GmMode::Manual;
    for automatic in [false, true] {
        if automatic && !manual {
            continue;
        }
        let mut game = Game::create_seeded(
            defs.clone(),
            SqliteStorage::in_memory().unwrap(),
            Box::new(FixedClock(0)),
            7,
        )
        .unwrap();
        if automatic {
            let mode = charming_rpg_dsl::model::GmMode::Auto;
            let _ = game.edit(Edit::Gm { mode }, None);
        }
        play(&mut game, 40);
        seen_once(&mut game);
        let walk = |name: &str| Walk {
            out: &out,
            slot: name.to_string(),
        };
        game.definition().serialize(walk("definitions")).unwrap();
        game.world().serialize(walk("world")).unwrap();
        for entry in game.timeline().unwrap().iter() {
            entry.kind.serialize(walk("timeline")).unwrap();
        }
        played += 1;
    }
    (out.into_inner(), played)
}

/// The shape of what a world file stores, one line each, in order.
fn layout() -> Vec<String> {
    let out = RefCell::new(BTreeSet::new());
    let bases = vec![
        root().join("content"),
        root().join("web-tests/content"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/layout/content"),
    ];
    let mut played = 0;
    // Each game as it is, then each layer in a game (see Content Layers
    // in docs/dsl/content-layers.md)
    let mut all: Vec<(PathBuf, PathBuf, charming_rpg_dsl::Layers)> = Vec::new();
    for base in bases {
        let pairs = games(&base);
        all.extend(
            pairs
                .iter()
                .map(|(s, sc)| (s.clone(), sc.clone(), charming_rpg_dsl::Layers::default())),
        );
        all.extend(layered(&base, &pairs));
    }
    // Each game on a thread of its own, as they take a minute one after
    // another. Each finds its lines in a set, and the sets are merged in
    // order, so what is found is the same whichever finishes first.
    let found: Vec<(BTreeSet<String>, usize)> = std::thread::scope(|scope| {
        let threads: Vec<_> = all
            .iter()
            .map(|(system, scenario, layers)| {
                std::thread::Builder::new()
                    .stack_size(16 << 20)
                    .spawn_scoped(scope, move || play_one(system, scenario, layers))
                    .unwrap()
            })
            .collect();
        threads
            .into_iter()
            .map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    for (lines, count) in found {
        out.borrow_mut().extend(lines);
        played += count;
    }
    assert!(played > 10, "only {played} games were found to play");
    // What a sample of play may not store, as content comes and goes: a
    // value for each field the engine leaves out when it is empty and no
    // content may use, made on purpose, so a later change to it is caught.
    let walk = |name: &str| Walk {
        out: &out,
        slot: name.to_string(),
    };
    let kind = |value: serde_json::Value| -> charming_rpg_engine::timeline::EntryKind {
        serde_json::from_value(value).unwrap()
    };
    for entry in [
        serde_json::json!({"AttributeChanged": {"attribute": "LIF", "before": {"Number": "1"}, "after": {"Number": "2"}, "logged": false, "held_from": "3"}}),
        serde_json::json!({"StatusStarted": {"status": "s", "instance": 1, "stored": {}, "due": 10}}),
        serde_json::json!({"StatusEnded": {"status": "s", "instance": 1, "how": "ungiven", "stored": {}}}),
        // What a game which asks for time on purpose no longer halts for
        serde_json::json!({"Halted": {"reason": "the automatic GM stopped"}}),
        serde_json::json!({"TimeAnswered": {"answer": "Held", "amount": 101}}),
        // What a sample of play reached before a rest's benefits came at its
        // end, which play no longer reaches by chance
        serde_json::json!({"RollChanged": {"roll": "r", "step": {"kind": "outcome", "source": "s", "detail": "d"}, "total": "1"}}),
        serde_json::json!({"SustainEnded": {"sustain": "s", "source": 1, "use": 2, "how": "Full"}}),
        serde_json::json!({"UseRecovered": {"ability": "a", "instance": 1, "left": 1}}),
        // A spell prepared, which play no longer reaches by chance, as a fifth edition game
        // holds it to a Long Rest
        serde_json::json!({"AbilityReadied": {"ability": "a", "instance": 1, "ready": true}}),
        // What a sample of play does not reach by chance: a status which ended
        // as its charges were used, a `let` value which is nothing, and a
        // tick abandoned at a Prompt, as it starts an action
        serde_json::json!({"StatusEnded": {"status": "s", "instance": 1, "how": "used", "stored": {}}}),
        serde_json::json!({"Value": {"name": "n", "value": "Null", "reads": []}}),
        serde_json::json!({"Abandoned": {"start": {"Action": {"action": "a", "inputs": {}, "actor": 1, "by": "Player"}}, "secret": false}}),
        // A cancelled event and a withdrawn request, which no content played here reaches
        serde_json::json!({"Unscheduled": {"event": "e", "due": 1}}),
        serde_json::json!({"TimeAnswered": {"answer": "Withdrawn", "amount": 1}}),
        // Sites and walking together, which only some content reaches
        serde_json::json!({"Walk": {"path": [[1, 1]], "forced": false, "with": [2], "left_out": [3]}}),
        serde_json::json!({"SiteEntered": {"map": 1, "site": "s", "to": 2, "with": [3]}}),
        serde_json::json!({"SiteLeft": {"map": 1, "site": "s", "from": 2, "with": [3]}}),
        serde_json::json!({"SiteFound": {"map": 1, "site": "s", "group": "g"}}),
        serde_json::json!({"Edited": {"edit": {"Site": {"map": 1, "site": "s", "change": {"Add": {"at": [1, 1], "to": 2, "icon": "town", "label": "L", "note": "N", "found": true, "visible": false}}}}, "secret": false}}),
        serde_json::json!({"Edited": {"edit": {"Site": {"map": 1, "site": "s", "change": {"Move": {"at": [1, 1]}}}}, "secret": false}}),
        serde_json::json!({"Edited": {"edit": {"Site": {"map": 1, "site": "s", "change": {"Found": {"found": true}}}}, "secret": false}}),
        serde_json::json!({"Edited": {"edit": {"Site": {"map": 1, "site": "s", "change": {"Show": {"visible": true}}}}, "secret": false}}),
        serde_json::json!({"Edited": {"edit": {"Site": {"map": 1, "site": "s", "change": "Remove"}}, "secret": false}}),
    ] {
        kind(entry).serialize(walk("timeline")).unwrap();
    }
    let request: charming_rpg_engine::world::TimeRequest =
        serde_json::from_value(serde_json::json!({
            "amount": 4800, "cause": 1, "long": true,
            "reasons": [[{"Named": [2, "Brannoc"]}, {"Text": " rests"}]],
            "asks": [{"amount": 4800, "reason": [{"Text": "a rest"}], "asked_by": 2, "cause": 1,
                      "long": true, "round": false, "key": {"String": "rest"}}],
        }))
        .unwrap();
    request.serialize(walk("Time.request")).unwrap();
    let instance: charming_rpg_engine::world::Instance =
        serde_json::from_value(serde_json::json!({
            "id": 1, "status": "s", "target": 2, "source": 3, "due": 10,
        }))
        .unwrap();
    instance.serialize(walk("World.instances[]")).unwrap();
    let origin: charming_rpg_engine::world::Origin = serde_json::from_value(serde_json::json!({
        "id": 1, "kind": "action", "actor": 2, "action": "a", "source": 3,
    }))
    .unwrap();
    origin.serialize(walk("World.origins.*")).unwrap();
    let site: charming_rpg_dsl::model::SiteDef = serde_json::from_value(serde_json::json!({
        "name": "s", "at": [1, 1], "to": "town", "to_entity": 2, "icon": "town",
        "label": "L", "note": "N", "found": true, "visible": false,
    }))
    .unwrap();
    site.serialize(walk("MapDef.sites[]")).unwrap();
    // A walk with companions, which only some content writes
    let e = |kind| charming_rpg_dsl::expr::Expr::new(kind, None);
    let walking = charming_rpg_dsl::model::WalkDef {
        entity: e(charming_rpg_dsl::expr::ExprKind::Var("self".into())),
        path: e(charming_rpg_dsl::expr::ExprKind::Array(Vec::new())),
        forced: None,
        spends: None,
        cost: None,
        then: None,
        with: Some(e(charming_rpg_dsl::expr::ExprKind::Array(Vec::new()))),
    };
    walking.serialize(walk("EffectKind::Walk")).unwrap();
    let found: std::collections::BTreeMap<String, BTreeSet<String>> =
        [("g".to_string(), ["s".to_string()].into())].into();
    found.serialize(walk("Map.found")).unwrap();
    let came_in_by: std::collections::BTreeMap<
        charming_rpg_engine::world::EntityId,
        (charming_rpg_engine::world::EntityId, String),
    > = [(
        charming_rpg_engine::world::EntityId(1),
        (charming_rpg_engine::world::EntityId(2), "s".to_string()),
    )]
    .into();
    came_in_by.serialize(walk("World.came_in_by")).unwrap();
    // The prepared encounters which began a fight, and the one which ended
    // last, which no content played here ends
    let run = serde_json::json!({"name": "n", "leave_out": ["c"], "counts": {"c": 2}});
    let runs: Vec<charming_rpg_engine::world::PreparedRun> =
        serde_json::from_value(serde_json::json!([run])).unwrap();
    runs.serialize(walk("World.last_encounter")).unwrap();
    let turns: charming_rpg_engine::world::Turns = serde_json::from_value(serde_json::json!({
        "slots": [], "participants": [], "current": 0, "acted": [], "actions": 0,
        "prepared": [run],
    }))
    .unwrap();
    turns.serialize(walk("Time.turns")).unwrap();
    // An event scheduled with a key, which `unschedule` cancels by
    let scheduled: charming_rpg_engine::world::Scheduled =
        serde_json::from_value(serde_json::json!({
            "due": 1, "event": "e", "args": {}, "cause": 1, "key": {"String": "k"},
        }))
        .unwrap();
    scheduled.serialize(walk("Time.queue[]")).unwrap();
    // The tables the world is kept in, as the file made them, which it
    // does as its world is stored.
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("world.db");
    let defs = charming_rpg_dsl::load_game(
        &root().join("content/systems/uugh"),
        &root().join("content/scenarios/morning_bonk"),
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    drop(
        Game::create_seeded(
            defs,
            SqliteStorage::create_file(&path).unwrap(),
            Box::new(FixedClock(0)),
            7,
        )
        .unwrap(),
    );
    let conn = rusqlite::Connection::open(&path).unwrap();
    let mut tables = conn
        .prepare("SELECT sql FROM sqlite_master WHERE type = 'table' AND name IN ('definition_sets', 'entities', 'timeline', 'world')")
        .unwrap();
    let sql: Vec<String> = tables
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    drop(tables);
    drop(conn);
    let mut lines: Vec<String> = out.into_inner().into_iter().collect();
    for table in sql {
        lines.push(format!(
            "table: {}",
            table.split_whitespace().collect::<Vec<_>>().join(" ")
        ));
    }
    lines.sort();
    lines
}

#[test]
fn what_a_world_stores_is_kept_in_step_with_the_layout_version() {
    let lines = layout();
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/layout")
        .join(format!("v{SCHEMA_VERSION}.txt"));
    let now = lines.join("\n") + "\n";
    if std::env::var_os("CHARMING_WRITE_LAYOUT").is_some() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, now).unwrap();
        return;
    }
    let Ok(kept) = std::fs::read_to_string(&file) else {
        panic!(
            "There is no record of the layout of version {SCHEMA_VERSION}, {}. \
             If SCHEMA_VERSION has just risen, write it with: \
             CHARMING_WRITE_LAYOUT=1 cargo test -p charming-rpg-storage --test layout",
            file.display()
        );
    };
    if kept == now {
        return;
    }
    let before: BTreeSet<&str> = kept.lines().collect();
    let after: BTreeSet<&str> = now.lines().collect();
    let added: Vec<&&str> = after.difference(&before).collect();
    let removed: Vec<&&str> = before.difference(&after).collect();
    panic!(
        "What a world file stores has changed, and SCHEMA_VERSION ({SCHEMA_VERSION}) has not \
         risen, so a world made before the change would fail to open with a serde error \
         instead of being upgraded as it opens.\n\
         Added: {added:#?}\nRemoved: {removed:#?}\n\
         Raise SCHEMA_VERSION in crates/charming-rpg-storage/src/lib.rs, add a step from the \
         version before to crates/charming-rpg-storage/src/upgrade.rs, then write the new \
         layout with: CHARMING_WRITE_LAYOUT=1 cargo test -p charming-rpg-storage --test layout\n\
         (If only new content now uses a path the layout already had, write the file again \
         and leave the version.) See Old worlds in docs/engine/worlds.md."
    );
}
