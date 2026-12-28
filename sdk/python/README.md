# agentd Python SDK

A synchronous, standard-library client for standalone agentd. Install from a
checkout with `python3 -m pip install ./sdk/python` (Python 3.10+). This client
also ships as a [wheel](../../docs/clients.md). It has no dependency on the hosted Everruns SDK.

Follow the [quickstart](../../docs/quickstart.md) up to step 2 to create the
`bike-shop` agent, then run this.

```python
import os
from agentd import Client

client = Client(
    os.getenv("AGENTD_URL", "http://127.0.0.1:7700"),
    os.getenv("AGENTD_API_KEY"),
)
sid = client.create_session("bike-shop")
turn = client.send(sid, "Can I bring my bike on Monday?")
print(turn["status"], turn.get("text"))
```

```text
completed We're closed on Monday. You can bring it on Tuesday from 10:00.
```

Store `sid` and send the next message to it. `client.messages(sid)` returns the
whole conversation.

Use `client.push(definition)` to publish a parsed JSON agent. The return value
includes its ID and revision. Connect a model provider with `put_secret` and
`put_provider`, then check the key with `models`:

    client.put_secret("openai-key", os.environ["OPENAI_API_KEY"])
    client.put_provider("openai", "openai", secret="openai-key")
    print([model["id"] for model in client.models("openai") or []])

`models` returns `None` when the provider cannot list its models. `drivers()`
names the drivers and the credential fields they take. See the [complete demo](../../examples/demo.py)
for provider setup. `call(method, path, body=None, timeout=60)` supports other
JSON endpoints. Use HTTPS outside loopback. Keep the key on the server.

A failed turn can return HTTP 200. Inspect the status. HTTP errors raise
`AgentdError`, a `urllib.error.HTTPError` with the server's `detail`,
`problem_code` and `hint`. A timeout does not cancel a turn. Check history
before retrying. For client tools use the asynchronous message/event exchange
in [examples/client.py](../../examples/client.py) instead of waiting on send.

Use `client.follow(sid, after_sequence=cursor, retries=3)` for bounded
reconnection. Close the generator when done. Use `client.cancel(sid)` to
stop the server turn. The [client guide](../../docs/clients.md) covers
nonblocking sends, client tool results and session files.
