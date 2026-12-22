//! Running a request's work: away from the async runtime, and on a world by
//! its worker.

use std::sync::Arc;

use axum::response::Response;
use charming_rpg_engine::Game;
use charming_rpg_storage::{Role, SqliteStorage};

use crate::worker::Asker;
use crate::worlds::Worlds;

use super::{ApiError, bearer, limits};

/// Runs blocking work, e.g. loading content, away from the async runtime.
pub(super) async fn blocking<R: Send + 'static>(
    f: impl FnOnce() -> Result<R, ApiError> + Send + 'static,
) -> Result<R, ApiError> {
    let span = tracing::Span::current();
    tokio::task::spawn_blocking(move || span.in_scope(f))
        .await
        .map_err(|e| ApiError::failed(format!("the request stopped before it was answered: {e}")))?
}

tokio::task_local! {
    /// Whether the request may do something, as all but a `GET` may.
    static DOING: bool;
    /// Who sends the request, for a world's places: their token, and
    /// whether they are the GM, which `authorise` finds out.
    static ASKER: std::cell::RefCell<Option<Asker>>;
}

/// Says for `on_world` whether a request may do something: a `GET` only
/// reads, and adds nothing to the Timeline (see Reading changes nothing in
/// docs/API.md).
pub(super) async fn doing_or_reading(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let doing = !matches!(
        *request.method(),
        axum::http::Method::GET | axum::http::Method::HEAD
    );
    let asker = bearer(request.headers()).map(|token| Asker {
        key: token.to_string(),
        gm: false,
    });
    ASKER
        .scope(
            std::cell::RefCell::new(asker),
            DOING.scope(doing, next.run(request)),
        )
        .await
}

/// Says the request comes from the GM, whose places in a world are their
/// own (see `Asker`).
pub(super) fn asker_is_gm(role: Role) {
    let _ = ASKER.try_with(|a| {
        if let Some(asker) = a.borrow_mut().as_mut() {
            asker.gm = role == Role::Gm;
        }
    });
}

/// Runs `work` as the request which started it asked, with who asked and
/// whether it may do something, which a task of its own does not carry.
pub(super) fn as_asked<F: std::future::Future + Send + 'static>(
    work: F,
) -> impl std::future::Future<Output = F::Output> + Send + 'static {
    let doing = DOING.try_with(|d| *d).unwrap_or(false);
    let asker = ASKER.try_with(|a| a.borrow().clone()).unwrap_or(None);
    ASKER.scope(std::cell::RefCell::new(asker), DOING.scope(doing, work))
}

/// Runs `f` on a world, by its worker. A blocking thread is held only to
/// send it, which may open the world; its answer is waited for without one,
/// so requests waiting on a slow world hold up no other.
///
/// A request which may do something first records the errors views found
/// in the world as it is, which reading them did not (see Errors while
/// running in docs/engine/ticks.md).
pub(super) async fn on_world<R: Send + 'static>(
    worlds: Arc<Worlds>,
    world: String,
    f: impl FnOnce(&mut Game<SqliteStorage>) -> Result<R, ApiError> + Send + 'static,
) -> Result<R, ApiError> {
    let doing = DOING.try_with(|d| *d).unwrap_or(false);
    waiting_on_world(worlds, world, doing, true, f).await
}

/// As `on_world`, for a request which only reads the world, though it may be
/// one which does something to the user's drafts: nothing is recorded in the
/// world for it.
pub(super) async fn read_world<R: Send + 'static>(
    worlds: &Arc<Worlds>,
    world: &str,
    f: impl FnOnce(&mut Game<SqliteStorage>) -> Result<R, ApiError> + Send + 'static,
) -> Result<R, ApiError> {
    waiting_on_world(Arc::clone(worlds), world.to_string(), false, true, f).await
}

/// As `read_world`, but waits for the answer as long as it takes, for a step
/// which must know whether the world did what it was sent: one run in a task
/// of its own, which the request's wait ending does not stop.
pub(super) async fn read_world_through<R: Send + 'static>(
    worlds: &Arc<Worlds>,
    world: &str,
    f: impl FnOnce(&mut Game<SqliteStorage>) -> Result<R, ApiError> + Send + 'static,
) -> Result<R, ApiError> {
    waiting_on_world(Arc::clone(worlds), world.to_string(), false, false, f).await
}

pub(super) async fn waiting_on_world<R: Send + 'static>(
    worlds: Arc<Worlds>,
    world: String,
    doing: bool,
    limited: bool,
    f: impl FnOnce(&mut Game<SqliteStorage>) -> Result<R, ApiError> + Send + 'static,
) -> Result<R, ApiError> {
    let f = move |g: &mut Game<SqliteStorage>| {
        if doing {
            g.record_noted()?;
        }
        f(g)
    };
    // Who asks, for the world's places (see `Asker`); one which only reads
    // is served while time passes in parts
    let asker = ASKER.try_with(|a| a.borrow().clone()).unwrap_or(None);
    let limit = if limited {
        worlds.world_time()
    } else {
        // As long as it takes: a day, which no world takes
        std::time::Duration::from_secs(86_400)
    };
    let answer =
        blocking(move || Ok(worlds.call_async_with(&world, asker.as_ref(), !doing, f)?)).await?;
    limits::world_answer(answer, limit).await
}
