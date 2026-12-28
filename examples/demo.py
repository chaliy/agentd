"""Start a temporary stock daemon and submit a folder-format Everruns agent."""
import argparse
from pathlib import Path

from client import Client, private_daemon, read_package
from providers import configure, options


def register(client, provider=None, doppler=None, *, anthropic_compat=False):
    package = Path(__file__).with_name("bike-shop") / "agent.toml"
    definition = read_package(package.parent)
    if provider:
        configure(client, definition, provider, doppler, anthropic_compat=anthropic_compat)
        print("Model", definition["model"]["model"])
    else:
        definition["model"] = {"provider": "Sim", "model": "llmsim-default"}
        client.put_provider("Sim", "llmsim")
    pushed = client.push(definition)
    print(f"Submitted {package.name} → {pushed['id']} revision {pushed['revision']}")
    return pushed["id"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options(parser)
    parser.add_argument("--doppler", nargs=2, metavar=("PROJECT", "CONFIG"),
                        help="read only the selected API key with the Doppler CLI")
    parser.add_argument("--anthropic-compat", action="store_true",
                        help="use Anthropic's Chat Completions endpoint instead of Messages")
    parser.add_argument("prompt", nargs="?", default="Can I drop off my bike on Monday?")
    args = parser.parse_args()
    if args.anthropic_compat and args.provider != "anthropic":
        parser.error("--anthropic-compat requires --provider anthropic")
    if args.doppler and not args.provider:
        parser.error("--doppler requires a live provider")
    with private_daemon() as address:
        client = Client(*address)
        agent = register(client, args.provider, args.doppler, anthropic_compat=args.anthropic_compat)
        sid = client.create_session(agent)
        print("Session", sid, "" if args.provider else "(simulated replies)")
        print("You:", args.prompt)
        reply = client.send(sid, args.prompt)
        if reply["status"] != "completed":
            reason = reply.get("error") or "No answer. Check provider settings and model access."
            code = reply.get("error_code") or reply["status"]
            raise SystemExit(f"{code}: {reason}")
        if not reply["text"]:
            raise RuntimeError("no text reply")
        print("Agent:", reply["text"])


if __name__ == "__main__":
    main()
