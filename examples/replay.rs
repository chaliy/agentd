//! Offline provider for the example recordings. Start a fresh process per run.
//! Only model output is scripted. The client, tools and session store are real.
use agentd::StandardHost;
use everruns::{LlmSimConfig, Model, SimToolCall, SimTurn};
use serde_json::{Value, json};

fn tool(name: &str, arguments: Value) -> SimTurn {
    SimTurn::ToolCalls(vec![SimToolCall {
        name: name.into(),
        arguments,
        id: None,
    }])
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let coding = Model::simulated_with_config(LlmSimConfig::scripted(vec![
        tool("read_source", json!({})),
        tool("run_tests", json!({})),
        tool("set_comparison", json!({"operator": ">="})),
        tool("run_tests", json!({})),
        SimTurn::Assistant("The free shipping threshold now includes exactly $50.".into()),
    ]));
    let orders = Model::simulated_with_config(LlmSimConfig::scripted(vec![
        tool("lookup_order", json!({"order_id": "A-1042"})),
        SimTurn::Assistant("A-1042 shipped with DHL.".into()),
        tool(
            "change_address",
            json!({"order_id":"A-1043", "address":"9 Station Road"}),
        ),
        SimTurn::Assistant("Delivery for A-1043 changed to 9 Station Road.".into()),
    ]));
    agentd::cli::run(
        StandardHost::new().provider("replay", move |name| match name {
            "coding" => Some(coding.clone()),
            "orders" => Some(orders.clone()),
            _ => None,
        }),
    )
    .await
}
