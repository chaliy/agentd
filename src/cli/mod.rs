//! The `agentd` command line: starting the server and its cluster parts, and
//! the client commands. `args.rs` holds the commands, their flags and help.
//!
//! Decision: a node binary may bring its own host (model providers and tools)
//! and still use this command line through [`main`] or [`run`]. Platform
//! routing is not part of agentd: the Everruns server carries it
//! (`everruns-server agentd edge ...`, crates/edge).
//!
//! A node also serves the gateway API, so a single node is a complete local
//! runtime.

mod args;
pub(crate) mod client;
mod controller;
mod events;
mod guide;
pub mod inspect;
pub mod k8s;
mod manage;
pub(crate) mod output;
mod packages;
mod providers;
mod push;
mod rotation;
mod run_chat;
mod snapshot;
mod watch;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use args::{Cli, Inspect, InstallOptions, Mode};
use client::Client;
use output::Output;

use crate::cluster::{Topology, TopologySource};
use crate::gateway::Gateway;
use crate::host::Host;
use crate::node::{Node, NodeConfig};
use crate::state::ShardId;
use crate::types::NodeId;

/// A hosted shard must not expose `/dp/v1` or org routes with missing
/// credentials. Standalone `serve` supplies its own link token and auth; an
/// HA install uses its authenticated install gateway in place of a JWKS.
// THREAT[TM-AUTH-042]: require the fleet link in both modes and a JWKS for
// externally hosted org tokens.
fn require_hosted_security(
    token: Option<&str>,
    jwks_url: Option<&str>,
    data_plane: Option<&str>,
    install: bool,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        token.is_some_and(|value| !value.trim().is_empty()),
        "a hosted node needs AGENTD_DP_TOKEN"
    );
    if !install {
        anyhow::ensure!(
            jwks_url.is_some_and(|value| !value.trim().is_empty()),
            "a hosted node needs AGENTD_JWKS_URL"
        );
    }
    require_data_plane(data_plane)
}

fn require_data_plane(data_plane: Option<&str>) -> anyhow::Result<()> {
    anyhow::ensure!(
        data_plane.is_some_and(|value| !crate::org_token::data_plane_ids(value).is_empty()),
        "a hosted data plane needs AGENTD_DATA_PLANE"
    );
    Ok(())
}

fn require_install_link(token: Option<&str>) -> anyhow::Result<()> {
    anyhow::ensure!(
        token.is_some_and(|value| !value.trim().is_empty()),
        "an install gateway needs AGENTD_DP_TOKEN for shard and control-plane requests"
    );
    Ok(())
}

fn require_shard_listener_token(
    listen: SocketAddr,
    token: &crate::node_control::LinkToken,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        listen.ip().is_loopback() || token.is_some(),
        "a non-loopback shard listener needs AGENTD_DP_TOKEN"
    );
    Ok(())
}

/// The trailing `-N` of `HOSTNAME`: a StatefulSet pod's ordinal, which
/// names its node (decision: no shell in the image to compute it).
fn hostname_ordinal() -> anyhow::Result<u64> {
    let host = std::env::var("HOSTNAME")
        .map_err(|_| anyhow::anyhow!("no id given and HOSTNAME is unset"))?;
    ordinal(&host)
        .ok_or_else(|| anyhow::anyhow!("no id given and HOSTNAME {host:?} ends in no ordinal"))
}

fn ordinal(host: &str) -> Option<u64> {
    host.rsplit_once('-')?.1.parse().ok()
}

fn parse_services(specs: &[String]) -> anyhow::Result<BTreeMap<String, String>> {
    let mut services = BTreeMap::new();
    for spec in specs {
        let (name, root) = spec
            .split_once('=')
            .ok_or_else(|| anyhow::anyhow!("--service must be NAME=URL"))?;
        anyhow::ensure!(
            !name.is_empty()
                && name.len() <= 64
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "invalid service name: {name}"
        );
        let parsed = reqwest::Url::parse(root)?;
        anyhow::ensure!(
            matches!(parsed.scheme(), "http" | "https")
                && parsed.host().is_some()
                && parsed.username().is_empty()
                && parsed.password().is_none()
                && parsed.query().is_none()
                && parsed.fragment().is_none(),
            "--service {name} needs an HTTP(S) root without credentials, query, or fragment"
        );
        anyhow::ensure!(
            services
                .insert(name.to_owned(), root.trim_end_matches('/').to_owned())
                .is_none(),
            "duplicate --service {name}"
        );
    }
    Ok(services)
}

// Decision: logs go to stderr. Commands print results on stdout, and a
// supervisor or `docker logs` collects both.
pub fn init_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(console::colors_enabled_stderr())
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,openraft=warn".into()),
        )
        .try_init();
}

/// The whole program: parse the command line, run until stopped and print a
/// failure the way `--output` asks. For a binary whose command line this is.
pub async fn main(host: impl Host) -> std::process::ExitCode {
    let cli = Cli::read(std::env::args_os());
    let output = cli.output;
    if !cli.command.serves() {
        // Rust ignores SIGPIPE, so `agentd guide | head` would panic on its
        // next line. A server keeps that: a reader that left is no reason to
        // stop it.
        // SAFETY: restores a default disposition before any thread prints.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    }
    match execute(host, cli).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            output::report(output, &error);
            std::process::ExitCode::FAILURE
        }
    }
}

/// Parse the command line and run until stopped.
pub async fn run(host: impl Host) -> anyhow::Result<()> {
    run_from(host, std::env::args_os()).await
}

/// [`run`] with the command line given, the program name first: a binary
/// that carries agentd as one of its subcommands (`everruns-server agentd
/// node ...`) passes what follows its own subcommand.
pub async fn run_from<I, T>(host: impl Host, args: I) -> anyhow::Result<()>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    execute(host, Cli::read(args)).await
}

async fn execute(host: impl Host, cli: Cli) -> anyhow::Result<()> {
    agentskit_cli_contract::ui::init(cli.color);
    init_tracing();
    let output = cli.output;
    let host: Arc<dyn Host> = Arc::new(host);
    // Decision: the control plane this data plane is linked to serves its
    // injected capabilities and its sessions' Memory; it is often on an
    // internal address (a cluster service, `127.0.0.1` locally), which the
    // MCP client refuses for any other server. Every mode reads it, since
    // nodes and executors both run turns.
    if let Ok(control_plane) = std::env::var("AGENTD_CONTROL_PLANE")
        && !control_plane.is_empty()
    {
        agentskit_core::mcp::trust_controller_origin(&control_plane);
    }
    // Any mode may be part of an install: executors then look up a group's
    // secrets in the install's too, and read environment-sourced ones when
    // the install allows them.
    let truthy = |name: &str| {
        std::env::var(name).is_ok_and(|v| matches!(v.as_str(), "1" | "true" | "yes" | "on"))
    };
    if truthy("AGENTD_ENV_SECRETS") {
        crate::secret_sources::allow_env(true);
    }
    if truthy("AGENTD_ALLOW_SECRET_RESOLVER") {
        crate::secret_sources::allow_resolver(true);
    }
    let host: Arc<dyn Host> = if let Some(path) = cli.capability_catalog {
        Arc::new(crate::capabilities::capability_catalog::CatalogHost {
            inner: host,
            catalog: crate::capabilities::capability_catalog::load(&path)?,
        })
    } else {
        host
    };
    match cli.command {
        Mode::Node {
            topology,
            shard,
            node,
            data,
            store,
            memory_budget_mb,
            memory_limit_mb,
            raft_port_offset,
            unload_idle_secs,
            max_turns_per_node,
            pressure_turns,
            snapshot_every,
            keep_log,
            join,
            listen,
            executor_cap,
            control_plane,
            services,
            install,
        } => {
            if let Some(url) = control_plane.as_deref() {
                anyhow::ensure!(
                    !url.trim().is_empty(),
                    "AGENTD_CONTROL_PLANE must not be empty"
                );
                require_hosted_security(
                    crate::node_control::link_token().as_deref(),
                    std::env::var("AGENTD_JWKS_URL").ok().as_deref(),
                    std::env::var("AGENTD_DATA_PLANE").ok().as_deref(),
                    install,
                )?;
            }
            if install {
                require_install_link(crate::node_control::link_token().as_deref())?;
            }
            let node = match node {
                Some(node) => node,
                None => hostname_ordinal()? + 1,
            };
            let source = TopologySource::File(topology);
            let seeded = source.read()?.shards.get(&shard).cloned();
            let members = match (&seeded, join) {
                (Some(members), false) => members.clone(),
                (None, false) => anyhow::bail!("shard {shard} not in topology (use --join)"),
                (_, true) => Default::default(),
            };
            let addr = listen
                .or_else(|| seeded.and_then(|m| m.get(&node).cloned()))
                .ok_or_else(|| anyhow::anyhow!("node {node}: no address (use --listen)"))?;
            let cfg = NodeConfig {
                shard,
                node_id: node,
                members,
                data_dir: data,
                store: crate::store::Store::open(&store)?,
                memory_budget: memory_budget_mb * 1024 * 1024,
                memory_limit: memory_limit_mb << 20,
                raft_port_offset,
                unload_idle: (unload_idle_secs > 0).then(|| Duration::from_secs(unload_idle_secs)),
                max_turns_per_node,
                pressure_turns,
                snapshot_every,
                keep_log,
                executors: if executor_cap == 0 {
                    crate::node::ExecutorMode::InNode
                } else {
                    crate::node::ExecutorMode::Pull {
                        max_running: executor_cap,
                    }
                },
                control_plane: if install {
                    // The node is its shard's control plane: its feed goes
                    // to its own listener (`serve::install_on_node`).
                    let addr: SocketAddr = addr.parse()?;
                    let mut cp = crate::node_control::ControlPlane::new(format!(
                        "http://127.0.0.1:{}",
                        addr.port()
                    ));
                    cp.controller = control_plane.clone();
                    Some(cp)
                } else {
                    control_plane.map(crate::node_control::ControlPlane::new)
                },
                services: parse_services(&services)?,
            };
            // A node out of memory restarts itself (`pressure`, level 4).
            crate::pressure::enable_restart();
            tokio::select! {
                biased;
                () = crate::pressure::fence_requested() => {
                    std::process::exit(crate::pressure::FENCE_EXIT)
                }
                () = crate::pressure::restart_requested() => {
                    std::process::exit(crate::memwatch::RESTART_EXIT)
                }
                served = async {
                    if install {
                        let store = cfg.store.clone();
                        let listener = bind_retrying(addr.parse()?).await?;
                        serve_node_with(cfg, host, source, listener, join, move |gateway| {
                            crate::serve::install_on_node(gateway, store)
                        })
                        .await
                    } else {
                        serve_node(cfg, host, source, addr.parse()?, join).await
                    }
                } => served,
            }
        }
        Mode::Executor {
            topology,
            id,
            store,
            slots,
            mirror_sessions,
            cache_mb,
            listen,
            memory_limit_mb,
            services,
            turn_mcp,
            credential_mcp,
            quarantine,
        } => {
            let id = match id {
                Some(id) => id,
                None => (1 << 32) + hostname_ordinal()?,
            };
            let cfg = crate::executor::ExecutorConfig {
                id,
                topology: TopologySource::File(topology),
                store: crate::store::Store::open(&store)?.with_cache(cache_mb << 20),
                slots,
                mirror_sessions,
                pull_wait: Duration::from_secs(1),
                memory_limit: memory_limit_mb << 20,
                control_plane: std::env::var("AGENTD_CONTROL_PLANE")
                    .ok()
                    .filter(|url| !url.is_empty()),
                services: parse_services(&services)?,
                turn_mcp,
                credential_mcp,
                link_token: crate::node_control::link_token(),
                quarantine,
            };
            serve_executor(cfg, host, listen).await
        }
        Mode::Fsd {
            topology,
            store,
            listen,
        } => {
            let gateway = Gateway::new(TopologySource::File(topology));
            gateway.set_capability_registry(host.capability_registry());
            gateway.set_capability_catalog(host.capability_catalog());
            let store = crate::store::Store::open(&store)?.with_cache(64 << 20);
            let fsd = crate::fsd::Fsd::new(gateway, store);
            let app = fsd
                .router()
                .route("/health", axum::routing::get(|| async { "ok" }));
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, "fsd listening");
            axum::serve(listener, app.into_make_service()).await?;
            Ok(())
        }
        Mode::Restore {
            single_node_data,
            topology,
            shard,
            store,
            nodes,
            at,
            incarnation,
            survivor,
            dry_run,
        } => {
            let store = crate::store::Store::open(&store)?;
            let (source, shard, local) = match (single_node_data, topology, shard) {
                (Some(data), None, None) => (
                    crate::install::single_node::recovery_seed(&data, dry_run)?,
                    0,
                    BTreeMap::from([(1, data.join("node"))]),
                ),
                (None, Some(path), Some(shard)) => (
                    TopologySource::File(path),
                    shard,
                    nodes.into_iter().collect(),
                ),
                _ => anyhow::bail!("give --single-node-data or both --topology and --shard"),
            };
            let report = restore(
                &store,
                &source,
                shard,
                &local,
                RestorePoint {
                    at,
                    survivor,
                    incarnation,
                },
                dry_run,
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        Mode::RestoreOrg {
            topology,
            store,
            org,
            at,
        } => {
            let store = crate::store::Store::open(&store)?;
            let gateway = Gateway::new(TopologySource::File(topology));
            gateway.set_capability_registry(host.capability_registry());
            gateway.set_capability_catalog(host.capability_catalog());
            gateway.refresh_registry().await;
            let report = crate::restore::restore_org(&store, &gateway, &org, at).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        Mode::Inspect {
            topology,
            connection,
            what,
        } => match topology {
            Some(topology) => inspect(Topology::load(&topology)?, output, what).await,
            None => inspect_server(&connection, output, what).await,
        },
        Mode::Controller(command) => controller::run(command, output).await,
        Mode::RotateKey {
            file,
            id,
            retire_old,
        } => rotation::rotate(&file, &id, retire_old, output),
        Mode::Backup { data, destination } => snapshot::snapshot(&data, &destination, output),
        Mode::RestoreLocal { source, data } => snapshot::snapshot(&source, &data, output),
        Mode::Resources => {
            println!("{}", serde_json::to_string(&crate::container::read())?);
            Ok(())
        }
        Mode::StoreCheck { store } => {
            let checks = crate::store_check::run(&store).await?;
            println!("{}", serde_json::to_string_pretty(&checks)?);
            let failed: Vec<&str> = checks.iter().filter(|c| !c.ok).map(|c| c.name).collect();
            if !failed.is_empty() {
                anyhow::bail!("store checks failed: {}", failed.join(", "));
            }
            Ok(())
        }
        Mode::Repack {
            store,
            dry_run,
            delete_originals,
        } => {
            let store = crate::store::Store::open(&store)?;
            let options = crate::repack::Options {
                dry_run,
                delete_originals,
            };
            let prompts = crate::repack::prompts(&store, options).await?;
            let feed = crate::repack::feed(&store, options).await?;
            let report = serde_json::json!({ "prompts": prompts, "feed": feed });
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        Mode::Gateway {
            topology,
            listen,
            install,
            tls,
            options,
        } => {
            let tls = tls.files();
            if install {
                require_install_link(crate::node_control::link_token().as_deref())?;
            }
            let gateway = Gateway::new(TopologySource::File(topology));
            gateway.set_capability_registry(host.capability_registry());
            gateway.set_capability_catalog(host.capability_catalog());
            gateway.set_driver_registry(Arc::new(crate::providers::drivers(host.as_ref())));
            let mut app = crate::gateway::router(gateway.clone());
            if install {
                app = install_gateway(&gateway, &options, tls.as_ref())?;
            }
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!(%listen, install, tls = tls.is_some(), "gateway listening");
            match tls {
                Some(files) => crate::install_tls::serve(listener, app, &files).await?,
                None => axum::serve(listener, app.into_make_service()).await?,
            }
            Ok(())
        }
        Mode::Serve {
            data,
            listen,
            dev,
            slots,
            memory_budget_mb,
            services,
            turn_mcp,
            credential_mcp,
            tls,
            options,
        } => {
            let options = options.normalized();
            let tls = tls.files();
            let scheme = if tls.is_some() { "https" } else { "http" };
            let cfg = crate::serve::ServeConfig {
                data,
                listen,
                store: options.store.clone(),
                dev,
                env_secrets: options.env_secrets(dev),
                allow_secret_resolver: options.allow_secret_resolver,
                auth: options.auth(dev)?,
                slots,
                memory_budget_mb,
                services: parse_services(&services)?,
                turn_mcp,
                credential_mcp,
                tls,
            };
            let mut served = crate::serve::start(cfg, host).await?;
            println!("agentd serving on {scheme}://{}", served.addr);
            // SIGTERM too: in a container agentd is PID 1, which ignores a
            // signal it has no handler for, so `docker stop` would wait out
            // its grace period.
            let mut term =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
            tokio::select! {
                result = served.wait() => return result,
                _ = tokio::signal::ctrl_c() => {},
                _ = term.recv() => {},
            };
            served.shutdown().await;
            Ok(())
        }
        Mode::Push {
            target,
            model,
            instructions,
            prune,
            dry_run,
            connection,
        } => {
            let sources = match (model, instructions) {
                (Some(model), Some(instructions)) => {
                    let id = target.to_string_lossy();
                    vec![push::inline(&id, &model, &instructions)?]
                }
                _ => push::sources(&target, prune)?,
            };
            let client = Client::new(&connection)?;
            push::push(&client, &sources, push::Options { prune, dry_run }, output).await
        }
        Mode::Init { folder, model } => packages::init(&folder, &model, output),
        Mode::Validate { path } => packages::validate(host.as_ref(), &path, output),
        Mode::Diff {
            path,
            against,
            connection,
        } => {
            let sources = push::sources(&path, false)?;
            let client = match against {
                Some(_) => None,
                None => Some(Client::new(&connection)?),
            };
            push::diff(client.as_ref(), &sources, against.as_deref(), output).await
        }
        Mode::Capabilities => {
            packages::capabilities(host.as_ref(), output);
            Ok(())
        }
        Mode::Agents {
            connection,
            command,
        } => manage::agents(command, &connection, output).await,
        Mode::UsageRecords { connection, after } => {
            let mut query = url::form_urlencoded::Serializer::new(String::new());
            query.append_pair("type", "Usage").append_pair("wait", "0");
            if let Some(cursor) = after {
                query.append_pair("after", &cursor);
            }
            if let Some(name) = &connection.namespace {
                query.append_pair("namespace", name);
            }
            let path = format!("/v1/stream?{}", query.finish());
            let report = Client::new(&connection)?.get(&path).await?;
            if output.is_text() {
                println!("{}", Output::Yaml.render(&report));
            } else {
                output.print(&report);
            }
            Ok(())
        }
        Mode::Status { connection } => Client::new(&connection)?.diagnose(false, output).await,
        Mode::Doctor { connection } => Client::new(&connection)?.diagnose(true, output).await,
        Mode::Models {
            connection,
            command: args::Models::List { provider, refresh },
        } => {
            providers::providers(
                args::Providers::Models { provider, refresh },
                connection.namespace.as_deref(),
                &connection,
                output,
            )
            .await
        }
        Mode::Providers {
            connection,
            command,
        } => {
            providers::providers(
                command,
                connection.namespace.as_deref(),
                &connection,
                output,
            )
            .await
        }
        Mode::Secrets {
            connection,
            command,
        } => {
            providers::secrets(
                command,
                connection.namespace.as_deref(),
                &connection,
                output,
            )
            .await
        }
        Mode::Sessions {
            connection,
            command,
        } => manage::sessions(command, &connection, output).await,
        Mode::Watch {
            session,
            new,
            since,
            until_idle,
            deltas,
            connection,
        } => {
            let options = watch::Options {
                new,
                since,
                until_idle,
                deltas,
            };
            watch::watch(&session, options, &connection, output).await
        }
        Mode::Logs {
            session,
            connection,
        } => run_chat::history(&session, &connection, output).await,
        Mode::Run {
            agent,
            prompt,
            client,
            connection,
        } => run_chat::run(&agent, &prompt, client, &connection, output).await,
        Mode::Chat {
            agent,
            session,
            client,
            connection,
        } => {
            let (agent, session) = (agent.as_deref(), session.as_deref());
            run_chat::chat(agent, session, client, &connection, output).await
        }
        Mode::Guide { topic } => guide::print(topic.as_deref()),
        // Blocking: it only waits on kubectl and helm.
        Mode::K8s(command) => tokio::task::spawn_blocking(move || crate::k8s::run(command)).await?,
    }
}

/// A gateway that serves an install (`gateway --install`): the push API
/// and the stream behind the install's auth, and the shards' control plane
/// behind the link's token (`AGENTD_DP_TOKEN`, which the nodes send).
fn install_gateway(
    gateway: &Arc<Gateway>,
    options: &InstallOptions,
    tls: Option<&crate::install_tls::TlsFiles>,
) -> anyhow::Result<axum::Router> {
    let options = &options.clone().normalized();
    let dp_key = crate::executor::data_plane_key()?
        .ok_or_else(|| anyhow::anyhow!("an install's gateway needs AGENTD_DP_KEY"))?;
    let auth = options.auth(false)?;
    anyhow::ensure!(
        auth.has_credentials() || tls.is_some_and(|files| files.client_ca.is_some()),
        "an install needs credentials: AGENTD_API_KEYS, --api-keys-file, AGENTD_JWKS_URL or --client-ca"
    );
    let store = options
        .store
        .as_deref()
        .map(crate::store::Store::open)
        .transpose()?;
    crate::secret_sources::allow_env(options.env_secrets(false));
    crate::secret_sources::allow_resolver(options.allow_secret_resolver);
    let install =
        crate::install::Install::new(crate::install::INSTALL, dp_key, store.clone(), auth.clone());
    gateway.set_install(install.clone());
    if let Some(store) = store.clone() {
        tokio::spawn(crate::install_stream::trim_loop(gateway.clone(), store));
    }
    // As `serve` does: the install's own group, and the environment's
    // provider keys with --env-secrets. Every gateway runs it; both steps
    // are idempotent.
    tokio::spawn(crate::serve::bootstrap(
        gateway.clone(),
        install,
        options.env_secrets(false),
    ));
    let token = crate::node_control::link_token().map(Arc::from);
    let app = crate::gateway::router(gateway.clone())
        // Open, like `serve`'s: probes and `agentd k8s up` read it.
        .route("/health", axum::routing::get(|| async { "ok" }))
        .layer(axum::middleware::from_fn_with_state(
            auth,
            crate::install_auth::check,
        ))
        .layer(axum::middleware::from_fn(crate::install::problem::envelope))
        .merge(crate::install_stream::control_plane(gateway.clone()).layer(
            axum::middleware::from_fn_with_state(token, crate::node_control::require_link_token),
        ));
    // As `serve` does: the file service, which checks its own per-sandbox
    // tokens, so sandboxes mount from the install's public address.
    Ok(match store {
        Some(store) => app.merge(crate::fsd::Fsd::new(gateway.clone(), store).router()),
        None => app,
    })
}

/// What the `restore` command restores from.
struct RestorePoint {
    at: Option<i64>,
    survivor: Option<PathBuf>,
    incarnation: Option<u64>,
}

/// The `restore` command: a dry run, a rebuild, or seeding nodes of a
/// rebuilt incarnation.
async fn restore(
    store: &crate::store::Store,
    topology: &TopologySource,
    shard: ShardId,
    local: &std::collections::BTreeMap<NodeId, PathBuf>,
    point: RestorePoint,
    dry_run: bool,
) -> anyhow::Result<serde_json::Value> {
    let RestorePoint {
        at,
        survivor,
        incarnation,
    } = point;
    if dry_run {
        let found = match &survivor {
            Some(dir) => crate::restore::with_survivor(store, shard, dir).await?,
            None => crate::restore::state_at(store, shard, at).await?,
        };
        return Ok(serde_json::json!({
            "shard": shard,
            "from": found.from.map(|c| serde_json::json!({ "incarnation": c.inc, "index": c.index })),
            "last_index": found.last,
            "clock_ms": found.state.clock_ms,
            "sessions": found.state.sessions.len(),
            "replayed": found.replayed,
            "from_survivor": found.from_survivor,
        }));
    }
    if local.is_empty() {
        anyhow::bail!("name the nodes on this machine with --node <id>=<dir>");
    }
    if let Some(incarnation) = incarnation {
        let mut seeded = serde_json::Map::new();
        for (node, dir) in local {
            let index = crate::restore::seed(store, shard, incarnation, *node, dir).await?;
            seeded.insert(node.to_string(), index.into());
        }
        return Ok(
            serde_json::json!({ "shard": shard, "incarnation": incarnation, "seeded": seeded }),
        );
    }
    let members = topology
        .read()?
        .shards
        .get(&shard)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("shard {shard} not in topology"))?;
    let rebuilt =
        crate::restore::rebuild(store, shard, &members, local, at, survivor.as_deref()).await?;
    Ok(serde_json::to_value(rebuilt)?)
}

fn parse_node_dir(value: &str) -> Result<(NodeId, PathBuf), String> {
    let (node, dir) = value
        .split_once('=')
        .ok_or_else(|| format!("expected <node>=<dir>, got {value}"))?;
    let node = node.parse().map_err(|e| format!("node id {node}: {e}"))?;
    Ok((node, PathBuf::from(dir)))
}

fn parse_at(value: &str) -> Result<i64, String> {
    value.parse::<i64>().or_else(|_| {
        chrono::DateTime::parse_from_rfc3339(value)
            .map(|t| t.timestamp_millis())
            .map_err(|e| format!("{value}: neither Unix milliseconds nor RFC 3339 ({e})"))
    })
}

/// Start a node and serve its API and the gateway API on `listen`.
pub async fn serve_node(
    cfg: NodeConfig,
    host: Arc<dyn Host>,
    topology: TopologySource,
    listen: SocketAddr,
    join: bool,
) -> anyhow::Result<()> {
    let listener = bind_retrying(listen).await?;
    serve_node_on(cfg, host, topology, listener, join).await
}

/// How long a starting node waits for its port to come free.
const BIND_WAIT: Duration = Duration::from_secs(30);

/// Bind `addr`, waiting up to [`BIND_WAIT`] while it is still in use.
///
/// Decision: a node killed with SIGKILL holds its sockets until the kernel
/// finishes the call it was in (an fsync under load can take seconds), and
/// one started again at once found its port taken and exited: the hour
/// soak lost a node of its shard that way for good (Mac mini, 2026-11-25),
/// and the shard, left with two, stalled. Kubernetes restarts a container
/// that exits, but with a growing backoff; waiting here costs nothing.
async fn bind_retrying(addr: SocketAddr) -> anyhow::Result<tokio::net::TcpListener> {
    let started = std::time::Instant::now();
    loop {
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => return Ok(listener),
            Err(error)
                if error.kind() == std::io::ErrorKind::AddrInUse
                    && started.elapsed() < BIND_WAIT =>
            {
                tracing::warn!(%addr, "port still in use; waiting for it");
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// [`serve_node`] on a listener the caller already bound, so a caller that
/// must know the address first (a test fleet) never gives the port up.
pub async fn serve_node_on(
    cfg: NodeConfig,
    host: Arc<dyn Host>,
    topology: TopologySource,
    listener: tokio::net::TcpListener,
    join: bool,
) -> anyhow::Result<()> {
    serve_node_with(cfg, host, topology, listener, join, |_| axum::Router::new()).await
}

/// [`serve_node_on`] with `extra` routes beside the node's, built from its
/// gateway (`serve.rs` adds the install's own control plane).
pub async fn serve_node_with(
    cfg: NodeConfig,
    host: Arc<dyn Host>,
    topology: TopologySource,
    listener: tokio::net::TcpListener,
    join: bool,
    extra: impl FnOnce(Arc<Gateway>) -> axum::Router,
) -> anyhow::Result<()> {
    let gateway = Gateway::new(topology);
    serve_node_with_gateway(cfg, host, listener, join, gateway, extra).await
}

/// Node listener with the gateway owned by a standalone install. Its route
/// table deliberately excludes install push routes, even when the shared
/// gateway is already configured for the public listener.
pub(crate) async fn serve_node_with_gateway(
    cfg: NodeConfig,
    host: Arc<dyn Host>,
    listener: tokio::net::TcpListener,
    join: bool,
    gateway: Arc<Gateway>,
    extra: impl FnOnce(Arc<Gateway>) -> axum::Router,
) -> anyhow::Result<()> {
    let shard = cfg.shard;
    let id = cfg.node_id;
    let listen = listener.local_addr()?;
    require_shard_listener_token(
        listen,
        &crate::node_control::shard_link_token(cfg.control_plane.as_ref()),
    )?;
    gateway.set_capability_registry(host.capability_registry());
    gateway.set_capability_catalog(host.capability_catalog());
    gateway.set_driver_registry(Arc::new(crate::providers::drivers(host.as_ref())));
    let node = Node::start(cfg, host).await?;
    let shard_token = node.shard_http.token();
    if let Some(cp) = &node.cfg.control_plane {
        if let Some(key) = &cp.dp_key {
            gateway.set_dp_key(Some(key.0));
        }
        if let Some(url) = &cp.jwks_url {
            gateway.require_org_tokens(Arc::new(crate::org_token::OrgTokens::new(
                Some(url.clone()),
                Some(cp.data_plane.clone()),
            )));
        }
    }
    gateway.set_link_token(shard_token.as_ref().map(ToString::to_string));
    let _ = node.gateway.set(gateway.clone());
    let offset = node.cfg.raft_port_offset;
    let (raft_router, _raft_admission_owner) = crate::network::router(&node, shard_token.clone());
    let (raft, _raft_server) = if offset == 0 {
        (raft_router, None)
    } else {
        let raft_listen = SocketAddr::new(listen.ip(), listen.port().saturating_add(offset));
        let server = node
            .raft_threads
            .serve(raft_listener(raft_listen)?, raft_router)?;
        tracing::info!(shard, node = id, %raft_listen, "raft listening");
        (axum::Router::new(), Some(server))
    };
    let app = crate::api::router(node.clone())
        .merge(raft)
        .merge(crate::exec_api::router(node.clone()))
        .merge(crate::stream::router(node.clone()))
        .merge(crate::api_session::router(node.clone()))
        .merge(crate::api_files::router(node.clone()))
        .merge(crate::sqldb::router(node.clone()))
        .merge(crate::gateway_dp::shard_router(node.clone()))
        .merge(crate::gateway::router_without_install(gateway.clone()))
        .merge(extra(gateway))
        .layer(axum::middleware::from_fn_with_state(
            node.clone(),
            crate::catchup::guard,
        ))
        .layer(axum::middleware::from_fn_with_state(
            shard_token,
            crate::node_control::require_shard_token,
        ));
    tracing::info!(shard, node = id, %listen, "node listening");
    // Decision: serve a make-service, not the router. axum 0.8 serving a
    // `Router` rebuilds its route table (a map of every route) for each
    // connection and keeps it while the connection lives: ~280 MB on a node
    // that 7,000 streams reconnected to after a peer's kill (heap profile,
    // 2026-11-23). `into_make_service` builds it once.
    // The parent is aborted when a standalone install stops. A detached
    // server would keep its saved loopback address bound across a restart.
    let server = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        axum::serve(listener, app.into_make_service()).await
    }));
    if !join {
        // Decision: a node that can't form its shard stops serving too, so
        // it reads as down rather than as a member that never elects.
        node.bootstrap().await?;
    }
    node.spawn_loops();
    server.await??;
    Ok(())
}

/// Raft's listener on `addr`, not yet tied to any runtime. Reusing the
/// address lets a restarted node take its port back at once.
fn raft_listener(addr: SocketAddr) -> anyhow::Result<std::net::TcpListener> {
    // Bound after the API port, which waited for the old process to go
    // (`bind_retrying`); a few tries cover the Raft port freeing just after.
    let mut tries = 0;
    loop {
        let socket = if addr.is_ipv4() {
            tokio::net::TcpSocket::new_v4()?
        } else {
            tokio::net::TcpSocket::new_v6()?
        };
        socket.set_reuseaddr(true)?;
        match socket.bind(addr) {
            Ok(()) => return Ok(socket.listen(1024)?.into_std()?),
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse && tries < 40 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// How long a draining executor waits for its turns to hand off. Below the
/// pod's termination grace (`infra/k8s/dataplane` in the SaaS repository).
const DRAIN_LIMIT: Duration = Duration::from_secs(60);

/// Run an executor until stopped (SIGTERM drains it first).
pub async fn serve_executor(
    cfg: crate::executor::ExecutorConfig,
    host: Arc<dyn Host>,
    listen: Option<SocketAddr>,
) -> anyhow::Result<()> {
    let executor = crate::executor::Executor::start(cfg, host)?;
    executor.spawn();
    if let Some(listen) = listen {
        let app = crate::executor::router(executor.clone());
        let listener = tokio::net::TcpListener::bind(listen).await?;
        tracing::info!(%listen, "executor listening");
        tokio::spawn(async move { axum::serve(listener, app.into_make_service()).await });
    }
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
        _ = executor.restart_wanted.notified() => {}
    }
    tracing::info!(running = executor.running(), "draining");
    executor.drain();
    // Decision: a drain waits a bounded time. A turn that cannot hand off
    // (its shard does not answer) would hold the process forever; leaving
    // it costs that turn one step, resumed elsewhere once its claim expires.
    let limit = tokio::time::Instant::now() + DRAIN_LIMIT;
    while executor.running() > 0 && tokio::time::Instant::now() < limit {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if executor.running() > 0 {
        tracing::warn!(running = executor.running(), "drain limit reached; leaving");
    }
    if executor.wants_restart() {
        // A distinct code, so the restart counts as the executor's own.
        std::process::exit(crate::memwatch::RESTART_EXIT);
    }
    Ok(())
}

/// Write a topology file for `shards` shards of `nodes` nodes each on
/// localhost, ports `base + 100 * shard + node`.
pub fn local_topology(shards: u32, nodes: u64, base: u16) -> Topology {
    let mut topology = Topology {
        directory_shard: 0,
        shards: Default::default(),
    };
    for shard in 0..shards {
        let members = (1..=nodes)
            .map(|node| {
                (
                    node,
                    format!("127.0.0.1:{}", base as u64 + 100 * shard as u64 + node),
                )
            })
            .collect();
        topology.shards.insert(shard, members);
    }
    topology
}

/// Inspect a cluster's nodes directly, by their topology file.
async fn inspect(topology: Topology, output: Output, what: Inspect) -> anyhow::Result<()> {
    use crate::inspect::Target;
    let target = match what {
        Inspect::Shards => Target::Shards,
        Inspect::Session { id } => {
            Target::Session(agentskit::SessionId::parse(&client::session_id(&id)?)?)
        }
        Inspect::Moves => Target::Moves,
    };
    let text = crate::inspect::output(topology, !output.is_text(), target).await?;
    match output {
        Output::Text => println!("{text}"),
        _ => output.print(&serde_json::from_str(&text)?),
    }
    Ok(())
}

/// Inspect through a server, which knows its own nodes.
async fn inspect_server(
    connection: &client::Connection,
    output: Output,
    what: Inspect,
) -> anyhow::Result<()> {
    let path = match what {
        Inspect::Shards => "shards".to_owned(),
        Inspect::Session { id } => format!("session/{}", client::session_id(&id)?),
        Inspect::Moves => "moves".to_owned(),
    };
    let path = format!("/v1/inspect/{path}?json={}", !output.is_text());
    let client = Client::new(connection)?;
    match output {
        Output::Text => {
            let answer = client.open(reqwest::Method::GET, &path, None).await?;
            println!("{}", answer.text().await?);
        }
        _ => output.print(&client.get(&path).await?),
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod turn_mcp_tests;

#[cfg(test)]
mod controller_tests;
