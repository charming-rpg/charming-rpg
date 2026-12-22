//! Gaining a level, revising one, and taking the last back (see Advancement in docs/engine/characters.md),
//! for a library character and for the character in a seat. Each starts a
//! draft which is an edit, worked out, finished and sent to the GM as any
//! edit is (see edits.rs).

use super::extract::{PathOf, Session};
use std::sync::Arc;

use axum::extract::State;
use axum::response::IntoResponse;

use super::ApiError;
use super::edits::{Start, start_on_character, start_on_seat};
use crate::worlds::Worlds;

/// A level by its number among those gained, from 1, as the API names it.
fn revising(level: usize) -> Result<Start, ApiError> {
    level
        .checked_sub(1)
        .map(Start::Revise)
        .ok_or_else(|| ApiError::bad_request("levels gained are numbered from 1"))
}

pub(super) async fn gain_on_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_character(worlds, user, id, Start::Gain).await
}

pub(super) async fn revise_on_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf((id, level)): PathOf<(String, usize)>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_character(worlds, user, id, revising(level)?).await
}

pub(super) async fn take_back_on_character(
    State(worlds): State<Arc<Worlds>>,
    PathOf(id): PathOf<String>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_character(worlds, user, id, Start::TakeBack).await
}

pub(super) async fn gain_on_seat(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, seat)): PathOf<(String, String)>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_seat(worlds, user, world, seat, Start::Gain).await
}

pub(super) async fn revise_on_seat(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, seat, level)): PathOf<(String, String, usize)>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_seat(worlds, user, world, seat, revising(level)?).await
}

pub(super) async fn take_back_on_seat(
    State(worlds): State<Arc<Worlds>>,
    PathOf((world, seat)): PathOf<(String, String)>,
    Session(user): Session,
) -> Result<impl IntoResponse, ApiError> {
    start_on_seat(worlds, user, world, seat, Start::TakeBack).await
}
