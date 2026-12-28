# Models and keys

An agent names its model as a provider and a model ID, such as
`openai/gpt-6-luna`. A **provider** is an entry on your server: which vendor to
call, and which **secret** holds the key.

## On your machine

`agentd serve --dev` creates a provider for each key it finds when it starts.

| Variable | Provider |
| --- | --- |
| `OPENAI_API_KEY` | `openai` |
| `ANTHROPIC_API_KEY` | `anthropic` |
| `OPENROUTER_API_KEY` | `openrouter` |
| `GEMINI_API_KEY` | `gemini` |
| `MISTRAL_API_KEY` | `mistral` |

Restart it after you add a key.

## On a server

Store the key, then create the provider.

```bash
agentd secrets set openai-key --from-env OPENAI_API_KEY
agentd providers set openai --secret openai-key
agentd providers models openai
```

The last command asks the vendor which models your key can use, so it also
checks the key. The value of a secret can be replaced but never read back.

`agentd providers check openai/gpt-6-luna` looks for one model in that list. It
sends no prompt, so a listed model can still refuse yours, for example over a
quota.

[Call it from your app](app.md#2-add-a-model-key-and-an-agent) does the same over
HTTP.

## Another vendor or your own endpoint

`agentd providers drivers` lists the vendors agentd can call. For anything that
speaks the OpenAI API, choose a name and give its address:

```bash
agentd providers set local --driver openai --secret local-key \
  --base-url http://localhost:8000/v1
```

Agents then use `local/MODEL`. agentd cannot list the models of an endpoint on a
private address, but agents can use them.

Some vendors need several values. Give each one its own variable:

```bash
agentd secrets set mai-key \
  --from-env tenant_id=TENANT_ID \
  --from-env client_id=CLIENT_ID \
  --from-env client_secret=CLIENT_SECRET
```

## A different key for one agent

Use this to separate costs or limits. Everything else about the provider stays
the same.

```bash
agentd secrets set orders-key --from-env ORDERS_OPENAI_KEY
agentd providers set-key openai --secret orders-key --agent orders
```

`--session` does it for one session. A turn uses the session's key, then the
agent's, then the provider's. To give a customer a key of their own, use a
[namespace](customers.md).

## Rotate a key

Set the secret again. Running sessions use the new value within 30 seconds, and
agents need no change.

```bash
agentd secrets set openai-key --from-env NEW_OPENAI_API_KEY
```

`agentd secrets list` shows what uses each secret. One that a provider uses
cannot be deleted. To replace a key on a live server without failed turns, follow
the [rotation steps](operations.md#rotate-provider-credentials).

## When a turn fails

| `error_code` | What to do |
| --- | --- |
| `provider_misconfigured` | The provider does not exist or its key does not work. Run `agentd providers models NAME` |
| `model_unavailable` | The model ID is wrong, or your key cannot use it. Choose one from that list |
| `model_not_configured` | The agent has no `model`. Add one, push it and start a new session |

A push warns when the agent's provider does not exist yet. Create it and send
the message again.
