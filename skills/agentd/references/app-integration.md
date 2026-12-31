# Call agents from an application

The app's backend creates a session, saves the session ID next to its own user
or ticket, and sends each message to that session. Keep the agentd key on the
backend. Anyone holding it can read every session.

[Python, TypeScript and Rust clients](https://agentd.everruns.com/clients/)
can replay session events from a saved sequence. Reconnect after the last
processed durable event. Never automatically resend a prompt on timeout.
The [helpdesk example](https://agentd.everruns.com/examples/helpdesk/)
scopes every ticket lookup to its authenticated customer.

## The three calls

```sh
export AGENTD_URL=http://127.0.0.1:7700
# With serve --dev, leave out the Authorization headers.
auth="Authorization: Bearer $AGENTD_API_KEY"

session=$(curl -fsS -H "$auth" "$AGENTD_URL/v1/sessions" \
  --json '{"agent_id":"helper","labels":{"user":"42"}}' | jq -er .id)

curl -fsS -H "$auth" "$AGENTD_URL/v1/sessions/$session/messages?wait=true" \
  --json '{"text":"Are you open on Monday?"}'

curl -fsS -H "$auth" "$AGENTD_URL/v1/sessions/$session/messages"
```

With `wait=true` the reply holds `status`, the new `messages` and, when the turn
completed, `text` with the whole answer. Releases up to 0.1.2 have no `text`:
join the `messages[].content[]` parts of type `text` instead. Labels are fixed when the session
is created. They help with filtering and do not control access.

## Python

The [Python SDK](https://github.com/everruns/agentd/tree/main/sdk/python) uses
only the standard library and is installed from a checkout with
`python3 -m pip install ./sdk/python`.

```python
import os
from agentd import Client

client = Client(os.environ["AGENTD_URL"], os.getenv("AGENTD_API_KEY"))
session = client.create_session("helper")
turn = client.send(session, "Are you open on Monday?")
if turn["status"] != "completed":
    raise RuntimeError(turn.get("error", turn["status"]))
print(turn["text"])
```

For other languages, use the
[OpenAPI spec](https://agentd.everruns.com/openapi.json).

## Wait, stream or poll

| Need | Use |
| --- | --- |
| A script or a short reply | `POST .../messages?wait=true` |
| Live progress in a UI | `GET /v1/sessions/ID/sse` |
| A worker that must not miss a step | `GET /v1/sessions/ID/events?since_id=LAST_EVENT_ID` |
| Agents with tools that run in the app | Events. See [tools.md](tools.md) |
| Usage across all sessions | `GET /v1/stream`. See [multi-tenant.md](multi-tenant.md) |

A turn is over at `turn.completed`, `turn.failed`, `turn.cancelled` or
`turn.sealed`, which means that agentd stopped it. Stop one
with `POST /v1/sessions/ID/cancel`.

## Fail and retry safely

- **Check `status`.** A failed turn returns HTTP 200 with `status` set to
  `failed`, an `error` and often an `error_code`.
- **Branch on `code`.** A refused request returns JSON with a stable `code`, a
  `detail` for people and sometimes a `hint`.
- **Make sends idempotent.** Give each message a `client_message_id`, a UUID
  that the app saves first. Sending the same ID again returns the original
  turn instead of starting another.
- **A client timeout does not stop the turn.** Read the messages or events
  before deciding to resend.
- **Back off on 429.** The server is shedding load. Follow `Retry-After`.

## Shared conversations

Several people can use one session. The app must check membership on every read
and write, because agentd only sees the app's key. See
[Share a session](https://github.com/everruns/agentd/blob/main/examples/MULTIUSER.md).

Working clients to copy from are in the
[examples](https://github.com/everruns/agentd/tree/main/examples).
