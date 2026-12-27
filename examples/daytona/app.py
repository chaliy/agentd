"""Run the shipping repair in a fresh Daytona sandbox."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from providers import configure, options, read_key
from client import ROOT, ToolSession, private_daemon

PROJECT = HERE.parent / "coding-agent"
TEST = "python3 -B -E -s -m unittest test_shipping"


def repair(client, box):
    cwd = box.get_work_dir()
    for filename in ("shipping.py", "test_shipping.py"):
        box.fs.upload_file((PROJECT / "fixture" / filename).read_bytes(), f"{cwd}/{filename}")
    source = f"{cwd}/shipping.py"
    steps = []

    def read_source():
        return {"source": box.fs.download_file(source).decode()}

    def run_tests():
        response = box.process.exec(TEST, cwd=cwd, timeout=20)
        steps.append(response.exit_code)
        print(response.result)
        return {"exit_code": response.exit_code, "output": response.result}

    def set_comparison(operator):
        if operator not in (">", ">=") or 1 not in steps:
            return {"error": "reproduce the failure first and use > or >="}
        code = f"def free_shipping(cents):\n    return cents {operator} 5000\n"
        box.fs.upload_file(code.encode(), source)
        steps.append("edit")
        return {"updated": True}

    tools = dict(read_source=read_source, run_tests=run_tests, set_comparison=set_comparison)
    ran = client.ask("Fix free shipping for orders of exactly $50.", tools)
    if set(ran) != set(tools) or steps[-1:] != [0] or "edit" not in steps:
        raise RuntimeError("expected a failing test, an edit and a passing rerun")
    print("Verified shipping.py:", read_source()["source"])


def run(client, daytona, params):
    box = daytona.create(params)
    try:
        print("Sandbox", box.id)
        repair(client, box)
    finally:
        daytona.delete(box, wait=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options(parser, "--replay")
    parser.add_argument("--doppler", nargs=2, metavar=("PROJECT", "CONFIG"),
                        help="read the Daytona and selected provider keys using the Doppler CLI")
    args = parser.parse_args()
    provider = args.provider
    key = read_key("DAYTONA_API_KEY", args.doppler)
    from daytona import CreateSandboxFromSnapshotParams, Daytona, DaytonaConfig

    params = CreateSandboxFromSnapshotParams(
        language="python", network_block_all=True, auto_stop_interval=5, auto_delete_interval=0,
    )
    definition = json.loads((PROJECT / "coding.json").read_text())
    with private_daemon(None if provider else ROOT / "target/debug/examples/replay") as address:
        client = ToolSession(*address)
        if provider:
            configure(client, definition, provider, args.doppler)
        else:
            definition["model"] = {"provider": "replay", "model": "coding"}
        client.start(definition)
        run(client, Daytona(DaytonaConfig(api_key=key)), params)


if __name__ == "__main__":
    main()
