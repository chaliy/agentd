# Run your first agent
For a one-command run from a checkout, try the [packaged agent demo](examples/demo.md).
It starts and stops a private server. Follow this guide to keep a session on disk.

[Install and start agentd](install.md), then follow one conversation through
a server restart. This example uses the built-in simulator, `curl` and `jq`.
It makes no external model calls. With Docker, keep the terminal where you
set `AGENTD_API_KEY`. With `serve --dev`, open another terminal and leave
that variable unset.

## 1. Register an agent

Define a small shell function to send JSON to the local server. It adds the
API key for authenticated installs.

```bash
api() {
  local path="$1"
  shift
  curl -fsS -H 'Content-Type: application/json' \
    -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}" \
    "http://127.0.0.1:7700$path" "$@"
}
api /health
api /v1/secrets/sim -X PUT \
  -d '{"value":"unused","bind":{"model":"Sim","provider_type":"llmsim"}}'
api /v1/agents/demo -X PUT \
  -d '{"name":"demo","instructions":"Answer briefly.","model":{"provider":"Sim","model":"llmsim-default"}}'
```

The first push creates revision 1. The simulator accepts a placeholder
credential. Your application can reuse the same agent for many users.

## 2. Start a conversation

```bash
SESSION=$(api /v1/sessions -d '{"agent_id":"demo"}' | jq -er .id)
echo "$SESSION"
api "/v1/sessions/$SESSION/messages?wait=true" -d '{"text":"ping"}' | jq
```

Look for `"status": "completed"` and a simulated response. Keep the session
ID. In an app, store it against the signed-in user's conversation and
check ownership before forwarding each request.

## 3. Restart and read the reply

For a native install, stop the server with Ctrl-C and repeat the same
`agentd serve` command with the same data directory. For Docker, run
`docker restart agentd`. After the health check succeeds, return to the
terminal that still has the `SESSION` variable.

```bash
api "/v1/sessions/$SESSION/messages" | jq
api "/v1/sessions/$SESSION/messages?wait=true" -d '{"text":"continue"}' | jq
```

The first request retrieves the prior exchange from disk. The second adds
a turn to that same conversation. Starting a new session would give you a
fresh history.

## 4. Connect a real model

Model calls can incur charges. Use a model available to your account.

A secret stores a sensitive value; binding it to a model provider tells `agentd`
which key to use when calling that provider. Here we push a default OpenAI key
(with `serve --dev`, `OPENAI_API_KEY` from your shell is already loaded for
you):

```bash
curl -fsS -X PUT http://127.0.0.1:7700/v1/secrets/openai-key \
  -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}" -H 'content-type: application/json' \
  -d "{\"value\": \"$OPENAI_API_KEY\", \"bind\": {\"model\": \"openai\"}}"
```

Next, push an [agent definition](https://everruns.com/docs/reference/agent-package/) under an id:

```bash
curl -fsS -X PUT http://127.0.0.1:7700/v1/agents/helper \
  -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}" -H 'content-type: application/json' \
  -d '{"name": "helper", "instructions": "Answer briefly.", "model": {"provider": "openai", "model": "gpt-6.2-sol"}}'
```

The response includes the agent's `revision`. Pushing the exact same definition
again is a no-op (`"changed": false`); pushing an edit creates the next
revision. Invalid definitions are rejected immediately (`400`) instead of
failing on the first turn.

For the following CLI commands, install the native binary alongside the server.
Docker users can skip ahead to [HTTP requests](#over-http).

If you keep agents in git, put one `.json` or `.yaml` file per agent in a folder
(the filename becomes the agent id) and sync the whole folder:

```bash
agentd push ./agents --url http://127.0.0.1:7700
```

Add `--prune` to remove agents that no longer have a file. Sessions already in
progress keep the revision they started with.

## 5. Run the new agent

### From the CLI

Use `agentd run` for a single prompt or `agentd chat` for an interactive chat
until Ctrl-D. Both accept `--url`, `--api-key` (or `AGENTD_URL` and
`AGENTD_API_KEY`), and repeated `--label name=value` flags:

```bash
agentd run helper "What is agentd?" --label customer=c-42
agentd chat helper --label customer=c-42
```

Pass `-` as the prompt to `agentd run` to read from stdin. `chat` prints the new
session id on stderr so you can inspect it afterward.

### Over HTTP

Create a session with whatever labels your app uses to organize sessions (for
example, customer id or channel):

```bash
SESSION=$(curl -fsS -X POST http://127.0.0.1:7700/v1/sessions \
  -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}" -H 'content-type: application/json' \
  -d '{"agent_id": "helper", "labels": {"customer": "c-42", "channel": "web"}}' \
  | jq -r .id)
```

Send a message. `?wait=true` blocks until the turn finishes; omit it to return
immediately while the turn runs in the background:

```bash
curl -fsS -X POST "http://127.0.0.1:7700/v1/sessions/$SESSION/messages?wait=true" \
  -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}" -H 'content-type: application/json' \
  -d '{"text": "What is agentd?"}'
```

Labels never change once a session is created, and they appear on every event
and usage record for that session. Filter sessions by label with
`GET /v1/sessions?label=customer=c-42`. `agentd` automatically adds
`agentd.agent` (the agent id) and reserves the `agentd.` prefix.

Your app can also store small string key-value pairs on a session at
`/v1/sessions/{id}/storage/values/{key}` (`PUT` with `{"value": "..."}`, `GET`
for a single key, `DELETE` to remove it; missing keys return `404`, values are
capped at 256 KiB). Session secrets stay on `/v1/sessions/{id}/secrets/{name}`
and are never returned through storage reads.

## 6. Read the event stream

Instead of polling every session one by one, your app can read `GET /v1/stream`:
a single chronological feed of everything happening across `agentd` (session
events, token usage and dollar cost per turn, session summaries, and agent
changes). Every record includes its session's labels so you can filter by
customer, channel, or event type:

```bash
curl -fsS "http://127.0.0.1:7700/v1/stream?label=customer=c-42&wait=20" \
  -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}"
```

Each response returns `{"data": [...], "cursor": "..."}`. Pass the cursor back
as `after=` on the next request to resume without missing or duplicating
records. `wait=` long-polls for up to 30 seconds until new records arrive.
Filter with repeated `label=name=value` and `type=` parameters (record kinds
such as `Usage`, `Session`, `Event`, or specific event types such as
`turn.completed`).

Send `Accept: text/event-stream` to receive the same feed as Server-Sent Events
with each record's cursor as the SSE `id`, so reconnecting with `Last-Event-ID`
picks up right where you left off. Records are retained for 30 days; an expired
cursor returns `410 Gone`.

## Next steps

- [Examples](examples.md) include the [coding agent](examples/coding-agent.md),
  [Multi-tenant controller](examples/controller.md),
  [Client-side tools](examples/client-tools.md),
  and [Custom Rust binary](examples/custom-binary.md).
- [Production & HA](production.md): per-customer namespaces, scoped
  secrets and external secret resolvers, auth, TLS, S3, and 3-node HA cells.
- [HTTP API](api.md): complete endpoint reference.
- [Guarantees & Operations](operations.md): failure guarantees, Prometheus
  metrics, `agentd inspect`, and point-in-time restore.
