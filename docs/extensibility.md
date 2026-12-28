# Extensibility

Choose the integration boundary according to who owns the data and where the
code can run. Most applications can add a tool without rebuilding the daemon.

| Requirement | Extension point | Deployment |
| --- | --- | --- |
| Set instructions, model or enabled tools | Push a new agent revision | HTTP or `agentd push` |
| Use a tool with access to the signed-in user's project | Client-side tool | Run in the application |
| Share a tool across agents and languages | Named MCP service | Deploy a service reachable by executors |
| Supply Rust functions or custom provider selection | `StandardHost` | Build a custom binary |
| Compose a capability registry or control outbound calls | `with_capability_registry` or `egress` | Configure the host before starting it |

## Keep private workflows in the client

A coding assistant can request a change while the user's client retains
control of the checkout. Give the model a narrow operation such as replacing
one comparison. The application validates the arguments, displays the diff
and decides whether it may write. Avoid passing arbitrary shell commands
to the developer's machine.

When the application receives `tool.call_requested`, read the call ID,
validate the tool name and arguments, run the operation and submit the
result to `POST /v1/sessions/{session}/tool-results`. Persist the result by
session and call ID before sending it if the operation has side effects.
Replaying a request should return the same outcome.

See [client-side tools](examples/client-tools.md) for a Python implementation
and [the API reference](api.md#sessions) for the response format.

## Share functionality through MCP

A named service lets the operator bind a deployment-specific URL while the
agent definition uses a stable name. For a service named `catalog`, the
operator supplies `--service catalog=https://catalog.example.com`. Reference
`${services.catalog}/mcp` in the definition. An unknown name fails when the
runtime builds the agent. Check network reachability from the executor and
scope service credentials to the intended users.

## Embed the runtime in Rust

The same CLI can run with a custom [host](../src/runtime/host.rs). Register
providers and tools while composing the host, before dispatching commands.
The [assistant example](../examples/agentd-assistant/main.rs) supplies the
`clock` factory and constructs the OpenAI client used below.

```rust
let host = StandardHost::new()
    .provider("openai", move |model| {
        Some(Model::new(model, openai.clone()))
    })
    .tool(clock);

agentd::cli::run(host).await
```

The provider factory maps a model name to a configured model. The tool
factory creates the implementation named by the agent definition. Keep
provider keys in the host environment or secret store. Build every executor
that can receive the session with compatible registrations. Otherwise a turn
may succeed on one machine and fail after reassignment.

## Verify an extension

1. Start the custom binary and inspect `GET /v1/tools` before pushing a definition.
2. Start a fresh session and verify the tool request, arguments and returned
   result. Try an invalid argument and a denied request.
3. Disconnect after the tool runs but before submitting its result. Reconnect,
   replay the stored result and verify that the external action happened once.

The [full Rust walkthrough](../examples/agentd-assistant/README.md) includes the required
imports, build command and HTTP requests.
