# Agents

An agent is a name, instructions, a model and tools. You push it to the server,
and every session you start with it follows that definition.

## Keep an agent in files

```bash
agentd init bike-shop --model openai/gpt-6-luna
```

```text
created    bike-shop/agent.toml
created    bike-shop/instructions.md
```

The folder's name is the agent ID.

| File | Holds |
| --- | --- |
| `agent.toml` | Name, model, tools and limits |
| `instructions.md` | The system prompt |
| `skills/NAME/SKILL.md` | Optional. Knowledge the agent loads when it needs it |
| `files/` | Optional. Files every session starts with |

Edit `instructions.md`, then check the agent, see what would change, and push.

```bash
agentd validate bike-shop
agentd diff bike-shop
agentd push bike-shop
```

This is the Everruns package format. Its
[reference](https://everruns.com/docs/reference/agent-package/) lists every
field. agentd warns about the few it does not act on, such as `channels`.

## Write good instructions

Say who the agent works for, what it knows and what to do when it does not know.

```markdown
You answer customers of a small bike shop.

- Open Tuesday to Saturday, 10:00 to 18:00.
- A repair takes two working days.
- If you do not know something, say so and offer to ask the shop.
```

Facts that change, such as the state of an order, belong in a
[tool](tools.md) and not in the instructions.

## Change an agent

Pushing a changed agent creates a new **revision**. Pushing the same one again
changes nothing.

**A session keeps the revision it started with.** Your customers' conversations
do not change under them, and you need a new session to test an edit:

```bash
agentd push bike-shop
agentd run bike-shop "How long does a repair take?"
```

To go back, push the earlier files from Git.

## Keep many agents in one folder

`push`, `validate` and `diff` also take a folder of agents. Each is a package
folder or one `.yaml`, `.json` or `.toml` file, whose name is the agent ID.

```yaml
# agents/helper.yaml
name: helper
instructions: You help customers of a bike shop.
model:
  provider: openai
  model: gpt-6-luna
```

In a deployment script, make the server match the folder:

```bash
agentd push ./agents --prune --dry-run
```

```text
unchanged  helper (revision 3)
updated    bike-shop (revision 2)
deleted    old-helper (revision 1)
```

`--prune` deletes the agents that are not in the folder. Leave out `--dry-run`
to do it.

## Over HTTP

`PUT /v1/agents/{id}` takes the same definition as JSON. The ID in the URL is
also the name, so the body can leave it out. See the [HTTP API](api.md#agents).
