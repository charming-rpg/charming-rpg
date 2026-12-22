//! Requests and answers as JSON, in the API's form (see Requests in docs/API.md).

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use super::ApiError;

pub(super) type Answer<T> = Result<Json<T>, ApiError>;

/// An answer, as JSON in the API's form: a value or an input tagged by
/// `kind`, not as it is stored (see `charming_rpg_dsl::wire`, and Types of its
/// own in docs/API.md). The switch is on only while it is written.
#[derive(Debug, Clone)]
pub(super) struct Json<T>(pub T);

impl<T: serde::Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        charming_rpg_dsl::wire::wire(|| axum::Json(self.0).into_response())
    }
}
pub(super) type Body<T> = Result<Sent<T>, ApiError>;

/// A request's JSON body, read as `T` (see Requests in docs/API.md): a JSON
/// object, never an array of its fields, though serde would take one; and
/// what is wrong with it said by the field, e.g. "`route.path[0]`: ...".
pub(super) struct Sent<T>(pub T);

impl<T, S> axum::extract::FromRequest<S> for Sent<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: axum::extract::Request, state: &S) -> Result<Self, ApiError> {
        let json = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .is_some_and(|v| {
                let v = v.trim();
                v == "application/json" || (v.starts_with("application/") && v.ends_with("+json"))
            });
        if !json {
            return Err(ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "a request's body is JSON, and says `Content-Type: application/json`",
            ));
        }
        let bytes = axum::body::Bytes::from_request(request, state)
            .await
            .map_err(|e| {
                if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                    ApiError::too_large()
                } else {
                    ApiError::bad_request(format!(
                        "the request's body could not be read: {}",
                        e.body_text()
                    ))
                }
            })?;
        read_body(&bytes).map(Sent)
    }
}

/// A body as `T`, held to the rules for requests, as `Sent` reads one.
pub(super) fn read_body<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, ApiError> {
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err(ApiError::bad_request(
            "the request's JSON is not right: a body is a JSON object, such as `{\"action\": \"wake_up\"}`",
        ));
    }
    // Not in form, whether it is not JSON or not the request's shape, so
    // `422` is left for what the game's content cannot do
    let not_right = |at: String, e: &serde_json::Error| {
        ApiError::bad_request(if at == "." {
            format!("the request's JSON is not right: {e}")
        } else {
            format!("the request's JSON is not right: `{at}`: {e}")
        })
    };
    let mut read = serde_json::Deserializer::from_slice(bytes);
    // In the API's form, as answers are (see `Json`).
    let value = charming_rpg_dsl::wire::wire(|| serde_path_to_error::deserialize(&mut read))
        .map_err(|e| not_right(e.path().to_string(), e.inner()))?;
    read.end().map_err(|e| not_right(".".into(), &e))?;
    Ok(value)
}
