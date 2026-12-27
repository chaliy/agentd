"""Start a temporary stock daemon and submit a single-file Everruns agent."""
import argparse
import json
from pathlib import Path

from client import Client, private_daemon
from providers import configure, options


def register(client, provider=None):
    package = Path(__file__).with_name("demo") / "agent.json"
    definition = json.loads(package.read_text())
    if provider:
        configure(client, definition, provider)
    else:
        definition["model"] = {"provider": "Sim", "model": "llmsim-default"}
        secret = {"value": "unused", "bind": {"model": "Sim", "provider_type": "llmsim"}}
        client.call("PUT", "/v1/secrets/provider", secret)
    pushed = client.push(definition)
    print(f"Submitted {package.name} → {pushed['id']} revision {pushed['revision']}")
    return pushed["id"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options(parser)
    parser.add_argument("prompt", nargs="?", default="Can I drop off my bike on Monday?")
    args = parser.parse_args()
    with private_daemon() as address:
        client = Client(*address)
        agent = register(client, args.provider)
        sid = client.create_session(agent)
        print("Session", sid, "using", args.provider or "simulated replies")
        print("You:", args.prompt)
        reply = client.send(sid, args.prompt)
        if reply["status"] != "completed":
            raise RuntimeError(reply["status"])
        answer = "\n".join(part["text"] for msg in reply["messages"]
                           for part in msg["content"] if part["type"] == "text")
        if not answer:
            raise RuntimeError("no text reply")
        print("Agent:", answer)


if __name__ == "__main__":
    main()
