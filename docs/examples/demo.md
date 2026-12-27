# Run a packaged agent

Start in the [agentd checkout](https://github.com/chaliy/agentd) with Python
3.11+ and an installed `agentd`. For a source build, `just demo` builds and
runs the local binary. With an installed binary run this from the repo root.

```sh
python3 examples/demo.py
```

The [demo](../../examples/demo.py) starts `agentd serve` on a free loopback
port, creates a temporary data directory and generates a private API key.
It ignores any running install and removes the data on exit.

1. Register the built-in simulator with a placeholder credential.
2. Read [agent.json](../../examples/demo/agent.json), a single-file
   [Everruns agent package](https://everruns.com/docs/reference/agent-package/).
   Push it to `PUT /v1/agents/bike-shop`. The daemon validates the definition
   and returns revision 1.
3. Create a session with `POST /v1/sessions` and the returned agent ID.
4. Send a question to the session's `messages?wait=true` endpoint. Print the
   answer only after the turn completes.

A successful offline run looks like this. The port and session ID vary.

```text
agentd serve ready at http://127.0.0.1:36231
Submitted agent.json → bike-shop revision 1
Session session_… using simulated replies
You: Can I drop off my bike on Monday?
Agent: Hello! I'm a simulated LLM response.
```

The simulator confirms the request flow. It does not interpret opening hours.
To keep your history, use the [persistent quickstart](../quickstart.md).

## Ask a real model

Supply `OPENAI_API_KEY` securely in your shell and set `OPENAI_MODEL` to an
OpenAI model available to your account. This sends instructions and the prompt
to OpenAI and may incur charges.

```sh
python3 examples/demo.py --live "Can I drop off my bike on Monday?"
```

The client changes the model binding in memory and sends the provider key to
the temporary daemon. The shop opens Tuesday through Saturday. Check whether
the answer rules out Monday and suggests Tuesday.

## Use your own app

The [Python SDK](../../sdk/python/README.md) runs this example. Install it
from source with `python3 -m pip install ./sdk/python`. It covers pushing
agents, creating sessions, sending turns and reading history. The
[Rust example](custom-binary.md) embeds the runtime. For other languages,
start with the [HTTP reference](../api.md).
