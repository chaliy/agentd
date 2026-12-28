# Define and push agents

## Quickest: one command

```sh
agentd push helper --model openai/gpt-6-luna --instructions "Answer briefly."
```

The part before the first slash is the provider, the rest is the model ID, as
in `openrouter/meta/muse-ember-1.1`. This replaces the whole definition of an
existing `helper`, including its tools. Use a file for anything beyond
instructions and a model.

## Keep agents in Git

Start a package folder. Its name is the agent ID.

```sh
agentd init bike-shop --model openai/gpt-6-luna
```

```text
bike-shop/
  agent.toml         name, model, capabilities, limits
  instructions.md    the system prompt
  skills/            optional, one folder with a SKILL.md per skill
  files/             optional, files every session starts with
```

This is the Everruns agent package format, so a package written for Everruns
works as it is. agentd warns about fields that it does not act on, such as
`channels` and `triggers`.

```sh
agentd capabilities              # tools an agent may name
agentd validate bike-shop        # checks it without a server
agentd diff bike-shop            # what a push would change
agentd push bike-shop
```

```text
created    bike-shop (revision 1)
```

`push`, `validate` and `diff` also read a single `.json`, `.yaml`, `.toml`,
`.md` or `.zip` file, and a folder that holds several agents:

```yaml
# agents/helper.yaml
name: helper
instructions: |
  You help customers of a bike shop. Open Tuesday to Saturday.
  If you do not know something, say so.
model:
  provider: openai
  model: gpt-6-luna
```

```sh
agentd push ./agents
```

In such a folder the filename is a flat file's agent ID, and a package uses the
`name` in its manifest. Sessions start an agent by its ID. Keep `name` the same:
a push warns when they differ. Over HTTP the body can leave `name` out. Each line says `created`, `updated`, `unchanged` or
`deleted`. A folder without agents is an error.

`--prune` also **deletes every agent on the server that is not in the folder**.
Run it with `--dry-run` first, show the user what it would delete, and only
then run it for real.

A definition can also set `capabilities`, `mcpServers`, `tools` and limits such
as `max_iterations`. See [tools.md](tools.md) and the
[field reference](https://everruns.com/docs/reference/agent-package/).

## Connect a model provider

`model.provider` names a provider on the server: a vendor's driver, its
settings and the secret with its key.

- With `--dev`, the server creates providers at startup from the keys in its
  environment.
- Otherwise store the key as a secret and create the provider. `--from-env`
  names the variable, so the key never appears in the command line.

```sh
agentd secrets set openai-key --from-env OPENAI_API_KEY
agentd providers set openai --secret openai-key
agentd providers models openai     # asks the vendor, so it checks the key too
```

For an OpenAI-compatible endpoint, choose your own provider name and add
`--driver openai --base-url URL`. `agentd providers drivers` lists the drivers
and the fields each needs in its secret. Give several fields by repeating
`--from-env FIELD=VARIABLE`.

One agent or session can have its own key while the rest of the provider stays:

```sh
agentd providers set-key openai --secret orders-key --agent orders
```

These commands need a server newer than 0.1.2. The
[API reference](https://agentd.chaliy.name/api/#providers) has the HTTP routes.

On current source builds, `agentd providers check PROVIDER/MODEL` refreshes
the vendor catalog without sending a prompt. A successful lookup does not
guarantee generation access or quota. An unsupported catalog is inconclusive.

Choose a model ID from `agentd providers models`. A push succeeds without
calling the model. It warns when the provider does not exist, but a wrong model
ID or key only shows up when a turn runs. The failed turn then says so.

## Change an agent

1. Edit the file and push. Expect `updated` and a higher revision.
2. Test in a **new** session with `agentd run`. Existing sessions keep the
   revision they started with.
3. To go back, push the earlier file from Git.

`agentd agents list` shows what is on the server and `agentd agents show ID`
prints a definition. `agentd agents delete ID` leaves the agent's sessions on the
revision they already use.

For a checked-in example on current builds clone `chaliy/agentd` and run
`agentd validate examples/bike-shop` followed by `agentd push examples/bike-shop`.
It uses OpenRouter. The collection under `examples/packages` includes
bundled files and skills. Check access with `agentd client doctor --json`.
Select an existing environment profile with `--profile NAME` and a tenant
with `--namespace NAME`. Do not start a new local server for a remote profile.
