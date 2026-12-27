# Share a session between users

> **[View example code on GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/multiuser.py)** · `examples/multiuser.py`

Ada and Sam coordinate a bike repair. They both need to see the same replies.
Eve is outside their room and must not read or change its history.

With Python 3.11+ and agentd installed, set `ANTHROPIC_API_KEY` and run
from the repository root. Both messages go to Claude and may incur charges.
For Muse Ember via OpenRouter or GPT-6 Luna via OpenAI, choose the [provider and key](demo.md).

```sh
python3 examples/multiuser.py --provider anthropic
```

The [room controller](../../examples/multiuser.py) starts a private daemon
and registers the [bike shop agent](demo.md). It creates **one session**,
sends two turns in order and checks that both members see the same history.
It attempts a read and a write as Eve and fails if either succeeds. The
membership checks run in the application. Use `--offline` instead of
`--provider anthropic` to repeat them with simulated replies.

A successful run ends with a line like this.

```text
Shared session session_… verified. Eve denied read and write.
```

## What belongs in the backend

- Derive each principal from an authenticated request. The example substitutes
  three fixed identities. Never trust a user ID from the message body.
- Persist the room, session ID and membership in your application. Recheck
  permissions on every read, write, tool call and stream subscription. Keep
  the daemon key private. Anyone holding it can bypass this room controller.
- Serialize turns per room if order matters. Store the author in your own audit
  trail. The visible name prefix only gives the model conversational context.
- Everything contributed to a shared conversation can influence later replies.
  Give private conversations separate sessions. Use [namespaces](controller.md)
  to separate customers and their secrets.
