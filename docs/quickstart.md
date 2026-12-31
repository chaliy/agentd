# Quickstart

Start a server, create an agent and ask it something. Then restart the
server and continue the same conversation.

You need [agentd](install.md) and an OpenAI API key. Other vendors
[work too](#use-another-model).

## 1. Start the server

```bash
export OPENAI_API_KEY=sk-...
agentd serve --dev
```

Leave it running. `--dev` is for your own machine: it accepts only local
connections, asks for no password and takes model keys from the environment.

## 2. Create an agent

In a second terminal:

```bash
agentd push bike-shop --model openai/gpt-6-luna \
  --instructions "You answer customers of a bike shop.
    We are open Tuesday to Saturday, 10:00 to 18:00."
```

```text
created    bike-shop (revision 1)
```

## 3. Ask it something

```bash
agentd run bike-shop "Can I bring my bike on Monday?"
```

```text
Session session_01a2b930a40f763a9ffe23cf46184a41
We're closed on Monday. You can bring it on Tuesday from 10:00.
```

## 4. Restart the server and continue

Stop the server with Ctrl-C and start it again from the same folder. Then use
your session ID:

```bash
agentd chat --session session_01a2b930a40f763a9ffe23cf46184a41
```

```text
> And how late that day?
Until 18:00.
```

The agent still knows which day you meant. The server keeps the conversation,
so your app only has to remember the session ID.

## Use another model

Set the vendor's key before you start the server, and name the model in step 2.

| Vendor | Key | `--model` |
| --- | --- | --- |
| Anthropic | `ANTHROPIC_API_KEY` | `anthropic/claude-sonnet-5-6` |
| OpenRouter | `OPENROUTER_API_KEY` | `openrouter/meta/muse-ember-1.1` |

[Models and keys](models.md) covers other vendors and your own endpoints.

## Run a package from Git

With a [source build](install.md) and a server started with
`OPENROUTER_API_KEY`, try the [bike shop package](../examples/bike-shop/agent.toml).
It uses Muse Ember through OpenRouter. Pushing it replaces the inline
definition for future sessions. Existing conversations keep their revision.

```sh
git clone --depth 1 https://github.com/everruns/agentd.git agentd-examples
cd agentd-examples
agentd validate examples/bike-shop
agentd push examples/bike-shop
agentd run bike-shop "When can I collect a repair?"
```

Try the [other packages](../examples/packages/README.md) for tools, bundled files and skills.

## Next

- [Call it from your app](app.md), with curl or Python.
- [Keep agents in files](agents.md) and in Git.
- [Give an agent tools](tools.md).
