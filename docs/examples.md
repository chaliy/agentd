# Examples

These runnable examples show the main ways applications embed or talk to `agentd`
with no control plane, database, or separate UI:

| Example | Code | Language | What it demonstrates |
| --- | --- | --- | --- |
| [Packaged agent](examples/demo.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/demo.py) | Python SDK | Start a private daemon, push a JSON agent and ask Muse Ember, OpenAI or Claude. |
| [Blood HTTP client](examples/blood.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/blood/main.blood) | Blood | Create a bike shop session and decode a completed turn using the native HTTP client. |
| [Shared session](examples/multiuser.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/multiuser.py) | Python SDK | Give two members the same history and reject a third user. |
| [Daytona coding agent](examples/daytona.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/daytona/app.py) | Python + Daytona | Repair and test a fixture in a disposable sandbox with a tool-capable model. |
| [Coding agent](examples/coding-agent.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/coding-agent/app.py) | Python (stdlib) | Inspect source, reproduce a failing test, edit a comparison and verify the fix. |
| [Multi-tenant controller](examples/controller.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/agentd-standalone/controller.py) | Python (stdlib) | Push model keys and agents from JSON files, give each customer a namespace, label sessions, aggregate cost from `/v1/stream`, and close a namespace over its limit. |
| [Client-side tools](examples/client-tools.md) | [GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/agentd-client-tools/app.py) | Python (stdlib) | Keep private business data inside your app. Declare `client_side` tools on an agent, watch for `tool.call_requested` events, run the tool locally, and resume turns via `/tool-results`. |
| [Custom Rust binary](examples/custom-binary.md) | [GitHub ↗](https://github.com/chaliy/agentd/tree/main/examples/agentd-assistant) | Rust | Embed `agentd` as a library with `StandardHost` so custom model providers and native tools live inside your own binary across `serve`, `node`, and `executor`. |

For your first run, [choose a model and key](examples/demo.md), then use
`python3 examples/demo.py --provider ember` from the checkout with agentd
installed. Use `just examples` for offline checks with scripted responses.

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
