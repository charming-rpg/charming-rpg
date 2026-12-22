//! The engine's previews on a map, `maps.wasm`: where an action can reach,
//! what an area takes in, the cells it may choose, what a move warns of,
//! and distances (see Map previews in docs/page/maps.md). It runs
//! `charming_rpg_engine::previews`, which is what the server runs, so a preview
//! cannot disagree with the rules. Of a map it holds only what
//! `GET /maps/{map}` sent, so it cannot be told what its player may not
//! know, and it needs no rules of the game: the map carries what its
//! previews read.

use std::cell::RefCell;

use super::{answer, with_input};
use charming_rpg_engine::previews::{Plan, StandIn};
use charming_rpg_engine::world::EntityId;
use charming_rpg_engine::{At, GridModel, MapModel, Place, reach_model};
use serde::{Deserialize, Serialize};
use serde_json::Value;

thread_local! {
    /// The map given by `load_map`.
    static MAP: RefCell<Option<MapModel>> = const { RefCell::new(None) };
}

/// What is asked of a map: the entity and action, with the `plan` the action
/// came with, for `reach`, `area` and `choices`, and `at` for `area`.
#[derive(Deserialize)]
pub struct MapAsked {
    pub entity: EntityId,
    pub action: String,
    pub plan: Plan,
    pub at: Option<At>,
}

/// What the module says of a map, or `None` if there is nothing to say.
type Said<T> = Result<Option<T>, String>;

/// As JSON.
fn value<T: Serialize>(answer: Option<T>) -> Said<Value> {
    answer
        .map(|a| serde_json::to_value(a).map_err(|e| e.to_string()))
        .transpose()
}

/// What `GET /maps/{map}/reach` says, worked out here.
pub fn reach_on(map: &MapModel, json: &str) -> Said<Value> {
    let asked: MapAsked = charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())?;
    let stand_in = StandIn::new(map, Some(&asked.plan), Some(asked.entity));
    let reach = stand_in.reach(map, &asked.plan).map_err(|e| e.message)?;
    let step = match map.grid {
        GridModel::Measured { step, .. } => Some(step),
        _ => None,
    };
    value(reach.map(|r| reach_model(asked.entity, &asked.action, &r, step)))
}

/// What `POST /maps/{map}/area` says, worked out here.
pub fn area_on(map: &MapModel, json: &str) -> Said<Value> {
    let asked: MapAsked = charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())?;
    let at = asked.at.ok_or("this needs `at`")?;
    let stand_in = StandIn::new(map, Some(&asked.plan), Some(asked.entity));
    value(stand_in.area(&asked.plan, at.0).map_err(|e| e.message)?)
}

/// What `GET /maps/{map}/choices` says, worked out here.
pub fn choices_on(map: &MapModel, json: &str) -> Said<Value> {
    let asked: MapAsked = charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())?;
    let stand_in = StandIn::new(map, Some(&asked.plan), Some(asked.entity));
    let cells = stand_in.choices(&asked.plan).map_err(|e| e.message)?;
    Ok(cells.map(|c| {
        let cells: Vec<At> = c.into_iter().map(At).collect();
        serde_json::json!({ "cells": cells })
    }))
}

/// What `check` of `POST /maps/{map}/free-move` warns of, worked out here. A
/// client adds why the action cannot be taken, if it cannot.
pub fn warnings_on(map: &MapModel, json: &str) -> Said<Value> {
    let asked: MapAsked = charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())?;
    let at = asked.at.ok_or("this needs `at`")?;
    let stand_in = StandIn::new(map, Some(&asked.plan), Some(asked.entity));
    value(
        stand_in
            .warnings(map, &asked.plan, at.0)
            .map_err(|e| e.message)?,
    )
}

/// What `GET /maps/{map}/measure` says, worked out here: `places` is a list
/// of points and entity ids.
pub fn measure_on(map: &MapModel, json: &str) -> Said<Value> {
    let places: Vec<Place> = charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())?;
    value(map.measure(&places))
}

/// Gives the module the map to work on: the answer to `GET /maps/{map}`, and
/// nothing else. 1 if it could be read, otherwise 0.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load_map(ptr: *mut u8, len: usize) -> u32 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| {
        let map = unsafe { with_input(ptr, len, |text| charming_rpg_dsl::from_json(text).ok()) }
            .flatten();
        let ok = map.is_some();
        MAP.with(|m| *m.borrow_mut() = map);
        u32::from(ok)
    })
}

/// Asks the map something, for `null` if it cannot be worked out, which sends
/// the page to the server.
unsafe fn on_map<R: Serialize>(
    ptr: *mut u8,
    len: usize,
    ask: impl FnOnce(&MapModel, &str) -> Said<R>,
) -> *mut u8 {
    let found = unsafe {
        with_input(ptr, len, |text| {
            MAP.with(|m| ask(m.borrow().as_ref()?, text).ok().flatten())
        })
    };
    let json = found
        .flatten()
        .and_then(|a| serde_json::to_string(&a).ok())
        .unwrap_or_else(|| "null".into());
    answer(&json)
}

/// See `reach_on`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reach(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| unsafe { on_map(ptr, len, reach_on) })
}

/// See `area_on`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn area(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| unsafe { on_map(ptr, len, area_on) })
}

/// See `choices_on`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn choices(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| unsafe { on_map(ptr, len, choices_on) })
}

/// See `warnings_on`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn warnings(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| unsafe { on_map(ptr, len, warnings_on) })
}

/// See `measure_on`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn measure(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| unsafe { on_map(ptr, len, measure_on) })
}
