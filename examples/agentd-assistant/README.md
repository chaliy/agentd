# Give an agent a native clock tool

[main.rs](main.rs) embeds agentd in a Rust binary and registers an OpenAI
provider and the `utc_now` tool. From the repository root with Rust and
the agentd CLI installed, set `OPENAI_API_KEY` in the server shell and run

```sh
cargo run --locked --example assistant -- serve --dev --data ./assistant-data
```

In a second terminal, register [both agents](agents/) and ask for the time.
The request can incur model charges.

```sh
agentd push examples/agentd-assistant/agents
agentd run assistant "What time is it in Kyiv? Use utc_now."
```

Expect a time in Kyiv. Check `GET /v1/tools` for the clock registration.
See the [walkthrough](../../docs/examples/custom-binary.md) for how the
provider and native tool run in the same process.
