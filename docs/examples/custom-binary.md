# Custom Rust Binary

> **[View example code on GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/agentd-assistant/main.rs)** · `examples/agentd-assistant`

This example compiles `agentd` directly into your own Rust binary using
`agentd::cli::run` and `StandardHost`. The server reads credentials
from its environment when it starts. The CLI client never needs the model key.

## What it does

1. Registers an OpenAI provider from `OPENAI_API_KEY` inside the binary.
2. Registers a native `utc_now` `FunctionTool` directly on `StandardHost`.
3. Hands CLI dispatch to `agentd::cli::run(...)`, exposing the full
   `agentd` HTTP API and cluster roles.

## Run the custom host

From the repository root, export `OPENAI_API_KEY` in the server shell.
The [Rust program](../../examples/agentd-assistant/main.rs) registers the
provider and the `utc_now` tool before it starts serving requests.

```sh
cargo run --locked --example assistant -- serve --dev --data ./assistant-data
```

In another terminal, use the installed CLI to push the two example agents
and ask the assistant for the time. This sends a billable request to OpenAI.

```sh
agentd push examples/agentd-assistant/agents
agentd run assistant "What time is it in Kyiv? Use utc_now."
```

Expect an answer with the current local time in Kyiv. To confirm that the
server registered the clock independently of the model’s answer, run
`curl -fsS http://127.0.0.1:7700/v1/tools` and look for `utc_now`.

## Scaling the custom binary

Because the binary calls `agentd::cli::run`, it supports every cluster
role (`node`, `executor`, `gateway`). You can run the exact same binary in
development (`serve --dev`) and in a multi-node Kubernetes deployment with no
code changes.

## Related guides

- [Quickstart](../quickstart.md)
- [Production & HA](../production.md)
- [Everruns Framework](https://everruns.com/docs/framework/) (when you want agents in-process without a daemon)
