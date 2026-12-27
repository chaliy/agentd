# Run a packaged agent

> **[View example code on GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/demo.py)** · `examples/demo.py`

Can a customer drop off a bike on Monday? Run one command from the
[repository](https://github.com/chaliy/agentd) with Python 3.11+ and agentd
installed. Choose a row and export its key using your secret manager.
The prompt and shop instructions go to the selected provider. Calls can cost money.

| Model | API key | Default model ID | Override |
| --- | --- | --- | --- |
| Muse Ember via OpenRouter | `OPENROUTER_API_KEY` | `meta/muse-ember-1.1:free` | `OPENROUTER_MODEL` |
| OpenAI | `OPENAI_API_KEY` | `gpt-4.1-mini` | `OPENAI_MODEL` |
| Claude via Anthropic | `ANTHROPIC_API_KEY` | `claude-sonnet-4-6` | `ANTHROPIC_MODEL` |

```sh
python3 examples/demo.py --provider ember
```

To compare answers, run the same package with another provider.

```sh
python3 examples/demo.py --provider openai
python3 examples/demo.py --provider claude
```

With a source checkout and Rust, `just demo ember` builds and runs the local
binary. Substitute `openai` or `claude` for the other models. If the free
route is unavailable, set `OPENROUTER_MODEL` to an ID your account can use.

## Use Doppler

With the Doppler CLI signed in, replace `my-project` and `dev` with your
project and config. Choose one provider per run.

```sh
python3 examples/demo.py --provider ember --doppler my-project dev
```

The demo requests only the API key named in the table for that provider.
It passes the key to the temporary daemon over loopback. If the lookup
fails, the demo stops before sending a prompt. Model overrides still
come from your shell.

## Check the answer

The [agent package](../../examples/demo/agent.json) says the shop opens
Tuesday through Saturday. Look for an answer that rules out Monday and
suggests Tuesday. Try a different question with
`python3 examples/demo.py --provider ember "When do you close on Friday?"`.

1. The Python client starts a private daemon on loopback with a temporary
   data directory and a random API key.
2. It [binds the provider](../../examples/providers.py) and submits the
   [Everruns package](https://everruns.com/docs/reference/agent-package/)
   to `PUT /v1/agents/bike-shop`. Only the in-memory model selection changes.
3. It creates a session, submits the question with `messages?wait=true`
   and prints the completed answer. The temporary install is removed on exit.

To keep history, follow the [persistent quickstart](../quickstart.md).
For a credential-free check, `python3 examples/demo.py --offline` runs
the same requests with a simulated reply. Omitting all flags also selects
this mode for existing automation. It cannot check the shop's hours.

## Use your own app

The [Python SDK](../../sdk/python/README.md) runs this example. Install it
from source with `python3 -m pip install ./sdk/python`. It covers pushing
agents, creating sessions, sending turns and reading history. The
[Rust example](custom-binary.md) embeds the runtime. For other languages,
start with the [HTTP reference](../api.md).
