default:
    @just --list

# Formatting, package boundaries and knowledge links
check: check-okf
    cargo fmt --all --check
    python3 verifiers/boundary.py
    python3 verifiers/layout.py
    bash verifiers/control-plane.sh

# Validate the knowledge bundle and exercise its regression tests.
check-okf:
    python3 -m unittest discover -s verifiers -p test_okf.py
    python3 verifiers/okf.py knowledge
    @if command -v okf-lint >/dev/null; then okf-lint knowledge --max-line-length 10000; else echo "okf-lint unavailable locally. CI runs the pinned linter."; fi

lint:
    cargo clippy --locked --all-targets -- -D warnings

test:
    cargo test --locked --no-fail-fast

# A real daemon and simulated provider, including recovery
smoke:
    cargo build --locked --bin agentd
    python3 verifiers/standalone.py
    python3 verifiers/quickstart.py

# Start an isolated stock daemon and submit an Everruns package
demo provider="offline":
    cargo build --locked --bin agentd
    AGENTD_BIN=target/debug/agentd python3 examples/demo.py {{ if provider == "offline" { "--offline" } else { "--provider " + quote(provider) } }}

# Evaluate the pinned model and coding workload, without a fleet dispatch
verify-75k:
    verifiers/agents-75k/verify --quick

examples:
    cargo build --locked --bin agentd --example replay
    AGENTD_BIN=target/debug/agentd python3 examples/demo.py --offline
    AGENTD_BIN=target/debug/agentd python3 examples/multiuser.py --offline
    python3 examples/daytona/test_app.py
    python3 examples/coding-agent/app.py --replay
    python3 examples/agentd-client-tools/app.py --replay

# Build three HTTP clients and exercise isolated customer tickets
clients:
    cargo build --locked --bin agentd
    npm ci --prefix sdk/typescript --ignore-scripts
    npm run build --prefix sdk/typescript
    cargo build --locked --manifest-path sdk/rust/Cargo.toml --example session
    python3 verifiers/clients.py

verify: check lint test smoke examples clients

# Check the design and the implementation, including negative controls
models:
    bash verifiers/tla.sh
    bash verifiers/protocol.sh --mutate

docs:
    pnpm --dir site install --frozen-lockfile
    pnpm --dir site run build

# Helm 3 and PyYAML. No Kubernetes context required.
check-chart:
    python3 verifiers/chart.py
