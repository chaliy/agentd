"""Shared, standard-library client for short client-tool sessions."""
import argparse
import json
import os
import secrets
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from contextlib import contextmanager
from pathlib import Path


@contextmanager
def endpoint(replay):
    if not replay:
        yield os.getenv("AGENTD_URL", "http://127.0.0.1:7700").rstrip("/"), os.getenv("AGENTD_API_KEY")
        return

    binary = Path(__file__).resolve().parents[1] / "target/debug/examples/replay"
    if not binary.is_file():
        raise SystemExit("Run cargo build --locked --example replay first")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    key = secrets.token_hex(24)
    with tempfile.TemporaryDirectory() as data:
        child = subprocess.Popen(
            [binary, "serve", "--listen", address, "--data", data],
            env={"AGENTD_API_KEYS": "demo:" + key, "HOME": data, "PATH": os.defpath},
            stdout=subprocess.DEVNULL,
        )
        try:
            url = "http://" + address
            for _ in range(150):
                if child.poll() is not None:
                    raise RuntimeError("replay daemon exited")
                try:
                    Client(url, key).call("GET", "/v1/agents", timeout=2)
                    break
                except (urllib.error.URLError, TimeoutError):
                    time.sleep(0.2)
            else:
                raise TimeoutError("daemon did not start")
            print("agentd ready  |  simulated model  |  real local tools")
            yield url, key
        finally:
            child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


class Client:
    def __init__(self, url, key):
        self.url = url
        self.key = key
        self.after = 0

    def call(self, method, path, body=None, timeout=60):
        request = urllib.request.Request(
            self.url + path, method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"content-type": "application/json"},
        )
        if self.key:
            request.add_header("authorization", f"Bearer {self.key}")
        with urllib.request.urlopen(request, timeout=timeout) as response:
            text = response.read().decode()
        return json.loads(text) if text else None

    def ask(self, text, tools):
        print(f"> {text}")
        self.call("POST", self.path + "/messages", {"text": text})
        ran = []
        deadline = time.monotonic() + 180
        while time.monotonic() < deadline:
            events = self.call("GET", self.path + "/events?order_desc=true&limit=100")["data"]
            for event in sorted(events, key=lambda e: e["sequence"]):
                if event["sequence"] <= self.after:
                    continue
                self.after = event["sequence"]
                if event["type"] == "turn.failed":
                    raise RuntimeError(str(event["data"])[:400])
                if event["type"] == "turn.completed":
                    print("Agent:", event["data"].get("final_answer_preview", ""))
                    return ran
                if event["type"] != "tool.call_requested":
                    continue
                results = []
                for request in event["data"]["tool_calls"]:
                    name, args = request["name"], request["arguments"]
                    print(f"  {name}({json.dumps(args) if args else ''})")
                    tool = tools.get(name)
                    result = tool(**args) if tool else {"error": "unknown tool"}
                    ran.append(name)
                    results.append({"tool_call_id": request["id"], "result": result})
                self.call("POST", self.path + "/tool-results", {"tool_results": results})
            time.sleep(0.2)
        raise TimeoutError("turn did not complete")


@contextmanager
def session(file):
    parser = argparse.ArgumentParser()
    parser.add_argument("--replay", action="store_true", help="start a private simulated provider")
    replay = parser.parse_args().replay
    definition = json.loads(file.read_text())
    name = definition["name"]
    with endpoint(replay) as (url, key):
        client = Client(url, key)
        if replay:
            definition["model"] = {"provider": "replay", "model": name}
        else:
            secret = os.getenv("OPENAI_API_KEY")
            if not secret:
                raise SystemExit("Set OPENAI_API_KEY or use --replay")
            client.call("PUT", "/v1/secrets/openai", {"value": secret, "bind": {"model": "openai"}})
        client.call("PUT", "/v1/agents/" + name, definition)
        sid = client.call("POST", "/v1/sessions", {"agent_id": name})["id"]
        client.path = "/v1/sessions/" + sid
        yield client
