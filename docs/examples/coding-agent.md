# Coding agent

A shop offers free shipping on orders of $50 or more. Its checkout uses
`cents > 5000`, so an order of exactly $50 still incurs shipping.
Give the agent a failing test and just enough access to fix the comparison.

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
For remote execution, try the [Daytona sandbox](daytona.md).

## Follow the repair

1. The [client](../../examples/coding-agent/app.py) copies the fixture into a
   temporary directory and registers the [agent](../../examples/coding-agent/coding.json).
2. `read_source` returns the function. `run_tests` checks 4999, 5000 and 5001
   cents. Only the middle case fails.
3. `set_comparison` accepts only `>` and `>=`. An invalid operator returns an
   error without writing. The client prints the changed line.
4. A new test process checks the edit. The client fails if the agent skips a
   tool or if the last edit has no passing test. The temporary directory is
   removed even if the session fails.

## Let a model decide
Set `OPENAI_MODEL` to override the example model with one available to your account.

Start a private development daemon with `cargo run --locked -- serve --dev`.
In another terminal, export `OPENAI_API_KEY` and run
`python3 examples/coding-agent/app.py`. The shared [client](../../examples/client.py)
writes the key to the daemon's OpenAI secret and registers the agent. Use a
dedicated install. Model calls can incur charges and the provider receives
source and test output. The tool order and result can vary.

The tool interface accepts no file paths, shell commands or arbitrary patches.
This example assumes a trusted fixture. To run code from untrusted repositories,
isolate the test process and restrict its network, credentials and resources.
See [client-side tools](client-tools.md) for the HTTP exchange and
[extensibility](../extensibility.md) for other ways to add tools.
