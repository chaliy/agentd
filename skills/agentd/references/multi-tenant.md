# Serve several customers

Give each customer a namespace. It has its own agents, secrets, settings,
sessions and encryption key. Do not rely on labels for isolation, because they
only filter.

agentd does not know the customers' users, plans or balances. The app signs
people in, picks the namespace on the server side, and decides when a customer
must stop.

## Create a customer

```sh
auth="Authorization: Bearer $AGENTD_API_KEY"
ns="$AGENTD_URL/v1/namespaces/acme"

curl -fsS -H "$auth" -X PUT "$ns" --json '{"max_running_turns": 4}'
printf '%s' "$OPENAI_API_KEY" | jq -Rs '{value: .}' |
  curl -fsS -H "$auth" -X PUT "$ns/secrets/openai-key" --json @- -o /dev/null
curl -fsS -H "$auth" -X PUT "$ns/providers/openai" \
  --json '{"driver": "openai", "secret": "openai-key"}'
curl -fsS -H "$auth" -X PUT "$ns/agents/support" --json @support.json
curl -fsS -H "$auth" "$ns/sessions" --json '{"agent_id": "support"}'
```

Push agents over HTTP here. The CLI's `push`, `run` and `chat` only use the
`default` namespace. After creation, messages and events use the usual
`/v1/sessions/ID/...` paths.

To let a customer bring their own key, give their namespace its own secret. To
use another key for one agent or session, override only the key. The driver and
base URL stay the provider's.

```sh
curl -fsS -H "$auth" -X PUT "$ns/agents/support/providers/openai" \
  --json '{"secret": "support-key"}'
```

`/v1/sessions/ID/providers/openai` does the same for one session. `DELETE` on
either path goes back to the wider key.

## Control access

- An **API key** can do everything in every namespace. Keep it on the backend.
- A **namespace token** can go to a browser or an edge server. It is a JWT from
  the identity provider set in `AGENTD_JWKS_URL`, with an `org` claim naming the
  namespace and the `sessions:write` scope.
- Only one identity may push. The first caller that pushes owns the install and
  others get `403`. To hand it over, see `agentd admin controller --help`.

## Track usage and stop spending

Read usage records and save the cursor in the same transaction as the totals.

```sh
curl -fsS -H "$auth" "$AGENTD_URL/v1/stream?type=Usage&wait=20&after=$cursor"
```

Leave out `after` on the first read. Continue from the returned `cursor` even
when a page is empty. Each record has `namespace`, `labels`, token counts and
`cost_micros`. Records can be read twice after a crash, so make the consumer
idempotent. An expired cursor returns `410`.

To stop a customer, close the namespace. Running turns finish, and new messages
wait until it opens again.

```sh
curl -fsS -H "$auth" -X PUT "$ns" --json '{"open": false}'
```

Usage arrives after the work is done, so a customer can go slightly over a
limit. `DELETE` on a namespace removes its agents, secrets and key for good.
Ask first.

The [controller example](https://agentd.everruns.com/examples/controller/) does
all of this in Python.
