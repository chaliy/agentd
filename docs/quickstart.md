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

In a second terminal, clone the [bike shop example](https://github.com/chaliy/agentd/tree/main/examples/bike-shop).
If you already have a checkout, open its `examples/bike-shop` directory instead.

```bash
git clone --depth 1 https://github.com/chaliy/agentd.git agentd-example
cd agentd-example/examples/bike-shop
```

Push the directory for the provider you chose in step 1. Each contains
one `bike-shop.yaml` file. Its filename gives the agent its ID, `bike-shop`.

**Muse Ember**

```bash
agentd push openrouter
```

```text
created    bike-shop (revision 1)
```

[View the agent definition ↗](../examples/bike-shop/openrouter/bike-shop.yaml)

**OpenAI**

```bash
agentd push openai
```

```text
created    bike-shop (revision 1)
```

[View the agent definition ↗](../examples/bike-shop/openai/bike-shop.yaml)

**Claude**

```bash
agentd push anthropic
```

```text
created    bike-shop (revision 1)
```

[View the agent definition ↗](../examples/bike-shop/anthropic/bike-shop.yaml)

---

## 3. Run a single prompt

`agentd run` starts a fresh session, prints the answer to standard output
and exits. The session ID goes to standard error. Live calls may incur charges.
The exact reply will vary.

```bash
agentd run bike-shop "Can I bring my bike on Monday?"
```

```text
We're closed on Monday. You can bring your bike on Tuesday.
```

For scripts, use `-` to read the prompt from standard input.

```bash
printf '%s\n' 'Are you open Monday?' | agentd run bike-shop -
```

```text
No, we're closed on Monday.
```

## 4. Optional conversation

Use `chat` to keep several questions in one session. Type your questions
at the `>` prompt and press Ctrl-D to leave. Ctrl-C stops an answer.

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

## Register without a file and read saved messages

These commands require agentd 0.1.2 or later. Check with `agentd --version`.

To skip the checkout in step 2, push the name, model and instructions directly.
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

To continue that conversation, run `agentd chat --session` with its ID. To follow
it live from another terminal, run `agentd watch` with the same ID. Both need a
release newer than 0.1.2.

## Next steps

- [Write an agent as files and use the CLI in scripts](cli.md).
- [Use an SDK](clients.md) or [build a ticket service](examples/helpdesk.md).
- [Run a packaged agent in Python](examples/demo.md), including a free offline test.
- [Send requests over HTTP](quickstart-http.md) or [use Blood](examples/blood.md).
- [Share one session between users](examples/multiuser.md).
