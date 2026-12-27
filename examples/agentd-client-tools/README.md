# Run tools in your application

[app.py](app.py) keeps orders in memory. The [agent](agents/orders.json)
can request a lookup or address change. The app checks the order before
it accepts a change.

From the repository root start a private server.

```sh
agentd serve --dev --data ./orders-data
```

In a second terminal, set `OPENAI_API_KEY` and run the Python client.
The provider receives the prompts and tool results. Calls can incur charges.

```sh
python3 examples/agentd-client-tools/app.py --provider openai
```

Look for `Verified in the in-memory order: 9 Station Road`.
See the [other providers](../../docs/examples/demo.md) and
[tool exchange](../../docs/examples/client-tools.md).

For a scripted replay without model credentials, use Rust and Python 3.11+.

```sh
cargo build --locked --example replay
python3 examples/agentd-client-tools/app.py --replay
```
