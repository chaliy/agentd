# Fix a checkout bug with agentd

[app.py](app.py) gives the model three tools for inspecting, testing and
editing a temporary copy of [shipping.py](fixture/shipping.py). The shop
offers free shipping at exactly $50, but the code checks for more than $50.

Start a dedicated development server.

```sh
agentd serve --dev --data ./coding-data
```

In a second terminal set `OPENAI_API_KEY` and run from the repository root
with Python 3.11+. This sends source and test output to OpenAI and may
incur charges.

```sh
python3 examples/coding-agent/app.py --provider openai
```

Expect a failing test at 5000 cents, a change from `>` to `>=` and a passing
rerun. See the [walkthrough](../../docs/examples/coding-agent.md) for
other providers or use the [Daytona sandbox](../../docs/examples/daytona.md).

For an offline replay with real local tests and scripted model replies, run

```sh
cargo build --locked --example replay
python3 examples/coding-agent/app.py --replay
```
