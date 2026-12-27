#!/usr/bin/env python3
"""A bounded loopback load test. This does not satisfy the replicated fleet gate."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
from threading import local
import time


@contextmanager
def server(binary, directory):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    key = secrets.token_hex(24)
    env = {"HOME": directory, "PATH": os.defpath, "AGENTD_API_KEYS": "test:" + key}
    client = local()

    def call(method, path, body=None):
        if not hasattr(client, "http"):
            client.http = HTTPConnection("127.0.0.1", port, timeout=90)
        headers = {"Authorization": "Bearer " + key, "Content-Type": "application/json"}
        client.http.request(method, path, None if body is None else json.dumps(body), headers)
        response = client.http.getresponse()
        data = response.read()
        if response.status // 100 != 2:
            raise RuntimeError(f"{method} {path} returned {response.status}: {data[:200]!r}")
        return json.loads(data) if data else None

    process = subprocess.Popen(
        [binary, "serve", "--listen", f"127.0.0.1:{port}", "--data", directory,
         "--slots", "64", "--memory-budget-mb", "8192"], env=env, stdout=subprocess.DEVNULL,
    )
    try:
        deadline = time.monotonic() + 240
        while True:
            if process.poll() is not None or time.monotonic() > deadline:
                raise RuntimeError("agentd failed to start")
            try:
                call("GET", "/v1/agents")
                break
            except (ConnectionError, RuntimeError):
                client.http.close()
                time.sleep(0.25)
        yield call, process.pid
    finally:
        process.terminate()
        try:
            process.wait(timeout=60)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
            raise


def verify(binary, count):
    report = {"version": subprocess.check_output([binary, "--version"], text=True).strip(),
              "target": count, "workers": 48, "model": "llmsim", "nodes": 1, "memory_budget_mib": 8192, "slots": 64}
    print("START", json.dumps(report), flush=True)
    with tempfile.TemporaryDirectory() as directory:
        sessions = {}
        with server(binary, directory) as (call, pid):
            call("PUT", "/v1/secrets/sim",
                 {"value": "unused", "bind": {"model": "Sim", "provider_type": "llmsim"}})
            call("PUT", "/v1/agents/check", {"name": "check", "instructions": "Reply briefly.",
                                           "model": {"provider": "Sim", "model": "llmsim-default"}})

            def turn(index):
                sid = call("POST", "/v1/sessions", {"agent_id": "check"})["id"]
                prompt = f"probe {index}"
                reply = call("POST", f"/v1/sessions/{sid}/messages?wait=true", {"text": prompt})
                if reply["status"] != "completed":
                    raise RuntimeError(f"turn {index} returned {reply['status']}")
                return sid, prompt

            start = time.monotonic()
            with ThreadPoolExecutor(report["workers"]) as pool:
                for offset in range(0, count, 500):
                    for sid, prompt in pool.map(turn, range(offset, min(offset + 500, count))):
                        if sid in sessions:
                            raise RuntimeError("duplicate session id")
                        sessions[sid] = prompt
                    if len(sessions) % 5000 == 0 or len(sessions) == count:
                        print("completed", len(sessions), "seconds", round(time.monotonic() - start, 2), flush=True)
            report["create_and_turn_seconds"] = round(time.monotonic() - start, 3)
            report["completed"] = len(sessions)
            status = Path(f"/proc/{pid}/status")
            if status.exists():
                report["load_peak_rss_kib"] = int(status.read_text().split("VmHWM:")[1].split()[0])

        start = time.monotonic()
        with server(binary, directory) as (read, _):
            report["restart_seconds"] = round(time.monotonic() - start, 3)

            def check(item):
                sid, prompt = item
                history = read("GET", f"/v1/sessions/{sid}/messages")["data"]
                if len(history) != 2 or [m["role"] for m in history] != ["user", "agent"]:
                    raise RuntimeError(f"unexpected history for {sid}")
                if history[0]["content"][0]["text"] != prompt or not any(
                    "simulated LLM response" in part.get("text", "") for part in history[1]["content"]
                ):
                    raise RuntimeError(f"wrong transcript for {sid}")
                return 1

            items = list(sessions.items())
            restored = 0
            with ThreadPoolExecutor(report["workers"]) as pool:
                for offset in range(0, count, 500):
                    restored += sum(pool.map(check, items[offset:offset + 500]))
                    if restored % 5000 == 0 or restored == count:
                        print("verified", restored, flush=True)
            report["histories_verified"] = restored
            report["restart_and_read_seconds"] = round(time.monotonic() - start, 3)
        if restored != count or len(sessions) != count:
            raise RuntimeError("driver totals differ")
    print("RESULT", json.dumps(report))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--sessions", type=int, default=100)
    args = parser.parse_args()
    if not 1 <= args.sessions <= 75000:
        parser.error("choose between 1 and 75000 sessions")
    verify(args.binary.resolve(), args.sessions)
