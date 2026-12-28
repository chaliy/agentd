//! `agentd admin controller`: who owns a server's agents. The rules are in
//! `cluster/controller.rs`.

use std::path::PathBuf;

use axum::http::StatusCode;
use clap::Subcommand;
use serde_json::json;

use super::client::{Client, Connection};
use super::output::Output;
use crate::cluster::controller::{operator_gateway, transfer};
use crate::group::valid_controller;

// Doc comments here are help text, as in `cli/args.rs`.
#[derive(Subcommand)]
pub enum Controller {
    /// Hand the server's agents over to another API key or token identity
    ///
    /// The first identity that pushes owns the server's agents. Run this with
    /// that owner's API key.
    Rotate {
        /// The new owner's identity, not its secret, such as `app-v2`
        #[arg(long, value_name = "IDENTITY")]
        controller: String,
        /// The current `revision`, from `GET /v1/controller`
        #[arg(long, value_name = "N")]
        expected_revision: u64,
        #[command(flatten)]
        connection: Connection,
    },
    /// Forget a lost owner, so the next push claims the server
    ///
    /// Works beside the server, not through its API: give its data directory,
    /// or the topology file and AGENTD_DP_TOKEN. API keys stay valid.
    Reset {
        /// The cluster's topology file
        #[arg(
            long,
            env = "AGENTD_TOPOLOGY",
            conflicts_with = "data",
            required_unless_present = "data",
            value_name = "FILE"
        )]
        topology: Option<PathBuf>,
        /// The `--data` directory of `agentd serve`
        #[arg(long, conflicts_with = "topology", value_name = "DIR")]
        data: Option<PathBuf>,
        /// Install name
        #[arg(long, default_value = crate::install::INSTALL)]
        install: String,
        /// The recorded owner. Anything else refuses the reset
        #[arg(long, value_name = "IDENTITY")]
        expected: String,
        /// The current `revision`, from `agentd admin controller show`
        #[arg(long, value_name = "N")]
        expected_revision: u64,
    },
    /// Show the recorded owner and revision
    Show {
        /// The cluster's topology file. Needs AGENTD_DP_TOKEN
        #[arg(
            long,
            env = "AGENTD_TOPOLOGY",
            conflicts_with = "data",
            required_unless_present = "data",
            value_name = "FILE"
        )]
        topology: Option<PathBuf>,
        /// The `--data` directory of `agentd serve`
        #[arg(long, conflicts_with = "topology", value_name = "DIR")]
        data: Option<PathBuf>,
        /// Install name
        #[arg(long, default_value = crate::install::INSTALL)]
        install: String,
    },
}

/// Prints JSON lines in text output too: scripts read the revision from it.
pub async fn run(command: Controller, output: Output) -> anyhow::Result<()> {
    let print = |value: serde_json::Value| match output {
        Output::Text => println!("{value}"),
        _ => output.print(&value),
    };
    match command {
        Controller::Rotate {
            controller,
            expected_revision,
            connection,
        } => {
            anyhow::ensure!(valid_controller(&controller), "invalid controller identity");
            let body = json!({ "controller": controller, "expected_revision": expected_revision });
            let client = Client::new(&connection)?;
            print(
                client
                    .call(reqwest::Method::PUT, "/v1/controller", Some(&body))
                    .await?,
            );
        }
        Controller::Reset {
            topology,
            data,
            install,
            expected,
            expected_revision,
        } => {
            anyhow::ensure!(
                valid_controller(&expected),
                "invalid expected controller identity"
            );
            anyhow::ensure!(crate::install::valid_name(&install), "invalid install id");
            let gateway = operator_gateway(topology, data).await?;
            transfer(
                &gateway,
                &install,
                expected,
                expected_revision,
                None,
                StatusCode::CONFLICT,
            )
            .await
            .map_err(|(status, reason)| {
                anyhow::anyhow!("controller reset failed ({status}): {reason}")
            })?;
            print(
                json!({ "controller": null, "revision": expected_revision + 1, "next_push_claims": true }),
            );
        }
        Controller::Show {
            topology,
            data,
            install,
        } => {
            anyhow::ensure!(crate::install::valid_name(&install), "invalid install id");
            let gateway = operator_gateway(topology, data).await?;
            let directory = gateway
                .directory_shard()
                .map_err(|(_, reason)| anyhow::anyhow!(reason))?;
            let config: Option<crate::control::OrgConfig> = gateway
                .call(directory, &format!("/shard/orgs/{install}/full"), None)
                .await
                .map_err(|(_, reason)| anyhow::anyhow!(reason))?;
            let group = config.and_then(|config| config.group).unwrap_or_default();
            print(json!({ "controller":group.controller, "revision":group.controller_revision }));
        }
    }
    Ok(())
}
