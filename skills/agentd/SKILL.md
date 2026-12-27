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
[Custom Rust binary](https://agentd.chaliy.name/examples/custom-binary/).

## Concepts

- **Agent**: a named definition with instructions, a model and tools.
- **Revision**: a version of that definition. Pushing a change creates a new
  one. Pushing the same definition again changes nothing.
- **Session**: one conversation. It keeps the agent revision it started with.
  The app stores the session ID.
- **Turn**: the work started by one message, including model and tool calls.
- **Event**: one recorded step of a turn, such as `turn.completed`.
- **Secret**: a provider key, bound to the provider name that agents reference.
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
agentd history SESSION_ID              # saved messages, no model call
```

The CLI talks to `http://127.0.0.1:7700`. Set `AGENTD_URL` and
`AGENTD_API_KEY` for another server.

## Rules for every task

- **Look before you install or start.** Reuse a healthy server. Leave data
  directories, volumes, keys and unrelated processes alone.
- **Trust the installed version.** Check `agentd --version` and
  `agentd COMMAND --help` before relying on a flag from memory.
- **Keep `--dev` on a private machine.** It accepts anonymous requests and
  imports provider keys from the shell.
- **Keep keys out of the chat, logs and Git.** Pass them through the
  environment or a secret manager and never print them.
- **Ask before spending or deleting.** Live turns cost money. `push --prune`,
  `k8s destroy` and removing a data directory cannot be undone.
- **Start a new session to test a changed agent.** Existing sessions keep the
  old revision.
- **Check the turn status.** A failed turn still returns HTTP 200 with
  `"status": "failed"`.
- **Read history before resending.** After a timeout the turn may still be
  running or already done.
- **Finish with evidence.** Report the version, the endpoint, the agent
  revision and a session that completed. Say which replies were simulated.

## References

**agentd**

- [Documentation](https://agentd.chaliy.name/), with an index for agents in
  [llms.txt](https://agentd.chaliy.name/llms.txt) and everything on one page in
  [llms-full.txt](https://agentd.chaliy.name/llms-full.txt)
- [Quickstart](https://agentd.chaliy.name/quickstart/),
  [HTTP quickstart](https://agentd.chaliy.name/quickstart-http/) and
  [concepts](https://agentd.chaliy.name/concepts/)
- [HTTP API](https://agentd.chaliy.name/api/) and
  [OpenAPI 3.1 spec](https://agentd.chaliy.name/openapi.json)
- [Architecture](https://agentd.chaliy.name/architecture/) and
  [guarantees](https://agentd.chaliy.name/operations/)
- [Examples](https://agentd.chaliy.name/examples/) and the
  [Python SDK](https://github.com/chaliy/agentd/tree/main/sdk/python)
- [Source and issues](https://github.com/chaliy/agentd) and
  [releases](https://github.com/chaliy/agentd/releases). The same docs are in
  [docs/](https://github.com/chaliy/agentd/tree/main/docs) if the site is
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
