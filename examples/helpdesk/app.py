"""A local ticket API. The authenticated customer's identity selects the namespace."""
import argparse
import hmac
import json
import os
from pathlib import Path
import re
import secrets
import sqlite3
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.error import HTTPError, URLError

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from client import Client
from providers import PROVIDERS, read_key

CUSTOMERS = ("north", "south")


def provision(client, provider):
    """Explicit setup for a dedicated development installation."""
    if provider == "offline":
        driver, model, key = "llmsim", "llmsim-default", None
    else:
        driver, variable, override, default = PROVIDERS[provider]
        key, model = read_key(variable), os.getenv(override) or default
    for customer in CUSTOMERS:
        root = f"/v1/namespaces/helpdesk-{customer}"
        client.call("PUT", root, {"open": True})
        settings = {"driver": driver}
        if key:
            client.call("PUT", root + "/secrets/vendor", {"value": key})
            settings["secret"] = "vendor"
        client.call("PUT", root + "/providers/support", settings)
        client.call("PUT", root + "/agents/desk", {
            "name": "desk", "model": {"provider": "support", "model": model},
            "instructions": "The repair shop opens Tuesday to Saturday, 9 to 5. "
                            "Answer briefly. Never promise a booking.",
        })


class Handler(BaseHTTPRequestHandler):
    timeout = 15

    def log_message(self, *args):
        pass  # No URLs, ticket IDs or headers in request logs.

    def respond(self, status, **body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def handle_ticket(self):
        auth = self.headers.get("Authorization", "").encode()
        customer = next((name for name, token in self.server.tokens.items()
                         if hmac.compare_digest(auth, ("Bearer " + token).encode())), None)
        if not customer:
            return self.respond(401, error="invalid customer token")
        try:
            return self.route(customer)
        except (HTTPError, URLError, TimeoutError, OSError, sqlite3.Error):
            return self.respond(502, error="service unavailable; check history before retrying")

    do_POST = do_GET = handle_ticket

    def route(self, customer):
        client = self.server.client
        db = self.server.db
        if self.command == "POST" and self.path == "/tickets":
            # Store only the mapping. Conversation data lives in agentd.
            session = client.call("POST", f"/v1/namespaces/helpdesk-{customer}/sessions",
                                  {"agent_id": "desk"})["id"]
            ticket = secrets.token_hex(16)
            with db:
                db.execute("INSERT INTO tickets VALUES (?, ?, ?)", (customer, ticket, session))
            return self.respond(201, ticket=ticket)

        match = re.fullmatch(r"/tickets/([a-f0-9]{32})", self.path)
        row = match and db.execute("SELECT session FROM tickets WHERE owner=? AND id=?",
                                   (customer, match[1])).fetchone()
        if not row:
            return self.respond(404, error="ticket not found")
        session = row[0]
        if self.command == "POST":
            try:
                length = int(self.headers.get("Content-Length", "0"))
                if not 0 < length <= 8192:
                    raise ValueError
                text = json.loads(self.rfile.read(length))["text"]
                if not isinstance(text, str) or not text.strip():
                    raise ValueError
            except (ValueError, KeyError, TypeError, RecursionError):
                return self.respond(400, error="send JSON with a nonempty text field, up to 8 KiB")
            turn = client.send(session, text)
            if turn["status"] != "completed":
                return self.respond(502, error="turn did not complete")
        # Never expose internal events or tool output to the customer.
        messages = [{"role": msg["role"], "text": part["text"]}
                    for msg in client.messages(session) if msg["role"] in ("user", "agent")
                    for part in msg["content"] if part["type"] == "text"]
        return self.respond(200, messages=messages)


def serve(client, database, port):
    tokens = {name: os.environ[f"HELPDESK_{name.upper()}_KEY"] for name in CUSTOMERS}
    if len(set(tokens.values())) != len(tokens) or any(len(t) < 24 for t in tokens.values()):
        raise SystemExit("Use distinct random customer keys of at least 24 characters")
    with HTTPServer(("127.0.0.1", port), Handler) as server:
        server.tokens, server.client = tokens, client
        server.db = sqlite3.connect(database)
        try:
            server.db.execute("CREATE TABLE IF NOT EXISTS tickets "
                              "(owner TEXT NOT NULL, id TEXT PRIMARY KEY, session TEXT NOT NULL)")
            print(f"http://127.0.0.1:{server.server_port}", flush=True)
            server.serve_forever()
        finally:
            server.db.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--setup", choices=[*PROVIDERS, "offline"])
    parser.add_argument("--db", default="helpdesk.sqlite")
    parser.add_argument("--port", type=int, default=8700)
    args = parser.parse_args()
    client = Client(os.getenv("AGENTD_URL", "http://127.0.0.1:7700"), os.getenv("AGENTD_API_KEY"))
    if args.setup:
        provision(client, args.setup)
    else:
        serve(client, args.db, args.port)
