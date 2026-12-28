# Build a two-customer helpdesk

> **[View application code ↗](https://github.com/chaliy/agentd/blob/main/examples/helpdesk/app.py)** · [Isolation tests ↗](../../verifiers/clients.py)

A customer creates a ticket, asks a question and returns later. The Python
service stores the customer, ticket and session IDs in SQLite. Agentd keeps
the messages. The caller only sees a ticket ID and the conversation text.

## Start the backend

Use a fresh local agentd built from [source](../install.md#build-from-source).
In a private development environment, start `agentd serve --dev` in one
terminal. In a second terminal at the checkout root, load
`OPENROUTER_API_KEY` from your secret manager and run the setup once.
It creates or updates the dedicated namespaces `helpdesk-north` and
`helpdesk-south`, their providers and their desk agents. Use a disposable
server because this command reopens those namespaces and replaces settings.

```bash
python3 examples/helpdesk/app.py --setup openrouter
```

Use `--setup openai` or `--setup anthropic` with the corresponding key, or
`--setup offline` for a scripted reply without credentials. Only message
submission calls the model. Keep the shell open for the following commands.

```bash
export HELPDESK_NORTH_KEY="$(openssl rand -hex 24)"
export HELPDESK_SOUTH_KEY="$(openssl rand -hex 24)"
db="$(mktemp -d)/tickets.sqlite"
python3 examples/helpdesk/app.py --db "$db" &
app=$!
```

Wait for the app to print its address. Use curl and jq to open a ticket.

```bash
base=http://127.0.0.1:8700/tickets
north="Authorization: Bearer $HELPDESK_NORTH_KEY"
ticket=$(curl -fsS -H "$north" -X POST "$base" | jq -er .ticket)
curl -fsS -H "$north" "$base/$ticket" \
  --json '{"text":"Are you open on Monday?"}' | jq
```

A live model may phrase the answer differently.

```json
{
  "messages": [
    {"role": "user", "text": "Are you open on Monday?"},
    {"role": "agent", "text": "We are closed on Monday."}
  ]
}
```

## Check access and recovery

```bash
curl -sS -H "Authorization: Bearer $HELPDESK_SOUTH_KEY" "$base/$ticket"
```

```json
{"error": "ticket not found"}
```

The application derives the namespace from the authenticated identity.
Every lookup includes the owner, so an existing ticket from another
customer and a missing ticket both return HTTP 404. A bad token returns 401.

Stop the application with `kill "$app"`, start it again with the same keys
and database, and read the ticket without making another model call.

```bash
python3 examples/helpdesk/app.py --db "$db" &
app=$!
```

```bash
curl -fsS -H "$north" "$base/$ticket"
kill "$app"
```

This single-process example binds to loopback. For production, replace the
demo tokens with verified identities, use a production HTTP server, set
request and spending limits, and back up the application database alongside
[agentd state](../operations.md). Do not expose the daemon's controller key.
