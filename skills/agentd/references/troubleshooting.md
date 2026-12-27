# Troubleshoot agentd

Work from the outside in: is the server up, was the request accepted, did the
turn finish, and what does the server log say.

```sh
export AGENTD_URL=http://127.0.0.1:7700    # inspect needs this or --url
curl -fsS "$AGENTD_URL/health"
agentd history SESSION_ID                  # what was said
agentd inspect session SESSION_ID          # what it is doing now
agentd inspect shards                      # server health
curl -fsS -H "Authorization: Bearer $AGENTD_API_KEY" \
  "$AGENTD_URL/v1/sessions/SESSION_ID/events?order_desc=true&limit=20"
```

None of these call a model. Remove keys and customer text before sharing the
output.

## A turn failed

The client often sees only "I encountered an error while processing your
request". The cause is in the **server log**. Search it for the session ID and
`Actor turn failed`.

| Log or symptom | Fix |
| --- | --- |
| `host provider openai is not configured` | The server has no key for that provider. Load it and restart a `--dev` server, or [store a secret](agents.md#connect-a-model-provider) |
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
  `POST /v1/sessions/ID/cancel` if the user wants to stop it.

## A request is refused

| Response | Meaning |
| --- | --- |
| `401` | The key is missing or wrong. Send only the secret, without the `app:` prefix |
| `403` on a push | Another key pushed first and owns this install. Use that key, or see `agentd controller --help` |
| `404` with `has no agent` | The agent is not in this namespace. Check `GET /v1/agents` and `AGENTD_URL` |
| `400` on a push | The definition is invalid. The body says why |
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

## A push prints nothing

No JSON or YAML files were found. See [agents.md](agents.md#keep-agents-in-git).

## Still stuck

Search the [issues](https://github.com/chaliy/agentd/issues). If the user wants
to report it, include the version, the platform, the exact command and the log
lines, without secrets.
