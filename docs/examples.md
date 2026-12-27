# Examples

These runnable examples show the main ways applications embed or talk to `agentd`
with no control plane, database, or separate UI:

| Example | Language | What it demonstrates |
| --- | --- | --- |
| [Packaged agent](examples/demo.md) | Python SDK | Start a private daemon, push a JSON agent and ask a simulated or live model. |
| [Shared session](examples/multiuser.md) | Python SDK | Give two members the same history and reject a third user. |
| [Daytona coding agent](examples/daytona.md) | Python + Daytona | Repair and test a fixture in a disposable sandbox with a scripted or live model. |
| [Coding agent](examples/coding-agent.md) | Python (stdlib) | Inspect source, reproduce a failing test, edit a comparison and verify the fix. |
| [Multi-tenant controller](examples/controller.md) | Python (stdlib) | Push model keys and agents from JSON files, give each customer a namespace, label sessions, aggregate cost from `/v1/stream`, and close a namespace over its limit. |
| [Client-side tools](examples/client-tools.md) | Python (stdlib) | Keep private business data inside your app. Declare `client_side` tools on an agent, watch for `tool.call_requested` events, run the tool locally, and resume turns via `/tool-results`. |
| [Custom Rust binary](examples/custom-binary.md) | Rust | Embed `agentd` as a library with `StandardHost` so custom model providers and native tools live inside your own binary across `serve`, `node`, and `executor`. |

Run `just examples` from the repository root to try the coding and order
sessions with scripted model responses and real tools. Each guide also
explains how to use a live provider.

## Which pattern should you pick?

- **Start with [Multi-tenant controller](examples/controller.md)** if your
  backend speaks HTTP in any language and you want `agentd` to own sessions,
  retries, and spend enforcement while your app owns users and billing.
- **Add [Client-side tools](examples/client-tools.md)** when agents need to
  read or mutate state inside your app without exposing internal databases or
  credentials to `agentd`.
- **Use [Custom Rust binary](examples/custom-binary.md)** if you are
  already writing Rust and want to ship one self-contained daemon with built-in
  tools and provider credentials compiled into your host.
