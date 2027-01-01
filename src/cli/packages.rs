//! Agent definitions on disk: reading, checking, comparing and starting one.
//! Everything here works without a server except `diff` against one.
//!
//! Decisions:
//! - Every layout of the Everruns agent package reads through the Framework's
//!   own loader: a folder with `agent.toml` (or `.md`, `.yaml`, `.json`), its
//!   `instructions.md`, `skills/` and `files/`, or a ZIP of one. Assets are
//!   inlined, so the server gets one self-contained definition.
//! - A folder is either one package or a collection: a manifest at its top
//!   makes it a package. A collection holds flat files and package folders.
//! - A flat file's id is its name; a package's id is its manifest's `name`,
//!   since `agent.toml` names nothing.
//! - A self-contained JSON or YAML file is sent as written, not normalized.
//!   A controller may keep a compiled definition there, or a body with a
//!   `catalog` card, and pushing it again must not create a revision.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use agentskit::{AgentPackage, PackageError, PackageFormat};
use agentskit_cli_contract::ui;
use anyhow::Result;
use serde_json::{Value, json};

use super::output::{Failure, Output};
use crate::host::Host;

const MANIFESTS: [&str; 5] = [
    "agent.toml",
    "agent.md",
    "agent.yaml",
    "agent.yml",
    "agent.json",
];

/// Package fields another host acts on and agentd does not.
const IGNORED: [&str; 7] = [
    "harness",
    "model_role",
    "model_preset",
    "channels",
    "triggers",
    "agents",
    "members",
];

const LAYOUTS: &str = "Give a package folder with an agent.toml, one .json, .yaml, .toml, .md or .zip file, or a folder of them. `agentd init NAME` starts a new one";

/// One agent read from disk.
#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub path: PathBuf,
    pub definition: Value,
}

impl Source {
    /// The definition without a controller's `catalog` card around it.
    fn package(&self) -> &Value {
        unwrapped(&self.definition)
    }

    /// Fields of the package that agentd accepts but does not act on.
    pub fn ignored(&self) -> Vec<&'static str> {
        let package = self.package();
        IGNORED
            .into_iter()
            .filter(|field| match &package[*field] {
                Value::Null => false,
                Value::Array(items) => !items.is_empty(),
                Value::Object(fields) => !fields.is_empty(),
                _ => true,
            })
            .collect()
    }
}

/// A pushed body's package: a controller may wrap it with a card.
pub fn unwrapped(body: &Value) -> &Value {
    body.get("definition").unwrap_or(body)
}

fn manifest_of(dir: &Path) -> bool {
    MANIFESTS.iter().any(|name| dir.join(name).is_file())
}

/// Whether `path` holds many agents rather than one.
pub fn is_collection(path: &Path) -> bool {
    path.is_dir() && !manifest_of(path)
}

/// The agents at `path`, by id. Never empty.
pub fn read(path: &Path) -> Result<Vec<Source>> {
    let shown = path.display();
    if !path.exists() {
        return Err(
            Failure::new("no_such_path", format!("{shown}: no such file or folder"))
                .hint(LAYOUTS)
                .into(),
        );
    }
    if !is_collection(path) {
        return Ok(vec![read_one(path)?]);
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let child = entry?.path();
        let agent = if child.is_dir() {
            manifest_of(&child)
        } else {
            // Markdown and archives only by name: a folder of agents has a
            // README beside them.
            matches!(extension(&child), "json" | "yaml" | "yml" | "toml")
        };
        if agent {
            found.push(read_one(&child)?);
        }
    }
    if found.is_empty() {
        return Err(
            Failure::new("no_agents", format!("{shown}: no agents in this folder"))
                .hint(LAYOUTS)
                .into(),
        );
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    if let Some(pair) = found.windows(2).find(|pair| pair[0].id == pair[1].id) {
        return Err(Failure::new(
            "duplicate_agent",
            format!(
                "{} and {} both define agent {}",
                pair[0].path.display(),
                pair[1].path.display(),
                pair[0].id
            ),
        )
        .hint("A flat file is named by its filename, a package by `name` in its manifest")
        .into());
    }
    Ok(found)
}

fn extension(path: &Path) -> &str {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
}

fn read_one(path: &Path) -> Result<Source> {
    let conventional = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| MANIFESTS.contains(&name));
    let flat = path.is_file() && !conventional && extension(path) != "zip";
    let raw = match extension(path) {
        "json" | "yaml" | "yml" if flat => Some(parse(path)?),
        _ => None,
    };
    let mut definition = match raw {
        Some(raw) if !needs_folder(path, &raw) => raw,
        _ => {
            let package = AgentPackage::load(path).map_err(|e| invalid(path, &e))?;
            let text = package
                .to_string(PackageFormat::Json)
                .map_err(|e| invalid(path, &e))?;
            serde_json::from_str(&text)?
        }
    };
    let id = if flat {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
    } else {
        definition["name"].as_str().unwrap_or_default()
    };
    if !crate::install::valid_name(id) || matches!(id, "." | "..") {
        return Err(Failure::new(
            "invalid_name",
            format!("{}: {id:?} is not an agent ID", path.display()),
        )
        .hint("Use letters, digits, `-`, `_` and `.`")
        .into());
    }
    let id = id.to_owned();
    if flat {
        // As the server does, so `validate`, `diff` and a dry run see the
        // definition that a push stores.
        let package = match definition.get("definition") {
            Some(_) => &mut definition["definition"],
            None => &mut definition,
        };
        crate::install::agent_name::settle(&id, package, true)
            .map_err(|e| Failure::new("invalid_agent", format!("{}: {e}", path.display())))?;
    }
    Ok(Source {
        id,
        path: path.to_owned(),
        definition,
    })
}

fn parse(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path)?;
    let parsed: Result<Value, String> = if extension(path) == "json" {
        serde_json::from_str(&text).map_err(|e| e.to_string())
    } else {
        serde_saphyr::from_str_with_options(
            &text,
            serde_saphyr::options! {
                strict_booleans: true,
                merge_keys: serde_saphyr::MergeKeyPolicy::AsOrdinary,
                with_snippet: false,
            },
        )
        .map_err(|e| e.to_string())
    };
    let value =
        parsed.map_err(|e| Failure::new("invalid_agent", format!("{}: {e}", path.display())))?;
    if !value.is_object() {
        return Err(Failure::new(
            "invalid_agent",
            format!(
                "{}: an agent is an object with a name, instructions and a model",
                path.display()
            ),
        )
        .into());
    }
    Ok(value)
}

/// Whether a flat definition points at files beside it.
fn needs_folder(path: &Path, raw: &Value) -> bool {
    if raw.get("definition").is_some() {
        return false;
    }
    let listed = |field: &str| raw[field].as_array().is_some_and(|items| !items.is_empty());
    let sources = |field: &str| {
        raw[field].as_array().is_some_and(|files| {
            files
                .iter()
                .any(|f| f.is_string() || f["source"].is_string())
        })
    };
    raw["instructions_file"].is_string()
        || raw["avatar"].is_string()
        || listed("skills")
        || sources("files")
        || sources("initial_files")
        || (raw.get("instructions").is_none()
            && raw.get("system_prompt").is_none()
            && path.with_file_name("instructions.md").is_file())
}

fn diagnostics(error: &PackageError) -> Vec<String> {
    error
        .0
        .iter()
        .map(|d| match d.path.is_empty() {
            true => d.message.clone(),
            false => format!("{}: {}", d.path, d.message),
        })
        .collect()
}

fn invalid(path: &Path, error: &PackageError) -> Failure {
    Failure::new(
        "invalid_agent",
        format!("{}: {}", path.display(), diagnostics(error).join("; ")),
    )
    .hint("Fields: https://everruns.com/docs/reference/agent-package/")
}

/// `agentd validate`: whether this version of agentd can run each agent.
pub fn validate(host: &dyn Host, path: &Path, output: Output) -> Result<()> {
    let mut agents = Vec::new();
    let mut failed = 0;
    for source in read(path)? {
        let problem = crate::host::check(host, source.package(), &BTreeMap::new())
            .err()
            // `serve --service` names these, so only the server knows them.
            .filter(|error| !error.contains("unknown service in URL"));
        let ignored = source.ignored();
        if output.is_text() {
            match &problem {
                None => ui::ok(format!("{}  {}", source.id, ui::dim(source.path.display()))),
                Some(error) => ui::fail(format!("{}: {error}", source.path.display())),
            }
            warn_ignored(&source.id, &ignored);
        }
        failed += usize::from(problem.is_some());
        agents.push(json!({
            "id": source.id,
            "path": source.path,
            "valid": problem.is_none(),
            "error": problem,
            "ignored": ignored,
        }));
    }
    if !output.is_text() {
        output.print(&json!({ "valid": failed == 0, "agents": agents }));
    }
    match failed {
        0 => Ok(()),
        1 => Err(Failure::new("invalid_agent", "1 agent is not valid").into()),
        n => Err(Failure::new("invalid_agent", format!("{n} agents are not valid")).into()),
    }
}

pub fn warn_ignored(id: &str, ignored: &[&str]) {
    if !ignored.is_empty() {
        ui::warn(format!(
            "{id}: agentd does not act on {}",
            ignored.join(", ")
        ));
    }
}

/// What changes from `before` to `after`, both definitions.
pub fn changes(before: &Value, after: &Value) -> Result<Vec<Value>> {
    let load = |value: &Value| {
        AgentPackage::parse_compiled(&unwrapped(value).to_string(), PackageFormat::Json)
            .map_err(|e| Failure::new("invalid_agent", diagnostics(&e).join("; ")))
    };
    let found = load(before)?
        .diff(&load(after)?)
        .map_err(|e| Failure::new("invalid_agent", diagnostics(&e).join("; ")))?;
    found
        .iter()
        .map(|change| Ok(serde_json::to_value(change)?))
        .collect()
}

pub fn print_changes(changes: &[Value]) {
    let short = |value: &Value| {
        let text = match value {
            Value::String(text) => text.replace('\n', "⏎"),
            other => other.to_string(),
        };
        match text.char_indices().nth(120) {
            Some((at, _)) => format!("{}…", &text[..at]),
            None => text,
        }
    };
    use console::style;
    for change in changes {
        println!("  {}", change["path"].as_str().unwrap_or_default());
        if !change["before"].is_null() {
            println!(
                "    {}",
                style(format!("- {}", short(&change["before"]))).red()
            );
        }
        if !change["after"].is_null() {
            println!(
                "    {}",
                style(format!("+ {}", short(&change["after"]))).green()
            );
        }
    }
}

/// `agentd init`: a package folder that validates as it is.
pub fn init(folder: &Path, model: &str, output: Output) -> Result<()> {
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let ok = !name.is_empty()
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.ends_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !ok {
        return Err(
            Failure::new("invalid_name", format!("{name:?} is not an agent name"))
                .hint("Use lowercase letters, digits and `-`, for example `agentd init bike-shop`")
                .into(),
        );
    }
    let (provider, model) = super::push::provider_and_model(model)?;
    if folder.is_dir() && std::fs::read_dir(folder)?.next().is_some() {
        return Err(Failure::new(
            "already_exists",
            format!("{} is not empty", folder.display()),
        )
        .hint("Choose a new folder, or edit the agent that is there")
        .into());
    }
    let manifest = format!(
        "\
schema_version = 1
name = \"{name}\"
description = \"What this agent is for\"
# Built-in tools. `agentd capabilities` lists them.
capabilities = []

[model]
provider = {}
model = {}
",
        json!(provider),
        json!(model)
    );
    let instructions = "\
You are a helpful assistant.

Answer briefly. If you do not know something, say so.
";
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join("agent.toml"), manifest)?;
    std::fs::write(folder.join("instructions.md"), instructions)?;
    let files = ["agent.toml", "instructions.md"].map(|file| folder.join(file));
    if output.is_text() {
        for file in &files {
            println!("created    {}", file.display());
        }
        let shown = folder.display();
        ui::detail(format!(
            "Edit the instructions, then {} and {}",
            ui::cmd(format!("agentd push {shown}")),
            ui::cmd(format!("agentd chat {name}"))
        ));
    } else {
        output.print(&json!({ "id": name, "path": folder, "files": files }));
    }
    Ok(())
}

/// `agentd capabilities`: what an agent may name on this version.
pub fn capabilities(host: &dyn Host, output: Output) {
    let registry = host.capability_registry();
    let mut seen = BTreeSet::new();
    let mut found: Vec<_> = registry
        .list()
        .into_iter()
        .filter(|capability| seen.insert(capability.id().to_owned()))
        .map(|c| {
            (
                c.id().to_owned(),
                c.name().to_owned(),
                c.description().to_owned(),
            )
        })
        .collect();
    found.sort();
    if output.is_text() {
        let rows: Vec<_> = found
            .into_iter()
            .map(|(id, name, _)| vec![id, name])
            .collect();
        super::output::table(&["ID", "NAME"], &rows);
    } else {
        let data: Vec<_> = found
            .into_iter()
            .map(|(id, name, description)| {
                json!({ "id": id, "name": name, "description": description })
            })
            .collect();
        output.print(&json!({ "data": data }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    fn ids(path: &Path) -> Vec<String> {
        read(path).unwrap().into_iter().map(|s| s.id).collect()
    }

    fn code(path: &Path) -> Failure {
        Failure::of(&read(path).unwrap_err())
    }

    const TOML: &str = "schema_version = 1\nname = \"bike-shop\"\n[model]\nprovider = \"openai\"\nmodel = \"gpt-6-luna\"\n";
    const JSON: &str = r#"{"name":"helper","instructions":"Help.","model":{"provider":"openai","model":"gpt-6.2-sol"}}"#;
    const YAML: &str =
        "name: triage\ninstructions: Sort it.\nmodel:\n  provider: openai\n  model: gpt-6-luna\n";
    const SKILL: &str =
        "---\nname: returns\ndescription: Handle a return\n---\nAsk for the receipt.\n";

    #[test]
    fn a_package_folder_reads_with_its_instructions_skills_and_files() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("agent.toml", TOML),
                ("instructions.md", "Open Tuesday to Saturday.\n"),
                ("skills/returns/SKILL.md", SKILL),
                ("files/prices.md", "Tune-up: 60\n"),
                ("README.md", "not an agent"),
            ],
        );
        let sources = read(dir.path()).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].id, "bike-shop");
        let text = sources[0].definition.to_string();
        for part in ["Open Tuesday", "Ask for the receipt", "Tune-up: 60"] {
            assert!(text.contains(part), "{part} is missing from {text}");
        }
        // It is what a server takes, and what this one can build.
        let host = crate::host::StandardHost::new();
        crate::host::check(&host, &sources[0].definition, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn a_collection_holds_flat_files_and_package_folders() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("assistant.json", JSON),
                ("triage.yaml", YAML),
                ("shop/agent.toml", TOML),
                ("shop/instructions.md", "Hello.\n"),
                ("README.md", "not an agent"),
                ("notes/todo.txt", "not an agent"),
            ],
        );
        assert_eq!(ids(dir.path()), ["assistant", "bike-shop", "triage"]);
        assert_eq!(ids(&dir.path().join("triage.yaml")), ["triage"]);
        assert!(is_collection(dir.path()));
        assert!(!is_collection(&dir.path().join("shop")));
        // A self-contained file goes to the server as written.
        let json = read(&dir.path().join("assistant.json")).unwrap();
        assert_eq!(
            json[0].definition,
            serde_json::from_str::<Value>(JSON).unwrap()
        );
    }

    #[test]
    fn a_zip_reads_as_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let shop = dir.path().join("shop");
        write(
            &shop,
            &[("agent.toml", TOML), ("instructions.md", "Hello.\n")],
        );
        let zip = dir.path().join("shop.zip");
        std::fs::write(&zip, AgentPackage::load(&shop).unwrap().to_zip().unwrap()).unwrap();
        let (a, b) = (read(&shop).unwrap(), read(&zip).unwrap());
        assert_eq!((&a[0].id, &a[0].definition), (&b[0].id, &b[0].definition));
    }

    #[test]
    fn what_cannot_be_read_says_which_file_and_what_to_do() {
        let dir = tempfile::tempdir().unwrap();
        let missing = code(&dir.path().join("nonexist"));
        assert_eq!(missing.code, "no_such_path");
        assert!(missing.message.contains("nonexist"));
        let empty = code(dir.path());
        assert_eq!(empty.code, "no_agents");
        assert!(empty.hint.unwrap().contains("agent.toml"));
        write(dir.path(), &[("broken.json", "{")]);
        assert!(code(dir.path()).message.contains("broken.json"));
        std::fs::remove_file(dir.path().join("broken.json")).unwrap();
        write(
            dir.path(),
            &[
                ("bike-shop.yaml", YAML),
                ("shop/agent.toml", TOML),
                ("shop/instructions.md", "Hello.\n"),
            ],
        );
        assert_eq!(code(dir.path()).code, "duplicate_agent");
    }

    #[test]
    fn init_makes_a_package_that_validates_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("bike-shop");
        init(&folder, "openrouter/meta/muse-ember-1.1", Output::Json).unwrap();
        let sources = read(&folder).unwrap();
        assert_eq!(sources[0].id, "bike-shop");
        assert_eq!(
            sources[0].definition["model"]["model"],
            "meta/muse-ember-1.1"
        );
        validate(&crate::host::StandardHost::new(), &folder, Output::Json).unwrap();
        let again = init(&folder, "openai/gpt-6-luna", Output::Json).unwrap_err();
        assert_eq!(Failure::of(&again).code, "already_exists");
        assert!(init(&dir.path().join("Bike Shop"), "openai/x", Output::Json).is_err());
    }

    #[test]
    fn fields_agentd_does_not_act_on_are_named() {
        let dir = tempfile::tempdir().unwrap();
        let toml = TOML.replace("[model]", "harness = \"coding\"\n[model]");
        write(
            dir.path(),
            &[
                ("agent.toml", toml.as_str()),
                ("instructions.md", "Hello.\n"),
            ],
        );
        assert_eq!(read(dir.path()).unwrap()[0].ignored(), ["harness"]);
    }

    #[test]
    fn changes_name_the_fields_that_differ() {
        let before: Value = serde_json::from_str(JSON).unwrap();
        let mut after = before.clone();
        assert!(changes(&before, &after).unwrap().is_empty());
        after["instructions"] = "Help kindly.".into();
        let found = changes(&before, &after).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0]["path"].as_str().unwrap().contains("instructions"));
    }
}
