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
The definition declares `utc_now` with `type: client_side`. A server that has the
tool runs it. One that lacks it waits for an app to answer.

Because the binary calls `agentd::cli::run`, it has every agentd command and
cluster role (`node`, `executor`, `gateway`). Run the same binary on every machine
that can take a session, or a turn that worked on one fails on another.
