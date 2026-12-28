# Use the CLI

The `agentd` binary is both the server and its client. The client commands talk
to `http://127.0.0.1:7700` by default. For another server, set `AGENTD_URL` and
`AGENTD_API_KEY`, or pass `--url` and `--api-key`.

Most of this page needs a release newer than 0.1.2. Check with
`agentd --version`, or [build from source](install.md).

`agentd --help` lists every command and `agentd COMMAND --help` explains one.

## From an empty folder to a reply

Start a [development server](quickstart.md) with `OPENAI_API_KEY` set.
In a second terminal run these commands from a directory where you can
create a new folder. The last command sends one billable prompt.

```bash
agentd providers check openai/gpt-6-luna
agentd init assistant
agentd push assistant
agentd run assistant "Say hello in one sentence."
```

The first command refreshes the vendor catalog without sending a prompt.
A listed model can still have a quota or account restriction. For OpenRouter
use `agentd init assistant --model openrouter/meta/muse-ember-1.1` instead
and check the same provider and model before pushing.

## Write an agent

```bash
agentd init bike-shop --model openai/gpt-6-luna
```

```text
created    bike-shop/agent.toml
created    bike-shop/instructions.md
```

The folder is an [Everruns agent package](https://everruns.com/docs/reference/agent-package/).
Its name is the agent ID.

| File | Holds |
| --- | --- |
| `agent.toml` | Name, model, capabilities, MCP servers and limits |
| `instructions.md` | The system prompt |
| `skills/NAME/SKILL.md` | Optional skills |
| `files/` | Optional files that every session starts with |

Check it, see what a push would change, and push.

```bash
agentd validate bike-shop
agentd diff bike-shop
agentd push bike-shop
```

`agentd capabilities` lists the tools an agent can name in `capabilities`.
agentd accepts packages that also use Everruns platform fields, such as
`channels` and `triggers`, and warns that it does not act on them.

### Keep many agents in one folder

`push`, `validate` and `diff` read a package folder, a single `.json`, `.yaml`,
`.toml`, `.md` or `.zip` file, or a folder of packages and `.json`, `.yaml` and
`.toml` files. A flat file's name is its agent ID.

```bash
agentd push ./agents --prune --dry-run
```

```text
unchanged  helper (revision 3)
updated    bike-shop (revision 2)
deleted    old-helper (revision 1)
```

`--prune` deletes the server's agents that are not in the folder. `--dry-run`
shows the outcome and changes nothing. A push of an unchanged agent keeps its
revision, and running sessions keep the revision they started with.

## Talk to an agent

```bash
agentd run bike-shop "Can I bring my bike on Monday?"
agentd chat bike-shop
agentd chat --session SESSION_ID
```

`run` asks one thing in a new session. `chat` keeps a conversation, and
`--session` continues one. Replies appear as they are generated. Ctrl-C stops
the current answer. A failed answer does not end `chat`.

## Connect a model provider

An agent's model, such as `openai/gpt-6-luna`, starts with the name of a
provider. `serve --dev` creates providers from the keys in its environment. On
another server, store the key and create the provider yourself.

```bash
agentd secrets set openai-key --from-env OPENAI_API_KEY
agentd providers set openai --secret openai-key
agentd providers models openai
```

`secrets set` also reads the value from standard input. It never takes it as an
argument, because other programs can see those. `providers models` asks the
vendor, so it also checks the key. It needs a running executor, which `serve`
includes.

To check a specific model, run `agentd providers check openrouter/meta/muse-ember-1.1`.
The first slash separates the provider and model. Use `--output json`
in scripts. A missing provider, an unavailable catalog or a missing model
returns a nonzero exit status. For a driver without discovery, consult
the vendor and test a short prompt explicitly.

Set `--driver` when the provider's name is not a driver's, and `--base-url` for
an OpenAI-compatible endpoint:

```bash
agentd providers set local --driver openai --secret local-key \
  --base-url http://localhost:8000/v1
```

agentd does not list the models of an endpoint on a private address such as
this one. Agents can still use it.

`agentd providers drivers` lists the drivers and the fields each needs in its
secret. Give several fields by repeating `--from-env FIELD=VARIABLE`.

Give one agent or session its own key. The rest of the provider stays the same.

```bash
agentd providers set-key openai --secret orders-key --agent orders
agentd providers unset-key openai --agent orders
```

`agentd secrets list` shows what uses each secret, never its value. A secret
that a provider uses cannot be deleted. Both commands take `--namespace NAME`.

## Follow a session

```bash
agentd watch SESSION_ID
```

```text
user: Are you open on Saturday?
· lookup_hours
agent: Yes, we're open on Saturday.
✓ turn completed
```

`watch` shows the session so far, then what happens next until Ctrl-C. It
reconnects by itself without missing an event.

| Option | Effect |
| --- | --- |
| `--new` | Skip what already happened |
| `--since EVENT_ID` | Start after one event |
| `--until-idle` | Leave when nothing is left to do. Exit code 1 if the last turn failed |
| `--deltas` | Include text as it is generated |

## Manage a server

```bash
agentd agents list
agentd agents show bike-shop
agentd sessions list --agent bike-shop
agentd sessions send SESSION_ID "And on Sunday?"
agentd sessions cancel SESSION_ID
agentd inspect session SESSION_ID
```

`agents delete` and `sessions delete` cannot be undone. A new server allows
`sessions delete` once its storage format has caught up, about 90 minutes after
its first start. The error says how to do it at once.

## Use it from scripts and coding agents

Every client command takes `--output json` or `--output yaml` (`-o` for short).

```bash
agentd run bike-shop "Are you open on Monday?" -o json
```

```json
{
  "session_id": "session_01a2b930a40f763a9ffe23cf46184a41",
  "status": "completed",
  "text": "We're closed on Monday."
}
```

- Results go to standard output. Progress, server logs and errors go to
  standard error.
- `watch -o json` prints one complete [event](https://everruns.com/docs/event-reference/)
  per line, and `chat -o json` one answer per line.
- A failed command exits with code 1. A wrong flag exits with code 2.
- With JSON output a failure is JSON too:

```json
{
  "error": {
    "code": "provider_misconfigured",
    "hint": "Provider openai is missing or has no working key: ...",
    "message": "turn failed: ...",
    "session_id": "session_01a2b930a40f763a9ffe23cf46184a41"
  }
}
```

`agentd guide` prints a complete guide for coding agents, with every command of
the installed version. `agentd guide agents` prints one part.

Color follows `NO_COLOR` and `CLICOLOR_FORCE`. Use `--color always` or
`--color never` to decide yourself.
