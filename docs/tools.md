# Tools

A tool lets an agent look something up or do something. Pick by where the code
should run.

| The tool | Use |
| --- | --- |
| Needs your app's data or the user's permissions | [A tool in your app](#a-tool-in-your-app) |
| Is a service that several agents share | [An MCP server](#an-mcp-server) |
| Is common, such as the current time | [A built-in capability](#built-in-capabilities) |
| Runs commands or code you do not trust | [A sandbox](#a-sandbox) |
| Is Rust code you want in the server | [Your own binary](#your-own-binary) |

One agent can use all of them.

## A tool in your app

Declare the tool in the agent. The model sees the description and parameters.

```yaml
name: orders
instructions: Look up the order before you answer.
model: {provider: openai, model: gpt-6-luna}
tools:
  - type: client_side
    name: lookup_order
    description: Look up an order by its ID
    parameters:
      type: object
      properties:
        order_id: {type: string}
      required: [order_id]
```

When the model calls it, the turn pauses and your app does the work:

1. Send the message **without** `wait=true`. Otherwise your app waits for a turn
   that is waiting for your app.
2. [Read the session's events](sessions.md#follow-a-session) until
   `tool.call_requested`. Its `data.tool_calls` has an `id`, `name` and
   `arguments` for each call.
3. Check the arguments. The model wrote them, so make sure that this user may
   see this order.
4. Return the result with the call's ID.

```json
POST /v1/sessions/{session}/tool-results

{"tool_results": [{"tool_call_id": "call_123", "result": {"status": "shipped"}}]}
```

The turn continues. Keep reading, because the model can call more tools before
`turn.completed`. If a tool fails, send `"error": "reason"` instead of `result`.

When a tool changes something, save its outcome under the call ID before you
return it. After a crash you can then send the saved result instead of doing the
work twice.

[Order support](examples/client-tools.md) is a complete app in Python.

## An MCP server

```yaml
mcpServers:
  docs:
    type: http
    url: https://example.com/mcp
```

The agentd server calls this address, so it must be reachable from there.
Private and local addresses are refused. For
[credentials](https://everruns.com/docs/reference/agent-package/#mcp-server-settings),
use a secret and never the URL.

If the address differs between environments, name it when you start the server
and use the name in the agent:

```bash
agentd serve --dev --service catalog=https://catalog.example.com
```

```yaml
mcpServers:
  catalog:
    type: http
    url: ${services.catalog}/mcp
```

## Built-in capabilities

```yaml
capabilities: [current_time]
```

`agentd capabilities` lists what your version has. A push with a name it does
not know is refused.

## Ask a person first

A tool can wait for approval. For MCP tools, `tool_labels` in the server's entry
marks each one as `changes`, which asks, or `read_only`, which does not. The turn
pauses until your app sends the person's answer:

```json
POST /v1/sessions/{session}/tool-approvals

{"decisions": [{"tool_call_id": "call_123", "decision": "allow"}]}
```

A decision is `allow`, `allow_always`, `reject` or `reject_always`. Answer every
pending call in one request. Those you leave out count as not approved.

## A sandbox

Keep the sandbox in your app, behind client-side tools, as in the
[Daytona example](../examples/daytona/README.md). Or let agentd manage it and
[mount the session's files](fsd.md) in it.

## Your own binary

agentd is also a Rust library. Register a tool on the host and build your own
server with the same API and commands:

```rust
agentd::cli::run(StandardHost::new().tool(clock)).await
```

An agent names such a tool with `type: client_side`. `GET /v1/tools` lists the
tools a server was built with. Check it before you push: if the server lacks the
tool, the turn waits for your app to answer instead. Run the same binary on
every machine of a cluster.

The [assistant example](../examples/agentd-assistant/README.md) adds a clock and
a model provider this way.
