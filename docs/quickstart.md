# Run your first agent

## 1. Start agentd

Choose a model. Load the indicated key from your secret manager in the
terminal where you’ll run [agentd](install.md). If the server is already
running with your key, go to step 2.

**Muse Ember**

For Muse Ember 1.1, set `OPENROUTER_API_KEY`.

**OpenAI**

For GPT-6 Luna, set `OPENAI_API_KEY`.

**Claude**

For Claude Sonnet 5.6, set `ANTHROPIC_API_KEY`.

---

```bash
agentd serve --dev --data ./agentd-data
```

Leave the server running. Development mode reads provider keys at startup
and lets local users access the server without a password. Use a private
machine. If you started agentd before loading the key, restart it.

Using Docker without the CLI? Follow the [HTTP quickstart](quickstart-http.md).

## 2. Register a bike shop assistant

In a second terminal, make a directory for the agent definition.

```bash
mkdir -p agents
```

Save this file as **`agents/bike-shop.yaml`**. Its filename gives the agent
its ID, `bike-shop`. The provider tells agentd which key to use.

**Muse Ember**

```yaml
name: bike-shop
instructions: Open Tuesday to Saturday. Answer briefly.
model:
  provider: openrouter
  model: meta/muse-ember-1.1
```

**OpenAI**

```yaml
name: bike-shop
instructions: Open Tuesday to Saturday. Answer briefly.
model:
  provider: openai
  model: gpt-6-luna
```

**Claude**

```yaml
name: bike-shop
instructions: Open Tuesday to Saturday. Answer briefly.
model:
  provider: anthropic
  model: claude-sonnet-5-6
```

---

Push the directory to register the agent. This sends every agent file in
the directory. Pushing unchanged files keeps the same revision.

```bash
agentd push agents
```

```text
created    bike-shop (revision 1)
```

## 3. Ask a question

Each run starts a new session. Live model calls can incur charges.
The wording of the reply will vary.

```bash
agentd run bike-shop "Can I bring my bike on Monday?"
```

```text
We're closed on Monday. You can bring your bike on Tuesday.
```

## 4. Ask follow-up questions

Use `chat` to keep several questions in one session. Type your questions
at the `>` prompt and press Ctrl-D to leave.

```bash
agentd chat bike-shop
```

```text
Session session_01a2b930a40f763a9ffe23cf46184a41. Ctrl-D to leave.
> Are you open on Saturday?
Yes, we're open on Saturday.
> And the next day?
We're closed on Sunday.
```

## Shortcuts in the source build

These commands require a [build from main](install.md#build-from-source).
Homebrew 0.1.0 supports steps 1–4 above.

To skip the file in step 2, push the name, model and instructions directly.
The first slash separates the provider from the model ID.
Pushing an existing name replaces its entire definition.

**Muse Ember**

```bash
agentd push bike-shop --model openrouter/meta/muse-ember-1.1 \
  --instructions "Open Tuesday to Saturday. Answer briefly."
```

```text
created    bike-shop (revision 1)
```

**OpenAI**

```bash
agentd push bike-shop --model openai/gpt-6-luna \
  --instructions "Open Tuesday to Saturday. Answer briefly."
```

```text
created    bike-shop (revision 1)
```

**Claude**

```bash
agentd push bike-shop --model anthropic/claude-sonnet-5-6 \
  --instructions "Open Tuesday to Saturday. Answer briefly."
```

```text
created    bike-shop (revision 1)
```

---

To read a saved conversation, substitute the session ID printed by `chat`.
You can restart the server with the same data directory first.
Reading saved messages makes no model call.

```bash
agentd history session_01a2b930a40f763a9ffe23cf46184a41
```

```text
user: Are you open on Saturday?
agent: Yes, we're open on Saturday.
user: And the next day?
agent: We're closed on Sunday.
```

## Next steps

- [Run a packaged agent in Python](examples/demo.md), including a free offline test.
- [Send requests over HTTP](quickstart-http.md) or [use Blood](examples/blood.md).
- [Share one session between users](examples/multiuser.md).
