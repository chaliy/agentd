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

Put one JSON or YAML file per agent in a folder. The filename is the agent ID.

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

```text
created    helper (revision 1)
```

Each line says `created`, `updated` or `unchanged`. Check that every agent you
expect is listed:

- Only `.json`, `.yaml` and `.yml` files directly in the folder are read.
  A folder with none of them prints nothing and still succeeds.
- An `agent.toml` package folder from Everruns is not read. Move its
  instructions and settings into one JSON or YAML file.

`--prune` also **deletes every agent on the server that has no file**, without
asking. Never use it on an empty or partial folder. List the current agents
with `GET /v1/agents` and confirm with the user first.

A definition can also set `capabilities`, `mcpServers`, `tools` and limits such
as `max_iterations`. See [tools.md](tools.md) and the
[field reference](https://everruns.com/docs/reference/agent-package/).

## Connect a model provider

`model.provider` names a provider key stored on the server.

- With `--dev`, provider keys in the server's environment are registered at
  startup.
- Otherwise store the key as a secret. This reads it from the environment so
  that it never appears in the command line.

```sh
printf '%s' "$OPENAI_API_KEY" |
  jq -Rs '{value: ., bind: {model: "openai"}}' |
  curl -fsS -X PUT "$AGENTD_URL/v1/secrets/openai" \
    -H "Authorization: Bearer $AGENTD_API_KEY" --json @- -o /dev/null
```

For an OpenAI-compatible endpoint, choose your own provider name in
`bind.model` and add `provider_type`, `base_url` and `api`. A key can also be
scoped to one agent or session. The narrowest one wins. The
[API reference](https://agentd.chaliy.name/api/#secrets) has the fields.

Check the provider's current model list before choosing a model ID. agentd
accepts a push without calling the model, so a wrong ID or a missing key only
shows up when a turn runs.

## Change an agent

1. Edit the file and push. Expect `updated` and a higher revision.
2. Test in a **new** session with `agentd run`. Existing sessions keep the
   revision they started with.
3. To go back, push the earlier file from Git.

Deleting an agent with `DELETE /v1/agents/ID` leaves its running sessions on
the revision they already use.
