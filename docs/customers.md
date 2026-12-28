# Many customers

Give each customer a **namespace**. It has its own agents, model keys, sessions
and encryption key, and nothing in it can reach another one.

agentd knows nothing about your users, plans or invoices. Your app signs people
in, chooses the namespace and decides when a customer must stop.

## Add a customer

```bash
ns="$url/v1/namespaces/acme"

curl -fsS -H "$auth" -X PUT "$ns" --json '{"max_running_turns": 4}'
jq -n '{value: env.OPENAI_API_KEY}' |
  curl -fsS -H "$auth" -X PUT "$ns/secrets/openai-key" --json @-
curl -fsS -H "$auth" -X PUT "$ns/providers/openai" \
  --json '{"driver": "openai", "secret": "openai-key"}'
curl -fsS -H "$auth" -X PUT "$ns/agents/support" --json @support.json
```

To let customers bring their own model key, store theirs instead of yours.

Create sessions in the namespace. After that, a session's paths are the same as
everywhere.

```bash
curl -fsS -H "$auth" "$ns/sessions" --json '{"agent_id": "support"}'
```

Use `--namespace acme` or set `AGENTD_NAMESPACE=acme` on client commands.
An existing session keeps its namespace. The CLI checks it when you select one.

## Control access

Your API key opens every namespace, so keep it on your backend. Take the
namespace from the signed-in user and never from the request.

If a browser or an edge server must talk to agentd directly, give it a **namespace
token**: a JWT from your identity provider with the namespace in `org` and the
scope `sessions:write`. It can use that namespace's sessions and nothing else.
Set `AGENTD_JWKS_URL` so agentd can check it.

Only one identity may push agents and keys. The first that pushes owns the
server, and others get 403. `agentd admin controller --help` explains how to hand it
over.

## Track spending

One stream carries the usage of every session.

```bash
curl -fsS -H "$auth" "$url/v1/stream?type=Usage&wait=20&after=$cursor"
```

```json
{"data": [{"type": "Usage", "namespace": "acme", "cost_micros": 700, "labels": {}}],
 "cursor": "..."}
```

Add up `cost_micros` per `namespace`. A record can arrive twice after a crash, so
save the cursor together with your totals in one transaction. Continue from the
returned cursor even when a page is empty.

## Stop a customer

```bash
curl -fsS -H "$auth" -X PUT "$ns" --json '{"open": false}'
```

No new turn starts. Running turns finish, and new messages wait until you open
the namespace again.

You learn the cost of a turn after it ran, so a customer can go slightly over a
limit. `max_running_turns` keeps that small.

`DELETE` on the namespace removes its agents, keys and access for good.

The [multi-tenant app](examples/controller.md) does all of this in Python.
