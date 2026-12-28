"""Shared, standard-library client for short client-tool sessions."""
import argparse
import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.error
from contextlib import contextmanager
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "sdk/python"))
from agentd import Client
from providers import configure, options


@contextmanager
def endpoint(replay):
    if not replay:
        yield os.getenv("AGENTD_URL", "http://127.0.0.1:7700").rstrip("/"), os.getenv("AGENTD_API_KEY")
        return

    with private_daemon(ROOT / "target/debug/examples/replay") as address:
        yield address


def _daemon_env(data, key):
    # Keep the host's network path without inheriting provider or Doppler keys.
    network = ("HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "SSL_CERT_FILE", "SSL_CERT_DIR")
    env = {name: os.environ[name] for name in network if name in os.environ}
    env.update(AGENTD_API_KEYS="demo:" + key, HOME=data, PATH=os.defpath, RUST_LOG="warn")
    return env


@contextmanager
def private_daemon(binary=None):
    binary = Path(binary or os.getenv("AGENTD_BIN") or shutil.which("agentd") or ROOT / "target/debug/agentd")
    if not binary.is_file():
        raise SystemExit(f"Missing {binary}. Build agentd or the replay example first")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    key = secrets.token_hex(24)
    with tempfile.TemporaryDirectory() as data:
        child = subprocess.Popen(
            [binary, "serve", "--listen", address, "--data", data],
            env=_daemon_env(data, key),
            stdout=subprocess.DEVNULL,
        )
        try:
            url = "http://" + address
            for _ in range(150):
                if child.poll() is not None:
                    raise RuntimeError("daemon exited")
                try:
                    Client(url, key).call("GET", "/v1/agents", timeout=2)
                    break
                except (urllib.error.URLError, TimeoutError):
                    time.sleep(0.2)
            else:
                raise TimeoutError("daemon did not start")
            print(f"{binary.name} serve ready at {url}")
            yield url, key
        finally:
            child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


def read_package(folder):
    """Read the manifest and instructions for the two asset-free demos."""
    definition = tomllib.loads((folder / "agent.toml").read_text())
    definition["instructions"] = (folder / "instructions.md").read_text()
    return definition


class ToolSession(Client):
    def start(self, definition):
        self.push(definition)
        self.path = "/v1/sessions/" + self.create_session(definition["name"])
        self.after = 0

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
                self.tool_results(self.path.split("/")[-1], results)
            time.sleep(0.2)
        raise TimeoutError("turn did not complete")


@contextmanager
def session(file):
    parser = argparse.ArgumentParser()
    options(parser, "--replay")
    parser.set_defaults(provider="openai")
    provider = parser.parse_args().provider
    definition = read_package(file) if file.is_dir() else json.loads(file.read_text())
    name = definition["name"]
    with endpoint(provider is None) as (url, key):
        client = ToolSession(url, key)
        if provider:
            configure(client, definition, provider)
        else:
            definition["model"] = {"provider": "replay", "model": name}
        client.start(definition)
        yield client
