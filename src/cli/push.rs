//! `agentd push ./agents`: push agents from disk to an install
//! (`PUT /v1/agents/{id}`), the way a controller keeps its agents in git.
//!
//! Decisions:
//! - Every source is read before the first request, so a broken file stops a
//!   push before it changes anything.
//! - Unchanged agents keep their revision (the install compares), so
//!   pushing the same folder twice changes nothing.
//! - `--prune` deletes the install's agents that have no file; without it
//!   nothing is ever deleted. It needs a folder that holds agents: on an
//!   empty one, or on a single agent, it would delete everything else.
//!   Sessions already running keep their copy.
//! - `--dry-run` only reads. It is worked out here rather than asked of the
//!   server, because an older server would ignore the question and push.

use std::path::Path;

use anyhow::Result;
use reqwest::Method;
use serde_json::{Value, json};

use super::client::{Client, segment};
use super::output::{Failure, Output};
use super::packages::{self, Source};

/// What a push did to one agent.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Pushed {
    pub id: String,
    /// `created`, `updated`, `unchanged`, `deleted`.
    pub outcome: &'static str,
    pub revision: u64,
    /// What the server says will not work yet, such as a missing provider.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

pub struct Options {
    pub prune: bool,
    pub dry_run: bool,
}

/// `PROVIDER/MODEL`: the first slash separates them, a model id may have more.
pub fn provider_and_model(value: &str) -> Result<(&str, &str)> {
    value
        .split_once('/')
        .filter(|(provider, name)| !provider.trim().is_empty() && !name.trim().is_empty())
        .ok_or_else(|| {
            Failure::new("invalid_model", format!("{value:?} names no provider"))
                .hint("Use PROVIDER/MODEL, for example openai/gpt-6-luna")
                .into()
        })
}

/// The agent `--model` and `--instructions` describe.
pub fn inline(id: &str, model: &str, instructions: &str) -> Result<Source> {
    if !crate::install::valid_name(id) || matches!(id, "." | "..") {
        return Err(
            Failure::new("invalid_name", format!("{id:?} is not an agent name"))
                .hint("Use letters, digits, `-`, `_` and `.`")
                .into(),
        );
    }
    if instructions.trim().is_empty() {
        return Err(Failure::new("invalid_agent", "--instructions cannot be empty").into());
    }
    let (provider, name) = provider_and_model(model)?;
    Ok(Source {
        id: id.to_owned(),
        path: id.into(),
        definition: json!({
            "name": id, "instructions": instructions,
            "model": { "provider": provider, "model": name }
        }),
    })
}

/// The agents to push from `path`, refusing a prune that would empty a server.
pub fn sources(path: &Path, prune: bool) -> Result<Vec<Source>> {
    if prune && path.exists() && !packages::is_collection(path) {
        return Err(Failure::new(
            "unsafe_prune",
            format!(
                "{} is one agent, so --prune would delete every other agent on the server",
                path.display()
            ),
        )
        .hint("Give --prune the folder that holds all of them, or drop it")
        .into());
    }
    packages::read(path).map_err(|error| {
        // Someone who meant a name, not a path.
        let failure = Failure::of(&error);
        match path.to_str() {
            Some(name) if failure.code == "no_such_path" && !name.contains('/') => failure
                .hint(format!(
                    "Give an agent file or folder, or define it here: agentd push {name} --model PROVIDER/MODEL --instructions TEXT"
                ))
                .into(),
            _ => error,
        }
    })
}

/// The server's agents that have no source.
async fn extra(client: &Client, sources: &[Source]) -> Result<Vec<(String, u64)>> {
    let listed = client.get("/v1/agents").await?;
    Ok(listed["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = entry["id"].as_str().filter(|id| !id.is_empty())?;
            let kept = sources.iter().any(|source| source.id == id);
            (!kept).then(|| (id.to_owned(), entry["revision"].as_u64().unwrap_or(0)))
        })
        .collect())
}

/// What the server holds for `id`, if anything.
pub async fn current(client: &Client, id: &str) -> Result<Option<Value>> {
    match client.get(&format!("/v1/agents/{}", segment(id)?)).await {
        Ok(agent) => Ok(Some(agent)),
        Err(error) if Failure::of(&error).status == Some(404) => Ok(None),
        Err(error) => Err(error),
    }
}

/// What pushing `sources` would do, changing nothing.
async fn plan(client: &Client, sources: &[Source], prune: bool) -> Result<Vec<Pushed>> {
    let mut out = Vec::new();
    for source in sources {
        let (outcome, revision) = match current(client, &source.id).await? {
            None => ("created", 1),
            Some(agent) => {
                let revision = agent["revision"].as_u64().unwrap_or(0);
                let card = source.definition.get("definition").is_some()
                    && source.definition["catalog"] != agent["catalog"];
                match &agent["definition"] == packages::unwrapped(&source.definition) && !card {
                    true => ("unchanged", revision),
                    false => ("updated", revision + 1),
                }
            }
        };
        out.push(Pushed {
            id: source.id.clone(),
            outcome,
            revision,
            warnings: Vec::new(),
        });
    }
    if prune {
        out.extend(extra(client, sources).await?.into_iter().map(deleted));
    }
    Ok(out)
}

fn deleted((id, revision): (String, u64)) -> Pushed {
    Pushed {
        id,
        outcome: "deleted",
        revision,
        warnings: Vec::new(),
    }
}

/// Push `sources`, adding each outcome to `out` as it happens, so a failure
/// part way still shows what was done.
async fn publish(
    client: &Client,
    sources: &[Source],
    prune: bool,
    out: &mut Vec<Pushed>,
) -> Result<()> {
    for source in sources {
        let path = format!("/v1/agents/{}", segment(&source.id)?);
        let body = client
            .call(Method::PUT, &path, Some(&source.definition))
            .await
            .map_err(|error| {
                let mut failure = Failure::of(&error);
                // The server speaks about the definition; say which file.
                if failure
                    .status
                    .is_some_and(|status| status == 400 || status == 422)
                {
                    failure.message = format!("{}: {}", source.path.display(), failure.message);
                }
                failure
            })?;
        let revision = body["revision"].as_u64().unwrap_or(0);
        let outcome = match (body["changed"].as_bool(), revision) {
            (Some(false), _) => "unchanged",
            (_, 1) => "created",
            _ => "updated",
        };
        out.push(Pushed {
            id: source.id.clone(),
            outcome,
            revision,
            warnings: body["warnings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|warning| warning.as_str().map(str::to_owned))
                .collect(),
        });
    }
    if prune {
        for entry in extra(client, sources).await? {
            client
                .call(
                    Method::DELETE,
                    &format!("/v1/agents/{}", segment(&entry.0)?),
                    None,
                )
                .await?;
            out.push(deleted(entry));
        }
    }
    Ok(())
}

pub async fn push(
    client: &Client,
    sources: &[Source],
    options: Options,
    output: Output,
) -> Result<()> {
    let mut done = Vec::new();
    let result = if options.dry_run {
        plan(client, sources, options.prune)
            .await
            .map(|planned| done = planned)
    } else {
        publish(client, sources, options.prune, &mut done).await
    };
    if output.is_text() {
        for p in &done {
            println!("{} {} (revision {})", colored(p.outcome), p.id, p.revision);
        }
        for p in &done {
            for warning in &p.warnings {
                agentskit_cli_contract::ui::warn(format!("{}: {warning}", p.id));
            }
        }
        let mut warnings = done.iter().flat_map(|p| &p.warnings);
        if warnings.any(|warning| warning.contains("no provider")) {
            agentskit_cli_contract::ui::detail("Create a provider with `agentd providers set`");
        }
        for source in sources {
            packages::warn_ignored(&source.id, &source.ignored());
        }
        if options.dry_run && result.is_ok() {
            agentskit_cli_contract::ui::note("Dry run: nothing was changed");
        }
    } else if result.is_ok() || !done.is_empty() {
        output.print(&json!({ "dry_run": options.dry_run, "agents": done }));
    }
    result
}

/// The outcome in its column, colored by how much it matters.
fn colored(outcome: &str) -> console::StyledObject<String> {
    let cell = console::style(format!("{outcome:<10}"));
    match outcome {
        "created" => cell.green(),
        "updated" => cell.yellow(),
        "deleted" => cell.red(),
        _ => cell.dim(),
    }
}

/// `agentd diff`: what a push would change, field by field.
pub async fn diff(
    client: Option<&Client>,
    sources: &[Source],
    against: Option<&Path>,
    output: Output,
) -> Result<()> {
    let other = against.map(packages::read).transpose()?;
    let mut agents = Vec::new();
    for source in sources {
        let before = match (&other, client) {
            // Two single agents compare whatever they are called.
            (Some(other), _) if other.len() == 1 && sources.len() == 1 => {
                Some(other[0].definition.clone())
            }
            (Some(other), _) => other
                .iter()
                .find(|o| o.id == source.id)
                .map(|o| o.definition.clone()),
            (None, Some(client)) => current(client, &source.id).await?,
            (None, None) => None,
        };
        let changes = match &before {
            Some(before) => packages::changes(before, &source.definition)?,
            None => Vec::new(),
        };
        let outcome = match (&before, changes.is_empty()) {
            (None, _) => "created",
            (Some(_), true) => "unchanged",
            (Some(_), false) => "updated",
        };
        if output.is_text() {
            println!("{} {}", colored(outcome), source.id);
            packages::print_changes(&changes);
        }
        agents.push(json!({ "id": source.id, "outcome": outcome, "changes": changes }));
    }
    if !output.is_text() {
        let changed = agents.iter().any(|agent| agent["outcome"] != "unchanged");
        output.print(&json!({ "changed": changed, "agents": agents }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::client::tests::{connect, serve};
    use super::*;
    use axum::extract::{Path as Route, State};
    use axum::http::StatusCode;
    use axum::routing::{get, put};
    use axum::{Json, Router};
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    type Agents = Arc<Mutex<BTreeMap<String, Value>>>;

    /// A server that keeps agents, and refuses one called `bad` in words.
    async fn server(ids: &[&str]) -> (Client, Agents) {
        let agents: Agents = Arc::default();
        for id in ids {
            let source = inline(id, "openai/gpt-6-luna", "Old.").unwrap();
            agents
                .lock()
                .unwrap()
                .insert((*id).into(), source.definition);
        }
        let app = Router::new()
            .route(
                "/v1/agents",
                get(|State(agents): State<Agents>| async move {
                    let ids: Vec<Value> = agents
                        .lock()
                        .unwrap()
                        .keys()
                        .map(|id| json!({ "id": id, "revision": 1 }))
                        .collect();
                    Json(json!({ "data": ids }))
                }),
            )
            .route(
                "/v1/agents/{id}",
                put(
                    |State(agents): State<Agents>,
                     Route(id): Route<String>,
                     Json(body): Json<Value>| async move {
                        if id == "bad" {
                            return Err((StatusCode::BAD_REQUEST, "agent: unknown field `modle`"));
                        }
                        let before = agents.lock().unwrap().insert(id.clone(), body.clone());
                        let changed = before.as_ref() != Some(&body);
                        let revision = 1 + u64::from(before.is_some() && changed);
                        Ok(Json(
                            json!({ "id": id, "revision": revision, "changed": changed }),
                        ))
                    },
                )
                .get(
                    |State(agents): State<Agents>, Route(id): Route<String>| async move {
                        match agents.lock().unwrap().get(&id) {
                            Some(found) => Ok(Json(
                                json!({ "id": id, "revision": 1, "definition": found }),
                            )),
                            None => Err((StatusCode::NOT_FOUND, "no agent")),
                        }
                    },
                )
                .delete(
                    |State(agents): State<Agents>, Route(id): Route<String>| async move {
                        agents.lock().unwrap().remove(&id);
                        StatusCode::NO_CONTENT
                    },
                ),
            )
            .with_state(agents.clone());
        (connect(&serve(app).await, None), agents)
    }

    fn outcomes(done: &[Pushed]) -> Vec<(&str, &str)> {
        done.iter().map(|p| (p.id.as_str(), p.outcome)).collect()
    }

    #[test]
    fn inline_preserves_model_paths_and_rejects_incomplete_definitions() {
        let agent = inline("bike-shop", "openrouter/meta/muse-ember-1.1", "Hello").unwrap();
        assert_eq!(agent.definition["model"]["provider"], "openrouter");
        assert_eq!(agent.definition["model"]["model"], "meta/muse-ember-1.1");
        for invalid in ["missing", "/model", "openai/"] {
            assert!(inline("test", invalid, "hello").is_err());
        }
        assert!(inline("../test", "a/b", "hello").is_err());
        assert!(inline("test", "a/b", " ").is_err());
    }

    #[tokio::test]
    async fn a_refused_push_names_the_file_and_the_servers_reason() {
        let (client, _) = server(&[]).await;
        let sources = [
            inline("good", "openai/x", "Hi.").unwrap(),
            inline("bad", "openai/x", "Hi.").unwrap(),
        ];
        let mut done = Vec::new();
        let error = publish(&client, &sources, false, &mut done)
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "bad: agent: unknown field `modle`");
        assert_eq!(outcomes(&done), [("good", "created")]);
    }

    #[tokio::test]
    async fn a_dry_run_says_what_a_push_does_and_changes_nothing() {
        let (client, agents) = server(&["helper", "old", "same"]).await;
        let sources = [
            inline("helper", "openai/gpt-6-luna", "New.").unwrap(),
            inline("new", "openai/gpt-6-luna", "New.").unwrap(),
            inline("same", "openai/gpt-6-luna", "Old.").unwrap(),
        ];
        let before = agents.lock().unwrap().clone();
        let planned = plan(&client, &sources, true).await.unwrap();
        assert_eq!(*agents.lock().unwrap(), before);
        let mut done = Vec::new();
        publish(&client, &sources, true, &mut done).await.unwrap();
        assert_eq!(planned, done);
        assert_eq!(
            outcomes(&done),
            [
                ("helper", "updated"),
                ("new", "created"),
                ("same", "unchanged"),
                ("old", "deleted")
            ]
        );
        assert!(!agents.lock().unwrap().contains_key("old"));
    }

    #[test]
    fn a_prune_needs_a_folder_that_holds_agents() {
        let dir = tempfile::tempdir().unwrap();
        let refused = |path: &Path| Failure::of(&sources(path, true).unwrap_err()).code;
        assert_eq!(refused(dir.path()), "no_agents");
        let file = dir.path().join("helper.json");
        std::fs::write(&file, r#"{"name":"helper","instructions":"Hi."}"#).unwrap();
        assert_eq!(refused(&file), "unsafe_prune");
        assert_eq!(sources(dir.path(), true).unwrap().len(), 1);
    }
}
