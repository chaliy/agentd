# Multi-tenant Controller

> **[View example code on GitHub ↗](https://github.com/everruns/agentd/blob/main/examples/agentd-standalone/controller.py)** · `examples/agentd-standalone/controller.py`

This example uses `agentd` as a standalone backend for a multi-tenant app.
`controller.py` uses only the Python standard library. It owns customers, keys,
and spend limits, while `agentd` stores sessions and runs every turn.

## What it does

1. Makes a namespace per customer (`acme` and `globex`) with `PUT /v1/namespaces/{ns}`.
2. Gives each namespace the same OpenAI key as a secret, an `openai` provider that uses it, and two
   agents (`triage` and `support`) from `agents/*.json`.
3. Runs each customer's question through `triage` to classify the topic, then
   starts a `support` session labeled with the `topic`.
4. Reads `GET /v1/stream?type=Usage` with a cursor, sums each customer's cost
   by the record's `namespace`, and closes the namespace of a customer over its
   `$0.50` limit.

## Run it

Use a fresh local daemon. This example writes to the `acme` and `globex`
namespaces, reopens them on each run and can close them after the run.

```sh
agentd serve --dev --data ./controller-data
```

In another terminal, export `OPENAI_API_KEY` using your secret manager.
From the repository root run the Python client. Each run starts four
billable turns, two for triage and two for support.

```sh
python3 examples/agentd-standalone/controller.py
```

Example output on a fresh server. The labels, replies and costs vary.

```text
acme agent support: revision 1
acme agent triage: revision 1
globex agent support: revision 1
globex agent triage: revision 1

[acme] (repair) My rear brake squeaks. How long would a repair take?
  -> Repairs take two working days. ...

[globex] (opening-hours) Are you open on Mondays?
  -> We're closed on Mondays; we're open Tuesday to Saturday, 10:00 to 18:00.

acme: $0.0007 spent of $0.50 (open)
globex: $0.0006 spent of $0.50 (open)
```

Running it a second time pushes the same agents (their revisions stay unchanged)
and adds to each customer's spend.

## How the limit works

Both customers use the same OpenAI key in this demo. The controller stores
it as a secret in each namespace and creates an `openai` provider that uses
it, then labels each support session with the
category returned by the triage agent. Inspect the
[agent files](https://github.com/everruns/agentd/tree/main/examples/agentd-standalone/agents)
to change either model.

The controller follows the [usage stream](../api.md) cursor and sums recorded
costs per namespace. It checks the limit **after** running the turns.
This cannot prevent an individual request from exceeding the remaining budget.
See the [controller source](../../examples/agentd-standalone/controller.py)
for the loop and the [production guide](../production.md) for enforcement options.

## Related guides

- [Quickstart](../quickstart.md)
- [Production & HA](../production.md) (namespaces and scoped secrets)
- [HTTP API](../api.md)
