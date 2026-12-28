//! Errors of an install's public API as problem documents (RFC 9457), so a
//! person or a coding agent reads what went wrong and what to do next, and a
//! program branches on `code`.
//!
//! Decisions:
//! - Handlers keep answering a status and a plain-text reason, because the
//!   fleet's internal links and hosted controllers read those. Only the two
//!   public listeners (`serve` and `gateway --install`) wrap them, in one
//!   layer outside auth, so a refusal from any layer has the same shape.
//! - `code` follows the status unless the handler names a narrower one
//!   ([`Problem`]). A body that is JSON already keeps its own shape.

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// A reason is a sentence. Anything longer is cut, never buffered whole.
const REASON_MAX: usize = 64 * 1024;

/// A refusal with a code of its own and what the caller can do about it.
#[derive(Debug)]
pub(crate) struct Problem {
    status: StatusCode,
    detail: String,
    known: Option<Known>,
}

/// What a handler knows beyond the status, carried to [`envelope`].
#[derive(Debug, Clone)]
struct Known {
    code: &'static str,
    hint: String,
}

impl Problem {
    pub fn new(
        status: StatusCode,
        code: &'static str,
        detail: impl Into<String>,
        hint: impl Into<String>,
    ) -> Self {
        Self {
            status,
            detail: detail.into(),
            known: Some(Known {
                code,
                hint: hint.into(),
            }),
        }
    }
}

impl From<(StatusCode, String)> for Problem {
    fn from((status, detail): (StatusCode, String)) -> Self {
        Self {
            status,
            detail,
            known: None,
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let mut response = (self.status, self.detail).into_response();
        if let Some(known) = self.known {
            response.extensions_mut().insert(known);
        }
        response
    }
}

fn code_of(status: StatusCode) -> &'static str {
    match status {
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => "invalid_request",
        StatusCode::UNAUTHORIZED => "unauthorized",
        StatusCode::FORBIDDEN => "forbidden",
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::METHOD_NOT_ALLOWED => "method_not_allowed",
        StatusCode::CONFLICT => "conflict",
        StatusCode::GONE => "gone",
        StatusCode::PAYLOAD_TOO_LARGE => "too_large",
        StatusCode::UNSUPPORTED_MEDIA_TYPE => "unsupported_media_type",
        StatusCode::TOO_MANY_REQUESTS => "overloaded",
        StatusCode::NOT_IMPLEMENTED => "not_implemented",
        StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT => {
            "unavailable"
        }
        status if status.is_client_error() => "invalid_request",
        _ => "internal",
    }
}

/// The layer that turns a plain-text refusal into a problem document.
pub(crate) async fn envelope(request: Request, next: Next) -> Response {
    let route = format!("{} {}", request.method(), request.uri().path());
    let response = next.run(request).await;
    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }
    let kind = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !kind.is_empty() && !kind.starts_with("text/plain") {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let reason = to_bytes(body, REASON_MAX).await.unwrap_or_default();
    let reason = String::from_utf8_lossy(&reason).trim().to_owned();
    let title = status.canonical_reason().unwrap_or("Error");
    let detail = match reason.is_empty() {
        false => reason,
        // The router's own answers carry no body.
        true if status == StatusCode::NOT_FOUND => format!("no route {route}"),
        true if status == StatusCode::METHOD_NOT_ALLOWED => format!("{route} is not allowed"),
        true => title.to_owned(),
    };
    let known = parts.extensions.remove::<Known>();
    let mut problem = json!({
        "title": title,
        "status": status.as_u16(),
        "code": known.as_ref().map_or_else(|| code_of(status), |known| known.code),
        "detail": detail,
    });
    if let Some(known) = known {
        problem["hint"] = known.hint.into();
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.remove(header::CONTENT_TYPE);
    let mut response = Response::from_parts(parts, Body::empty());
    *response.body_mut() = Json(problem).into_response().into_body();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/problem+json"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::routing::{get, put};
    use serde_json::Value;
    use tower::ServiceExt;

    async fn ask(method: &str, path: &str) -> (Response, Value) {
        let app = Router::new()
            .route("/ok", get(|| async { "ok" }))
            .route(
                "/busy",
                get(|| async {
                    (
                        StatusCode::TOO_MANY_REQUESTS,
                        [(header::RETRY_AFTER, "2")],
                        "short of memory",
                    )
                }),
            )
            .route(
                "/agent",
                put(|| async {
                    Problem::new(StatusCode::BAD_REQUEST, "invalid_agent", "bad", "fix it")
                }),
            )
            .route(
                "/json",
                get(|| async { (StatusCode::NOT_IMPLEMENTED, Json(json!({ "code": "own" }))) }),
            )
            .layer(axum::middleware::from_fn(envelope));
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, REASON_MAX).await.unwrap();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (Response::from_parts(parts, Body::empty()), value)
    }

    #[tokio::test]
    async fn refusals_carry_a_code_a_reason_and_a_hint() {
        let (response, body) = ask("PUT", "/agent").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        assert_eq!(
            body,
            json!({ "title": "Bad Request", "status": 400, "code": "invalid_agent",
                    "detail": "bad", "hint": "fix it" })
        );
    }

    #[tokio::test]
    async fn headers_successes_and_json_bodies_are_kept() {
        let (response, body) = ask("GET", "/busy").await;
        assert_eq!(response.headers()[header::RETRY_AFTER], "2");
        assert_eq!(body["code"], "overloaded");
        assert_eq!(body["detail"], "short of memory");
        let (response, body) = ask("GET", "/ok").await;
        assert_eq!((response.status(), body), (StatusCode::OK, Value::Null));
        let (_, body) = ask("GET", "/json").await;
        assert_eq!(body, json!({ "code": "own" }));
    }

    #[tokio::test]
    async fn a_missing_route_says_which() {
        let (_, body) = ask("GET", "/v1/nothing").await;
        assert_eq!(body["detail"], "no route GET /v1/nothing");
        let (_, body) = ask("POST", "/ok").await;
        assert_eq!(body["code"], "method_not_allowed");
    }
}
