//! `run`, `chat` and `sessions send`: say something to an agent and show its
//! answer as it comes.
//!
//! Decisions:
//! - The stream is opened before the message is sent and the client names the
//!   message, so the turn that answers is found without a race.
//! - Text appears as it is generated only on a terminal. A pipe gets each
//!   answer once it is final: a retried generation streams twice, and a
//!   script cannot take the first try back.
//! - Ctrl-C cancels the turn, which would otherwise go on spending on the
//!   server. A second one leaves at once.
//! - `chat` outlives a failed turn. The session does too, and the next
//!   message may well work.

use std::collections::BTreeMap;
use std::io::{self, IsTerminal, Write};
use std::time::Duration;

use anyhow::Result;
use clap::Args;
use everruns_cli_contract::ui;
use everruns_contracts::typed_id::MessageId;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::client::{Client, Connection, segment, session_id};
use super::events::{self, Events, From};
use super::output::{Failure, Output, report};

#[derive(Args)]
pub struct ClientOptions {
    /// Session label, `name=value`. Repeat for more
    #[arg(long = "label", value_name = "NAME=VALUE")]
    pub(super) labels: Vec<String>,
    #[command(flatten)]
    pub(super) wait: Wait,
}

#[derive(Args, Clone, Copy)]
pub struct Wait {
    /// Seconds to wait for each answer. The turn goes on after that
    #[arg(long, value_name = "SECONDS", default_value = "600")]
    timeout: u64,
}

pub(super) fn labels(values: &[String]) -> Result<BTreeMap<String, String>> {
    let mut labels = BTreeMap::new();
    let invalid = |message: String| Failure::new("invalid_label", message);
    for value in values {
        let (name, label) = value
            .split_once('=')
            .filter(|(name, label)| !name.is_empty() && !label.is_empty())
            .ok_or_else(|| invalid(format!("label {value:?} must be name=value")))?;
        if labels.insert(name.to_owned(), label.to_owned()).is_some() {
            return Err(invalid(format!("label {name:?} was given twice")).into());
        }
    }
    Ok(labels)
}

async fn create(client: &Client, agent: &str, options: &ClientOptions) -> Result<String> {
    let body = json!({ "agent_id": agent, "labels": labels(&options.labels)? });
    let created = client.post("/v1/sessions", &body).await.map_err(|error| {
        let mut failure = Failure::of(&error);
        if failure.status == Some(404) && failure.hint.is_none() {
            failure.message = format!("no agent {agent} on this server");
            failure.hint =
                Some("See `agentd agents list`, or push it with `agentd push`".to_owned());
        }
        failure
    })?;
    created["id"].as_str().map(str::to_owned).ok_or_else(|| {
        Failure::new("unexpected_answer", "agentd did not return a session ID").into()
    })
}

/// What a person sees while a turn runs. Silent when neither stream is a
/// terminal, or when the output is for a program.
struct Live {
    /// Print text as it is generated.
    stream: bool,
    /// Show a spinner between steps.
    spin: bool,
    /// Name the tools the agent uses.
    steps: bool,
    spinner: Option<ui::Spinner>,
    /// Text of the current message already printed.
    shown: String,
}

impl Live {
    fn new(output: Output) -> Self {
        Self {
            stream: output.is_text() && io::stdout().is_terminal(),
            spin: output.is_text() && io::stderr().is_terminal(),
            steps: output.is_text(),
            spinner: None,
            shown: String::new(),
        }
    }

    fn thinking(&mut self) {
        if self.spin && self.spinner.is_none() && self.shown.is_empty() {
            self.spinner = Some(ui::Spinner::start("Thinking"));
        }
    }

    fn clear(&mut self) {
        if let Some(spinner) = self.spinner.take() {
            spinner.handle().finish_and_clear();
        }
    }

    fn delta(&mut self, text: &str) {
        if self.stream && !text.is_empty() {
            self.clear();
            print!("{text}");
            let _ = io::stdout().flush();
            self.shown.push_str(text);
        }
    }

    /// A message is final. What was streamed may be only part of it, or an
    /// attempt the server replaced.
    fn message(&mut self, text: &str) {
        self.clear();
        let shown = std::mem::take(&mut self.shown);
        if self.stream && !shown.is_empty() {
            println!();
        }
        if self.stream && shown.trim_end() != text.trim_end() {
            println!("{text}");
        }
    }

    fn step(&mut self, line: String) {
        self.clear();
        if self.steps {
            ui::note(ui::dim(line));
        }
    }

    fn end(&mut self) {
        self.clear();
        if !std::mem::take(&mut self.shown).is_empty() {
            println!();
        }
    }
}

/// A session this command talks to.
struct Talk<'a> {
    client: &'a Client,
    session: String,
    events: Events<'a>,
    live: Live,
    timeout: Duration,
}

impl<'a> Talk<'a> {
    async fn open(client: &'a Client, session: String, wait: Wait, output: Output) -> Result<Self> {
        let live = Live::new(output);
        let mut filter = vec![("exclude", "reason.thinking.delta")];
        if !live.stream {
            filter.push(("exclude", "output.message.delta"));
        }
        let events = Events::open(client, &session, From::Now, &filter).await?;
        Ok(Self {
            client,
            session,
            events,
            live,
            timeout: Duration::from_secs(wait.timeout.max(1)),
        })
    }

    /// Say `prompt` and return the agent's answer once its turn ended.
    async fn say(&mut self, prompt: &str) -> Result<String> {
        let answer = self.follow(prompt).await;
        self.live.end();
        match answer {
            Ok(text) => Ok(text),
            Err(error) => {
                let mut failure = Failure::of(&error).in_session(&self.session);
                if failure.hint.is_none() {
                    failure.hint = Some(self.advice(&failure.code).await);
                }
                Err(failure.into())
            }
        }
    }

    async fn follow(&mut self, prompt: &str) -> Result<String> {
        let message = MessageId::new().to_string();
        let path = format!("/v1/sessions/{}", segment(&self.session)?);
        self.client
            .post(
                &format!("{path}/messages"),
                &json!({ "id": message, "text": prompt }),
            )
            .await?;
        let deadline = Instant::now() + self.timeout;
        let mut answer = Vec::new();
        let mut sent = false;
        let mut stopping = false;
        loop {
            self.live.thinking();
            let event = tokio::select! {
                event = self.events.next() => event?,
                _ = tokio::signal::ctrl_c() => {
                    if stopping {
                        self.live.end();
                        std::process::exit(130);
                    }
                    stopping = true;
                    self.client.post(&format!("{path}/cancel"), &json!({})).await?;
                    continue;
                }
                () = tokio::time::sleep_until(deadline) => {
                    return Err(Failure::new(
                        "timeout",
                        format!("no answer after {} seconds; the turn is still running", self.timeout.as_secs()),
                    )
                    .hint(format!(
                        "Follow it with `agentd watch {0}`, or stop it with `agentd sessions cancel {0}`",
                        self.session
                    ))
                    .into());
                }
            };
            let kind = event["type"].as_str().unwrap_or_default();
            if !sent {
                // Whatever came before belongs to an earlier turn.
                sent = kind == "input.message" && event["data"]["message"]["id"] == message;
                continue;
            }
            match kind {
                "output.message.delta" => {
                    self.live
                        .delta(event["data"]["delta"].as_str().unwrap_or_default());
                }
                "output.message.completed" => {
                    // A failed turn also leaves its error as a message, for
                    // the people reading the conversation.
                    let failed = !event["data"]["message"]["metadata"]["error_code"].is_null();
                    let text = events::text(&event);
                    if !failed && !text.is_empty() {
                        self.live.message(&text);
                        answer.push(text);
                    }
                }
                "tool.started" => self.live.step(events::tools(&event)),
                "tool.call_requested" => self.live.step(format!(
                    "waiting for your app to answer {}",
                    events::tools(&event)
                )),
                "turn.completed" => return Ok(answer.join("\n")),
                "turn.failed" | "turn.sealed" | "turn.cancelled" => {
                    return Err(ended(kind, &event["data"]).into());
                }
                _ => {}
            }
        }
    }

    /// What to do about a failed turn, by its code.
    async fn advice(&self, code: &str) -> String {
        match code {
            "provider_misconfigured" => {
                let path = format!("/v1/sessions/{}/agent", self.session);
                let agent = self.client.get(&path).await.unwrap_or_default();
                let provider = agent["model"]["provider"].as_str().unwrap_or("PROVIDER");
                let variable = crate::serve::ENV_PROVIDERS
                    .iter()
                    .find(|(_, name)| *name == provider)
                    .map(|(variable, _)| {
                        format!("start `agentd serve --dev` with {variable} set, or ")
                    })
                    .unwrap_or_default();
                format!(
                    "Provider {provider} is missing or has no working key: {variable}create it with `agentd secrets set` and `agentd providers set {provider} --secret NAME`. Check it with `agentd providers models {provider}`"
                )
            }
            "model_not_configured" => {
                "Set `model` in the agent, push it and start a new session".into()
            }
            "cancelled" => format!("Continue with `agentd chat --session {}`", self.session),
            _ => format!(
                "See its steps with `agentd watch {} --until-idle`. The server's log has the cause",
                self.session
            ),
        }
    }
}

fn ended(kind: &str, data: &Value) -> Failure {
    let reason = data["error"].as_str().or_else(|| data["reason"].as_str());
    // The event's words send a person to the model settings of a hosted
    // Everruns, which this server does not have. `advice` says what it has.
    if data["error_code"] == "provider_misconfigured" {
        return Failure::new(
            "provider_misconfigured",
            "turn failed: the agent's model provider is not set up on this server",
        );
    }
    match kind {
        "turn.cancelled" => Failure::new("cancelled", "the turn was cancelled"),
        "turn.sealed" => Failure::new(
            "turn_stopped",
            format!("the turn was stopped: {}", reason.unwrap_or("no progress")),
        ),
        _ => Failure::new(
            data["error_code"].as_str().unwrap_or("turn_failed"),
            format!("turn failed: {}", reason.unwrap_or("no reason given")),
        ),
    }
}

/// The prompt as given, or all of standard input for `-`.
fn read_prompt(prompt: &str) -> Result<String> {
    let prompt = if prompt == "-" {
        io::read_to_string(io::stdin())?
    } else {
        prompt.to_owned()
    };
    if prompt.trim().is_empty() {
        return Err(Failure::new("empty_prompt", "the prompt is empty").into());
    }
    Ok(prompt)
}

fn completed(session: &str, text: &str) -> Value {
    json!({ "session_id": session, "status": "completed", "text": text })
}

async fn once(talk: &mut Talk<'_>, prompt: &str, output: Output) -> Result<()> {
    let answer = talk.say(prompt).await?;
    if !output.is_text() {
        output.print(&completed(&talk.session, &answer));
    } else if !talk.live.stream {
        println!("{answer}");
    }
    Ok(())
}

pub async fn run(
    agent: &str,
    prompt: &str,
    options: ClientOptions,
    connection: &Connection,
    output: Output,
) -> Result<()> {
    let prompt = read_prompt(prompt)?;
    let client = Client::new(connection)?;
    let session = create(&client, agent, &options).await?;
    if output.is_text() {
        eprintln!("{}", ui::dim(format!("Session {session}")));
    }
    let mut talk = Talk::open(&client, session, options.wait, output).await?;
    once(&mut talk, &prompt, output).await
}

pub async fn send(
    session: &str,
    prompt: &str,
    wait: Wait,
    connection: &Connection,
    output: Output,
) -> Result<()> {
    let session = session_id(session)?;
    let prompt = read_prompt(prompt)?;
    let client = Client::new(connection)?;
    let mut talk = Talk::open(&client, session, wait, output).await?;
    once(&mut talk, &prompt, output).await
}

/// Lines typed or piped in. A thread of its own, because a read of standard
/// input cannot be cancelled and would hold up leaving.
fn lines() -> tokio::sync::mpsc::Receiver<String> {
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    std::thread::spawn(move || {
        for line in io::stdin().lines() {
            let Ok(line) = line else { break };
            if tx.blocking_send(line).is_err() {
                break;
            }
        }
    });
    rx
}

pub async fn chat(
    agent: Option<&str>,
    resume: Option<&str>,
    options: ClientOptions,
    connection: &Connection,
    output: Output,
) -> Result<()> {
    let client = Client::new(connection)?;
    let session = match (resume, agent) {
        (Some(session), _) => session_id(session)?,
        (None, Some(agent)) => create(&client, agent, &options).await?,
        (None, None) => anyhow::bail!("give an agent or --session"),
    };
    let mut talk = Talk::open(&client, session.clone(), options.wait, output).await?;
    if output.is_text() {
        eprintln!("Session {session}. Ctrl-D to leave.");
    }
    let typing = output.is_text() && io::stdin().is_terminal();
    let mut lines = lines();
    let mut failed = None;
    loop {
        if typing {
            print!("{} ", console::style(">").cyan().bold());
            io::stdout().flush()?;
        }
        let prompt = tokio::select! {
            line = lines.recv() => line,
            _ = tokio::signal::ctrl_c() => None,
        };
        let Some(prompt) = prompt else {
            break;
        };
        if prompt.trim().is_empty() {
            continue;
        }
        match talk.say(&prompt).await {
            Ok(answer) if !output.is_text() => output.print_item(&completed(&session, &answer)),
            Ok(answer) if !talk.live.stream => println!("{answer}"),
            Ok(_) => {}
            Err(error) if !output.is_text() => {
                output.print_item(&json!({
                    "session_id": session,
                    "status": "failed",
                    "error": Failure::of(&error).to_json(),
                }));
                failed = Some(error);
            }
            Err(error) => {
                report(output, &error);
                failed = Some(error);
            }
        }
    }
    if typing {
        println!();
        ui::detail(format!(
            "Continue with {}",
            ui::cmd(format!("agentd chat --session {session}"))
        ));
    }
    // A person has seen each failure. A script needs the exit code too.
    match failed {
        Some(_) if !typing => Err(
            Failure::new("turn_failed", "not every message was answered")
                .in_session(&session)
                .into(),
        ),
        _ => Ok(()),
    }
}

/// `agentd history`: the saved conversation, without calling a model.
pub async fn history(session: &str, connection: &Connection, output: Output) -> Result<()> {
    let session = session_id(session)?;
    let client = Client::new(connection)?;
    let reply = client
        .get(&format!("/v1/sessions/{session}/messages"))
        .await?;
    if !output.is_text() {
        output.print(&reply);
        return Ok(());
    }
    for message in reply["data"].as_array().into_iter().flatten() {
        let role = message["role"].as_str().unwrap_or("unknown");
        let name = console::style(format!("{role}:")).bold();
        let name = if role == "agent" { name.cyan() } else { name };
        for part in message["content"].as_array().into_iter().flatten() {
            if part["type"] == "text"
                && let Some(text) = part["text"].as_str()
            {
                println!("{name} {text}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::client::tests::{connect, serve};
    use super::*;
    use axum::http::{HeaderMap, header};
    use axum::response::IntoResponse;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use futures::StreamExt;

    #[test]
    fn labels_are_parsed_without_silent_overrides() {
        assert_eq!(labels(&["org=one".into()]).unwrap()["org"], "one");
        assert!(labels(&["org".into()]).is_err());
        assert!(labels(&["org=".into()]).is_err());
        assert!(labels(&["org=one".into(), "org=two".into()]).is_err());
    }

    fn message(kind: &str, id: &str, text: &str, metadata: Value) -> Value {
        json!({ "type": kind, "data": { "message": {
            "id": id, "metadata": metadata, "content": [{ "type": "text", "text": text }]
        }}})
    }

    /// A session whose turn emits `events` after each message, with an older
    /// turn's end still on the stream.
    async fn server(events: Vec<Value>) -> Client {
        let (tx, _) = tokio::sync::broadcast::channel::<Value>(64);
        let (stream, sent) = (tx.clone(), tx);
        let auth = |headers: &HeaderMap| {
            assert_eq!(headers[header::AUTHORIZATION], "Bearer test-key");
        };
        let app = Router::new()
            .route(
                "/v1/sessions",
                post(
                    move |headers: HeaderMap, Json(body): Json<Value>| async move {
                        auth(&headers);
                        assert_eq!(body["agent_id"], "helper");
                        assert_eq!(body["labels"]["org"], "one");
                        Json(json!({ "id": "session_123" }))
                    },
                ),
            )
            .route(
                "/v1/sessions/session_123/agent",
                get(|| async { Json(json!({ "model": { "provider": "openai" } })) }),
            )
            .route(
                "/v1/sessions/session_123/sse",
                get(move || {
                    let events = tokio_stream::wrappers::BroadcastStream::new(stream.subscribe());
                    async move {
                        let frames = events
                            .map(|event| event.map(|event| format!("event: x\ndata: {event}\n\n")));
                        (
                            [(header::CONTENT_TYPE, "text/event-stream")],
                            axum::body::Body::from_stream(frames),
                        )
                            .into_response()
                    }
                }),
            )
            .route(
                "/v1/sessions/session_123/messages",
                post(move |Json(body): Json<Value>| async move {
                    let id = body["id"].as_str().unwrap();
                    let _ = sent.send(json!({ "type": "turn.completed", "data": {} }));
                    let _ = sent.send(message("input.message", id, "hello", Value::Null));
                    for event in events {
                        let _ = sent.send(event);
                    }
                    Json(json!({ "id": id }))
                }),
            );
        connect(&serve(app).await, Some("test-key"))
    }

    fn options() -> ClientOptions {
        ClientOptions {
            labels: vec!["org=one".into()],
            wait: Wait { timeout: 20 },
        }
    }

    async fn ask(client: &Client) -> Result<String> {
        let session = create(client, "helper", &options()).await?;
        assert_eq!(session, "session_123");
        Talk::open(client, session, options().wait, Output::Json)
            .await?
            .say("hello")
            .await
    }

    #[tokio::test]
    async fn an_answer_is_the_agents_text_from_the_messages_own_turn() {
        let client = server(vec![
            message(
                "output.message.completed",
                "m1",
                "Let me look.",
                Value::Null,
            ),
            json!({ "type": "tool.started", "data": { "tool_call": { "name": "web_fetch" } } }),
            message("output.message.completed", "m2", "world", Value::Null),
            json!({ "type": "turn.completed", "data": {} }),
        ])
        .await;
        assert_eq!(ask(&client).await.unwrap(), "Let me look.\nworld");
    }

    #[tokio::test]
    async fn a_failed_turn_says_which_provider_has_no_key() {
        let client = server(vec![
            message(
                "output.message.completed",
                "m1",
                "The AI provider is not set up correctly.",
                json!({ "error_code": "provider_misconfigured" }),
            ),
            json!({ "type": "turn.failed", "data": {
                "error": "The AI provider is not set up correctly.",
                "error_code": "provider_misconfigured",
            }}),
        ])
        .await;
        let failure = Failure::of(&ask(&client).await.unwrap_err());
        assert_eq!(failure.code, "provider_misconfigured");
        assert_eq!(failure.session.as_deref(), Some("session_123"));
        let hint = failure.hint.unwrap();
        assert!(hint.contains("agentd providers set openai"), "{hint}");
        assert!(hint.contains("OPENAI_API_KEY"), "{hint}");
    }
}
