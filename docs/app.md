# Call it from your app

Your app creates a session for each conversation, stores its ID and sends
messages to it over HTTP. This page uses curl 7.82 or later, jq and Python.

Use a [source build](install.md) for this guide. Provider management and
the answer's top-level `text` field are newer than 0.1.2. For the released
binary or image, see the [matching API contract](api.md).

## 1. Connect

```bash
url=http://127.0.0.1:7700
auth="Authorization: Bearer $AGENTD_API_KEY"
```

A server started with `--dev`, as in the [quickstart](quickstart.md), has no
key. Leave `AGENTD_API_KEY` empty and go to step 3.

## 2. Add a model key and an agent

A new [Docker](install.md#docker) server has neither. Store your OpenAI key,
create the provider that uses it, and push an agent that names the provider.

```bash
jq -n '{value: env.OPENAI_API_KEY}' |
  curl -fsS -H "$auth" --json @- -X PUT "$url/v1/secrets/openai-key"

curl -fsS -H "$auth" -X PUT "$url/v1/providers/openai" \
  --json '{"driver": "openai", "secret": "openai-key"}'

curl -fsS -H "$auth" -X PUT "$url/v1/agents/bike-shop" --json '{
  "instructions": "You answer customers of a bike shop. We are open Tuesday to Saturday, 10:00 to 18:00.",
  "model": {"provider": "openai", "model": "gpt-6-luna"}
}'
```

The last request answers with the agent's revision:

```json
{"changed":true,"id":"bike-shop","revision":1}
```

## 3. Start a session

```bash
session=$(curl -fsS -H "$auth" "$url/v1/sessions" \
  --json '{"agent_id": "bike-shop"}' | jq -r .id)
```

Store this ID next to your own user, ticket or chat.

## 4. Send a message

```bash
curl -fsS -H "$auth" \
  "$url/v1/sessions/$session/messages?wait=true" \
  --json '{"text": "Can I bring my bike on Monday?"}' |
  jq '{status, text}'
```

```json
{
  "status": "completed",
  "text": "We're closed on Monday. You can bring it on Tuesday from 10:00."
}
```

Send the next message to the same session, from any process, today or next
week. The agent remembers the conversation.

## 5. Read the conversation

```bash
curl -fsS -H "$auth" "$url/v1/sessions/$session/messages" |
  jq -r '.data[] | "\(.role): \(.content[0].text)"'
```

```text
user: Can I bring my bike on Monday?
agent: We're closed on Monday. You can bring it on Tuesday from 10:00.
```

## The same in Python

The [Python client](../sdk/python/README.md) needs only the standard library.

```sh
git clone --depth 1 https://github.com/everruns/agentd.git
python3 -m pip install ./agentd/sdk/python
```

```python
import os
from agentd import Client

client = Client("http://127.0.0.1:7700", os.getenv("AGENTD_API_KEY"))
session = client.create_session("bike-shop")
turn = client.send(session, "Can I bring my bike on Monday?")
print(turn["status"], turn.get("text"))
```

[Client libraries](clients.md) has a ready-made package, TypeScript and Rust. For
another language, generate a client from the [OpenAPI file](../openapi.json).

## Before you ship

- **Check `status`.** When the model fails, the HTTP status is still 200 and
  `status` is `failed`, with an `error` and usually an `error_code`.
- **Keep the API key on your backend.** It opens every session. Check in your
  app who may use which session.
- **Show progress** with [events](sessions.md#follow-a-session) instead of
  `wait=true` when answers take long.
- **Retry safely** with a [`client_message_id`](sessions.md#retry-safely).
