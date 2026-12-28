"""Synchronous agentd SDK for default-namespace sessions."""
import io
import time
from typing import Iterator, TypedDict
from urllib.error import URLError
import json
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import HTTPRedirectHandler, Request, build_opener


class _NoRedirect(HTTPRedirectHandler):
    """Never forward a daemon credential to a redirect target."""

    def redirect_request(self, *args):
        return None


class AgentdError(HTTPError):
    """A refused request, with the server's stable `problem_code`, `detail` and `hint`.

    `code` stays the HTTP status, as in `HTTPError`.
    """

    def __init__(self, error):
        text = error.read().decode(errors="replace")
        try:
            problem = json.loads(text)
        except ValueError:
            problem = {}
        if not isinstance(problem, dict):
            problem = {}
        self.detail = problem.get("detail") or text.strip() or error.reason
        self.problem_code = problem.get("code")
        self.hint = problem.get("hint")
        message = f"{self.detail} ({self.hint})" if self.hint else self.detail
        super().__init__(error.url, error.code, message, error.headers, io.BytesIO(text.encode()))


def segment(value):
    if not value or value in (".", ".."):
        raise ValueError("invalid path segment")
    return quote(value, safe="")


class Event(TypedDict, total=False):
    type: str
    sequence: int
    data: dict


def _file(session_id, path):
    parts = path.removeprefix("/").split("/")
    if parts[0] == "_":
        raise ValueError("reserved file endpoint")
    return "/v1/sessions/" + segment(session_id) + "/fs/" + "/".join(map(segment, parts))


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
        try:
            with self._http.open(request, timeout=timeout) as response:
                text = response.read().decode()
                return response.status, json.loads(text) if text else None
        except HTTPError as error:
            raise AgentdError(error) from None

    def push(self, definition):
        return self.call("PUT", "/v1/agents/" + segment(definition["name"]), definition)

    def put_secret(self, name, value):
        """Store text, or a dict for a credential with several fields."""
        return self.call("PUT", "/v1/secrets/" + segment(name), {"value": value})

    def put_provider(self, name, driver, secret=None, **settings):
        """Create or replace a provider. Settings are base_url, api and request_options."""
        body = {"driver": driver, **settings}
        if secret is not None:
            body["secret"] = secret
        return self.call("PUT", "/v1/providers/" + segment(name), body)

    def providers(self):
        return self.call("GET", "/v1/providers")["data"]

    def drivers(self):
        return self.call("GET", "/v1/drivers")["data"]

    def models(self, provider, refresh=False):
        """The vendor's models. None when this provider cannot list them."""
        query = "?refresh=true" if refresh else ""
        answer = self.call("GET", "/v1/providers/" + segment(provider) + "/models" + query)
        return answer["data"] if answer["supported"] else None

    def agents(self):
        return self.call("GET", "/v1/agents")["data"]

    def agent(self, name):
        return self.call("GET", "/v1/agents/" + segment(name))

    def delete_agent(self, name):
        return self.call("DELETE", "/v1/agents/" + segment(name))

    def delete_provider(self, name):
        return self.call("DELETE", "/v1/providers/" + segment(name))

    def cancel(self, session_id):
        return self.call("POST", "/v1/sessions/" + segment(session_id) + "/cancel", {})

    def start(self, session_id, text):
        return self.call("POST", "/v1/sessions/" + segment(session_id) + "/messages", {"text": text})

    def tool_results(self, session_id, results):
        return self.call("POST", "/v1/sessions/" + segment(session_id) + "/tool-results",
                         {"tool_results": results})

    def read_file(self, session_id, path):
        return self.call("GET", _file(session_id, path))

    def write_file(self, session_id, path, content, *, replace=False):
        return self.call("PUT" if replace else "POST", _file(session_id, path), {"content": content})

    def delete_file(self, session_id, path):
        return self.call("DELETE", _file(session_id, path))

    def follow(self, session_id, after_sequence=0, retries=3, timeout=60) -> Iterator[Event]:
        """Resume a bounded number of times. Only reads are retried."""
        if retries < 0:
            raise ValueError("negative retries")
        for attempt in range(retries + 1):
            try:
                for event in self.events(session_id, after_sequence, timeout):
                    yield event
                    after_sequence = max(after_sequence, event.get("sequence") or 0)
            except HTTPError:
                raise
            except (URLError, ConnectionError, TimeoutError):
                if attempt == retries:
                    raise
            if attempt < retries:
                time.sleep(min(0.25 * 2 ** min(attempt, 4), 4))

    def create_session(self, agent_id):
        return self.call("POST", "/v1/sessions", {"agent_id": agent_id})["id"]

    def send(self, session_id, text, timeout=180):
        path = "/v1/sessions/" + segment(session_id) + "/messages?wait=true"
        return self.call("POST", path, {"text": text}, timeout=timeout)

    def messages(self, session_id):
        return self.call("GET", "/v1/sessions/" + segment(session_id) + "/messages")["data"]

    def events(self, session_id, after_sequence=0, timeout=60) -> Iterator[Event]:
        """Iterate one SSE connection. Resume after the last durable sequence on EOF."""
        if type(after_sequence) is not int or after_sequence < 0:
            raise ValueError("expected a non-negative sequence")
        path = f"/v1/sessions/{segment(session_id)}/sse?after_sequence={after_sequence}"
        request = Request(self.url + path, headers={"Accept": "text/event-stream"})
        if self.key:
            request.add_header("authorization", f"Bearer {self.key}")
        try:
            with self._http.open(request, timeout=timeout) as response:
                yield from _events(response)
        except HTTPError as error:
            raise AgentdError(error) from None


def _events(lines):
    event, data = "", []
    for raw in lines:
        line = raw.decode().rstrip("\r\n")
        field, _, value = line.partition(":")
        value = value.removeprefix(" ")
        if not line:
            if event == "disconnecting":
                return
            if data and event != "connected":
                yield json.loads("\n".join(data))
            event, data = "", []
        elif field == "event":
            event = value
        elif field == "data":
            data.append(value)
