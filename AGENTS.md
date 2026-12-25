# agentd

Read [the OKF index](knowledge/index.md) and the relevant concepts before editing.
Keep the library and executable named `agentd`. Maintain the portable boundary
in [upstream.md](knowledge/upstream.md). Keep hosted product code upstream.

Use focused Cargo tests while iterating and the [verification guide](verifiers/README.md)
before committing. Run `just check` for the fast checks. When changing
guarantees, update the OKF concepts and log with the code. Public guides
live in `docs`. Use `just docs` to validate the built site.
