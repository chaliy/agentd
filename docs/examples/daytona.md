# Fix a bug in a Daytona sandbox

> **[View example code on GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/daytona/app.py)** · `examples/daytona/app.py`

The [Daytona client](../../examples/daytona/app.py) gives the coding agent
a disposable Python sandbox. You can watch the exact boundary case fail,
see the comparison change, and verify the fix without modifying your checkout.

## Let a model drive the repair

Use Python 3.11+, [agentd](../install.md) and a Daytona account. Set `DAYTONA_API_KEY` through
your shell's secret manager and choose a [model key](demo.md) for a model
with tool support. Live calls send fixture source and test output to the
provider and can incur charges. **Both modes create a billable Daytona sandbox.**
Run these commands from the repository root.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install -r examples/daytona/requirements.txt
python examples/daytona/app.py --provider anthropic
```

This uses Anthropic’s Claude Sonnet. For Muse Ember, use `--provider openrouter`
with `OPENROUTER_API_KEY`. For GPT-6 Luna, use `--provider openai` with
`OPENAI_API_KEY`.
For a completely local run use the [local coding example](coding-agent.md).

A successful run prints the final file after the tests pass.

```text
Verified shipping.py: def free_shipping(cents):
    return cents >= 5000
```

### Managed networks

If outbound HTTPS requires a trusted proxy, set `HTTPS_PROXY` on the host.
Add `--daytona-proxy` to the live or replay command. This configures the
pinned SDK's control and toolbox clients before the sandbox is created.
Leave TLS verification enabled. For a custom trust store, set
`SSL_CERT_FILE` to your organization's CA bundle. The flag refuses to
override a `NO_PROXY` exclusion for the Daytona API.

```sh
python examples/daytona/app.py --provider openai --daytona-proxy
```

This affects host requests to Daytona. The repair sandbox still blocks
outbound traffic and receives neither API key.

## Use Doppler

With the Doppler CLI signed in, substitute your project and config below.
Run this instead of the previous live command.

```sh
python examples/daytona/app.py --provider anthropic --doppler my-project dev
```

The client requests only `DAYTONA_API_KEY` and `ANTHROPIC_API_KEY`.
It passes the first to the Daytona SDK and the second to the temporary
daemon. Neither key is copied into the sandbox. A failed lookup stops
the example before it creates a sandbox.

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

## Replay the tool sequence

With Rust, the same Python dependencies and a Daytona key, use a scripted model.
The sandbox still runs the real tests and incurs Daytona charges.

```sh
cargo build --locked --example replay
python examples/daytona/app.py --replay
```
