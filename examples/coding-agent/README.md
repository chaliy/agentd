# Fix a checkout bug with agentd

Run from the repository root with Rust and Python 3.11+.

```sh
cargo build --locked --example replay
python3 examples/coding-agent/app.py --replay
```

Watch the test fail at 5000 cents, inspect the diff and verify the fix.
Only the model is scripted. The app runs the tests and edits a temporary
copy of [shipping.py](fixture/shipping.py).

[Recording](../../docs/assets/coding-agent.mp4) · [Walkthrough and live model setup](../../docs/examples/coding-agent.md)
