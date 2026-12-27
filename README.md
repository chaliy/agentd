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
  <a href="knowledge/index.md">Design decisions</a> ·
  <a href="verifiers/README.md">Verifiers</a>
</p>

Run `agentd` alongside your application the way you run Postgres. Your app
sends messages over HTTP and saves a session ID. The server calls models,
coordinates tools and keeps the conversation, files and execution history
on disk. Restart your app or the server and pick up the same session.

You bring the model and decide who can use each agent. One process on a
laptop is enough to start. There is no PostgreSQL dependency.

## Install and run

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
  ghcr.io/chaliy/agentd:0.1.0
```

Keep the same shell for Docker requests. For Homebrew, open a second terminal.
Check the server with `curl -fsS http://127.0.0.1:7700/health`.

**[Run your first agent](docs/quickstart.md)** with a built-in simulator.
Send a message, restart the server and read the reply using the same ID.
No provider account required. See [installation](docs/install.md) for supported
platforms, downloads, Compose and source builds.

## Pick an integration

| Goal | Example |
| --- | --- |
| Diagnose a failing test and verify a fix | [Coding agent](examples/coding-agent/) · [Video](docs/assets/coding-agent.mp4) |
| Manage customers, sessions and usage over HTTP | [Python controller](examples/agentd-standalone/) |
| Execute tools against private data in your app | [Python client tools](examples/agentd-client-tools/) · [Video](docs/assets/client-tools.mp4) |
| Compile a provider and native tool into your own binary | [Rust host](examples/agentd-assistant/) |

Both recordings use scripted model responses and real local tools. Run
`just examples` to reproduce them without credentials.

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

## Project status

This is an independent copy of [the standalone Everruns runtime](https://github.com/everruns/everruns/tree/dcb14685fbc7006e06912f12dc2117675c39ff66/crates/agentd)
under the [MIT license](LICENSE). The package, library and binary are named
`agentd`. The engine, contracts, capabilities, integrations and drivers are
pinned together in [Cargo.toml](Cargo.toml). Everruns still uses its in-tree
implementation. The standalone image comes from this repository. The Kubernetes
helper uses the upstream Everruns Helm chart.

See [Contributing](CONTRIBUTING.md) for checks and the [OKF bundle](knowledge/index.md)
for the reasoning behind the runtime.
