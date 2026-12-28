<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo-dark.svg">
    <img src="logo.svg" width="112" height="112" alt="agentd Ghost Daemon">
  </picture>
</p>

<h1 align="center">agentd</h1>

<p align="center">
  <strong>Postgres for agents.</strong> Install one server. Run agents from any app.<br>
  <a href="https://agentd.chaliy.name/">Docs</a> ·
  <a href="docs/install.md">Install</a> ·
  <a href="docs/quickstart.md">Quickstart</a> ·
  <a href="docs/api.md">HTTP API</a> ·
  <a href="docs/architecture.md">Architecture</a> ·
  <a href="verifiers/README.md">Verifiers</a>
</p>

Run `agentd` alongside your application the way you run Postgres. Your app
sends messages over HTTP and saves a session ID. The server calls models,
coordinates tools and keeps the conversation, files and execution history
on disk. Restart your app or the server and pick up the same session.

You bring the model and decide who can use each agent. One process on a
laptop is enough to start. There is no PostgreSQL dependency.

## Install and run

### With a coding agent

Paste this into a coding agent with access to your terminal.

```text
Set up agentd locally using https://github.com/chaliy/agentd/blob/main/skills/agentd/SKILL.md and verify it works.
```

Verification uses a local simulated reply and needs no model key. The
[agentd skill](skills/agentd/SKILL.md) also teaches your coding agent to write
agents, call them from an app, add tools, deploy and troubleshoot.

### Homebrew

For Apple Silicon and Linux (x86-64 or ARM64).

```sh
brew tap chaliy/agentd https://github.com/chaliy/agentd.git
brew install chaliy/agentd/agentd
agentd serve --dev --data ./agentd-data
```

Development mode accepts unauthenticated loopback requests and can import
provider credentials from your shell. Keep it private.

### Docker

```sh
export AGENTD_API_KEY="$(openssl rand -hex 24)"
docker run -d --name agentd -p 127.0.0.1:7700:7700 \
  -e AGENTD_API_KEYS="app:$AGENTD_API_KEY" -v agentd-data:/data \
  ghcr.io/chaliy/agentd:0.1.2
```

Keep the same shell for Docker requests. For Homebrew, open a second terminal.
Check the server with `curl -fsS http://127.0.0.1:7700/health`.

**[Run your first agent](docs/quickstart.md)** with Muse Ember, OpenAI or Claude.
Use the CLI to push an agent and chat. For Docker, follow the
[HTTP quickstart](docs/quickstart-http.md) to send and retrieve messages with curl.
The [CLI guide](docs/cli.md) covers agents kept as files, live sessions and JSON
output for scripts. See [installation](docs/install.md) for supported
platforms, downloads, Compose and source builds.

For an existing cluster, see [Deploy on Kubernetes](docs/kubernetes.md).

## Run a packaged agent

From a checkout with Python 3.11+ and agentd installed, export
`OPENROUTER_API_KEY` via your secret manager. This command starts its own
temporary server and sends one billable question to Muse Ember.

```sh
python3 examples/demo.py --provider openrouter
```

Illustrative reply to “Can I drop off my bike on Monday?”

```text
Agent: We're closed on Monday. Tuesday works.
```

Use `--provider openai` for GPT-6 Luna or `--provider anthropic` for Claude
Sonnet 5.6. Use `--offline` for a simulated reply. See the
[provider setup](docs/examples/demo.md), [client](examples/demo.py) and
[agent package](examples/demo/agent.json). To keep the conversation on
disk, use the [CLI](docs/quickstart.md) or [HTTP](docs/quickstart-http.md) quickstart.

## Pick an integration

| Goal | Example |
| --- | --- |
| Call the daemon from an application | [Python, TypeScript and Rust SDKs](docs/clients.md) · [OpenAPI 3.1](openapi.json) |
| Call agentd from Blood | [Walkthrough](docs/examples/blood.md) · [Blood client](examples/blood/main.blood) |
| Build a backend with isolated customers | [Helpdesk tutorial](docs/examples/helpdesk.md) · [Application](examples/helpdesk/app.py) |
| Share a conversation with room members | [Multi-user session](docs/examples/multiuser.md) |
| Diagnose a failing test and verify a fix | [Local coding agent](examples/coding-agent/) · [Daytona sandbox](docs/examples/daytona.md) |
| Manage customers, sessions and usage over HTTP | [Python controller](examples/agentd-standalone/) |
| Execute tools against private data in your app | [Python client tools](examples/agentd-client-tools/) |
| Compile a provider and native tool into your own binary | [Rust host](examples/agentd-assistant/) |

Run `just examples` for local checks without provider credentials.
See the [75k verifier and results](docs/scale.md) for the limits of existing scale evidence.

## Read the design

[Concepts](docs/concepts.md) · [Architecture](docs/architecture.md) ·
[Physical layout](docs/physical.md) · [Extensibility](docs/extensibility.md)

## What survives a failure?

![Gateways route to independent replicated cells. Executors run turns and cells ship logs and snapshots to object storage.](docs/assets/architecture.svg)

A single node recovers from a process restart using its local log and snapshots.
Losing its only disk also loses any backups on that disk. Replicated cells
commit on a Raft quorum and ship recovery points to object storage. External
tool calls may still have unknown outcomes after a failure. Read the
[guarantees](docs/operations.md) and
[production guide](docs/production.md) before deploying.

## Resources

- [75k Agents Milestone: Four Runtime Designs, from Temporal to Actors to Raft Shards](https://medium.com/everruns/75k-agents-milestone-four-runtime-designs-from-temporal-to-actors-to-raft-shards-645c80602030).
  How the runtime behind agentd evolved, and the simulated-model load test behind the 75,000-agent result.

## Project status

This is an independent copy of [the standalone Everruns runtime](https://github.com/everruns/everruns/tree/dcb14685fbc7006e06912f12dc2117675c39ff66/crates/agentd)
under the [MIT license](LICENSE). The package, library and binary are named
`agentd`. The engine, contracts, capabilities, integrations and drivers are
pinned together in [Cargo.toml](Cargo.toml). Everruns still uses its in-tree
implementation. This repository publishes both the container image and the
[standalone Kubernetes chart](docs/kubernetes.md).

See [Contributing](CONTRIBUTING.md) for development checks and design guidance.
