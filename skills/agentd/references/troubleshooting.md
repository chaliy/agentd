# Troubleshoot agentd

Work from the outside in: is the server up, was the request accepted, did the
turn finish, and what does the server log say.

```sh
curl -fsS http://127.0.0.1:7700/health
agentd sessions list                       # find the session
agentd watch SESSION_ID --until-idle       # what happened, step by step
agentd watch SESSION_ID --until-idle -o json   # every event, complete
agentd inspect session SESSION_ID          # where it runs and what it is doing
agentd inspect shards                      # server health
```

Set `AGENTD_URL` and `AGENTD_API_KEY` for a server other than the local one.
Errors have a `code` and often a `hint` that says what to do. Follow the hint
first.
None of these call a model. Remove keys and customer text before sharing the
output.

## A turn failed

The turn's `error_code` and message say why when the cause is safe to show. The
full cause is in the **server log**, which goes to stderr. Search it for the
session ID and `Actor turn failed`.

| Code, log or symptom | Fix |
| --- | --- |
| `provider_misconfigured` | The provider does not exist or its key does not work. Load the key and restart a `--dev` server, or [create the provider](agents.md#connect-a-model-provider). `agentd providers models PROVIDER` checks it. Then send the message again: a new provider works at once (0.1.2 needs up to 30 seconds) |
| The provider reports an authentication or quota error | Replace the key or fix the account. Do not retry in a loop |
| The provider does not know the model | Check the provider's model list and push the corrected agent |
| It worked before a restart | The server started without the provider key in its environment |
| The change to the agent has no effect | The session keeps its old revision. Start a new one |

## A turn does not finish

Look at the last event.

- **`tool.call_requested`**: the app has to return a result. If it is also
  waiting with `wait=true`, neither side can continue. See
  [tools.md](tools.md#client-side-tools).
- **An approval request**: someone has to
  [answer it](tools.md#approvals).
- **Only `input.message`**: the turn has not started. The namespace may be
  closed or at its turn limit, or the server may be overloaded.
- **A model or tool started**: it may just be slow. Cancel with
  `agentd sessions cancel SESSION_ID` if the user wants to stop it.

## A request is refused

The body has a stable `code`, a `detail` and sometimes a `hint`. The CLI prints
the same reason.

| Response | Meaning |
| --- | --- |
| `401` | The key is missing or wrong. Send only the secret, without the `app:` prefix |
| `403` on a push | Another key pushed first and owns this install. Use that key, or see `agentd admin controller --help` |
| `404` with `has no agent` | The agent is not in this namespace. Check `agentd agents list` and `AGENTD_URL` |
| `400` with `invalid_agent` | The definition is invalid. `detail` says why. `agentd validate PATH` finds the same problems without a server |
| `409` with `not waiting for an answer` | The turn already moved on. Read the events again |
| `410` | The stream cursor has expired |
| `429` | Overloaded. Wait for `Retry-After`, then check memory |

## The server does not start

- `an install needs credentials`: set an API key, or use `--dev` on loopback.
- `--dev serves without auth, so only on a loopback address`: listen on
  `127.0.0.1`, or configure keys and drop `--dev`.
- The port is in use: find the process. It may be a healthy agentd to reuse.
- A corrupt log is reported: do not delete files to force a start. Follow
  [Restore](production.md#restore).

## A push finds no agents

`no_agents` means that the folder holds neither an `agent.toml` nor agent files.
See [agents.md](agents.md#keep-agents-in-git).

## Still stuck

Search the [issues](https://github.com/everruns/agentd/issues). If the user wants
to report it, include the version, the platform, the exact command and the log
lines, without secrets.

## Example network failures

When outbound HTTPS requires a trusted proxy, keep TLS checks enabled.
The packaged Claude demo supports `--provider anthropic --anthropic-compat`
for Anthropic's Chat Completions endpoint. The Daytona client accepts
`--daytona-proxy` to use the host's HTTPS_PROXY. Both live examples can
incur charges. Confirm the selected provider and avoid retrying uncertain
turns or creating duplicate sandboxes.
