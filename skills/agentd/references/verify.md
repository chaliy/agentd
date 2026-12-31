# Verify an install

Start with the check that changes nothing. Run the full check on a fresh
install, or on an existing one when the user agrees to test data.

## Quick check

```sh
curl -fsS http://127.0.0.1:7700/health
```

Expect `ok`. This shows the server is up, not that agents work. If it does not
answer, see [troubleshooting.md](troubleshooting.md).

## Full check without a model key

[verify.py](../scripts/verify.py) needs Python 3 and nothing else. It pushes a
temporary agent with a simulated model, runs one turn, reads the saved messages
back and removes the agent. The test session stays. Run it from this skill's
directory.

```sh
python3 scripts/verify.py
```

If you only have the skill's web page, download the script, read it, and run it.

```sh
curl -fsSLO https://raw.githubusercontent.com/everruns/agentd/main/skills/agentd/scripts/verify.py
python3 verify.py
```

It reads `AGENTD_URL` and `AGENTD_API_KEY`, and only accepts a loopback URL.
Expect `Verified simulated session session_...`. On a server with several API
keys, use the application's own key: the first key that pushes becomes the
only one allowed to push.

## Check that sessions survive a restart

Stop the server, start it with the same data directory, then read the session
that the script printed.

```sh
agentd history SESSION_ID
```

## Check a real model

Only do this when the user asks, because it costs money. Send one short
question to an agent that uses their provider.

```sh
agentd run AGENT "Reply with one word."
```

It exits with code 1 and says why when the turn fails.

Stop on an authentication or quota error instead of retrying.

## Report

Give the user the version, the endpoint, the data location, which checks passed
and whether the reply was simulated. Include the commands to stop and restart
with the same data.
