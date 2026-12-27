#!/usr/bin/env python3
"""Check a local agentd with one simulated turn. Needs no model key."""
import json
import os
import uuid
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    """Never forward the API key to another address."""

    def redirect_request(self, *args):
        return None


BASE = os.getenv("AGENTD_URL", "http://127.0.0.1:7700").rstrip("/")
KEY = os.getenv("AGENTD_API_KEY")
HTTP = build_opener(ProxyHandler({}), NoRedirect())


def call(method, path, body=None):
    headers = {"Content-Type": "application/json"}
    if KEY:
        headers["Authorization"] = "Bearer " + KEY
    data = None if body is None else json.dumps(body).encode()
    request = Request(BASE + path, data=data, headers=headers, method=method)
    with HTTP.open(request, timeout=60) as response:
        return json.loads(response.read() or b"{}")


def main():
    if urlsplit(BASE).hostname not in ("127.0.0.1", "localhost", "::1"):
        raise SystemExit("This check writes test data, so AGENTD_URL must be a loopback address")
    name = "setup-" + uuid.uuid4().hex[:12]
    try:
        call("PUT", f"/v1/secrets/{name}", {
            "value": "unused", "bind": {"model": name, "provider_type": "llmsim"},
        })
        call("PUT", f"/v1/agents/{name}", {
            "name": name, "instructions": "Answer briefly.",
            "model": {"provider": name, "model": "llmsim-default"},
        })
        session = call("POST", "/v1/sessions", {"agent_id": name})["id"]
        path = f"/v1/sessions/{session}/messages"
        turn = call("POST", path + "?wait=true", {"text": "Setup check"})
        messages = call("GET", path)["data"]
        asked = any(m["role"] == "user" and m["content"][0].get("text") == "Setup check"
                    for m in messages)
        answered = any(m["role"] == "agent" and m["content"] for m in messages)
        if turn["status"] != "completed" or not asked or not answered:
            raise SystemExit("Setup verification failed")
    finally:
        for kind in ("agents", "secrets"):
            try:
                call("DELETE", f"/v1/{kind}/{name}")
            except OSError as error:
                print(f"Could not remove test {kind[:-1]} {name}: {error}")
    print("Verified simulated session", session)


if __name__ == "__main__":
    main()
