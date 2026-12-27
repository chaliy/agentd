# Fix a bug in a Daytona sandbox

The [Daytona client](../../examples/daytona/app.py) gives the coding agent
a disposable Python sandbox. You can watch the exact boundary case fail,
see the comparison change, and verify the fix without modifying your checkout.

## Run with a scripted model

Use Python 3.11+, Rust and a Daytona account. Set `DAYTONA_API_KEY` through
your shell's secret manager. **Both modes create a billable Daytona sandbox.**
Run these commands from the repository root.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r examples/daytona/requirements.txt
cargo build --locked --example replay
python examples/daytona/app.py
```

The replay host scripts the tool requests. The sandbox runs real tests.
For a completely local run use the [local coding example](coding-agent.md).

## Let a model drive the repair

Set `OPENAI_API_KEY` and `OPENAI_MODEL` to use an OpenAI model with tool
calling. This also incurs provider charges. OpenAI receives the fixture
source and test output.

```sh
cargo build --locked --bin agentd
python examples/daytona/app.py --live
```

## Follow the tools

The Python app starts a private daemon, registers [coding.json](../../examples/coding-agent/coding.json)
and creates a session. Daytona receives only the two shipping fixture files.
The app keeps the Daytona key and sends the live model key only to the daemon.

| Client tool | Sandbox operation | Expected evidence |
| --- | --- | --- |
| `read_source` | Download `shipping.py` | The comparison uses `>`. |
| `run_tests` | Run a fixed Python unittest command | The 5000-cent case fails. |
| `set_comparison` | Upload a function with an allowlisted operator | The comparison changes to `>=`. |
| `run_tests` | Run the same suite again | All three cases pass. |

The app posts results with the original tool call IDs. It requires a reproduced
failure, an edit and a passing final run. Model-selected paths and arbitrary
commands are outside this interface. The sandbox blocks outbound network
access. Cleanup requests deletion even on tool failure. If interrupted, check
the printed sandbox ID in Daytona. The five-minute idle stop and deletion on
stop are fallback safeguards.
