//! The command line's shape: every command, its flags and their help.
//!
//! Decision: doc comments in this file are the help people and coding agents
//! read, so they say what a command does and when to use it. Notes for
//! contributors go in `//` comments, which never reach help. A test refuses
//! source names in any help text, and another that every command has a group.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::builder::StyledStr;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use everruns_cli_contract::ui::ColorChoice;

use super::client::Connection;
use super::output::Output;
use super::run_chat::{ClientOptions, Wait};
use super::{parse_at, parse_node_dir};
use crate::state::ShardId;
use crate::types::NodeId;

/// The skill's source rather than the site's copy: it stays reachable when the
/// docs domain is not, and its guides sit beside it.
const SKILL_HELP: &str =
    "Using a coding agent? `agentd guide` prints everything it needs, or give it the agentd skill:
  https://github.com/chaliy/agentd/blob/main/skills/agentd/SKILL.md";

/// The root help's commands, in the order a new user needs them.
pub(super) const GROUPS: [(&str, &[&str]); 6] = [
    (
        "Client",
        &["status", "doctor", "init", "push", "run", "chat"],
    ),
    ("Agents", &["agents", "validate", "diff", "capabilities"]),
    ("Sessions", &["sessions", "watch", "history", "spending"]),
    ("Models", &["providers", "secrets", "models"]),
    ("Help", &["guide"]),
    (
        "Server",
        &[
            "serve",
            "inspect",
            "controller",
            "k8s",
            "node",
            "executor",
            "gateway",
            "fsd",
            "restore",
            "restore-org",
            "store-check",
            "backup",
            "rotate-key",
            "restore-local",
            "repack",
            "usage",
        ],
    ),
];

#[derive(Parser)]
#[command(name = "agentd", version, after_help = SKILL_HELP)]
#[command(about = "Run agents and keep durable sessions over HTTP")]
pub(super) struct Cli {
    /// Shorthand for --output json
    #[arg(long, global = true, conflicts_with = "output")]
    pub json: bool,
    /// Print results as text, json or yaml. Programs and coding agents should
    /// use json
    #[arg(
        short,
        long,
        global = true,
        value_enum,
        default_value = "text",
        value_name = "FORMAT",
        hide_possible_values = true,
        display_order = 900
    )]
    pub output: Output,
    /// Use color: auto, always or never. auto follows the terminal and NO_COLOR
    #[arg(
        long,
        global = true,
        value_enum,
        default_value = "auto",
        value_name = "WHEN",
        hide_possible_values = true,
        display_order = 901
    )]
    pub color: ColorChoice,
    /// File that names the capabilities agents may use. For operators
    #[arg(
        long,
        global = true,
        env = "AGENTD_CAPABILITY_CATALOG",
        value_name = "FILE",
        hide_short_help = true,
        display_order = 902
    )]
    pub capability_catalog: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Mode,
}

impl Cli {
    /// The command line with its grouped help. Clap lists subcommands in one
    /// flat block, which buries the five that matter most users.
    pub fn grouped() -> clap::Command {
        let mut command = Self::command();
        // Both explicit surfaces reuse the same argument definitions. Existing
        // direct invocations (including Helm entry points) stay compatible.
        for (name, about) in [
            ("client", "Work with agents on a running server"),
            ("server", "Start or administer a server"),
        ] {
            let mut group = clap::Command::new(name)
                .about(about)
                .subcommand_required(true)
                .arg_required_else_help(true);
            for (title, names) in GROUPS {
                if (title == "Server") == (name == "server") {
                    for mut action in names
                        .iter()
                        .filter_map(|sub| command.find_subcommand(sub))
                        .cloned()
                    {
                        if action.get_name() == "serve" {
                            action = action.visible_alias("start");
                        }
                        if action.get_name() == "spending" {
                            action = action.visible_alias("usage");
                        }
                        group = group.subcommand(action);
                    }
                }
            }
            command = command.subcommand(group);
        }
        let header = *command.get_styles().get_header();
        let literal = *command.get_styles().get_literal();
        let mut list = String::from("Use agentd client --help for client commands only.\n\n");
        for (title, names) in GROUPS {
            if title == "Server" {
                list.push_str(&format!("{header}Server:{header:#}\n  {literal}serve{literal:#}         Start a server\n  {literal}server{literal:#}        Server and cluster administration (agentd server --help)\n"));
                continue;
            }
            list.push_str(&format!("{header}{title}:{header:#}\n"));
            for name in names {
                let about = command
                    .find_subcommand(name)
                    .and_then(|sub| sub.get_about())
                    .map(ToString::to_string)
                    .unwrap_or_default();
                list.push_str(&format!("  {literal}{name:<13}{literal:#} {about}\n"));
            }
            list.push('\n');
        }
        command.help_template(StyledStr::from(format!(
            "{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{list}{header}Options:{header:#}\n{{options}}{{after-help}}"
        )))
    }

    /// Parse `args`, printing help or a usage error and exiting for those.
    pub fn read<I, T>(args: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        let matches = Self::grouped().get_matches_from(args);
        let selected = matches
            .subcommand_matches("server")
            .or_else(|| matches.subcommand_matches("client"))
            .unwrap_or(&matches);
        let mut cli = Self::from_arg_matches(selected).unwrap_or_else(|error| error.exit());
        if cli.json {
            cli.output = Output::Json;
        }
        cli
    }
}

#[derive(Subcommand)]
pub(super) enum Mode {
    /// Read one page of model usage, with a cursor for the next page
    Spending {
        /// Cursor from the previous page
        #[arg(long)]
        after: Option<String>,
        #[command(flatten)]
        connection: Connection,
    },
    /// Check that the HTTP server is healthy
    Status {
        #[command(flatten)]
        connection: Connection,
    },
    /// Check connectivity, credentials and provider configuration without a model call
    Doctor {
        #[command(flatten)]
        connection: Connection,
    },
    /// List models available through a provider
    Models {
        #[command(flatten)]
        connection: Connection,
        #[command(subcommand)]
        command: Models,
    },
    /// Run one node of a cluster's shard
    Node {
        /// The cluster's topology file
        #[arg(long, env = "AGENTD_TOPOLOGY", value_name = "FILE")]
        topology: PathBuf,
        /// The shard this node belongs to
        #[arg(long)]
        shard: ShardId,
        /// This node's ID. Default: one more than the number `HOSTNAME` ends
        /// in, so the StatefulSet pod `shard0-2` is node 3
        #[arg(long, env = "AGENTD_NODE")]
        node: Option<NodeId>,
        /// Directory for this node's log and snapshots
        #[arg(long, value_name = "DIR")]
        data: PathBuf,
        /// Object store shared by the whole cluster: `s3://bucket/prefix`
        /// (with `AWS_*` settings) or `file:///dir`
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
        /// Memory for sessions, in MiB. Past it, idle ones are unloaded.
        /// Leave headroom below the container limit
        #[arg(
            long,
            env = "AGENTD_MEMORY_BUDGET_MB",
            default_value = "1024",
            value_name = "MIB"
        )]
        memory_budget_mb: u64,
        /// Memory limit, in MiB. Near it the shard refuses new sessions, then
        /// new messages. 0: the container's limit
        #[arg(
            long,
            env = "AGENTD_MEMORY_LIMIT_MB",
            default_value = "0",
            value_name = "MIB"
        )]
        memory_limit_mb: u64,
        /// Replicate on the node's port plus this, apart from client load.
        /// The same on every node of a shard. 0: on the node's own port
        #[arg(
            long,
            env = "AGENTD_RAFT_PORT_OFFSET",
            default_value = "0",
            value_name = "N"
        )]
        raft_port_offset: u16,
        // Decision: 10 minutes by default, as `serve` and the Helm chart
        // do: an idle session's events otherwise stay resident until the
        // node is short of memory (memory design, step 3).
        /// Unload sessions idle this many seconds. 0: only when memory is short
        #[arg(
            long,
            env = "AGENTD_UNLOAD_IDLE_SECS",
            default_value = "600",
            value_name = "SECONDS"
        )]
        unload_idle_secs: u64,
        /// Turns this node runs at once. More wait their turn
        #[arg(
            long,
            env = "AGENTD_MAX_TURNS_PER_NODE",
            default_value = "256",
            value_name = "N"
        )]
        max_turns_per_node: usize,
        /// Turns the shard runs at once while it is short of memory
        #[arg(
            long,
            env = "AGENTD_PRESSURE_TURNS",
            default_value = "1024",
            value_name = "N"
        )]
        pressure_turns: usize,
        /// Log entries between snapshots
        #[arg(long, default_value = "20000", value_name = "ENTRIES")]
        snapshot_every: u64,
        /// Log entries kept in memory behind each snapshot, for nodes that
        /// fell behind
        #[arg(long, default_value = "256", value_name = "ENTRIES")]
        keep_log: u64,
        /// Join a running shard instead of forming one. Its leader must then
        /// add this node with `POST /v1/shards/{shard}/nodes`
        #[arg(long)]
        join: bool,
        /// Address to serve on. Needed with `--join` when the topology file
        /// does not list this node
        #[arg(long, value_name = "ADDRESS")]
        listen: Option<String>,
        /// Leave turns to executors, at most this many at once. 0: nodes run
        /// turns themselves
        #[arg(
            long,
            env = "AGENTD_EXECUTOR_CAP",
            default_value = "0",
            value_name = "N"
        )]
        executor_cap: usize,
        // The leader delivers the feed there and asks it for spend
        // allowances. Every mode trusts its origin for injected capabilities
        // and Memory (`run_from`).
        /// Base URL of the control plane that receives this shard's events
        #[arg(long, env = "AGENTD_CONTROL_PLANE", value_name = "URL")]
        control_plane: Option<String>,
        /// A service agents may name in MCP URLs, such as
        /// `catalog=https://example.com`. Repeat for more
        #[arg(long = "service", value_name = "NAME=URL")]
        services: Vec<String>,
        // The feed then goes to this node, not to `--control-plane`, which
        // only names the controller whose injected capabilities turns call
        // (`install.rs`, "A node as the install").
        /// Serve the public API on this node too, behind the fleet token
        #[arg(long, env = "AGENTD_INSTALL")]
        install: bool,
    },
    /// Run turns for every shard of a cluster
    Executor {
        /// The cluster's topology file
        #[arg(long, env = "AGENTD_TOPOLOGY", value_name = "FILE")]
        topology: PathBuf,
        /// This executor's ID, unique in the cluster and at least 2^32.
        /// Default: 2^32 plus the number `HOSTNAME` ends in
        #[arg(long, env = "AGENTD_EXECUTOR_ID")]
        id: Option<u64>,
        /// Object store shared by the whole cluster
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
        /// Turns to run at once
        #[arg(
            long,
            env = "AGENTD_EXECUTOR_SLOTS",
            default_value = "64",
            value_name = "N"
        )]
        slots: usize,
        /// Sessions to keep in memory after their turn ended
        #[arg(long, default_value = "4096", value_name = "N")]
        mirror_sessions: usize,
        /// Cache for the object store, in MiB
        #[arg(long, default_value = "256", value_name = "MIB")]
        cache_mb: usize,
        /// Address for `/health` and `/metrics`
        #[arg(long, value_name = "ADDRESS")]
        listen: Option<SocketAddr>,
        /// Memory limit, in MiB. Near it no new turns start. 0: the
        /// container's limit
        #[arg(
            long,
            env = "AGENTD_EXECUTOR_MEMORY_LIMIT_MB",
            default_value = "0",
            value_name = "MIB"
        )]
        memory_limit_mb: u64,
        /// A service agents may name in MCP URLs, such as
        /// `catalog=https://example.com`. Repeat for more
        #[arg(long = "service", value_name = "NAME=URL")]
        services: Vec<String>,
        /// Ask this service which MCP servers each turn gets
        #[arg(long, env = "AGENTD_TURN_MCP", value_name = "NAME=URL")]
        turn_mcp: Option<crate::turn_mcp::McpServiceHook>,
        /// Ask this service for the credentials MCP servers need
        #[arg(long, env = "AGENTD_CREDENTIAL_MCP", value_name = "NAME=URL")]
        credential_mcp: Option<crate::turn_mcp::McpServiceHook>,
        /// Take only turns that keep crashing their executor. Use with
        /// `--slots 1`
        #[arg(long, env = "AGENTD_EXECUTOR_QUARANTINE")]
        quarantine: bool,
    },
    // `serve` and install gateways run it in process.
    /// Serve session files to sandboxes that mount them
    Fsd {
        /// The cluster's topology file
        #[arg(long, env = "AGENTD_TOPOLOGY", value_name = "FILE")]
        topology: PathBuf,
        /// Object store shared by the whole cluster
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
        /// Address to serve on
        #[arg(long, env = "AGENTD_FSD_LISTEN", value_name = "ADDRESS")]
        listen: SocketAddr,
    },
    /// Rebuild a stopped shard from its copies in the object store
    ///
    /// Use it after a shard lost most of its nodes, or to go back to a moment
    /// before a bad release. Stop the shard's nodes first.
    Restore {
        /// Recover a stopped single-node install: its agentd data directory
        /// (the `agentd` directory inside `--data` for an all-in-one server)
        #[arg(long, value_name = "DIR", conflicts_with_all = ["topology", "shard", "nodes", "incarnation"])]
        single_node_data: Option<PathBuf>,
        /// The cluster's topology file
        #[arg(
            long,
            env = "AGENTD_TOPOLOGY",
            required_unless_present = "single_node_data",
            value_name = "FILE"
        )]
        topology: Option<PathBuf>,
        /// The shard to rebuild
        #[arg(long, required_unless_present = "single_node_data")]
        shard: Option<ShardId>,
        /// Object store shared by the whole cluster
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
        /// A node on this machine and its empty data directory. Repeat for
        /// more
        #[arg(long = "node", value_name = "NODE=DIR", value_parser = parse_node_dir)]
        nodes: Vec<(NodeId, PathBuf)>,
        /// The moment to go back to, Unix milliseconds or RFC 3339. Default:
        /// the newest state
        #[arg(long, value_name = "TIME", value_parser = parse_at)]
        at: Option<i64>,
        /// Seed these nodes from a rebuild already done on another machine,
        /// by the `incarnation` it printed
        #[arg(long, conflicts_with = "at", value_name = "N")]
        incarnation: Option<u64>,
        /// Data directory of a stopped node that survived. Give it whenever
        /// one is left: it can hold newer writes than the object store
        #[arg(long, value_name = "DIR", conflicts_with_all = ["at", "incarnation"])]
        survivor: Option<PathBuf>,
        /// Report what a restore would find, and write nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Take one organization's sessions back to a moment, on a running cluster
    RestoreOrg {
        /// The cluster's topology file
        #[arg(long, env = "AGENTD_TOPOLOGY", value_name = "FILE")]
        topology: PathBuf,
        /// Object store shared by the whole cluster
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
        /// The organization. No other one changes
        #[arg(long)]
        org: String,
        /// The moment to go back to, Unix milliseconds or RFC 3339
        #[arg(long, value_name = "TIME", value_parser = parse_at)]
        at: i64,
    },
    /// See where a session runs and how each shard keeps up
    #[command(
        after_help = "Examples:\n  agentd inspect shards\n  agentd inspect session SESSION -o json"
    )]
    Inspect {
        /// Read a cluster directly from its topology file, not through a
        /// server
        #[arg(
            long,
            global = true,
            env = "AGENTD_TOPOLOGY",
            conflicts_with = "url",
            value_name = "FILE"
        )]
        topology: Option<PathBuf>,
        #[command(flatten)]
        connection: Connection,
        #[command(subcommand)]
        what: Inspect,
    },
    /// Stage a new secret from stdin under an existing API key ID. Restart after changes
    RotateKey {
        /// Private file passed to serve --api-keys-file
        #[arg(long)]
        file: PathBuf,
        /// Existing caller ID
        id: String,
        /// Keep only the already staged secret for this caller
        #[arg(long)]
        retire_old: bool,
    },
    /// Copy stopped local data to a new directory, including the local encryption key
    Backup {
        /// Stopped server's data directory
        #[arg(long)]
        data: PathBuf,
        /// New directory on a trusted backup volume
        destination: PathBuf,
    },
    /// Restore an offline backup to a new local data directory
    RestoreLocal {
        /// Directory created by backup
        source: PathBuf,
        /// New server data directory
        #[arg(long)]
        data: PathBuf,
    },
    /// Print this container's CPU and memory as JSON
    Usage,
    /// Check that an object store behaves the way a cluster needs
    ///
    /// Works under a scratch prefix and deletes it after. Prints JSON, and
    /// fails when any check does.
    StoreCheck {
        /// The object store to check
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
    },
    /// Join small old objects in the object store into larger ones
    ///
    /// Safe beside a running cluster and safe to run again. Prints JSON.
    Repack {
        /// Object store shared by the whole cluster
        #[arg(long, env = "AGENTD_STORE", value_name = "URL")]
        store: String,
        /// Only list what a run would read and write
        #[arg(long)]
        dry_run: bool,
        /// Delete each small object once its replacement was read back and
        /// holds the same bytes. Without this they all stay
        #[arg(long, conflicts_with = "dry_run")]
        delete_originals: bool,
    },
    /// Run a stateless API gateway in front of a cluster
    Gateway {
        /// The cluster's topology file
        #[arg(long, env = "AGENTD_TOPOLOGY", value_name = "FILE")]
        topology: PathBuf,
        /// Address to serve on
        #[arg(long, value_name = "ADDRESS")]
        listen: SocketAddr,
        // The nodes' `AGENTD_CONTROL_PLANE` points here.
        /// Serve the public API with its own authentication, as `serve` does
        #[arg(long, env = "AGENTD_INSTALL")]
        install: bool,
        #[command(flatten)]
        tls: Tls,
        #[command(flatten)]
        options: InstallOptions,
    },
    /// Start an agentd server
    #[command(
        after_help = "Examples:\n  OPENAI_API_KEY=... agentd serve --dev\n  AGENTD_API_KEYS=me:SECRET agentd serve --listen 0.0.0.0:7700 --data /var/lib/agentd"
    )]
    Serve {
        /// Directory for sessions, agents and secrets
        #[arg(
            long,
            env = "AGENTD_DATA",
            default_value = ".agentd",
            value_name = "DIR"
        )]
        data: PathBuf,
        /// Address to serve on
        #[arg(
            long,
            env = "AGENTD_LISTEN",
            default_value = "127.0.0.1:7700",
            value_name = "ADDRESS"
        )]
        listen: SocketAddr,
        /// For your own machine: no authentication, and model provider keys
        /// come from the environment
        #[arg(long)]
        dev: bool,
        /// Turns to run at once
        #[arg(long, env = "AGENTD_SLOTS", default_value = "64", value_name = "N")]
        slots: usize,
        /// Memory for sessions, in MiB. Past it, idle ones are unloaded
        #[arg(
            long,
            env = "AGENTD_MEMORY_BUDGET_MB",
            default_value = "1024",
            value_name = "MIB"
        )]
        memory_budget_mb: u64,
        /// A service agents may name in MCP URLs, such as
        /// `catalog=https://example.com`. Repeat for more
        #[arg(long = "service", value_name = "NAME=URL")]
        services: Vec<String>,
        /// Ask this service which MCP servers each turn gets
        #[arg(long, env = "AGENTD_TURN_MCP", value_name = "NAME=URL")]
        turn_mcp: Option<crate::turn_mcp::McpServiceHook>,
        /// Ask this service for the credentials MCP servers need
        #[arg(long, env = "AGENTD_CREDENTIAL_MCP", value_name = "NAME=URL")]
        credential_mcp: Option<crate::turn_mcp::McpServiceHook>,
        #[command(flatten)]
        tls: Tls,
        #[command(flatten)]
        options: InstallOptions,
    },
    /// Hand the server over to another controller, or recover it
    #[command(subcommand)]
    Controller(super::controller::Controller),
    /// Create or update agents on a server
    ///
    /// Reads an Everruns agent package (a folder with agent.toml), a single
    /// .json, .yaml, .toml, .md or .zip file, or a folder of these. Pushing an
    /// unchanged agent does nothing. Running sessions keep the version they
    /// started with.
    #[command(
        after_help = "Examples:\n  agentd push ./bike-shop\n  agentd push ./agents --prune --dry-run\n  agentd push helper --model openai/gpt-6-luna --instructions 'Answer briefly.'"
    )]
    Push {
        /// Package folder, agent file or folder of agents. With --model and
        /// --instructions, the agent's name
        #[arg(value_name = "PATH")]
        target: PathBuf,
        /// Define the agent here: its model, such as openai/gpt-6-luna
        #[arg(
            long,
            requires = "instructions",
            conflicts_with = "prune",
            value_name = "PROVIDER/MODEL"
        )]
        model: Option<String>,
        /// Define the agent here: its instructions. Replaces the whole agent
        #[arg(long, requires = "model", value_name = "TEXT")]
        instructions: Option<String>,
        /// Delete the server's agents that are not in the folder
        #[arg(long)]
        prune: bool,
        /// Show what would change and change nothing
        #[arg(long)]
        dry_run: bool,
        #[command(flatten)]
        connection: Connection,
    },
    /// Start a new agent package
    ///
    /// Writes agent.toml and instructions.md into a new folder. The folder's
    /// name is the agent's name.
    #[command(after_help = "Example:\n  agentd init bike-shop --model openai/gpt-6-luna")]
    Init {
        /// Folder to create
        #[arg(value_name = "FOLDER")]
        folder: PathBuf,
        /// The agent's model
        #[arg(
            long,
            default_value = "openai/gpt-6-luna",
            value_name = "PROVIDER/MODEL"
        )]
        model: String,
    },
    /// Check agents without a server
    Validate {
        /// Package folder, agent file or folder of agents
        #[arg(value_name = "PATH", default_value = ".")]
        path: PathBuf,
    },
    /// Show what a push would change, field by field
    Diff {
        /// Package folder, agent file or folder of agents
        #[arg(value_name = "PATH", default_value = ".")]
        path: PathBuf,
        /// Compare with these agents on disk instead of the server's
        #[arg(long, value_name = "PATH")]
        against: Option<PathBuf>,
        #[command(flatten)]
        connection: Connection,
    },
    /// List the tools agents may name in `capabilities`
    Capabilities,
    /// List, show and delete the server's agents
    Agents {
        #[command(flatten)]
        connection: Connection,
        #[command(subcommand)]
        command: Agents,
    },
    /// Connect model vendors that agents name in `model`
    ///
    /// A provider is a vendor's driver, its settings and the secret that holds
    /// its key. An agent with the model `openai/gpt-6-luna` uses the provider
    /// `openai`.
    #[command(
        after_help = "Examples:\n  agentd secrets set openai-key --from-env OPENAI_API_KEY\n  agentd providers set openai --secret openai-key\n  agentd providers models openai"
    )]
    Providers {
        #[command(flatten)]
        connection: Connection,
        #[command(subcommand)]
        command: Providers,
    },
    /// Store the keys that providers use
    ///
    /// A stored value is encrypted and never shown again.
    #[command(
        after_help = "Examples:\n  agentd secrets set openai-key --from-env OPENAI_API_KEY\n  agentd secrets set openai-key < key.txt\n  agentd secrets set azure --from-env client_id=AZURE_ID --from-env client_secret=AZURE_SECRET"
    )]
    Secrets {
        #[command(flatten)]
        connection: Connection,
        #[command(subcommand)]
        command: Secrets,
    },
    /// List, continue, stop and delete sessions
    Sessions {
        #[command(flatten)]
        connection: Connection,
        #[command(subcommand)]
        command: Sessions,
    },
    /// Follow what happens in a session, live
    ///
    /// Shows the session so far, then what comes next until Ctrl-C. Text
    /// output shows messages, tools and how turns end. With `-o json` each
    /// line is one complete event.
    #[command(
        after_help = "Examples:\n  agentd watch SESSION\n  agentd watch SESSION --until-idle -o json"
    )]
    Watch {
        /// Session ID
        session: String,
        /// Skip what already happened
        #[arg(long, conflicts_with = "since")]
        new: bool,
        /// Start after this event ID
        #[arg(long, value_name = "EVENT")]
        since: Option<String>,
        /// Leave once the session has nothing left to do. Fails when its last
        /// turn did
        #[arg(long)]
        until_idle: bool,
        /// Include text as it is generated, piece by piece
        #[arg(long)]
        deltas: bool,
        #[command(flatten)]
        connection: Connection,
    },
    /// Print a session's messages, without calling a model
    History {
        /// Session ID
        session: String,
        #[command(flatten)]
        connection: Connection,
    },
    /// Ask an agent one thing in a new session
    ///
    /// Prints the answer to stdout and the session ID to stderr, so the
    /// conversation can go on with `agentd chat --session`. Ctrl-C cancels the
    /// turn.
    #[command(
        after_help = "Examples:\n  agentd run helper 'What is new in this release?'\n  git diff | agentd run reviewer - -o json"
    )]
    Run {
        /// An agent on the server
        agent: String,
        /// What to say, or `-` to read it from standard input
        prompt: String,
        #[command(flatten)]
        client: ClientOptions,
        #[command(flatten)]
        connection: Connection,
    },
    /// Talk with an agent, or continue a session
    ///
    /// Each line is one message. Ctrl-C stops the current answer and Ctrl-D
    /// leaves.
    #[command(after_help = "Examples:\n  agentd chat helper\n  agentd chat --session SESSION")]
    Chat {
        /// An agent on the server
        #[arg(required_unless_present = "session", conflicts_with = "session")]
        agent: Option<String>,
        /// Continue this session
        #[arg(long, value_name = "SESSION", conflicts_with = "labels")]
        session: Option<String>,
        #[command(flatten)]
        client: ClientOptions,
        #[command(flatten)]
        connection: Connection,
    },
    /// Install and manage agentd in a Kubernetes cluster
    #[command(subcommand)]
    K8s(crate::k8s::K8sCommand),
    /// Print the complete guide for coding agents
    ///
    /// Everything needed to write, push and run agents, and every command
    /// with its flags, as one Markdown document.
    Guide {
        /// Only one part: setup, verify, agents, app-integration, tools,
        /// multi-tenant, production, troubleshooting or commands
        topic: Option<String>,
    },
}

impl Mode {
    /// Whether this runs until stopped, answering others.
    pub fn serves(&self) -> bool {
        matches!(
            self,
            Self::Serve { .. }
                | Self::Node { .. }
                | Self::Executor { .. }
                | Self::Gateway { .. }
                | Self::Fsd { .. }
        )
    }
}

#[derive(Subcommand)]
pub(super) enum Models {
    /// List the models this key can use
    List {
        /// Provider name
        provider: String,
        /// Refresh the cached catalog
        #[arg(long)]
        refresh: bool,
    },
}

#[derive(Subcommand)]
pub(super) enum Agents {
    /// List the server's agents
    List,
    /// Print an agent's definition
    Show {
        /// Agent ID
        agent: String,
    },
    /// Delete an agent. Its sessions keep their copy and go on
    Delete {
        /// Agent ID
        agent: String,
    },
}

#[derive(Subcommand)]
pub(super) enum Providers {
    /// Check a provider and optionally a model against the vendor catalog without sending a prompt
    Check {
        /// Provider name, optionally followed by /MODEL
        #[arg(value_name = "PROVIDER[/MODEL]")]
        target: String,
    },
    /// List the providers agents can use
    List,
    /// Show a provider's settings and the name of its secret
    Show {
        /// Provider name
        provider: String,
    },
    /// Create a provider, or replace all its settings
    #[command(
        after_help = "Examples:\n  agentd providers set openai --secret openai-key\n  agentd providers set local --driver openai --secret local-key --base-url http://localhost:8000/v1"
    )]
    Set {
        /// Name that agents use, before the slash in `openai/gpt-6-luna`
        provider: String,
        /// How to talk to the vendor, from `agentd providers drivers`.
        /// Default: the driver with the provider's name
        #[arg(long)]
        driver: Option<String>,
        /// The secret that holds its key, from `agentd secrets set`
        #[arg(long, value_name = "NAME")]
        secret: Option<String>,
        /// The vendor's address, when it is not the driver's usual one
        #[arg(long, value_name = "URL")]
        base_url: Option<String>,
        /// The chat API, for drivers that have several
        #[arg(long)]
        api: Option<String>,
    },
    /// Delete a provider. Its secret stays
    Delete {
        /// Provider name
        provider: String,
    },
    /// Ask the vendor which models a provider's key can use
    Models {
        /// Provider name
        provider: String,
        /// Ask again now. An answer is otherwise kept for 10 minutes
        #[arg(long)]
        refresh: bool,
    },
    /// List the drivers and what a secret for each holds
    Drivers,
    /// Give one agent or session its own key for a provider
    ///
    /// Only the key changes. The driver and address stay the provider's.
    #[command(
        after_help = "Example:\n  agentd providers set-key openai --secret orders-key --agent orders"
    )]
    SetKey {
        /// Provider name
        provider: String,
        /// The secret that holds the key
        #[arg(long, value_name = "NAME")]
        secret: String,
        #[command(flatten)]
        holder: Holder,
    },
    /// Go back to the provider's own key for an agent or session
    UnsetKey {
        /// Provider name
        provider: String,
        #[command(flatten)]
        holder: Holder,
    },
}

#[derive(Subcommand)]
pub(super) enum Secrets {
    /// List secrets by name, and what uses each. Never their values
    List,
    /// Store a secret, or replace its value
    ///
    /// Reads the value from standard input, or from the environment with
    /// --from-env. It cannot be an argument, because other programs can see
    /// those.
    Set {
        /// Secret name
        name: String,
        /// Environment variable that holds the value. For a secret with
        /// several values, repeat it as FIELD=VARIABLE
        #[arg(long, value_name = "VARIABLE")]
        from_env: Vec<String>,
        #[command(flatten)]
        holder: Holder,
    },
    /// Delete a secret. Refused while a provider uses it
    Delete {
        /// Secret name
        name: String,
        #[command(flatten)]
        holder: Holder,
    },
}

/// Whose it is, when it is not the whole namespace's.
#[derive(clap::Args)]
pub(super) struct Holder {
    /// Only for this agent's sessions
    #[arg(long, value_name = "AGENT")]
    pub agent: Option<String>,
    /// Only for this session
    #[arg(long, value_name = "SESSION", conflicts_with = "agent")]
    pub session: Option<String>,
}

#[derive(Subcommand)]
pub(super) enum Sessions {
    /// List sessions, newest first
    List {
        /// Only this agent's
        #[arg(long)]
        agent: Option<String>,
        /// Only those with this label. Repeat for more
        #[arg(long = "label", value_name = "NAME=VALUE")]
        labels: Vec<String>,
        /// How many to show
        #[arg(long, default_value = "20", value_name = "N")]
        limit: u32,
        /// Continue a longer list from the `next_cursor` it ended with
        #[arg(long, value_name = "CURSOR")]
        after: Option<String>,
    },
    /// Print the saved messages without calling a model
    Logs {
        /// Session ID
        session: String,
    },
    /// Show what a session is doing
    Show {
        /// Session ID
        session: String,
    },
    /// Send one more message and print the answer
    Send {
        /// Session ID
        session: String,
        /// What to say, or `-` to read it from standard input
        prompt: String,
        #[command(flatten)]
        wait: Wait,
    },
    /// Stop a session's running turn. The session stays usable
    Cancel {
        /// Session ID
        session: String,
    },
    /// Delete a session and its history
    Delete {
        /// Session ID
        session: String,
    },
}

#[derive(Subcommand)]
pub(super) enum Inspect {
    /// Every shard: its leader, load, backups and how far each node lags
    Shards,
    /// One session: where it lives, what runs it and its last events
    Session {
        /// Session ID
        id: String,
    },
    /// Sessions that are moving between shards
    Moves,
}

#[derive(clap::Args)]
pub(super) struct Tls {
    /// PEM certificate chain: serve HTTPS
    #[arg(
        long,
        env = "AGENTD_TLS_CERT",
        requires = "tls_key",
        value_name = "FILE",
        help_heading = "TLS"
    )]
    tls_cert: Option<PathBuf>,
    /// PEM key of the certificate
    #[arg(
        long,
        env = "AGENTD_TLS_KEY",
        requires = "tls_cert",
        value_name = "FILE",
        help_heading = "TLS"
    )]
    tls_key: Option<PathBuf>,
    /// PEM CA. Accept clients with a certificate it signed
    #[arg(
        long,
        env = "AGENTD_CLIENT_CA",
        requires = "tls_cert",
        value_name = "FILE",
        help_heading = "TLS"
    )]
    client_ca: Option<PathBuf>,
}

impl Tls {
    pub fn files(self) -> Option<crate::install_tls::TlsFiles> {
        Some(crate::install_tls::TlsFiles {
            cert: self.tls_cert?,
            key: self.tls_key?,
            client_ca: self.client_ca,
        })
    }
}

/// What an install is configured with, wherever it runs.
#[derive(clap::Args, Clone)]
pub(super) struct InstallOptions {
    /// Object store for history, backups and the event stream:
    /// `s3://bucket/prefix` or `file:///dir`. `serve` keeps them in its data
    /// directory by default
    // `--install-store` was the name through 0.1.2.
    #[arg(
        long,
        alias = "install-store",
        env = "AGENTD_STORE",
        value_name = "URL"
    )]
    pub store: Option<String>,
    /// Let secrets come from this process's environment, model provider keys
    /// included. On by default with `serve --dev`
    #[arg(
        long,
        env = "AGENTD_ENV_SECRETS",
        num_args = 0..=1,
        default_missing_value = "true",
        value_name = "BOOL"
    )]
    pub env_secrets: Option<bool>,
    /// Let secrets come from the resolver service you configured
    #[arg(long, env = "AGENTD_ALLOW_SECRET_RESOLVER")]
    pub allow_secret_resolver: bool,
    /// File of API keys, one `id:secret` per line. `AGENTD_API_KEYS` takes
    /// the same lines directly
    #[arg(long, env = "AGENTD_API_KEYS_FILE", value_name = "FILE")]
    pub api_keys_file: Option<PathBuf>,
}

impl InstallOptions {
    pub fn env_secrets(&self, dev: bool) -> bool {
        self.env_secrets.unwrap_or(dev)
    }

    /// An empty variable (Compose's `${X:-}`) means unset.
    pub fn normalized(mut self) -> Self {
        self.store = self.store.filter(|s| !s.is_empty());
        self.api_keys_file = self.api_keys_file.filter(|p| !p.as_os_str().is_empty());
        self
    }

    pub fn auth(&self, dev: bool) -> anyhow::Result<crate::install_auth::Auth> {
        if dev {
            return Ok(crate::install_auth::Auth::open());
        }
        let mut auth = crate::install_auth::Auth::default();
        if let Ok(keys) = std::env::var("AGENTD_API_KEYS") {
            auth = auth.with_keys(&keys)?;
        }
        if let Some(file) = &self.api_keys_file {
            auth = auth.with_keys(&std::fs::read_to_string(file)?)?;
        }
        if let Ok(url) = std::env::var("AGENTD_JWKS_URL")
            && !url.is_empty()
        {
            auth = auth.with_jwks(url);
        }
        Ok(auth)
    }
}
