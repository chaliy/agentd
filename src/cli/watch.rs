//! `agentd watch`: what happens in a session, as it happens.
//!
//! Decisions:
//! - Text shows what a person follows a session for: messages, tools and how
//!   turns end. Every other event is in the JSON output, whole.
//! - `--until-idle` asks the server whether anything is left rather than
//!   stopping at the first finished turn: messages may be queued behind it.

use std::io::{self, IsTerminal, Write};

use agentskit_cli_contract::ui;
use anyhow::Result;
use console::style;
use serde_json::Value;

use super::client::{Client, Connection, session_id};
use super::events::{self, Events, From};
use super::output::{Failure, Output};

pub struct Options {
    pub new: bool,
    pub since: Option<String>,
    pub until_idle: bool,
    pub deltas: bool,
}

pub async fn watch(
    session: &str,
    options: Options,
    connection: &Connection,
    output: Output,
) -> Result<()> {
    tokio::select! {
        done = follow(session, options, connection, output) => done,
        // How a person ends it; not a failure.
        _ = tokio::signal::ctrl_c() => {
            println!();
            Ok(())
        }
    }
}

async fn follow(
    session: &str,
    options: Options,
    connection: &Connection,
    output: Output,
) -> Result<()> {
    let session = session_id(session)?;
    let client = Client::new(connection)?;
    let from = match options.since {
        Some(id) => From::After(id),
        None if options.new => From::Now,
        None => From::Start,
    };
    let filter: &[(&str, &str)] = match options.deltas {
        true => &[],
        false => &[
            ("exclude", "output.message.delta"),
            ("exclude", "reason.thinking.delta"),
        ],
    };
    let mut events = Events::open(&client, &session, from, filter).await?;
    if output.is_text() && io::stderr().is_terminal() {
        ui::detail(format!("Watching {session}. Ctrl-C to stop."));
    }
    let mut lines = Lines::default();
    let mut seen = None;
    // What a session already idle has left to show: nothing past this.
    let mut check = options.until_idle;
    loop {
        if check && let Some(succeeded) = idle(&client, &session, seen, options.new).await? {
            lines.end();
            return match succeeded {
                true => Ok(()),
                false => Err(
                    Failure::new("turn_failed", "the session's last turn failed")
                        .in_session(&session)
                        .into(),
                ),
            };
        }
        let event = events.next().await?;
        seen = event["sequence"].as_i64().or(seen);
        if output.is_text() {
            lines.show(&event);
        } else {
            output.print_item(&event);
        }
        check = options.until_idle && event["sequence"].is_i64();
    }
}

/// Whether the session has nothing left to do and everything up to now was
/// shown; then whether its last turn succeeded.
async fn idle(
    client: &Client,
    session: &str,
    seen: Option<i64>,
    only_new: bool,
) -> Result<Option<bool>> {
    let state = client.get(&format!("/v1/sessions/{session}")).await?;
    let last = state["last_sequence"].as_i64().unwrap_or(0);
    let shown = only_new || last == 0 || seen.is_some_and(|seen| seen >= last);
    let busy = !state["active"].is_null() || state["inbox"].as_u64().unwrap_or(0) > 0;
    Ok((shown && !busy).then(|| state["last_turn_succeeded"] != false))
}

/// Events as lines for a person.
#[derive(Default)]
struct Lines {
    /// Inside a message that is being printed piece by piece.
    open: bool,
}

impl Lines {
    fn end(&mut self) {
        if std::mem::take(&mut self.open) {
            println!();
        }
    }

    fn show(&mut self, event: &Value) {
        if event["type"] == "output.message.delta" {
            if !self.open {
                print!("{} ", style("agent:").cyan().bold());
                self.open = true;
            }
            print!("{}", event["data"]["delta"].as_str().unwrap_or_default());
            let _ = io::stdout().flush();
            return;
        }
        let streamed = self.open;
        if let Some(line) = line(event, streamed) {
            self.end();
            println!("{line}");
        } else if event["type"] == "output.message.completed" {
            self.end();
        }
    }
}

fn line(event: &Value, streamed: bool) -> Option<String> {
    let data = &event["data"];
    let reason = || {
        data["error"]
            .as_str()
            .or_else(|| data["reason"].as_str())
            .unwrap_or("no reason given")
            .to_owned()
    };
    Some(match event["type"].as_str()? {
        "input.message" => format!("{} {}", style("user:").bold(), events::text(event)),
        "output.message.completed" => {
            let text = events::text(event);
            if streamed || text.is_empty() {
                return None;
            }
            format!("{} {text}", style("agent:").cyan().bold())
        }
        "tool.started" => style(format!("· {}", events::tools(event)))
            .dim()
            .to_string(),
        "tool.completed" if data["status"].as_str().is_some_and(|s| s != "success") => {
            style(format!(
                "· {} {}",
                events::tools(event),
                data["status"].as_str().unwrap_or_default()
            ))
            .yellow()
            .to_string()
        }
        "tool.call_requested" => style(format!(
            "waiting for the app to answer {}",
            events::tools(event)
        ))
        .yellow()
        .to_string(),
        "turn.completed" => style("✓ turn completed").dim().to_string(),
        "turn.failed" => {
            let code = data["error_code"].as_str().unwrap_or("turn_failed");
            style(format!("✗ turn failed: {} ({code})", reason()))
                .red()
                .to_string()
        }
        "turn.cancelled" => style("✗ turn cancelled").yellow().to_string(),
        "turn.sealed" => style(format!("✗ turn stopped: {}", reason()))
            .red()
            .to_string(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shown(event: Value) -> Option<String> {
        line(&event, false).map(|line| console::strip_ansi_codes(&line).into_owned())
    }

    #[test]
    fn a_person_sees_messages_tools_and_how_turns_end() {
        let message = json!({ "message": { "content": [{ "type": "text", "text": "Hi" }] } });
        assert_eq!(
            shown(json!({ "type": "input.message", "data": message })).unwrap(),
            "user: Hi"
        );
        assert_eq!(
            shown(json!({ "type": "output.message.completed", "data": message })).unwrap(),
            "agent: Hi"
        );
        assert_eq!(
            shown(json!({ "type": "turn.failed", "data": { "error": "No key", "error_code": "provider_misconfigured" } })).unwrap(),
            "✗ turn failed: No key (provider_misconfigured)"
        );
        assert!(shown(json!({ "type": "reason.started", "data": {} })).is_none());
    }
}
