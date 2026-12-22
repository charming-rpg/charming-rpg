//! The HTTP API, under `/api/v1` (see Charming API in docs/API.md and
//! docs/API.md). Requests and answers are JSON. Each request to a world is
//! run by the world's worker, in turn with every other request to it.
//!
//! An action or answer the game refuses is not an HTTP error: it is a normal
//! answer, with the outcome `rejected`, and it is on the Timeline. HTTP
//! errors are for requests which are not right, e.g. an unknown world, and
//! carry `{"error": "..."}` saying what to do.

mod account;
mod agreements;
mod archive_characters;
mod archive_worlds;
mod archives;
mod around;
mod asking;
mod asks;
mod assets;
mod builder;
mod chances;
mod chapters;
mod characters;
mod cookies;
mod designs;
mod discord;
mod drafts;
mod edits;
mod endings;
mod errors;
mod extract;
mod given;
mod gm_edits;
mod graph;
mod json;
mod layers;
mod layout;
mod levels;
mod library;
mod limits;
mod maps;
mod members;
mod mine;
mod offers;
mod play;
mod players;
mod pools;
mod quotas;
mod ready;
mod recipes;
mod records;
mod replays;
pub(crate) use replays::KEPT_FILE;
pub(crate) use things::Own;
mod removal;
mod routes;
mod running;
mod safety;
mod sessions;
mod sheets;
mod sound;
mod tables;
mod telemetry;
mod things;
mod tilesets;
mod turns;
mod users;
mod welcome;
mod worlds;

use around::{
    api_version_header, authority_of, refuse_bodies_without_a_token, refuse_while_stopping,
    security_headers,
};
use asking::{
    NAMED_SEAT, Seat, TOKEN_HOLDER, acting, as_seat, authorise, authorise_keeper, bearer,
    no_sign_in, owner_only, role_of, seat_by_key, seat_key_of, seat_keys, seat_named, seat_of,
    seated, server_access, sign_in, signed_in, viewer_of, with_sign_in,
};
pub use errors::ApiError;
use json::{Answer, Body, Json, Sent, read_body};
pub use records::{TEXT_NUMBERS, entry_json};
pub use routes::router;
use running::{
    as_asked, asker_is_gm, blocking, doing_or_reading, on_world, read_world, read_world_through,
};

/// What a member with no name is called where others read it, rather than
/// by their provider's id.
const NO_NAME: &str = "a player with no name";

/// An answer made by hand, with every field which has no value left out, as
/// no answer has `null` (see Missing in docs/API.md). A `null` in a list is
/// kept, as its place says something.
fn no_nulls(mut value: serde_json::Value) -> serde_json::Value {
    fn strip(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                fields.retain(|_, v| !v.is_null());
                fields.values_mut().for_each(strip);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut value);
    value
}

/// The most Timeline entries sent at once.
pub const TIMELINE_PAGE_LIMIT: usize = 1000;
const TIMELINE_PAGE: usize = 100;
