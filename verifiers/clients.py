"""Run the SDK examples and two authenticated ticket clients against one real daemon."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
from urllib.request import Request, urlopen
from urllib.error import HTTPError

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from demo import Client, private_daemon, register
from helpdesk.app import provision


@contextmanager
def helpdesk(db, env):
    proc = subprocess.Popen(
        [sys.executable, "examples/helpdesk/app.py", "--port", "0", "--db", db],
        env=env, stdout=subprocess.PIPE, text=True,
    )
    try:
        url = proc.stdout.readline().strip()
        assert url.startswith("http://127.0.0.1:")
        yield url
    finally:
        proc.terminate()
        proc.wait(timeout=10)


def request(url, key, body=None, status=200):
    req = Request(url, None if body is None else json.dumps(body).encode(),
                  {"Authorization": f"Bearer {key}", "Content-Type": "application/json"})
    try:
        response = urlopen(req, timeout=30)
    except HTTPError as error:
        response = error
    with response:
        assert response.status == status, (response.status, status)
        return json.load(response)


def reconnect():
    """Force EOF after one durable event. All SDKs must resume at sequence five."""
    cursors = []

    class Stream(BaseHTTPRequestHandler):
        def do_GET(self):
            cursor = self.path.split("after_sequence=")[-1]
            cursors.append(cursor)
            seq, kind = (5, "turn.started") if cursor == "0" else (8, "turn.completed")
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            event = json.dumps({"sequence": seq, "type": kind, "data": {}})
            self.wfile.write(f"data: {event}\n\n".encode())

    with ThreadingHTTPServer(("127.0.0.1", 0), Stream) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}"
        env = dict(PATH=os.environ["PATH"], AGENTD_URL=url)
        try:
            assert [e["sequence"] for e in Client(url).follow("test", retries=1)] == [5, 8]
            subprocess.run(["sdk/rust/target/debug/examples/session", "--resume-test"],
                           env=env, check=True, timeout=10)
            subprocess.run(["node", "--input-type=module", "-e", """
                import {Client} from './sdk/typescript/dist/index.js';
                import assert from 'node:assert/strict';
                const seen = [];
                for await (const e of new Client(process.env.AGENTD_URL).follow('test', 0, 1)) {
                  seen.push(e.sequence);
                }
                assert.deepEqual(seen, [5, 8]);
            """], env=env, check=True, timeout=10)
            assert cursors == ["0", "5"] * 3, cursors
        finally:
            server.shutdown()
    print("PASS all three clients resume at the last durable event on EOF")


def run():
    reconnect()
    with private_daemon() as (url, key), tempfile.TemporaryDirectory() as temp:
        client = Client(url, key)
        agent = register(client)
        sid = client.create_session(agent)
        assert client.agents() and client.providers()
        client.write_file(sid, "notes.txt", "hello")
        client.write_file(sid, "notes.txt", "updated", replace=True)
        assert client.read_file(sid, "notes.txt")["content"] == "updated"
        client.delete_file(sid, "notes.txt")
        assert client.send(sid, "Monday?")["status"] == "completed"
        with_stream = client.follow(sid, timeout=10)
        try:
            event = next(e for e in with_stream if e["type"] == "turn.completed")
        finally:
            with_stream.close()
        assert event["sequence"] > 0
        env = dict(PATH=os.environ["PATH"], AGENTD_URL=url, AGENTD_API_KEY=key)
        binary = os.getenv("AGENTD_BIN") or ROOT / "target/debug/agentd"
        missing = subprocess.run([binary, "providers", "check", "missing/model"], env=env,
                                 timeout=20, capture_output=True, text=True)
        assert missing.returncode == 1 and "providers list" in missing.stderr, missing.stderr
        assert key not in missing.stderr
        for command in (["node", "sdk/typescript/session.mjs"],
                        ["sdk/rust/target/debug/examples/session"]):
            subprocess.run([*command, "--verify"], env=env, check=True, timeout=45)

        provision(client, "offline")
        north, south = secrets.token_hex(24), secrets.token_hex(24)
        env.update(HELPDESK_NORTH_KEY=north, HELPDESK_SOUTH_KEY=south)
        db = Path(temp) / "tickets.sqlite"
        with helpdesk(db, env) as address:
            request(address + "/tickets", "bad-token", {}, 401)
            ticket = request(address + "/tickets", north, {}, 201)["ticket"]
            path = "/tickets/" + ticket
            request(address + path, north, {"text": ""}, 400)
            reply = request(address + path, north, {"text": "Monday?"})
            assert [m["role"] for m in reply["messages"]] == ["user", "agent"]
        with helpdesk(db, env) as address:
            assert request(address + path, north) == reply
            request(address + path, south, status=404)
            request(address + path, south, {"text": "write"}, 404)
            assert request(address + path, north) == reply
            assert request(address + "/tickets", south, {}, 201)["ticket"] != ticket
        print("PASS all clients, replay, ticket recovery and tenant isolation")


if __name__ == "__main__":
    run()
