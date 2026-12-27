# Run your first agent

Build a bike shop assistant that answers questions about opening hours.
Give it one instruction, “Open Tuesday to Saturday,” then ask if you can
bring a bike on Monday. After you restart agentd, you’ll retrieve the
conversation without asking the model again.

## Before you start

[Start a local server](install.md) if you haven’t already. Choose the
terminal for this guide based on how you started agentd.

- **Homebrew or `agentd serve --dev`** — Leave the server running. Open
  a second terminal with `AGENTD_API_KEY` unset.
- **Docker** — Stay in the terminal where you exported `AGENTD_API_KEY`.
  You’ll need it to authenticate requests.

Use Bash with `curl` and `jq`. Keep this terminal open so the commands
share variables. When you reach registration, choose **CLI** if you have
the `agentd` command or **HTTP** to use curl alone.

## Connect to the server

This helper adds the server address and authentication to each request.
The server key grants access to agentd. Your provider key authorizes model calls.

```bash
api() {
  local path=$1
  shift
  curl -fsS "http://127.0.0.1:7700$path" \
    -H 'Content-Type: application/json' \
    -H "${AGENTD_API_KEY:+Authorization: Bearer $AGENTD_API_KEY}" "$@"
}
api /health
```

Expect `ok`. If the connection fails, check that agentd is still running.

## Choose one model

Choose Muse Ember 1.1, GPT-6 Luna or Claude Sonnet 5.6. Export the indicated
key before running the selected block. Live calls may incur charges.
Choose Offline for a simulated reply without a key.

**Muse Ember**

```bash
driver=openrouter
model=meta/muse-ember-1.1
key=${OPENROUTER_API_KEY:?}
```

**OpenAI**

```bash
driver=openai
model=gpt-6-luna
key=${OPENAI_API_KEY:?}
```

**Claude**

```bash
driver=anthropic
model=claude-sonnet-5-6
key=${ANTHROPIC_API_KEY:?}
```

**Offline**

```bash
driver=llmsim
model=llmsim-default
key=unused
```

---

Save the selected key on your local server. The agent will refer to this
connection as `shop`. Use a fresh install to avoid replacing an existing key.

```bash
printf '%s' "${key:?Choose a model first}" |
  jq -Rs --arg driver "$driver" \
    '{value: ., bind: {model: "shop", provider_type: $driver}}' |
  api /v1/secrets/shop -X PUT --data-binary @-
unset key
```

## 1. Register the agent

Create a temporary folder for the agent definition. The file contains the
shop’s instructions and model name. The key stays out of the file.

```bash
agents=$(mktemp -d)
cat > "$agents/demo.json" <<JSON
{
  "name": "demo",
  "instructions": "Open Tuesday to Saturday. Answer briefly.",
  "model": {"provider": "shop", "model": "$model"}
}
JSON
```

Choose CLI if you have the agentd binary, or HTTP if you only have Docker.
Run one command to register `demo`.

**CLI**

```bash
agentd push "$agents"
```

```text
created    demo (revision 1)
```

**HTTP**

```bash
api /v1/agents/demo -X PUT --data-binary @"$agents/demo.json"
```

```json
{"changed":true,"id":"demo","revision":1}
```

---

Pushing the same file again keeps revision 1. Editing it creates a new
revision for future sessions.

## 2. Start a conversation

**CLI**

```bash
agentd run demo "Can I bring my bike on Monday?"
```

An example answer from a live model might look like this.

```text
We're closed on Monday. You can bring your bike on Tuesday.
```

For a conversation with follow-up questions, start a new chat. Save the
session ID it prints, ask your question and press Ctrl-D to exit.

```bash
agentd chat demo
```

After exiting, paste the printed ID at this prompt to save it in your shell.

```sh
read -r -p "Session ID: " session
```

**HTTP**

Create a session and save the ID returned by the server.

```bash
session=$(api /v1/sessions \
  -d '{"agent_id":"demo"}' | jq -er .id)
echo "$session"
```

```text
session_01a2b930a40f763a9ffe23cf46184a41
```

Send a question. The server waits for the turn to finish. Print its status
and the text of the reply.

```bash
messages="/v1/sessions/$session/messages"
api "$messages?wait=true" \
  -d '{"text":"Can I bring my bike on Monday?"}' |
  jq -r '.status, (.messages[].content[] | .text // empty)'
```

Example output with a live model. Your session ID and wording will vary.

```text
completed
We're closed on Monday. You can bring your bike on Tuesday.
```

---

**Offline mode** returns `Hello! I'm a simulated LLM response.` It tests
the session flow without interpreting the opening hours.

## 3. Read the conversation after a restart

Stop and restart the server with the same data directory. With Docker use
`docker restart agentd`. Wait for `api /health` to return `ok`.

In the same client terminal, read the saved conversation with the ID from
step 2. This request makes no additional model call.

```bash
api "/v1/sessions/$session/messages" |
  jq -r '.data[] | [.role, .content[0].text] | @tsv'
```

For the Monday question, expect both sides of the conversation.

```text
user       Can I bring my bike on Monday?
agent      We're closed on Monday. You can bring your bike on Tuesday.
```

Your app can send another message to the same session ID to continue.
Check the signed-in user's access before reading or writing a session.

## Next steps

- [Call agentd from Python](examples/demo.md) or [Blood](examples/blood.md).
- [Share a conversation](examples/multiuser.md) between two authorized users.
- [Follow events and usage](api.md) across sessions or [operate a cluster](kubernetes.md).
