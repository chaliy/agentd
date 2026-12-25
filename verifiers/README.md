# Executable checks

Run from the repository root. A failed assertion or missing prerequisite returns a nonzero exit status.

| Command | Evidence | Limit |
| --- | --- | --- |
| `python3 verifiers/layout.py` | Checks subsystem directories, module discovery and direct dependency rules | Literal Rust paths only |
| `python3 verifiers/quickstart.py` | Runs the published Bash snippets across a restart, with and without authentication | Requires a local debug binary, Bash, jq and curl |
| `bash verifiers/image.sh IMAGE` | Verifies default command, authentication and recovery after container replacement | Requires Docker, jq, curl and OpenSSL |
| `just examples` | Exercises Python client tools, fixture repair and order changes against a fresh daemon | Scripted model responses |
| `python3 verifiers/boundary.py` | Checks package identity, Everruns pins, hosted features, dependency graph and product-specific calls | Static guard, no network execution |
| `bash verifiers/control-plane.sh` | Checks outbound control-plane paths stay in the link module | Literal Rust paths only |
| `cargo test --locked` | Unit, storage compatibility, hosting conformance, protocol simulation and Raft tests | Excludes the bounded model and ignored stress tests |
| `cargo build --locked && python3 verifiers/standalone.py` | Starts the local binary twice on loopback. Checks authentication, duplicate pushes, a simulated turn, filtered usage and persisted replies | Graceful single-node restart, local disk, no external LLM |
| `bash verifiers/tla.sh` | Checks the design of moves, grants, feed cursors, epochs and durability using TLC with negative controls | Requires Java, curl and sha256sum |
| `bash verifiers/protocol.sh` | Explores bounded interleavings on the real shard state machine | One session, bounded fault budgets |
| `bash verifiers/protocol.sh --mutate` | Repeats the walk with each known bug in a temporary copy. Requires the expected invariant failure | Takes longer and uses an additional Cargo profile |

The standalone check accepts a binary path as its first argument. It uses a temporary data directory and a random API key.
The hosted test fleet and large-scale benchmarks in Everruns require platform infrastructure. These checks make no throughput or multi-zone availability claims.
