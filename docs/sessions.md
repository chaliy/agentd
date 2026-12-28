# Sessions and events

A **session** is one conversation with one agent. The server stores its messages,
files and history. Your app stores the session ID.

Each message starts a **turn**: the model calls and tool calls that lead to an
answer. Every step of a turn is an **event**.

## Start and continue

```bash
agentd chat bike-shop
agentd chat --session SESSION_ID
agentd history SESSION_ID
```

From an app, `POST /v1/sessions` creates one and `POST
/v1/sessions/{session}/messages` continues it. See
[Call it from your app](app.md).

You can close your app, restart the server or answer from another machine. There
is nothing to load or save.

## Wait, stream or poll

| You want | Use |
| --- | --- |
| The answer to a short question | `POST .../messages?wait=true`, then read `text` |
| Text on the screen while it is written | `GET .../sse` |
| A worker that answers [tool calls](tools.md#a-tool-in-your-app) | `GET .../events?since_id=EVENT_ID` |
| Costs across all sessions | [`GET /v1/stream`](customers.md#track-spending) |

`wait=true` waits up to two minutes, or as long as `timeout_ms` says, at most ten
minutes. After that it answers 202 with `"status": "timeout"`, and the turn goes
on.

## Follow a session

From a terminal:

```bash
agentd watch SESSION_ID
```

```text
user: Are you open on Saturday?
· lookup_hours
agent: Yes, we're open on Saturday.
✓ turn completed
```

From an app, as Server-Sent Events:

```bash
curl -N -H "$auth" "$url/v1/sessions/$session/sse"
```

These are the events most apps need:

| Event | Meaning |
| --- | --- |
| `output.message.delta` | A piece of the answer, in `data.delta` |
| `output.message.completed` | A finished message, in `data.message` |
| `tool.call_requested` | Your app must run a tool |
| `turn.completed` | The turn is done |
| `turn.failed`, `turn.cancelled`, `turn.sealed` | The turn ended without an answer. `turn.sealed` means that agentd stopped it, for example at a spending limit |

Save the ID of the last event you handled. After a disconnect, send it as
`since_id` and you get everything after it, once. The
[event reference](https://everruns.com/docs/event-reference/) has every type.

## Retry safely

Your app can time out while the turn goes on. If it sends the message again, the
agent answers twice.

Give each message a `client_message_id`, a UUID that you save first. Sending the
same one again returns the original turn.

```json
{"text": "Cancel my order", "client_message_id": "7b0c4c1e-6c0b-4d6f-9d0e-2f3f6c1a9b11"}
```

On 429 the server is overloaded. Wait as long as `Retry-After` says.

## Find sessions again

Add labels when you create a session. They cannot change later.

```json
{"agent_id": "bike-shop", "labels": {"channel": "web", "ticket": "812"}}
```

```bash
agentd sessions list --agent bike-shop
curl -fsS -H "$auth" "$url/v1/sessions?label=ticket=812"
```

Labels are for finding sessions. They do not control access. To separate
customers, use [namespaces](customers.md).

## Share a conversation

Several people can write to one session. agentd sees only your app's key, so your
app must check who may read and write. It should also put the person's name in
the message text if the agent needs to know who is speaking. The
[shared room example](../examples/MULTIUSER.md) shows both.

## Stop or delete

```bash
agentd sessions cancel SESSION_ID
agentd sessions delete SESSION_ID
```

`cancel` stops the running turn and keeps the session. `delete` cannot be undone.
A new server allows it about 90 minutes after its first start.
