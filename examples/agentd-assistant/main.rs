//! agentd in your own binary: the OpenAI provider (credentials stay in the
//! binary) and a clock tool, `utc_now`, served by every agentd command this
//! binary runs. The agents are definitions pushed to it; see README.md.
//!
//! ```text
//! export OPENAI_API_KEY=...
//! cargo run --example assistant -- serve --dev
//! curl -s -X PUT localhost:7700/v1/agents/assistant -H 'content-type: application/json' \
//!   -d @examples/agentd-assistant/agents/assistant.json
//! ```
//!
//! `agents/assistant.json` answers with the clock tool; `agents/reviewer.json`
//! critiques text. Any other definition that uses OpenAI models and this
//! binary's tools (`GET /v1/tools`) runs too.

use agentd::StandardHost;
use agentskit::OpenAI;
use agentskit::prelude::*;
use serde_json::{Value, json};

fn clock() -> FunctionTool {
    FunctionTool::new(
        "utc_now",
        "The current UTC time, RFC 3339.",
        json!({ "type": "object", "properties": {} }),
        |_args: Value| async move {
            Ok::<_, String>(json!({ "utc_now": chrono::Utc::now().to_rfc3339() }))
        },
    )
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let openai = OpenAI::from_env().map_err(|error| anyhow::anyhow!("OPENAI_API_KEY: {error}"))?;
    agentd::cli::run(
        StandardHost::new()
            .provider("openai", move |model| {
                Some(Model::new(model, openai.clone()))
            })
            .tool(clock),
    )
    .await
}
