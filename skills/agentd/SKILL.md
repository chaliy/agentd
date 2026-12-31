---
name: agentd
description: Run AI agents and durable sessions with agentd, a self-hosted agent server with an HTTP API and CLI. Use when the user mentions agentd or wants to install it, define or push an agent, call agents from an app, add tools or MCP, isolate customers, deploy to production or Kubernetes, or debug a failed or stuck agent session.
---

# agentd

agentd is a server that runs AI agents, the way Postgres runs a database.
Start one process, push agent definitions to it, and send messages over HTTP
or the CLI. It calls the model, coordinates tools and keeps every conversation
on disk, so a session continues after the app or the server restarts.

It fits when agents need to outlive a request or a process, or when several
apps share them. The user brings the model keys and decides who may use each
agent. agentd has no user accounts, billing or web console.

## Pick a guide

Read the guide for the task before acting. Skip the others.

| Task | Guide |
| --- | --- |
| Install, start, stop, upgrade or remove a server | [setup.md](references/setup.md) |
| Prove that an install works | [verify.md](references/verify.md) |
| Write or change an agent, choose a model, add provider keys | [agents.md](references/agents.md) |
| Call agents from an application, stream replies, retry safely | [app-integration.md](references/app-integration.md) |
| Give an agent tools, MCP servers, approvals or a sandbox | [tools.md](references/tools.md) |
| Separate customers, limit access, track usage and spending | [multi-tenant.md](references/multi-tenant.md) |
| Authentication, TLS, S3, Kubernetes, monitoring, restore | [production.md](references/production.md) |
| Find out why a turn failed, hangs or is refused | [troubleshooting.md](references/troubleshooting.md) |

To compile a provider or a native Rust tool into the server, follow
[the assistant example](https://github.com/everruns/agentd/blob/main/examples/agentd-assistant/README.md).

## Choose a command

Use `agentd --help` to check the installed version’s commands. Run `agentd serve`
for a standalone server. Call `agentd push`, `run`, `chat` and `doctor` directly.
On current builds, `agentd service` starts individual roles (gateway, shard,
executor or fsd). `agentd admin` handles maintenance. Check `agentd usage --help`
before scripting it. Current builds report model usage and put CPU and
memory under `agentd admin resources`. On 0.1.2 use `node` for a shard
replica and omit the group prefix on existing operations.

## Concepts

- **Agent**: a named definition with instructions, a model and tools.
- **Revision**: a version of that definition. Pushing a change creates a new
  one. Pushing the same definition again changes nothing.
- **Session**: one conversation. It keeps the agent revision it started with.
  The app stores the session ID.
- **Turn**: the work started by one message, including model and tool calls.
- **Event**: one recorded step of a turn, such as `turn.completed`.
- **Provider**: the model vendor an agent names. It has a driver, optional
  settings such as a base URL, and the secret that holds its key.
- **Secret**: a stored credential. Its value can be replaced, never read back.
- **Namespace**: an isolated set of agents, secrets and sessions, usually one
  per customer. Short API paths and the CLI use the `default` namespace.

## The basic loop

Load a provider key such as `OPENAI_API_KEY` into the server's terminal from
the user's secret manager, then start the server.

```sh
agentd serve --dev --data ./agentd-data
```

In a second terminal, push an agent and talk to it.

```sh
agentd push helper --model openai/gpt-6-luna --instructions "Answer briefly."
agentd run helper "What can you do?"   # one prompt in a new session
agentd chat helper                     # a conversation, prints its session ID
agentd chat --session SESSION_ID       # continue it
agentd watch SESSION_ID                # follow it live from another terminal
agentd history SESSION_ID              # saved messages, no model call
```

For anything beyond one line of instructions, keep the agent as files. See
[agents.md](references/agents.md).

```sh
agentd init bike-shop                  # writes agent.toml and instructions.md
agentd validate bike-shop              # checks it without a server
agentd push bike-shop
```

The CLI talks to `http://127.0.0.1:7700`. Set `AGENTD_URL` and
`AGENTD_API_KEY` for another server.

`init`, `validate`, `watch`, `chat --session` and the output options below need a
release newer than 0.1.2. On an older one, use the [HTTP API](https://agentd.everruns.com/api/).

## Read the output from a program

Add `-o json` to any command (`-o yaml` works too). Results go to stdout.
Progress, logs and errors go to stderr.

```sh
agentd run helper "What can you do?" -o json
```

```json
{
  "session_id": "session_01a2b930a40f763a9ffe23cf46184a41",
  "status": "completed",
  "text": "I answer questions."
}
```

`watch` and `chat` print one JSON object per line. A failed command exits with
code 1 and prints `{"error": {"code", "message", "hint", "session_id"}}` to
stderr. Do what `hint` says before trying anything else. `agentd guide` prints
these guides and every command of the installed version.

## Rules for every task

- **Look before you install or start.** Reuse a healthy server. Leave data
  directories, volumes, keys and unrelated processes alone.
- **Trust the installed version.** Check `agentd --version` and
  `agentd COMMAND --help`, or `agentd guide commands`, before relying on a flag
  from memory.
- **Keep `--dev` on a private machine.** It accepts anonymous requests and
  imports provider keys from the shell.
- **Keep keys out of the chat, logs and Git.** Pass them through the
  environment or a secret manager and never print them.
- **Ask before spending or deleting.** Live turns cost money. `push --prune`,
  `agents delete`, `sessions delete`, `k8s destroy` and removing a data
  directory cannot be undone.
- **Start a new session to test a changed agent.** Existing sessions keep the
  old revision.
- **Check the turn status.** Over HTTP a failed turn still returns 200 with
  `"status": "failed"`. The CLI exits with code 1.
- **Read history before resending.** After a timeout the turn may still be
  running or already done.
- **Finish with evidence.** Report the version, the endpoint, the agent
  revision and a session that completed. Say which replies were simulated.

## References

**agentd**

- [Documentation](https://agentd.everruns.com/), with an index for agents in
  [llms.txt](https://agentd.everruns.com/llms.txt) and everything on one page in
  [llms-full.txt](https://agentd.everruns.com/llms-full.txt)
- [Quickstart](https://agentd.everruns.com/quickstart/),
  [calling it from an app](https://agentd.everruns.com/app/) and
  [sessions and events](https://agentd.everruns.com/sessions/)
- [HTTP API](https://agentd.everruns.com/api/) and
  [OpenAPI 3.1 spec](https://agentd.everruns.com/openapi.json)
- [Architecture](https://agentd.everruns.com/architecture/) and
  [guarantees](https://agentd.everruns.com/operations/)
- [Examples](https://github.com/everruns/agentd/tree/main/examples) and the
  [Python SDK](https://github.com/everruns/agentd/tree/main/sdk/python)
- [Source and issues](https://github.com/everruns/agentd) and
  [releases](https://github.com/everruns/agentd/releases). The same docs are in
  [docs/](https://github.com/everruns/agentd/tree/main/docs) if the site is
  unreachable.

**Everruns**, the open source project agentd is built on

- [Agent definition reference](https://everruns.com/docs/reference/agent-package/),
  the format agentd accepts
- [Built-in capabilities](https://everruns.com/docs/built-ins/) and the
  [event reference](https://everruns.com/docs/event-reference/)
- [Durable execution](https://everruns.com/docs/explanation/durable-execution/)
- [Everruns docs](https://everruns.com/docs/), their
  [llms.txt](https://everruns.com/docs/llms.txt) and the
  [source](https://github.com/everruns/everruns)
- [Everruns skill](https://github.com/everruns/everruns/tree/main/skills/everruns),
  for the full platform with a UI, channels and schedules. Its `everruns`
  commands do not work against agentd.

**Formats and protocols**

- [Model Context Protocol](https://modelcontextprotocol.io/)
- [Agent Skills](https://agentskills.io/)
