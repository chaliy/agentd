# Run an agent over HTTP

## 1. Connect to Docker

[Start the Docker container](install.md#docker). In the same Bash terminal,
prepare the authorization header and check the server. You’ll need curl 7.82 or later and jq.

```bash
url=http://127.0.0.1:7700
auth="Authorization: Bearer ${AGENTD_API_KEY:?}"
curl -fsS "$url/health"
```

```text
ok
```

## 2. Connect OpenAI

`AGENTD_API_KEY` authenticates your requests to agentd.
Load `OPENAI_API_KEY` from your secret manager to authorize model calls.

On a fresh local server, save the provider key under `openai`.
Repeating this request replaces that credential. The command prints
nothing on success.

```bash
printf '%s' "${OPENAI_API_KEY:?}" |
  jq -Rs '{value: ., bind: {model: "openai"}}' |
  curl -fsS -H "$auth" -X PUT "$url/v1/secrets/openai" \
    --json @- -o /dev/null
```

## 3. Register a bike shop assistant

The provider name matches the credential from step 2. The agent ID
`bike-shop` in the URL is the name you’ll use to start a session.

```bash
curl -fsS -H "$auth" -X PUT "$url/v1/agents/bike-shop" --json '{
  "name": "bike-shop",
  "instructions": "Open Tuesday to Saturday. Answer briefly.",
  "model": {"provider": "openai", "model": "gpt-6-luna"}
}'
```

```text
{"changed":true,"id":"bike-shop","revision":1}
```

## 4. Start a session

Save the returned ID. Each session has its own conversation history.

```bash
session=$(curl -fsS -H "$auth" "$url/v1/sessions" \
  --json '{"agent_id":"bike-shop"}' | jq -er .id)
echo "$session"
```

```text
session_01a2b930a40f763a9ffe23cf46184a41
```

## 5. Send a message

This request makes a billable model call. With `wait=true`, the server
waits for the turn to finish. The reply can vary.

```bash
messages="$url/v1/sessions/$session/messages"
curl -fsS -H "$auth" "$messages?wait=true" \
  --json '{"text":"Can I bring my bike on Monday?"}' |
  jq -r '.status, (.messages[].content[] | .text // empty)'
```

```text
completed
We're closed on Monday. You can bring your bike on Tuesday.
```

## 6. Read the conversation

Restart the container with `docker restart agentd`. Once `/health` returns
`ok`, read the saved messages in the same terminal without another model call.

```bash
curl -fsS -H "$auth" "$messages" |
  jq -r '.data[] | "\(.role): \(.content[0].text)"'
```

```text
user: Can I bring my bike on Monday?
agent: We're closed on Monday. You can bring your bike on Tuesday.
```

Send another message to the same URL to continue the conversation.
See the [HTTP reference](api.md) and [OpenAPI spec](../openapi.json).
