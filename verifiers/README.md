# Executable checks

Run from the repository root. A failed assertion or missing prerequisite returns a nonzero exit status.

| Command | Evidence | Limit |
| --- | --- | --- |
| `just check-okf` | Checks immediate indexes, metadata, links and date order against the [contract](../knowledge/knowledge-contract.md) | CI also requires upstream okf-lint |
| `python3 verifiers/layout.py` | Checks subsystem directories, module discovery and direct dependency rules | Literal Rust paths only |
| `just check-chart` | Renders the packaged chart for single-pod and HA installs and rejects unsafe configurations | Helm and PyYAML |
| `python3 site/check_layout.py` | Checks every page at three widths and command-only copy in terminals and Compose | Built docs, Python Playwright and Chromium or Chrome |
| `python3 verifiers/quickstart.py` | Runs every command of the quickstart and of “Call it from your app”, continues the quickstart's session after a restart, and exercises the skill's install check and the Python SDK README. Checks model names | Requires a local debug binary, Bash, jq and curl. Simulated replies |
| `bash verifiers/image.sh IMAGE` | Verifies default command, authentication and recovery after container replacement | Requires Docker, jq, curl and OpenSSL |
| `just examples` | Package submission, shared-room permissions, local repair, sandbox adapter cleanup and order changes | Simulated models and a local Daytona substitute |
| `python3 verifiers/api_contract.py` | Validates OpenAPI 3.1 and the demo exchange with the debug binary | Install `openapi-spec-validator==0.9.0` first |
| `just verify-75k` | [Pinned capacity model and historical evidence](agents-75k/RESULTS.md) | Fetch the [historical inputs](agents-75k/README.md) once. No fleet load. |
| `python3 verifiers/boundary.py` | Checks package identity, Everruns pins, hosted features, dependency graph and product-specific calls | Static guard, no network execution |
| `bash verifiers/control-plane.sh` | Checks outbound control-plane paths stay in the link module | Literal Rust paths only |
| `cargo test --locked` | Unit, storage compatibility, hosting conformance, protocol simulation and Raft tests | Excludes the bounded model and ignored stress tests |
| `python3 verifiers/upgrade.py /path/to/agentd-0.1.2` | Checks history and provider reuse on a copy, then reopens the original with 0.1.2 | Trusted prior binary, debug build or `--candidate PATH`, fresh local store, simulated turns |
| `cargo build --locked && python3 verifiers/standalone.py` | Starts the local binary on loopback and restores a stopped copy. Checks authentication, duplicate pushes, a simulated turn, filtered usage and persisted replies | Graceful single-node restart, local disk, no external LLM |
| `bash verifiers/tla.sh` | Checks the design of moves, grants, feed cursors, epochs, durability, restored branches and feed history custody using TLC with negative controls | Requires Java, curl and sha256sum |
| `bash verifiers/protocol.sh` | Explores bounded interleavings on the real shard state machine | One session, bounded fault budgets |
| `bash verifiers/protocol.sh --mutate` | Repeats the walk with each known bug in a temporary copy. Requires the expected invariant failure | Takes longer and uses an additional Cargo profile |

The standalone check accepts a binary path as its first argument. It uses a temporary data directory and a random API key.
The hosted test fleet and large-scale benchmarks in Everruns require platform infrastructure. These checks make no throughput or multi-zone availability claims.

Run `just clients` with Node 22+, npm, Python 3.11+ and Rust to replay
session events through the three SDKs, restart the ticket API and verify
that a second customer cannot read or write the first customer's ticket.
This uses an authenticated local daemon and a simulated provider.

## Adoption and recovery

- `python3 verifiers/packages.py` validates and registers all seven examples.
  It reads bundled files and skills and runs simulated turns without MCP traffic.
- `bash verifiers/upgrade-matrix.sh` checks 0.1.0 and 0.1.2 on Linux x86-64.
  It verifies each downloaded archive against a pinned checksum.
- `bash verifiers/failover.sh` creates and removes a temporary kind cluster
  and S3-compatible service. It needs Docker, kind, kubectl, Helm and a Linux
  debug build. It replaces one shard pod and verifies the prior session can
  still accept a turn. It does not simulate a regional or full storage loss.
