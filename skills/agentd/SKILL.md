---
name: agentd
description: Install, start and verify a local agentd server. Use when the user wants to set up agentd, check an existing install or run their first agent locally.
---

# Set up agentd

Install the standalone agent runtime from [chaliy/agentd](https://github.com/chaliy/agentd).
The goal is a working local endpoint, persistent storage and a verified session.
Use the machine the user intends to run it on. If you only have a remote
sandbox, say where the server would run before treating it as a local install.

## Inspect first

1. Check the OS and architecture with `uname -sm`. Look for `agentd --version`,
   Homebrew, Docker and an existing listener on port 7700.
2. Check `curl -fsS --max-time 3 http://127.0.0.1:7700/health`. If an existing
   agentd is healthy, reuse it. Verify its identity with a read of
   `GET /v1/agents` using the user's configured authorization if required.
   Avoid writing test data to an existing install without permission.
3. Leave unrelated processes, existing volumes, keys and data directories
   intact. Resolve port conflicts before starting another server.

## Install once

Follow the [install guide](https://github.com/chaliy/agentd/blob/main/docs/install.md)
for supported platforms, checksums and fallback commands. Respect an explicit
method preference. Otherwise use an existing binary first, then Homebrew on
supported systems, then Docker if available. For a native release, verify its
archive against the matching release's SHA256SUMS before extraction.

For Homebrew on Apple Silicon or supported Linux hosts use these commands.

```sh
brew tap chaliy/agentd https://github.com/chaliy/agentd.git
brew install chaliy/agentd/agentd
agentd --version
```

On a private single-user machine, start a fresh native install in a managed
terminal that stays running. Choose an unused persistent directory. Development
mode allows anonymous local requests, so exclude inherited credentials.

```sh
umask 077
env -i HOME="$HOME" PATH="$PATH" agentd serve --dev --data "$HOME/agentd-data"
```

For Docker follow the guide's loopback port binding, named volume and random
API key. Preserve the key in a user-controlled secret store for subsequent
requests. Never print keys, paste them into chat or commit them. On shared
machines use authentication. Avoid public listeners and production deployment.

## Verify and hand off

- Wait for `GET /health` to return `ok`. If startup fails, inspect the process
  and logs, redacting secrets. Check the port and data directory permissions.
- On a fresh install, run this Python 3 check in a second terminal. Use the
  same Docker shell that holds `AGENTD_API_KEY`, or unset that variable for
  a local development server. This creates a simulated agent and session.
  It needs no model key. Report success only if both messages are saved.

```python
import json
import os
import uuid
from urllib.request import Request, build_opener, ProxyHandler, HTTPRedirectHandler


class LocalOnly(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


http = build_opener(ProxyHandler({}), LocalOnly())
base = "http://127.0.0.1:7700"
headers = {"Content-Type": "application/json"}
if os.getenv("AGENTD_API_KEY"):
    headers["Authorization"] = "Bearer " + os.environ["AGENTD_API_KEY"]


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = Request(base + path, data=data, headers=headers, method=method)
    with http.open(req, timeout=60) as response:
        return json.loads(response.read() or b"{}")


name = "setup-" + uuid.uuid4().hex[:12]
call("PUT", "/v1/secrets/" + name, {
    "value": "unused", "bind": {"model": name, "provider_type": "llmsim"}
})
call("PUT", "/v1/agents/" + name, {
    "name": name, "instructions": "Answer briefly.",
    "model": {"provider": name, "model": "llmsim-default"}
})
sid = call("POST", "/v1/sessions", {"agent_id": name})["id"]
path = "/v1/sessions/" + sid + "/messages"
turn = call("POST", path + "?wait=true", {"text": "Setup check"})
messages = call("GET", path)["data"]
if turn["status"] != "completed" or not any(
    m["role"] == "user" and m["content"][0].get("text") == "Setup check"
    for m in messages
) or not any(m["role"] == "agent" and m["content"] for m in messages):
    raise SystemExit("Setup verification failed")
print("Verified simulated session", sid)
```

- Only make live calls when requested. Use the selected provider and key
  from the user's secret manager. For a smoke test send one short question,
  with no tools or retry loop. Stop on quota or authentication errors.
- Report the installed version, endpoint, storage location, checks actually
  completed and any remaining blocker. Give stop and restart commands using
  the same data location. Link the [first agent guide](https://agentd.chaliy.name/quickstart/).
