//! What the API answers when it cannot do what was asked: an HTTP error, or
//! the game's refusal (see How answers look in docs/API.md).

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use charming_rpg_engine::storage::StorageError;
use charming_rpg_engine::{GameError, ViewError};
use charming_rpg_storage::UsersError;
use serde_json::json;

use crate::signin::SignInError;
use crate::worker::WorkerError;
use crate::worlds::WorldError;

use super::Json;

/// An HTTP error, sent as `{"error": "..."}`.
#[derive(Debug)]
pub struct ApiError {
    pub(super) status: StatusCode,
    pub(super) message: String,
    /// More for a client to act on, beside `error`, by name, e.g. what a
    /// choice would take off.
    pub(super) more: Option<(&'static str, serde_json::Value)>,
    /// What failed on the server, in its own words, which may name a path
    /// on it or quote its database: written to the server's log, never
    /// sent (see How answers look in docs/API.md).
    pub(super) detail: Option<String>,
    /// The game's refusal, answered `200` with it, in place of an error
    /// (see `ApiError::refused`).
    pub(super) refused: Option<Box<charming_rpg_engine::Outcome>>,
}

/// The references of failures written to the log, so an answer can say
/// which line is its own, where traces are not sent: where they are, it is
/// the request's trace.
pub(super) static FAILURES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl ApiError {
    pub(super) fn new(status: StatusCode, message: impl Into<String>) -> Self {
        ApiError {
            status,
            message: message.into(),
            more: None,
            detail: None,
            refused: None,
        }
    }

    /// Something on the server failed, which the client cannot put right:
    /// `said` is sent, in plain words, and `detail` goes to the server's
    /// log, under a reference the answer gives.
    pub(super) fn internal(
        status: StatusCode,
        said: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        ApiError {
            detail: Some(detail.into()),
            ..Self::new(status, said)
        }
    }

    // One for each row of the table in How answers look in docs/API.md, so a
    // handler says what kind of failure it is, not its code.

    /// `400`: the request is not in form: its JSON, its shape, a field
    /// unknown, missing or of the wrong type, or two given where one is
    /// wanted.
    pub(super) fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    /// `401`: no token, or one which lets nobody in.
    pub(super) fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, message)
    }

    /// `403`: a token which may not do this.
    pub(super) fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, message)
    }

    /// `404`: no such thing, or path.
    pub(super) fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    /// `409`: in form, but not now, as the state of things stops it: a
    /// stale revision, a seat taken, a Prompt waiting, nothing to do.
    pub(super) fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }

    /// `413`: too large for its path. A route which takes more than the
    /// usual says so twice: its `DefaultBodyLimit` in `routes.rs`, and in
    /// `body_limit` in `replays.rs`, which reads a body sent with an
    /// `Idempotency-Key` whole first.
    pub(super) fn too_large() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "the request is too large for this path to take (see docs/API.md for its limits)",
        )
    }

    /// `422`: in form, but the game's content cannot do it: content with
    /// errors, a choice its rules do not allow, or a mistake in its rules
    /// met while answering.
    pub(super) fn unprocessable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, message)
    }

    /// `500`: something failed on the server, which says so plainly. What
    /// may name its paths or quote its database is `internal`'s.
    pub(super) fn failed(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }

    /// `502`: a service the server asks, such as Discord, failed.
    pub(super) fn bad_gateway(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_GATEWAY, message)
    }

    /// `503`: try again: busy, stopping, or the users' database down.
    pub(super) fn unavailable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, message)
    }

    /// Refused by the game, which is never an HTTP error: answered `200`
    /// with the outcome, as the viewer reads it, as every endpoint which
    /// asks the game answers its refusal. It is an error to the handler,
    /// so what it did first is undone, e.g. a seat it claimed.
    pub(super) fn refused(outcome: charming_rpg_engine::Outcome) -> Self {
        ApiError {
            refused: Some(Box::new(outcome)),
            ..Self::new(StatusCode::OK, String::new())
        }
    }

    /// Whether it is the server not being able to answer just now, which
    /// asking again may mend, and not an answer about who is asking.
    pub(super) fn is_transient(&self) -> bool {
        self.status.is_server_error() || self.status == StatusCode::TOO_MANY_REQUESTS
    }

    /// Whether signing in failed for want of the identity provider or of
    /// room to wait for it, which trying again may mend.
    pub(super) fn is_not_now(&self) -> bool {
        matches!(
            self.status,
            StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE
        )
    }

    /// What it says: its message, or the game's reason for refusing.
    pub(super) fn reason(&self) -> &str {
        match self.refused.as_deref() {
            Some(
                charming_rpg_engine::Outcome::Rejected { reason }
                | charming_rpg_engine::Outcome::Halted { reason },
            ) => reason,
            Some(charming_rpg_engine::Outcome::Waiting { question }) => question,
            _ => &self.message,
        }
    }

    /// The world's own file failed. Its storage gives the same error as the
    /// users' database, which `?` takes it for, so it is said here.
    pub(super) fn world_file(e: StorageError) -> Self {
        Self::internal(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the world's file failed",
            e.0,
        )
    }

    pub(super) fn file_store(e: StorageError) -> Self {
        Self::internal(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the file store failed",
            e.0,
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Some(outcome) = self.refused {
            return (StatusCode::OK, Json(*outcome)).into_response();
        }
        let message = match &self.detail {
            Some(detail) => {
                // The request's trace, where traces are sent, so the
                // operator finds what it did as well as this line
                let reference = crate::logs::trace_id().unwrap_or_else(|| {
                    FAILURES
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                        .to_string()
                });
                tracing::error!("Failure {reference}: {}: {detail}", self.message);
                format!(
                    "{}; the server's log says more, as failure {reference}",
                    self.message
                )
            }
            None => self.message,
        };
        let mut body = json!({ "error": message });
        if let (Some((key, value)), Some(fields)) = (self.more, body.as_object_mut()) {
            fields.insert(key.to_string(), value);
        }
        (self.status, Json(body)).into_response()
    }
}

impl From<WorldError> for ApiError {
    fn from(e: WorldError) -> Self {
        let status = match &e {
            WorldError::BadName { .. } => StatusCode::BAD_REQUEST,
            WorldError::NoTokens(_) => StatusCode::FORBIDDEN,
            WorldError::Creator(_) => StatusCode::CONFLICT,
            WorldError::NoWorld(_)
            | WorldError::NoContent { .. }
            | WorldError::Worker(WorkerError::Removed) => StatusCode::NOT_FOUND,
            WorldError::WorldExists(_) | WorldError::OtherLayout(_) | WorldError::InUse(_) => {
                StatusCode::CONFLICT
            }
            WorldError::Content(_) => StatusCode::UNPROCESSABLE_ENTITY,
            WorldError::Worker(
                WorkerError::Stopped
                | WorkerError::Busy
                | WorkerError::Crowded
                | WorkerError::ShutDown,
            ) => StatusCode::SERVICE_UNAVAILABLE,
            WorldError::Damaged(_) => StatusCode::INTERNAL_SERVER_ERROR,
            // The server's own words, which may name its paths: logged, and
            // said plainly
            WorldError::Users(e) => {
                return ApiError::internal(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "the users' database failed; try again in a moment",
                    e.as_str(),
                );
            }
            WorldError::Storage(e) => {
                return ApiError::internal(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "the server could not read or write what it keeps",
                    e.as_str(),
                );
            }
            WorldError::SignIn(e) => {
                return ApiError::internal(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "signing in is not set up in a way which works",
                    e.as_str(),
                );
            }
            WorldError::Worker(WorkerError::Open(e)) => {
                return ApiError::internal(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "the world could not be opened",
                    e.as_str(),
                );
            }
        };
        ApiError::new(status, e.to_string())
    }
}

impl From<SignInError> for ApiError {
    fn from(e: SignInError) -> Self {
        match &e {
            SignInError::BadRequest(_) => ApiError::bad_request(e.to_string()),
            SignInError::Refused(_) => ApiError::unauthorized(e.to_string()),
            // Which may name the provider's addresses, inside the stack
            SignInError::Provider(_) | SignInError::Failed(_) => ApiError::internal(
                StatusCode::BAD_GATEWAY,
                "the identity provider failed; try again in a moment",
                e.to_string(),
            ),
            SignInError::Busy => ApiError::unavailable(e.to_string()),
            SignInError::Store(_) => ApiError::internal(
                StatusCode::SERVICE_UNAVAILABLE,
                "the user could not be recorded; try again in a moment",
                e.to_string(),
            ),
        }
    }
}

/// A view not there is 404, one asked for the wrong subject 400, and one
/// whose content fails 422, as Explain's is.
impl From<ViewError> for ApiError {
    fn from(e: ViewError) -> Self {
        let status = match e {
            ViewError::NoView(_) | ViewError::NotFound(_) => StatusCode::NOT_FOUND,
            ViewError::Refused(_) => StatusCode::BAD_REQUEST,
            ViewError::Failed(_) => StatusCode::UNPROCESSABLE_ENTITY,
        };
        ApiError::new(status, e.to_string())
    }
}

/// The users' database failing. A world's file gives the same error, and is
/// said with `ApiError::world_file`.
impl From<UsersError> for ApiError {
    fn from(e: UsersError) -> Self {
        ApiError::internal(
            StatusCode::SERVICE_UNAVAILABLE,
            "the users' database failed; try again in a moment",
            e.0,
        )
    }
}

impl From<GameError> for ApiError {
    fn from(e: GameError) -> Self {
        match e {
            GameError::Chapter(_) => ApiError::conflict(e.to_string()),
            // The content's author's to put right, in the content's words
            GameError::Setup(_) => ApiError::unprocessable(e.to_string()),
            GameError::Storage(e) | GameError::Read(e) => ApiError::world_file(e),
        }
    }
}

impl From<QueryRejection> for ApiError {
    fn from(e: QueryRejection) -> Self {
        ApiError::bad_request(format!(
            "the request's query is not right: {}",
            e.body_text()
        ))
    }
}

impl From<PathRejection> for ApiError {
    fn from(e: PathRejection) -> Self {
        ApiError::bad_request(format!(
            "the request's path is not right: {}",
            e.body_text()
        ))
    }
}
