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

examples:
    cargo build --locked --example replay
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
