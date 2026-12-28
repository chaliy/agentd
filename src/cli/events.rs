//! A session's events as the server streams them, across dropped connections.
//!
//! Decision: a reconnect resumes after the last event that has an id, so a
//! drop neither repeats nor skips one. The server ends each stream after a
//! few minutes with `disconnecting`; that is not a failure and costs none of
//! the retries. Text deltas have no id and are not replayed: the completed
//! message that follows them carries the whole text.

use std::time::Duration;

use anyhow::Result;
use reqwest::Method;
use serde_json::Value;

use super::client::{Client, segment};
use super::output::Failure;

/// Consecutive failed reconnects before giving up, about 30 seconds.
const RETRIES: u32 = 7;
const FIRST_WAIT: Duration = Duration::from_millis(250);

/// Where a stream starts.
#[derive(Debug, Clone)]
pub enum From {
    Start,
    Now,
    After(String),
}

pub struct Events<'a> {
    client: &'a Client,
    session: String,
    /// `types` and `exclude`, already encoded.
    filter: String,
    cursor: String,
    body: Option<reqwest::Response>,
    buffer: Vec<u8>,
    failures: u32,
}

impl<'a> Events<'a> {
    /// Open the stream. Once this returns, no later event is missed.
    pub async fn open(
        client: &'a Client,
        session: &str,
        from: From,
        filter: &[(&str, &str)],
    ) -> Result<Self> {
        let mut query = String::new();
        for (name, value) in filter {
            query.push_str(&format!("&{name}={}", segment(value)?));
        }
        let cursor = match from {
            From::Start => "after_sequence=0".to_owned(),
            From::Now => String::new(),
            From::After(id) => format!("since_id={}", segment(&id)?),
        };
        let mut events = Self {
            client,
            session: session.to_owned(),
            filter: query,
            cursor,
            body: None,
            buffer: Vec::new(),
            failures: 0,
        };
        events.connect().await?;
        Ok(events)
    }

    async fn connect(&mut self) -> Result<()> {
        self.buffer.clear();
        let path = format!(
            "/v1/sessions/{}/sse?{}{}",
            segment(&self.session)?,
            self.cursor,
            self.filter
        );
        self.body = Some(self.client.open(Method::GET, &path, None).await?);
        Ok(())
    }

    /// The next event. Safe to cancel between events.
    pub async fn next(&mut self) -> Result<Value> {
        loop {
            while let Some(frame) = self.frame() {
                let frame = crate::gateway_sse::fields(&frame);
                let data: Value = serde_json::from_str(&frame.data).unwrap_or_default();
                match frame.event.as_deref() {
                    Some("connected") => {
                        if self.cursor.is_empty()
                            && let Some(sequence) = data["sequence"].as_i64()
                        {
                            self.cursor = format!("after_sequence={sequence}");
                        }
                    }
                    Some("disconnecting") => self.body = None,
                    // Keep-alives carry no data.
                    _ if data.is_object() => {
                        if let Some(id) = frame.id {
                            self.cursor = format!("since_id={}", segment(&id)?);
                        }
                        self.failures = 0;
                        return Ok(data);
                    }
                    _ => {}
                }
            }
            let Some(body) = &mut self.body else {
                self.reconnect().await?;
                continue;
            };
            match body.chunk().await {
                Ok(Some(chunk)) => self.buffer.extend_from_slice(&chunk),
                Ok(None) | Err(_) => {
                    self.body = None;
                    self.failures += 1;
                }
            }
        }
    }

    /// Take one whole frame out of the buffer.
    fn frame(&mut self) -> Option<Vec<u8>> {
        let end = self.buffer.windows(2).position(|pair| pair == b"\n\n")?;
        Some(self.buffer.drain(..end + 2).collect())
    }

    async fn reconnect(&mut self) -> Result<()> {
        loop {
            if self.failures > 0 {
                tokio::time::sleep(FIRST_WAIT * (1 << (self.failures - 1).min(5))).await;
            }
            let Err(error) = self.connect().await else {
                return Ok(());
            };
            self.failures += 1;
            let failure = Failure::of(&error);
            // A refusal is an answer: asking again will not change it.
            let refused = failure
                .status
                .is_some_and(|status| status < 500 && status != 429);
            if refused || self.failures > RETRIES {
                return Err(failure.in_session(&self.session).into());
            }
        }
    }
}

/// The text of an event's message, its parts joined.
pub fn text(event: &Value) -> String {
    event["data"]["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["type"] == "text")
        .filter_map(|part| part["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The names of the tools an event is about.
pub fn tools(event: &Value) -> String {
    let data = &event["data"];
    if let Some(name) = data["tool_name"].as_str() {
        return name.to_owned();
    }
    let calls = match &data["tool_calls"] {
        Value::Array(calls) => calls.iter().collect(),
        _ => vec![&data["tool_call"]],
    };
    let names: Vec<_> = calls
        .iter()
        .filter_map(|call| call["name"].as_str())
        .collect();
    match names.is_empty() {
        true => "a tool".into(),
        false => names.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::tests::{connect, serve};
    use super::*;
    use axum::Router;
    use axum::extract::RawQuery;
    use axum::http::{StatusCode, header};
    use axum::response::{IntoResponse, Response};
    use axum::routing::get;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    fn event(id: &str) -> String {
        format!("event: x\nid: {id}\ndata: {{\"id\":\"{id}\"}}\n\n")
    }

    /// Answers each connection with the next body, keeping what was asked.
    async fn script(bodies: Vec<String>) -> (String, Arc<Mutex<Vec<String>>>) {
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let bodies = Arc::new(Mutex::new(VecDeque::from(bodies)));
        let seen = asked.clone();
        let app = Router::new().route(
            "/v1/sessions/{id}/sse",
            get(move |RawQuery(query): RawQuery| {
                let (bodies, seen) = (bodies.clone(), seen.clone());
                async move {
                    seen.lock().unwrap().push(query.unwrap_or_default());
                    let next = bodies.lock().unwrap().pop_front();
                    match next {
                        Some(body) => {
                            ([(header::CONTENT_TYPE, "text/event-stream")], body).into_response()
                        }
                        None => (StatusCode::NOT_FOUND, "no session").into_response() as Response,
                    }
                }
            }),
        );
        (serve(app).await, asked)
    }

    #[tokio::test]
    async fn a_dropped_stream_resumes_after_the_last_event_and_ends_when_refused() {
        let connected = "event: connected\ndata: {\"sequence\":7}\n\n";
        let bye = "event: disconnecting\ndata: {}\n\n";
        let (url, asked) = script(vec![
            format!("{connected}:\n\n{bye}"),
            // Dropped without a word, half way through a frame.
            format!("{connected}{}event: x\nid: ev", event("event_1")),
            event("event_2"),
        ])
        .await;
        let client = connect(&url, None);
        let mut events = Events::open(&client, "session_1", From::Now, &[("exclude", "delta")])
            .await
            .unwrap();
        assert_eq!(events.next().await.unwrap()["id"], "event_1");
        assert_eq!(events.next().await.unwrap()["id"], "event_2");
        let failure = Failure::of(&events.next().await.unwrap_err());
        assert_eq!(failure.status, Some(404));
        assert_eq!(failure.session.as_deref(), Some("session_1"));
        assert_eq!(
            asked.lock().unwrap()[..3],
            [
                "&exclude=delta".to_owned(),
                "after_sequence=7&exclude=delta".to_owned(),
                "since_id=event_1&exclude=delta".to_owned(),
            ]
        );
    }
}
