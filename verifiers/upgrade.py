"""Rehearse a local upgrade using a trusted 0.1.0 or 0.1.2 binary and fresh data."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

from standalone import require, server


def rehearse(previous, candidate):
    version = subprocess.check_output([previous, "--version"], text=True).strip()
    require(version in ("agentd 0.1.0", "agentd 0.1.2"), "expected 0.1.0 or 0.1.2")
    with tempfile.TemporaryDirectory() as tmp:
        old = Path(tmp) / "before"
        old.mkdir()
        with server(old, previous) as api:
            # 0.1.2 created its provider via a secret binding.
            api("/v1/secrets/sim", "PUT", {"value": "unused", "bind": {
                "model": "Sim", "provider_type": "llmsim"}})
            api("/v1/agents/desk", "PUT", {
                "name": "desk", "instructions": "Answer",
                "model": {"provider": "Sim", "model": "llmsim-default"}})
            sid = api("/v1/sessions", "POST", {"agent_id": "desk"})["id"]
            path = f"/v1/sessions/{sid}/messages"
            turn = api(path + "?wait=true", "POST", {"text": "before upgrade"})
            require(turn["status"] == "completed", "previous version could not run")
            history = api(path)["data"]
            require(len(history) == 2, "expected a question and reply")

        copy = shutil.copytree(old, Path(tmp) / "candidate")
        with server(copy, candidate) as api:
            require(api(path)["data"] == history, "history changed on upgrade")
            turn = api(path + "?wait=true", "POST", {"text": "after upgrade"})
            require(turn["status"] == "completed", "legacy model binding stopped working")
            require(len(api(path)["data"]) == 4, "new turn was not saved")
            print("PASS prior session and legacy provider on candidate")

        with server(old, previous) as api:
            require(api(path)["data"] == history, "candidate changed original history")
            print("PASS original data reopens on", version)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("--candidate", type=Path, default=Path("target/debug/agentd"))
    args = parser.parse_args()
    rehearse(args.previous.resolve(), args.candidate.resolve())
