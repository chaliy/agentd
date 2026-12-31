# Coding agent

> **[View example code on GitHub ↗](https://github.com/everruns/agentd/blob/main/examples/coding-agent/app.py)** · `examples/coding-agent/app.py`

A shop offers free shipping on orders of $50 or more. Its checkout uses
`cents > 5000`, so an order of exactly $50 still incurs shipping.
Give the agent a failing test and just enough access to fix the comparison.

## Let a model decide

Start a dedicated local daemon from the repository root.

```sh
agentd serve --dev --data ./coding-data
```

In another terminal set `OPENAI_API_KEY` and run from the repository root.

```sh
python3 examples/coding-agent/app.py --provider openai
```

Use `--provider anthropic` or `--provider openrouter` with a [matching key](../models.md)
and a model that supports tools. The [client](../../examples/client.py)
registers the provider key with the daemon. Calls can incur charges and
send fixture source and test output to the provider. For remote execution,
try the [Daytona sandbox](../../examples/daytona/README.md).

Look for this edit followed by a passing test run.

```diff
-     return cents > 5000
+     return cents >= 5000
```

## Follow the repair

1. The [client](../../examples/coding-agent/app.py) copies the fixture into a
   temporary directory and registers the [agent](../../examples/packages/coding/agent.toml).
2. `read_source` returns the function. `run_tests` checks 4999, 5000 and 5001
   cents. Only the middle case fails.
3. `set_comparison` accepts only `>` and `>=`. An invalid operator returns an
   error without writing. The client prints the changed line.
4. A new test process checks the edit. The client fails if the agent skips a
   tool or if the last edit has no passing test. The temporary directory is
   removed even if the session fails.

The tool interface accepts no file paths, shell commands or arbitrary patches.
This example assumes a trusted fixture. To run code from untrusted repositories,
isolate the test process and restrict its network, credentials and resources.
See [client-side tools](client-tools.md) for the HTTP exchange and
[Tools](../tools.md) for other ways to add them.

## Run without credentials

From the repository root, build the example host and run the Python client.

```sh
cargo build --locked --example replay
python3 examples/coding-agent/app.py --replay
```

The [replay host](../../examples/replay.rs) scripts the model's tool requests
and final answer. A fresh daemon runs the session on loopback. The client
executes each tool locally and posts its result with the original call ID.
The test failures, edit and passing test come from a real temporary checkout.
