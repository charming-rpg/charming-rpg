//! How long a request may take (see Limits in docs/server/api-server.md), so one which never
//! finishes, a wedged world's or a client's which sends its body a byte a
//! minute, does not hold its connection and what it waits on for ever.

use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::header::{self, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use tokio::sync::oneshot;

use super::ApiError;
use crate::telemetry::{self, Limit};

/// How long a request is given to be answered. The event stream is answered
/// as soon as it starts, and goes on after, so this does not end it.
pub(super) const REQUEST_TIME: Duration = Duration::from_secs(60);

/// Answers `503` to a request which is not answered within the time.
pub(super) async fn time_limit(
    State(limit): State<Duration>,
    request: Request,
    next: Next,
) -> Response {
    match tokio::time::timeout(limit, next.run(request)).await {
        Ok(response) => response,
        Err(_) => {
            telemetry::refused(Limit::RequestTime);
            let mut response = ApiError::unavailable(format!(
                "this took more than {} seconds, so it was given up; try again in a moment",
                limit.as_secs().max(1)
            ))
            .into_response();
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
            response
        }
    }
}

/// Waits for a world's answer, for up to `limit`. What it was sent may still
/// be done after, as a world cannot be told to stop part way.
pub(super) async fn world_answer<R>(
    answer: oneshot::Receiver<Result<R, ApiError>>,
    limit: Duration,
) -> Result<R, ApiError> {
    match tokio::time::timeout(limit, answer).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(_)) => Err(ApiError::from(crate::worlds::WorldError::Worker(
            crate::worker::WorkerError::Stopped,
        ))),
        Err(_) => {
            telemetry::refused(Limit::WorldTime);
            Err(ApiError::unavailable(format!(
                "the world did not answer in {} seconds, so it is busy or stuck; try again in a moment",
                limit.as_secs().max(1)
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::http::StatusCode;
    use axum::routing::get;
    use tower::ServiceExt;

    #[tokio::test]
    async fn a_request_which_takes_too_long_is_given_up() {
        let app: Router = Router::new()
            .route(
                "/slow",
                get(|| async {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    "late"
                }),
            )
            .route("/quick", get(|| async { "in time" }))
            .layer(axum::middleware::from_fn_with_state(
                Duration::from_millis(100),
                time_limit,
            ));
        let get = |path: &str| {
            let request = Request::get(path).body(axum::body::Body::empty()).unwrap();
            app.clone().oneshot(request)
        };
        assert_eq!(get("/quick").await.unwrap().status(), StatusCode::OK);
        let slow = get("/slow").await.unwrap();
        assert_eq!(slow.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(slow.headers().contains_key(header::RETRY_AFTER));
    }

    #[tokio::test]
    async fn a_world_which_does_not_answer_is_given_up_on() {
        let (keep, answer) = oneshot::channel::<Result<u8, ApiError>>();
        let waited = world_answer(answer, Duration::from_millis(50)).await;
        let said = waited.err();
        assert_eq!(
            said.as_ref().map(|e| e.status),
            Some(StatusCode::SERVICE_UNAVAILABLE)
        );
        assert!(said.is_some_and(|e| e.message.contains("busy or stuck")));
        drop(keep);

        let (sent, answer) = oneshot::channel::<Result<u8, ApiError>>();
        assert!(sent.send(Ok(7)).is_ok());
        let waited = world_answer(answer, Duration::from_millis(50)).await;
        assert!(matches!(waited, Ok(7)));
    }
}
