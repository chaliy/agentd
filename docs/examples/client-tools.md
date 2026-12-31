# Client-side Tools

> **[View example code on GitHub ↗](https://github.com/everruns/agentd/blob/main/examples/agentd-client-tools/app.py)** · `examples/agentd-client-tools/app.py`

In this example, `agentd` holds the session and calls the model, while your app
owns its internal order records and executes tools locally. Private data never
leaves your app: `agentd` sees only the tool results your code chooses to return.

## What it does

1. Pushes `agents/orders.json`, which declares two `client_side` tools:
   `lookup_order` and `change_address`.
2. Creates a session and sends two customer requests in sequence.
3. Watches `GET /v1/sessions/{session}/events` for `tool.call_requested`.
4. Runs the requested tool against the app's own `ORDERS` store and posts the
   result back to `POST /v1/sessions/{session}/tool-results`.
5. Lets `agentd` resume the turn and produce the final answer (`turn.completed`).

## Run with a live model
Set `OPENAI_API_KEY` in your client shell. Live calls can incur charges.
Use `--provider openrouter` or `--provider anthropic` with a [matching key](../models.md)
to try another tool-capable model.

Start a dedicated server in one terminal.

```sh
agentd serve --dev --data ./orders-data
```

From the checkout in a second terminal, run the client. It asks about
order A-1042, then changes the delivery address for A-1043.

```sh
python3 examples/agentd-client-tools/app.py --provider openai
```

The last line confirms the change in the app’s own order records.

```text
Verified in the in-memory order: 9 Station Road
```

## Replay without credentials

Run these commands from the repository root. The model is scripted. The
daemon, event loop and local order updates run normally.

```sh
cargo build --locked --example replay
python3 examples/agentd-client-tools/app.py --replay
```

## Return a tool result

The [agent definition](../../examples/agentd-client-tools/agents/orders.json)
describes which arguments the model can send. The [app](../../examples/agentd-client-tools/app.py)
looks up the requested tool in an allowlist. It rejects an address change
if the order has already shipped.

When the app receives `tool.call_requested`, it returns the tool’s result
and the original call ID to `POST /v1/sessions/{id}/tool-results`.
Here is an illustrative payload for one successful change.

```json
{
  "tool_results": [{
    "tool_call_id": "call_123",
    "result": {"order_id":"A-1043", "address":"9 Station Road", "changed":true}
  }]
}
```

The [shared client](../../examples/client.py) polls for the next event and
stops on completion, failure or timeout.

## Related guides

- [HTTP API](../api.md#sessions) (`/events`, `/sse`, `/tool-results`, `/tool-approvals`)
- [Multi-tenant controller](controller.md)
