#!/usr/bin/env python3
"""Exercise a real install on loopback with a simulated provider and fresh keys."""
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

BINARY = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/agentd").resolve()
KEY = secrets.token_hex(24)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


@contextmanager
def server(directory):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    env = {k: v for k, v in os.environ.items() if not k.startswith("AGENTD_")}
    env["AGENTD_API_KEYS"] = "verifier:" + KEY
    child = subprocess.Popen([BINARY, "serve", "--listen", address, "--data", directory],
                             env=env)
    try:
        def api(path, method="GET", body=None, key=KEY):
            headers = {"Content-Type": "application/json"}
            if key:
                headers["Authorization"] = "Bearer " + key
            data = json.dumps(body).encode() if body is not None else None
            req = Request("http://" + address + path, data, headers, method=method)
            with urlopen(req, timeout=30) as response:
                return json.load(response)

        for _ in range(150):
            require(child.poll() is None, "daemon exited before readiness")
            try:
                api("/v1/agents")
                break
            except HTTPError as error:
                if error.code < 500:
                    raise
            except URLError:
                pass
            time.sleep(0.2)
        else:
            raise RuntimeError("gateway did not become ready")
        yield api
    finally:
        child.terminate()
        try:
            child.wait(timeout=20)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
            raise


def verify(directory):
    with server(directory) as api:
        for key in (None, "bad" * 12):
            try:
                api("/v1/agents", key=key)
            except HTTPError as error:
                require(error.code == 401, f"unexpected auth response {error.code}")
            else:
                raise RuntimeError("accepted invalid credentials")
        print("PASS missing and incorrect credentials refused")
        api("/v1/secrets/model-key", "PUT",
            {"value": "unused", "bind": {"model": "Sim", "provider_type": "llmsim"}})
        agent = {"name": "helper", "instructions": "Answer.",
                 "model": {"provider": "Sim", "model": "llmsim-default"}}
        require(api("/v1/agents/helper", "PUT", agent)["revision"] == 1, "initial revision")
        require(api("/v1/agents/helper", "PUT", agent)["changed"] is False, "duplicate push")
        session = api("/v1/sessions", "POST", {"agent_id": "helper", "labels": {"org": "smoke"}})
        path = "/v1/sessions/" + session["id"]
        reply = api(path + "/messages?wait=true", "POST", {"text": "ping"})
        require(reply["status"] == "completed" and "simulated LLM response" in json.dumps(reply),
                f"turn did not complete: {reply}")
        print("PASS idempotent push and simulated turn")
        cursor = ""
        for _ in range(10):
            query = urlencode({"label": "org=smoke", "wait": 3, "after": cursor})
            page = api("/v1/stream?" + query)
            if any(record["type"] == "Usage" for record in page["data"]):
                break
            cursor = page["cursor"]
        else:
            raise RuntimeError("no usage record on filtered stream")
        print("PASS usage stream")
    with server(directory) as api:
        require(api("/v1/agents/helper")["revision"] == 1, "lost agent")
        require("simulated LLM response" in json.dumps(api(path + "/messages")), "lost reply")
        print("PASS agent and session history recovered after restart")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as data:
        verify(data)
