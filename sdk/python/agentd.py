"""Synchronous agentd SDK for default-namespace sessions."""
import json
from urllib.parse import quote
from urllib.request import HTTPRedirectHandler, Request, build_opener


class _NoRedirect(HTTPRedirectHandler):
    """Never forward a daemon credential to a redirect target."""

    def redirect_request(self, *args):
        return None


def segment(value):
    if not value or value in (".", ".."):
        raise ValueError("invalid path segment")
    return quote(value, safe="")


class Client:
    def __init__(self, url="http://127.0.0.1:7700", key=None):
        self.url = url.rstrip("/")
        self.key = key
        self._http = build_opener(_NoRedirect())

    def call(self, method, path, body=None, timeout=60):
        return self._request(method, path, body, timeout)[1]

    def _request(self, method, path, body, timeout):
        request = Request(
            self.url + path, method=method,
            data=None if body is None else json.dumps(body).encode(),
            headers={"content-type": "application/json"},
        )
        if self.key:
            request.add_header("authorization", f"Bearer {self.key}")
        with self._http.open(request, timeout=timeout) as response:
            text = response.read().decode()
            return response.status, json.loads(text) if text else None

    def push(self, definition):
        return self.call("PUT", "/v1/agents/" + segment(definition["name"]), definition)

    def create_session(self, agent_id):
        return self.call("POST", "/v1/sessions", {"agent_id": agent_id})["id"]

    def send(self, session_id, text, timeout=180):
        path = "/v1/sessions/" + segment(session_id) + "/messages?wait=true"
        return self.call("POST", path, {"text": text}, timeout=timeout)

    def messages(self, session_id):
        return self.call("GET", "/v1/sessions/" + segment(session_id) + "/messages")["data"]
