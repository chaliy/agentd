//! `POST /v1/sessions/{id}/messages?wait=true` for a session on a shard: the
//! message is admitted as without `wait`, then the call follows the
//! session's events until the turn that carries the message ends, and
//! answers as the control plane does (`api/messages.rs`): `200` with
//! `completed` or `failed` and the messages after the sent one, or `202`
//! with `timeout` and what exists so far. A completed turn also has `text`,
//! the answer in plain words.
//!
//! The turn is found by the message, not by a count taken before it was
//! sent: a shard admits a message into a running turn (it steers it), so the
//! turn that answers is the first one to end after the message's own
//! `input.message`. A cancelled turn ends the wait as `failed`, where the
//! control plane's wait runs on to its deadline.

use std::sync::Arc;
use std::time::Duration;

use agentskit_contracts::typed_id::{MessageId, SessionId};
use agentskit_core::events::Event;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::gateway::Gateway;

/// The control plane's budget: two minutes unless asked, ten at most.
const DEFAULT_TIMEOUT_MS: u64 = 120_000;
const MAX_TIMEOUT_MS: u64 = 600_000;
const POLL: Duration = Duration::from_millis(250);

/// `wait` and `timeout_ms` from a send's query; `None` without `wait=true`.
pub(crate) fn requested(raw: Option<&str>) -> Option<Duration> {
    let mut wait = false;
    let mut timeout = None;
    for (key, value) in url::form_urlencoded::parse(raw.unwrap_or_default().as_bytes()) {
        match &*key {
            "wait" => wait = value == "true",
            "timeout_ms" => timeout = value.parse::<u64>().ok(),
            _ => {}
        }
    }
    wait.then(|| {
        Duration::from_millis(
            timeout
                .unwrap_or(DEFAULT_TIMEOUT_MS)
                .clamp(1, MAX_TIMEOUT_MS),
        )
    })
}

/// How the turn that carries the message ended.
#[derive(Debug, PartialEq)]
enum Ended {
    Completed,
    Failed { error: String, code: Option<String> },
}

/// What the events read so far say about the message's turn.
#[derive(Default)]
struct Follow {
    /// The message's own `input.message`, once read.
    sent: Option<Value>,
    sent_sequence: Option<i32>,
    /// Messages after it.
    after: Vec<Value>,
    ended: Option<Ended>,
    /// The last sequence read.
    cursor: i32,
}

impl Follow {
    fn read(&mut self, message: MessageId, events: &[Event]) {
        let id = message.to_string();
        for event in events {
            let sequence = event.sequence.unwrap_or(0);
            self.cursor = self.cursor.max(sequence);
            if self.ended.is_some() {
                continue;
            }
            let Some(sent_at) = self.sent_sequence else {
                if event.event_type == "input.message"
                    && let Some(listed) = super::v1::message_of(event)
                    && listed["id"].as_str() == Some(id.as_str())
                {
                    self.sent = Some(listed);
                    self.sent_sequence = Some(sequence);
                }
                continue;
            };
            if sequence <= sent_at {
                continue;
            }
            if let Some(listed) = super::v1::message_of(event) {
                self.after.push(listed);
            }
            self.ended = match event.event_type.as_str() {
                agentskit_core::TURN_COMPLETED => Some(Ended::Completed),
                agentskit_core::TURN_FAILED => Some(failed(event, "turn failed")),
                agentskit_core::TURN_CANCELLED => Some(failed(event, "turn cancelled")),
                agentskit_core::TURN_SEALED => Some(failed(event, "turn sealed")),
                _ => None,
            };
        }
    }
}

/// A failed turn's detail, as the control plane reads it, with the code a
/// client branches on. Both are what the event already discloses.
fn failed(event: &Event, otherwise: &str) -> Ended {
    let data = serde_json::to_value(&event.data).unwrap_or_default();
    let text = |field: &str| data[field].as_str().map(str::to_owned);
    Ended::Failed {
        error: text("error")
            .or_else(|| text("reason"))
            .unwrap_or_else(|| otherwise.to_owned()),
        code: text("error_code"),
    }
}

/// The agent's words in `messages`, as `agentd run` prints them: a line per
/// message, without the errors an earlier failed turn left in the log. A
/// client that only wants the answer needs no walk through content parts.
fn answer_text(messages: &[Value]) -> String {
    let texts = messages
        .iter()
        .filter(|m| m["role"] == "agent" && m["metadata"]["error_code"].is_null())
        .map(|m| {
            let parts = m["content"].as_array().into_iter().flatten();
            parts
                .filter(|part| part["type"] == "text")
                .filter_map(|part| part["text"].as_str())
                .collect::<String>()
        })
        .filter(|text| !text.is_empty());
    texts.collect::<Vec<_>>().join("\n")
}

/// Follow `session` until the turn that carries `message` ends or the
/// budget runs out, and answer as the control plane's wait does.
/// `accepted` is the `201` body, kept for a message not read back yet.
pub(crate) async fn answer(
    gateway: &Arc<Gateway>,
    session: SessionId,
    message: MessageId,
    accepted: Value,
    budget: Duration,
) -> Response {
    let deadline = Instant::now() + budget;
    let mut follow = Follow::default();
    loop {
        // A long session can have hundreds of MB of events. Keep only one
        // byte-bounded page at a time while advancing the same cursor.
        loop {
            let before = follow.cursor;
            let page = match super::v1::read_events_page(gateway, session, before, i32::MAX).await {
                Ok(page) => page,
                Err(error) => return error.into_response(),
            };
            follow.read(message, &page.events);
            if follow.ended.is_some()
                || !page.more
                || follow.cursor <= before
                || Instant::now() >= deadline
            {
                break;
            }
        }
        if follow.ended.is_some() || Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(POLL.min(deadline.saturating_duration_since(Instant::now()))).await;
    }
    let text = (follow.ended == Some(Ended::Completed)).then(|| answer_text(&follow.after));
    let mut failure = None;
    let (code, status) = match follow.ended {
        Some(Ended::Completed) => (StatusCode::OK, "completed"),
        // The control plane answers a failed turn with no messages.
        Some(Ended::Failed { error, code }) => {
            follow.after.clear();
            failure = Some((error, code));
            (StatusCode::OK, "failed")
        }
        None => (StatusCode::ACCEPTED, "timeout"),
    };
    let mut body = json!({
        "status": status,
        "message": follow.sent.unwrap_or(accepted),
        "messages": follow.after,
    });
    if let Some(text) = text {
        body["text"] = json!(text);
    }
    if let Some((error, code)) = failure {
        body["error"] = json!(error);
        if let Some(code) = code {
            body["error_code"] = json!(code);
        }
    }
    (code, Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentskit_core::events::{EventContext, TurnSealedData};

    #[test]
    fn a_sealed_turn_ends_the_message_wait_as_failed() {
        let session = SessionId::new();
        let message = MessageId::new();
        let mut event = Event::new(
            session,
            EventContext::default(),
            TurnSealedData {
                turn_id: agentskit_contracts::typed_id::TurnId::new(),
                reason: "budget".into(),
                detail: None,
                iterations: None,
                usage: None,
            },
        );
        event.sequence = Some(2);
        let mut follow = Follow {
            sent_sequence: Some(1),
            ..Default::default()
        };
        follow.read(message, &[event]);
        assert_eq!(
            follow.ended,
            Some(Ended::Failed {
                error: "budget".into(),
                code: None
            })
        );
    }

    #[test]
    fn the_answer_text_is_what_the_agent_said() {
        let part = |text: &str| json!({ "type": "text", "text": text });
        let messages = [
            json!({ "role": "agent", "content": [part("Let me look.")] }),
            json!({ "role": "agent", "content": [{ "type": "tool_call", "name": "hours" }] }),
            json!({ "role": "user", "content": [part("And Sunday?")] }),
            json!({ "role": "agent", "content": [part("no key")],
                    "metadata": { "error_code": "provider_misconfigured" } }),
            json!({ "role": "agent", "content": [part("Closed "), part("on Sunday.")] }),
        ];
        assert_eq!(answer_text(&messages), "Let me look.\nClosed on Sunday.");
        assert_eq!(answer_text(&[]), "");
    }

    #[test]
    fn wait_is_asked_with_a_bounded_budget() {
        assert_eq!(requested(None), None);
        assert_eq!(requested(Some("wait=false")), None);
        assert_eq!(
            requested(Some("wait=true")),
            Some(Duration::from_millis(DEFAULT_TIMEOUT_MS))
        );
        assert_eq!(
            requested(Some("timeout_ms=5&wait=true")),
            Some(Duration::from_millis(5))
        );
        assert_eq!(
            requested(Some("wait=true&timeout_ms=99999999")),
            Some(Duration::from_millis(MAX_TIMEOUT_MS))
        );
    }
}
