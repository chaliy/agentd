# CLI

The `agentd` binary is the server and its client. `agentd --help` lists every
command and `agentd COMMAND --help` explains one.

The client talks to `http://127.0.0.1:7700`. For another server:

```bash
export AGENTD_URL=https://agentd.example.com
export AGENTD_API_KEY=...
```

`--url` and `--api-key` do the same for one command.

## Commands

| Command | Does |
| --- | --- |
| `serve` | Run a server. `--dev` is for your own machine |
| `init`, `validate`, `diff`, `push` | [Write and publish agents](agents.md) |
| `agents list`, `show`, `delete` | Manage the agents on a server |
| `run AGENT PROMPT` | Ask one thing in a new session |
| `chat AGENT`, `chat --session ID` | Start or continue a conversation |
| `history ID` | Print the saved messages |
| `watch ID` | [Follow a session](#follow-a-session) |
| `sessions list`, `send`, `cancel`, `delete` | [Manage sessions](sessions.md) |
| `providers`, `secrets` | [Connect models](models.md) |
| `capabilities` | List the built-in tools an agent can name |
| `inspect shards`, `inspect session ID` | Look inside a running server |
| `k8s` | [Run agentd on Kubernetes](kubernetes.md) |
| `store-check`, `restore` | [Back up and restore](operations.md) |
| `guide` | Print a complete guide for coding agents |

## Follow a session

`agentd watch SESSION_ID` shows the session so far, then what happens next until
Ctrl-C. It reconnects by itself without missing an event.

| Option | Effect |
| --- | --- |
| `--new` | Skip what already happened |
| `--since EVENT_ID` | Start after one event |
| `--until-idle` | Leave when nothing is left to do. Exit code 1 if the last turn failed |
| `--deltas` | Include text as it is generated |

## Use it in scripts

Use `-` to read the prompt from standard input, and `-o json` or `-o yaml` to get
data.

```bash
echo "Are you open on Monday?" | agentd run bike-shop - -o json
```

```json
{
  "session_id": "session_01a2b930a40f763a9ffe23cf46184a41",
  "status": "completed",
  "text": "We're closed on Monday."
}
```

- Results go to standard output. Progress, logs and errors go to standard error.
- `watch -o json` prints one [event](https://everruns.com/docs/event-reference/)
  per line, and `chat -o json` one answer per line.
- A failed command exits with code 1, a wrong flag with code 2.
- With `-o json` a failure is JSON too:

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

Color follows `NO_COLOR` and `CLICOLOR_FORCE`, or `--color always` and
`--color never`.
