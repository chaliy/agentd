# Run a packaged agent

Run the [Python client](../demo.py) with Python 3.11+ and
agentd installed. It starts a private server, registers a bike shop agent
and asks whether Monday works for a repair. Each run sends one question
and the shop instructions to a provider. Live answers can incur charges.

## Choose a provider

Run **one** command from the repository root after exporting the matching
key in your secret manager.

**Muse Ember** via OpenRouter uses `OPENROUTER_API_KEY`.

```sh
python3 examples/demo.py --provider openrouter
```

**GPT-6 Luna** via OpenAI uses `OPENAI_API_KEY`.

```sh
python3 examples/demo.py --provider openai
```

**Claude** via Anthropic uses `ANTHROPIC_API_KEY`.

```sh
python3 examples/demo.py --provider anthropic
```

If you are building from source, `just demo openrouter` builds the CLI first.
You can substitute `openai` or `anthropic`.

### Claude behind an HTTPS proxy

The Anthropic driver uses Messages by default. If a managed network requires
a proxy that the native driver cannot reach, the text demo can use Anthropic's
Chat Completions compatibility endpoint. Keep `ANTHROPIC_API_KEY` and the
same model. Choose this command **instead** of the Messages example.

```sh
python3 examples/demo.py --provider anthropic --anthropic-compat
```

The provider stays named `anthropic`. The OpenAI-compatible driver sends
the request to `https://api.anthropic.com/v1` with the Anthropic key.
No OpenAI account is involved. Compatibility mode covers this text example.
Do not assume parity for native Messages features.

## What to expect

The server address, session ID and answer will vary. Here is an illustrative
live response.

```text
Model meta/muse-ember-1.1
Submitted agent.toml → bike-shop revision 1
Session session_…
You: Can I drop off my bike on Monday?
Agent: We're closed on Monday. Tuesday works.
```

## Change the model

| Provider | Default model | Environment override |
| --- | --- | --- |
| `openrouter` | [meta/muse-ember-1.1](https://openrouter.ai/meta/muse-ember-1.1) | `OPENROUTER_MODEL` |
| `openai` | [gpt-6-luna](https://developers.openai.com/api/docs/models/gpt-6-luna) | `OPENAI_MODEL` |
| `anthropic` | [claude-sonnet-5-6](https://platform.claude.com/docs/en/about-claude/models/overview) | `ANTHROPIC_MODEL` |

To run Claude through OpenRouter, use the same connection as Ember and
override its model. Only `OPENROUTER_API_KEY` is needed.

```sh
OPENROUTER_MODEL=anthropic/claude-sonnet-5.6 \
  python3 examples/demo.py --provider openrouter
```

If your network requires a proxy or a private certificate authority, the
temporary server inherits `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`,
`SSL_CERT_FILE` and `SSL_CERT_DIR`. Include `127.0.0.1` in `NO_PROXY`
to keep local requests off the proxy.

## Use Doppler

With the Doppler CLI signed in, replace `my-project` and `dev` with your
project and config. Choose one provider per run.

```sh
python3 examples/demo.py --provider openrouter --doppler my-project dev
```

The demo requests only the API key listed above for that provider.
It passes the key to the temporary daemon over loopback. If the lookup
fails, the demo stops before sending a prompt. Model overrides still
come from your shell.

## Check the answer

The [agent package](../bike-shop/agent.toml) says the shop opens
Tuesday through Saturday. Look for an answer that rules out Monday and
suggests Tuesday. Try a different question with
`python3 examples/demo.py --provider openrouter "When do you close on Friday?"`.

1. The Python client starts a private daemon on loopback with a temporary
   data directory and a random API key.
2. It [creates the provider](../providers.py) and submits the
   [Everruns package](https://everruns.com/docs/reference/agent-package/)
   to `PUT /v1/agents/bike-shop`. Only the in-memory model selection changes.
3. It creates a session, submits the question with `messages?wait=true`
   and prints the completed answer. The temporary install is removed on exit.

To keep history, follow the [persistent quickstart](../../docs/quickstart.md).
For a credential-free check, `python3 examples/demo.py --offline` runs
the same requests with a simulated reply. Omitting all flags also selects
this mode for existing automation. It cannot check the shop's hours.

## Use your own app

The [Python SDK](../../sdk/python/README.md) runs this example. Install it
from source with `python3 -m pip install ./sdk/python`. It covers pushing
agents, creating sessions, sending turns and reading history. The
[Rust example](../agentd-assistant/README.md) embeds the runtime. For other languages,
start with the [HTTP reference](../../docs/api.md).

On current source builds the native Anthropic Messages driver uses standard
HTTPS forward proxy settings for both generation and model discovery.
Use only a trusted proxy that checks public destinations during connection.
The compatibility option remains available for older deployments.
