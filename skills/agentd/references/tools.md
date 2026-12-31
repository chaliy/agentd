# Give an agent tools

| The tool needs | Use |
| --- | --- |
| Private data or a user's permissions in your app | A client-side tool |
| To be shared by many agents or languages | An MCP server |
| Something common, such as the time or files | A built-in capability |
| Shell commands on untrusted code | A sandbox |
| Rust code inside the server | A [custom binary](https://github.com/everruns/agentd/blob/main/examples/agentd-assistant/README.md) |

One definition can combine them.

```yaml
name: orders
instructions: Look up the order before answering.
model: {provider: openai, model: gpt-6-luna}
capabilities: [current_time]
mcpServers:
  docs:
    type: http
    url: https://example.com/mcp
tools:
  - type: client_side
    name: lookup_order
    description: Look up an order by ID
    parameters:
      type: object
      properties:
        order_id: {type: string}
      required: [order_id]
```

## Client-side tools

The app runs the tool and agentd waits for the result.

1. Send the message **without** `wait=true`. A caller that blocks on the reply
   cannot answer the tool call.
2. Read the session's events until `tool.call_requested`. Its
   `data.tool_calls` holds `id`, `name` and `arguments`.
3. Treat the arguments as untrusted input. Accept only known tool names, and
   check that this user may do this.
4. Return each result with the original call ID to
   `POST /v1/sessions/ID/tool-results`.
5. Keep reading. The turn can request more tools before `turn.completed`.

```json
{"tool_results": [{"tool_call_id": "call_123", "result": {"status": "shipped"}}]}
```

Send `"error": "reason"` instead of `result` when the tool fails. If a tool
changes something, save its outcome under the call ID before returning it, so
that a retry does not repeat the change.

The [client tools walkthrough](https://agentd.everruns.com/examples/client-tools/)
has a complete loop in Python.

## MCP servers

List servers under `mcpServers`. The server running the turn must be able to
reach the URL. Private and loopback addresses are normally refused. If the URL
differs between environments, let the operator name it at startup and use
`url: ${services.catalog}/mcp` in the definition.

```sh
agentd serve --dev --data ./agentd-data --service catalog=https://catalog.example.com
```

Never put credentials in the URL or the definition. Authentication options are
in the [MCP settings reference](https://everruns.com/docs/reference/agent-package/#mcp-server-settings).

## Approvals

A tool that needs approval pauses the turn until the app answers for the
person. For MCP tools, `tool_labels` in the server's entry marks each one as
`changes` (asks) or `read_only` (does not ask).

```json
{"decisions": [{"tool_call_id": "ID_FROM_THE_REQUEST", "decision": "allow"}]}
```

Post it to `/v1/sessions/ID/tool-approvals`. The decision is `allow`,
`allow_always`, `reject` or `reject_always`. Answer every pending request in
one call, because any you leave out count as not approved.

## Built-in capabilities and sandboxes

Add built-ins by name under `capabilities`. The
[built-ins reference](https://everruns.com/docs/built-ins/) lists them, and some
need the full Everruns platform. A push fails with a reason if the server cannot
build the agent.

To run commands safely, either keep the sandbox in the app behind client-side
tools, as in the [Daytona example](https://github.com/everruns/agentd/blob/main/examples/daytona/README.md),
or let agentd manage one and
[mount the session's files](https://agentd.everruns.com/fsd/).
