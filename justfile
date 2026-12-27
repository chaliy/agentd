default:
    @just --list

# Formatting, package boundaries and knowledge links
check:
    cargo fmt --all --check
    python3 verifiers/boundary.py
    python3 verifiers/layout.py
    bash verifiers/control-plane.sh
    python3 verifiers/okf.py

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
demo:
    cargo build --locked --bin agentd
    AGENTD_BIN=target/debug/agentd python3 examples/demo.py

# Evaluate the pinned model and coding workload, without a fleet dispatch
verify-75k:
    verifiers/agents-75k/verify --quick

examples:
    cargo build --locked --bin agentd --example replay
    AGENTD_BIN=target/debug/agentd python3 examples/demo.py
    AGENTD_BIN=target/debug/agentd python3 examples/multiuser.py
    python3 examples/daytona/test_app.py
    python3 examples/coding-agent/app.py --replay
    python3 examples/agentd-client-tools/app.py --replay

verify: check lint test smoke examples

# Check the design and the implementation, including negative controls
models:
    bash verifiers/tla.sh
    bash verifiers/protocol.sh --mutate

docs:
    pnpm --dir site install --frozen-lockfile
    pnpm --dir site run build
