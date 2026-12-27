# agentd Python SDK

A synchronous, standard-library client for standalone agentd. Install from a
checkout with `python3 -m pip install ./sdk/python` (Python 3.10+). This client
is distributed as source. It has no dependency on the hosted Everruns SDK.

Against a private daemon with the [demo agent](../../examples/demo/agent.json)
and its provider already registered, run the following on your backend.

```python
import os
from agentd import Client

client = Client(os.environ["AGENTD_URL"], os.environ["AGENTD_API_KEY"])
sid = client.create_session("bike-shop")
turn = client.send(sid, "When can I bring in my bike?")
if turn["status"] == "completed":
    print(turn["messages"])
print(client.messages(sid))
```

Use `client.push(definition)` to publish a parsed JSON agent. The return value
includes its ID and revision. See the [complete demo](../../examples/demo.py)
for provider setup. `call(method, path, body=None, timeout=60)` supports other
JSON endpoints. Use HTTPS outside loopback. Keep the key on the server.

A failed turn can return HTTP 200. Inspect the status. HTTP errors raise
`urllib.error.HTTPError`. A timeout does not cancel a turn. Check history
before retrying. For client tools use the asynchronous message/event exchange
in [examples/client.py](../../examples/client.py) instead of waiting on send.
