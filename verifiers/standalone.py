#!/usr/bin/env python3
"""Exercise a real install on loopback with a simulated provider and fresh keys."""
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import threading
import time
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request, urlopen

BINARY = Path("target/debug/agentd").resolve()
KEY = secrets.token_hex(24)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


@contextmanager
def server(directory, binary=BINARY, *, key_file=None, active_key=KEY):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    env = {k: v for k, v in os.environ.items() if not k.startswith("AGENTD_")}
    if key_file:
        env["AGENTD_API_KEYS_FILE"] = str(key_file)
    else:
        env["AGENTD_API_KEYS"] = "verifier:" + KEY
    child = subprocess.Popen([binary, "serve", "--listen", address, "--data", directory],
                             env=env)
    try:
        def api(path, method="GET", body=None, key=active_key):
            headers = {"Content-Type": "application/json"}
            if key:
                headers["Authorization"] = "Bearer " + key
            data = json.dumps(body).encode() if body is not None else None
            req = Request("http://" + address + path, data, headers, method=method)
            with urlopen(req, timeout=30) as response:
                text = response.read()
                return json.loads(text) if text else None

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


def refused(code, call, *args):
    """The reason `call` is refused with `code`."""
    try:
        call(*args)
    except HTTPError as error:
        reason = error.read().decode()
        require(error.code == code, f"expected {code}, got {error.code}: {reason}")
        return reason
    raise RuntimeError(f"expected {code}: {args}")


@contextmanager
def vendor():
    """A stand-in for a model vendor's API that keeps the keys it was sent."""
    keys = []

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            self.rfile.read(int(self.headers.get("Content-Length", 0)))
            keys.append(self.headers.get("Authorization", ""))
            self.send_response(401)
            self.end_headers()
            self.wfile.write(b'{"error": {"message": "no"}}')

        def log_message(self, *args):
            pass

    httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    try:
        yield f"http://127.0.0.1:{httpd.server_port}/v1", keys
    finally:
        httpd.shutdown()


def verify_providers(api):
    drivers = {d["id"]: d for d in api("/v1/drivers")["data"]}
    require(drivers["llmsim"]["credentials"] == [] and drivers["openai"]["credentials"],
            f"unexpected drivers {sorted(drivers)}")
    require(len(drivers["mai"]["credentials"]) == 2, "MAI has two kinds of credential")

    api("/v1/namespaces/shop", "PUT", {})
    ns = "/v1/namespaces/shop"
    provider = {"driver": "openai", "secret": "key", "base_url": "https://models.example/v1"}
    refused(400, api, ns + "/providers/main", "PUT", provider)
    api(ns + "/secrets/key", "PUT", {"value": {"api_key": "namespace-secret-value"}})
    refused(400, api, ns + "/providers/main", "PUT", {**provider, "driver": "nope"})
    made = api(ns + "/providers/main", "PUT", provider)
    require(made["secret"] == "key", f"unexpected provider {made}")
    require(api(ns + "/providers/main") == made and api(ns + "/providers")["data"] == [made],
            "provider reads differ from the push")
    require("namespace-secret-value" not in json.dumps(api(ns + "/secrets")), "secret disclosed")
    refused(404, api, "/v1/providers/main")
    require("provider main" in refused(409, api, ns + "/secrets/key", "DELETE"), "409 names no provider")
    print("PASS drivers and namespace providers")

    listed = api(ns + "/providers/main/models")
    require(listed["supported"] is False and listed["data"] == [], f"unexpected models {listed}")
    require(api(ns + "/providers/main/models") == listed, "listing was not kept")
    refused(404, api, ns + "/providers/gone/models")
    print("PASS model listing through an executor")

    agent = {"name": "orders", "instructions": "Answer.", "model": {"provider": "main", "model": "m"}}
    require("warnings" not in api(ns + "/agents/orders", "PUT", agent), "unexpected warning")
    lost = {**agent, "name": "lost", "model": {"provider": "gone", "model": "m"}}
    require("gone" in api(ns + "/agents/lost", "PUT", lost)["warnings"][0], "no warning")

    with vendor() as (url, keys):
        api(ns + "/providers/main", "PUT", {**provider, "base_url": url})

        def ask(session):
            keys.clear()
            api(f"/v1/sessions/{session}/messages?wait=true", "POST", {"text": "ping"})
            require(keys, "the provider was not called")
            return set(keys)

        def create():
            return api(ns + "/sessions", "POST", {"agent_id": "orders"})["id"]

        require(ask(create()) == {"Bearer namespace-secret-value"}, "wrong namespace key")
        api(ns + "/secrets/agent-key", "PUT", {"value": "agent-secret-value"})
        session = create()
        api(f"/v1/sessions/{session}/secrets/own", "PUT", {"value": "session-secret-value"})
        api(f"/v1/sessions/{session}/providers/main", "PUT", {"secret": "own"})
        # The base URL still comes from the provider: the stand-in sees the call.
        require(ask(session) == {"Bearer session-secret-value"}, "wrong session key")
        refused(404, api, ns + "/agents/orders/providers/gone", "PUT", {"secret": "agent-key"})
        refused(400, api, ns + "/agents/orders/providers/main", "PUT", {"secret": "gone"})
        # A second agent, because a namespace's keys are reused for 30 seconds.
        api(ns + "/agents/returns", "PUT", {**agent, "name": "returns"})
        api(ns + "/agents/returns/providers/main", "PUT", {"secret": "agent-key"})
        returns = api(ns + "/sessions", "POST", {"agent_id": "returns"})["id"]
        require(ask(returns) == {"Bearer agent-secret-value"}, "wrong agent key")
        api(ns + "/agents/returns/providers/main", "DELETE")
    api(ns + "/providers/main", "DELETE")
    require(api(ns + "/providers")["data"] == [], "provider not deleted")
    api(ns + "/secrets/key", "DELETE")
    print("PASS session, agent and namespace keys on one provider")


def verify_rotation(binary):
    with tempfile.TemporaryDirectory() as root:
        data = Path(root) / "data"
        file = Path(root) / "keys"
        old, new = secrets.token_hex(24), secrets.token_hex(24)
        file.touch(mode=0o600)
        file.write_text("controller:" + old + "\n")
        command = [binary, "server", "rotate-key", "--file", file, "controller"]
        for retire in (False, True):
            result = subprocess.run(command + (["--retire-old"] if retire else []),
                                    input=new, text=True, capture_output=True, check=True)
            require(all(secret not in result.stdout + result.stderr for secret in (old, new)),
                    "rotation leaked a secret")
            with server(data, binary, key_file=file, active_key=new) as api:
                api("/v1/agents")
                if not retire:
                    api("/v1/agents", key=old)
                else:
                    try:
                        api("/v1/agents", key=old)
                    except HTTPError as error:
                        require(error.code == 401, "old key returned an unexpected error")
                    else:
                        raise RuntimeError("old API key still works after retirement")
        print("PASS API key overlap and retirement after restart")


def verify(directory, binary=BINARY):
    verify_rotation(binary)
    with server(directory, binary) as api:
        for key in (None, "bad" * 12):
            try:
                api("/v1/agents", key=key)
            except HTTPError as error:
                require(error.code == 401, f"unexpected auth response {error.code}")
            else:
                raise RuntimeError("accepted invalid credentials")
        print("PASS missing and incorrect credentials refused")
        verify_providers(api)
        # The shorthand that makes a provider with its secret, and takes it along.
        bind = {"value": "unused", "bind": {"model": "Sim", "provider_type": "llmsim"}}
        api("/v1/secrets/model-key", "PUT", bind)
        require([p["name"] for p in api("/v1/providers")["data"]] == ["sim"], "bound provider not listed")
        api("/v1/secrets/model-key", "DELETE")
        require(api("/v1/providers")["data"] == [], "binding outlived its secret")
        api("/v1/providers/Sim", "PUT", {"driver": "llmsim"})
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
        with tempfile.TemporaryDirectory() as temp:
            refused = subprocess.run([binary, "server", "backup", "--data", directory,
                                      Path(temp) / "copy"], capture_output=True)
            require(refused.returncode != 0 and b"already in use" in refused.stderr,
                    "live backup must respect the server lock")
    # Restore a stopped copy at a new path. The original must remain intact.
    with tempfile.TemporaryDirectory() as destination:
        backup = Path(destination) / "backup"
        copy = Path(destination) / "restored"
        subprocess.run([binary, "server", "backup", "--data", directory, backup], check=True)
        subprocess.run([binary, "server", "restore-local", backup, "--data", copy], check=True)
        require(subprocess.run([binary, "server", "restore-local", backup, "--data", copy],
                               capture_output=True).returncode != 0, "restore overwrote data")
        with server(copy, binary) as restored:
            require("simulated LLM response" in json.dumps(restored(path + "/messages")),
                    "restored copy lost history")
            turn = restored(path + "/messages?wait=true", "POST", {"text": "after restore"})
            require(turn["status"] == "completed", "restored session cannot run")
    with server(directory, binary) as api:
        require(len(api(path + "/messages")["data"]) == 2, "restore wrote to original data")
        require(api("/v1/agents/helper")["revision"] == 1, "lost agent")
        require("simulated LLM response" in json.dumps(api(path + "/messages")), "lost reply")
        print("PASS agent and session history recovered after restart")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as data:
        verify(data, Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else BINARY)
