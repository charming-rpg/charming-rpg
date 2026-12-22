//! The stream of a user's own notices, about them rather than a world: a
//! session starting or ending in a world they belong to (see `GET
//! /me/events` in docs/API.md).

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::StreamExt;
use futures_util::stream;
use tokio::sync::broadcast::{self, error::RecvError};

use super::extract::Session;
use super::{ApiError, bearer};
use crate::notices::UserNotice;
use crate::worlds::Worlds;

/// How long a stream goes without asking again whether its session is
/// still good, which a stream with nothing to tell would not find out.
const RECHECK: Duration = Duration::from_secs(60);

/// What the stream needs between events.
struct Feed {
    worlds: Arc<Worlds>,
    token: String,
    receiver: broadcast::Receiver<UserNotice>,
    /// Its place among the user's open streams, given back as it ends.
    _place: crate::quotas::StreamPlace,
}

fn event(notice: &UserNotice) -> Event {
    Event::default()
        .event("notice")
        .json_data(notice)
        .unwrap_or_else(|e| Event::default().comment(format!("a notice could not be sent: {e}")))
}

/// The signed-in user's own notices, as Server Sent Events. A stream counts
/// among the user's open streams, as a world's does (see Limits for those
/// signed in in docs/server/api-server.md), and ends as its session does, or as the server
/// stops. Nothing missed while it was closed is sent again: the first
/// screen says which worlds are in session (see `GET /me`).
pub(super) async fn my_events(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    Session(user): Session,
) -> Result<Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let place = worlds
        .stream_place(&user)
        .ok_or_else(|| super::quotas::too_many_streams(&worlds))?;
    let feed = Feed {
        receiver: worlds.subscribe_user(&user.id),
        token: bearer(&headers).unwrap_or_default().to_string(),
        worlds,
        _place: place,
    };
    let stream = stream::unfold(feed, |mut feed| async move {
        loop {
            let next = tokio::select! {
                next = feed.receiver.recv() => next,
                () = feed.worlds.until_stopping() => return None,
                () = tokio::time::sleep(RECHECK) => {
                    feed.worlds.session(&feed.token)?;
                    continue;
                }
            };
            match next {
                Ok(notice) => {
                    // Not told what a session which has run out may not hear
                    feed.worlds.session(&feed.token)?;
                    return Some((Ok(event(&notice)), feed));
                }
                // Too far behind to say what it missed: the first screen
                // reads again
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    });
    let opened = stream::once(async { Ok(Event::default().comment("listening")) });
    Ok(Sse::new(opened.chain(stream)).keep_alive(KeepAlive::default()))
}
