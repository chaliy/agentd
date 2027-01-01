<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo-dark.svg">
    <img src="logo.svg" width="112" height="112" alt="agentd Ghost Daemon">
  </picture>
</p>

<h1 align="center">agentd</h1>

<p align="center">
  <strong>Postgres for agents.</strong> Install one server. Run agents from any app.<br>
  <a href="https://everruns.com/agentd/">Docs</a> ·
  <a href="docs/install.md">Install</a> ·
  <a href="docs/quickstart.md">Quickstart</a> ·
  <a href="docs/app.md">Call it from your app</a> ·
  <a href="examples/README.md">Examples</a> ·
  <a href="docs/api.md">HTTP API</a>
</p>

Run `agentd` alongside your application the way you run Postgres. Your app
sends messages over HTTP and saves a session ID. The server calls models,
coordinates tools and keeps the conversation, files and execution history
on disk. Restart your app or the server and pick up the same session.

You bring the model and decide who can use each agent. One process on a
laptop is enough to start. There is no PostgreSQL dependency.

## Quickstart

On Apple Silicon or Linux, install agentd and start a server with your OpenAI
key. `--dev` is for your own machine: it accepts only local connections and asks
for no password.

```sh
brew tap everruns/tap
brew install everruns/tap/agentd
export OPENAI_API_KEY=sk-...
agentd serve --dev
```

In a second terminal, create an agent and ask it something.

```sh
agentd push bike-shop --model openai/gpt-6-luna \
  --instructions "You answer customers of a bike shop.
    We are open Tuesday to Saturday, 10:00 to 18:00."
agentd run bike-shop "Can I bring my bike on Monday?"
```

```text
Session session_01a2b930a40f763a9ffe23cf46184a41
We're closed on Monday. You can bring it on Tuesday from 10:00.
```

Restart the server and continue with `agentd chat --session` and that ID. The
agent remembers. The [quickstart](docs/quickstart.md) has other models and the
next steps.

Prefer Docker, a binary or a source build? See [Install](docs/install.md). Or
paste this into a coding agent that can use your terminal:

```text
Set up agentd locally using https://github.com/everruns/agentd/blob/main/skills/agentd/SKILL.md and verify it works.
```

For a checked-in agent, [run a package from Git](docs/quickstart.md#run-a-package-from-git).
On [current source builds](docs/cli.md), `agentd doctor` checks access without
generating a reply. Use `agentd serve` for a standalone server, `agentd service`
for distributed services and `agentd admin` for maintenance.

## Call it from your app

The following example reads the answer field available on [current source builds](docs/install.md).

```sh
session=$(curl -fsS localhost:7700/v1/sessions \
  --json '{"agent_id": "bike-shop"}' | jq -r .id)
curl -fsS "localhost:7700/v1/sessions/$session/messages?wait=true" \
  --json '{"text": "Can I bring my bike on Monday?"}' | jq -r .text
```

[Call it from your app](docs/app.md) adds authentication. There are
[clients for Python, TypeScript and Rust](docs/clients.md).

## Documentation

| Build | Run |
| --- | --- |
| [Agents](docs/agents.md) in files and Git | [Production](docs/production.md): auth, TLS, storage |
| [Tools](docs/tools.md) in your app, over MCP or built in | [Kubernetes](docs/kubernetes.md) |
| [Models and keys](docs/models.md) | [Guarantees, monitoring and restore](docs/operations.md) |
| [Sessions and events](docs/sessions.md) | [Architecture](docs/architecture.md) |
| [Many customers](docs/customers.md) | [CLI](docs/cli.md) · [HTTP API](docs/api.md) · [OpenAPI](openapi.json) |

The [examples](examples/README.md) are complete programs. Most run without a
model key.

## What survives a failure?

![Gateways route to independent replicated cells. Executors run turns and cells ship logs and snapshots to object storage.](docs/assets/architecture.svg)

A single node recovers from a process restart using its local log and snapshots.
Losing its only disk also loses any backups on that disk. Replicated cells
commit on a Raft quorum and ship recovery points to object storage. External
tool calls may still have unknown outcomes after a failure. Read the
[guarantees](docs/operations.md) and
[production guide](docs/production.md) before deploying.

Current source builds [stream archived snapshots during recovery](docs/operations.md#archive-compatibility).
Existing installations keep writing plain archives without a migration.

## Resources

- [75k verifier and results](verifiers/agents-75k/RESULTS.md) and the limits of
  the existing scale evidence.
- [75k Agents Milestone: Four Runtime Designs, from Temporal to Actors to Raft Shards](https://medium.com/everruns/75k-agents-milestone-four-runtime-designs-from-temporal-to-actors-to-raft-shards-645c80602030).
  How the runtime behind agentd evolved, and the simulated-model load test behind the 75,000-agent result.

## Project status

This is an independent copy of [the standalone Everruns runtime](https://github.com/everruns/everruns/tree/dcb14685fbc7006e06912f12dc2117675c39ff66/crates/agentd)
under the [MIT license](LICENSE). The package, library and binary are named
`agentd`. The engine, contracts, capabilities, integrations and drivers all
come from [Agentskit](https://github.com/everruns/agentskit) at one revision
in [Cargo.toml](Cargo.toml). Everruns still uses its in-tree
implementation. This repository publishes both the container image and the
[standalone Kubernetes chart](docs/kubernetes.md).

See [Contributing](CONTRIBUTING.md) for development checks and design guidance.
