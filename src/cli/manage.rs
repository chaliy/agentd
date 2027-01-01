//! `agentd agents` and `agentd sessions`: what is on the server, and the
//! small changes to it.

use agentskit_cli_contract::ui;
use anyhow::Result;
use reqwest::Method;
use serde_json::{Value, json};

use super::args::{Agents, Sessions};
use super::client::{Client, Connection, segment, session_id};
use super::output::{Failure, Output, table};

/// Say what was done, in both kinds of output.
pub(super) fn done(output: Output, id: &str, outcome: &str) {
    if output.is_text() {
        println!("{outcome:<10} {id}");
    } else {
        output.print(&json!({ "id": id, "outcome": outcome }));
    }
}

fn no_agent(error: anyhow::Error, agent: &str) -> anyhow::Error {
    let mut failure = Failure::of(&error);
    if failure.status == Some(404) {
        failure.message = format!("no agent {agent} on this server");
        failure.hint = Some("See `agentd agents list`".into());
    }
    failure.into()
}

pub async fn agents(command: Agents, connection: &Connection, output: Output) -> Result<()> {
    let client = Client::new(connection)?;
    match command {
        Agents::List => {
            let listed = client.get("/v1/agents").await?;
            if !output.is_text() {
                output.print(&listed);
                return Ok(());
            }
            let rows: Vec<_> = listed["data"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|agent| {
                    vec![
                        cell(&agent["id"]),
                        cell(&agent["revision"]),
                        cell(&agent["name"]),
                    ]
                })
                .collect();
            if rows.is_empty() {
                ui::note("No agents yet. Push one with `agentd push`");
            } else {
                table(&["ID", "REVISION", "NAME"], &rows);
            }
        }
        Agents::Show { agent } => {
            let found = client
                .get(&format!("/v1/agents/{}", segment(&agent)?))
                .await
                .map_err(|error| no_agent(error, &agent))?;
            if output.is_text() {
                eprintln!(
                    "{}",
                    ui::dim(format!("{agent} (revision {})", cell(&found["revision"])))
                );
                // What a file for `agentd push` holds.
                println!("{}", Output::Yaml.render(&found["definition"]));
            } else {
                output.print(&found);
            }
        }
        Agents::Delete { agent } => {
            let path = format!("/v1/agents/{}", segment(&agent)?);
            // The API deletes what is not there without a word. A person who
            // mistyped the name wants to know.
            client
                .get(&path)
                .await
                .map_err(|error| no_agent(error, &agent))?;
            client.call(Method::DELETE, &path, None).await?;
            done(output, &agent, "deleted");
        }
    }
    Ok(())
}

pub async fn sessions(command: Sessions, connection: &Connection, output: Output) -> Result<()> {
    let client = || Client::new(connection);
    match command {
        Sessions::List {
            agent,
            labels,
            limit,
            after,
        } => {
            let mut path = format!("/v1/sessions?limit={limit}");
            for (name, value) in super::run_chat::labels(&labels)? {
                path.push_str(&format!("&label={}", segment(&format!("{name}={value}"))?));
            }
            if let Some(agent) = &agent {
                path.push_str(&format!(
                    "&label={}",
                    segment(&format!("agentd.agent={agent}"))?
                ));
            }
            if let Some(cursor) = &after {
                path.push_str(&format!("&cursor={}", segment(cursor)?));
            }
            let listed = client()?.get(&path).await?;
            if !output.is_text() {
                output.print(&listed);
                return Ok(());
            }
            let rows: Vec<_> = listed["data"]
                .as_array()
                .into_iter()
                .flatten()
                .map(session_row)
                .collect();
            if rows.is_empty() {
                ui::note("No sessions. Start one with `agentd chat AGENT`");
            } else {
                table(&["ID", "AGENT", "CREATED", "STATE", "TITLE"], &rows);
            }
            if let Some(next) = listed["next_cursor"].as_str() {
                ui::detail(format!("More with --after {next}"));
            }
        }
        Sessions::Logs { session } => {
            super::run_chat::history(&session, connection, output).await?
        }
        Sessions::Show { session } => {
            let session = session_id(&session)?;
            let found = client()?.get(&format!("/v1/sessions/{session}")).await?;
            if output.is_text() {
                println!("{}", Output::Yaml.render(&found));
            } else {
                output.print(&found);
            }
        }
        Sessions::Send {
            session,
            prompt,
            wait,
        } => super::run_chat::send(&session, &prompt, wait, connection, output).await?,
        Sessions::Cancel { session } => {
            let session = session_id(&session)?;
            client()?
                .post(&format!("/v1/sessions/{session}/cancel"), &json!({}))
                .await?;
            done(output, &session, "cancelled");
        }
        Sessions::Delete { session } => {
            let session = session_id(&session)?;
            client()?
                .call(Method::DELETE, &format!("/v1/sessions/{session}"), None)
                .await?;
            done(output, &session, "deleted");
        }
    }
    Ok(())
}

pub(super) fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn session_row(session: &Value) -> Vec<String> {
    let created = session["created_ms"]
        .as_i64()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|at| at.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_default();
    let state = match session["running"].as_bool() {
        Some(true) => "running",
        _ => "idle",
    };
    vec![
        cell(&session["id"]),
        cell(&session["agent"]),
        created,
        state.to_owned(),
        cell(&session["title"]),
    ]
}
