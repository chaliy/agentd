<p align="center">
  <img src="assets/logo.svg" width="90" height="90" alt="">
</p>

<h1 align="center">agentd</h1>

<p align="center">
  Durable agent sessions powered by Everruns Core.<br>
  <a href="https://agentd.chaliy.name/">Docs</a> ·
  <a href="docs/quickstart.md">Quickstart</a> ·
  <a href="docs/api.md">HTTP API</a> ·
  <a href="knowledge/index.md">Design decisions</a> ·
  <a href="verifiers/README.md">Verifiers</a>
</p>

Push an agent definition, start a session and follow its events over HTTP.
Your application owns users, permissions and billing. `agentd` stores the
conversation, files and databases, runs turns, and recovers interrupted work.

Start with one process on a laptop. For higher availability, replicate a cell
across machines. Add cells for more sessions or executors for more concurrent
turns. The Rust library lets you register your own providers and native tools
alongside the standard CLI.

## Run a turn without an API key

Install [rustup](https://rustup.rs/), a C/C++ toolchain, CMake, pkg-config
and Python 3.11+. The first build downloads the pinned Everruns source and
compiles the model drivers and sandbox integrations.

```sh
git clone https://github.com/chaliy/agentd.git
cd agentd
cargo build --locked
python3 verifiers/standalone.py
```

This starts a private local server with a temporary key, sends a prompt to
a simulated model, verifies the usage stream, then restarts the server and
reads the reply from disk. It removes the test data on exit.

To keep a server running for development, use a separate data directory.

```sh
target/debug/agentd serve --dev --data ./agentd-data
```

Development mode accepts unauthenticated loopback requests and can import
provider keys from your environment. Keep the port private. Follow the
[quickstart](docs/quickstart.md) to push your first agent.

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
implementation. The referenced container images and Helm chart come from
Everruns.

See [Contributing](CONTRIBUTING.md) for checks and the [OKF bundle](knowledge/index.md)
for the reasoning behind the runtime.
