"""Validate the published API and exercise its core schemas against a real daemon."""
import json
import re
from pathlib import Path
import sys

from jsonschema import Draft202012Validator
from openapi_spec_validator import validate

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from demo import Client, private_daemon, register

spec = json.loads((ROOT / "openapi.json").read_text())
validate(spec)


def check(schema, value):
    Draft202012Validator({"components": spec["components"], **schema}).validate(value)


class CheckedClient(Client):
    def call(self, method, path, body=None, timeout=60):
        plain = path.split("?")[0]
        route, = [item for key, item in spec["paths"].items()
                  if re.fullmatch(re.sub(r"\{\w+\}", "[^/]+", key), plain)]
        operation = route[method.lower()]
        if body is not None:
            check(operation["requestBody"]["content"]["application/json"]["schema"], body)
        status, value = super()._request(method, path, body, timeout)
        code = str(status)
        check(operation["responses"][code]["content"]["application/json"]["schema"], value)
        return value


with private_daemon(ROOT / "target/debug/agentd") as address:
    client = CheckedClient(*address)
    sid = client.create_session(register(client))
    if client.send(sid, "ping")["status"] != "completed" or len(client.messages(sid)) < 2:
        raise SystemExit("missing turn or history")
    client.write_file(sid, "welcome.txt", "one")
    client.write_file(sid, "welcome.txt", "two", replace=True)
    assert client.read_file(sid, "welcome.txt")["content"] == "two"
    client.delete_file(sid, "welcome.txt")
    client.call("GET", f"/v1/sessions/{sid}/events")
    client.call("GET", "/v1/sessions")
    client.put_secret("contract", {"api_key": "unused"})
    client.put_provider("contract", "openai", "contract", base_url="https://models.example/v1")
    client.call("GET", "/v1/providers/contract")
    if "contract" not in [provider["name"] for provider in client.providers()]:
        raise SystemExit("missing provider")
    if not client.drivers():
        raise SystemExit("missing drivers")
print("PASS OpenAPI and demo exchange")
