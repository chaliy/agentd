#!/usr/bin/env python3
"""Guard the portable runtime and its single revision of Agentskit."""
import json
import re
import subprocess
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "Cargo.toml").read_text())
deps = manifest["workspace"]["dependencies"]
url = "https://github.com/everruns/agentskit"
required = {"agentskit", "agentskit-core", "agentskit-contracts", "agentskit-cli-contract",
            "agentskit-capabilities", "agentskit-coding", "agentskit-integrations",
            "agentskit-drivers", "agentskit-llmsim"}
revision = deps["agentskit-core"]["rev"]
if not re.fullmatch("[0-9a-f]{40}", revision):
    raise SystemExit("Pin the full Agentskit commit")
for name in required:
    dep = deps[name]
    if (dep.get("git"), dep.get("rev")) != (url, revision):
        raise SystemExit(f"{name} diverged from the Agentskit pin")

graph = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root))
package, = graph["packages"]
if package["name"] != "agentd":
    raise SystemExit("The library and CLI ship as agentd")
direct = {dep["name"] for dep in package["dependencies"] if dep["kind"] is None}
if required - direct:
    raise SystemExit(f"Missing direct framework dependencies: {sorted(required - direct)}")
expected = required | {"agentskit-macros", "agentskit-runner"}
locked = []
for item in tomllib.loads((root / "Cargo.lock").read_text())["package"]:
    name, source = item["name"], item.get("source", "")
    if name == "everruns" or name.startswith("everruns-"):
        raise SystemExit(f"Everruns package in dependency graph: {name}")
    if name == "agentskit" or name.startswith("agentskit-") or source.startswith("git+"):
        if source != f"git+{url}?rev={revision}#{revision}":
            raise SystemExit(f"Unexpected source for {name}: {source}")
        locked.append(name)
if sorted(locked) != sorted(expected):
    raise SystemExit(f"Expected one copy of each framework crate, found {locked}")
for dep in package["dependencies"]:
    if {"embedded-platform-docs", "hosted-integration-catalog"} & set(dep["features"]):
        raise SystemExit(f"Hosted features enabled on {dep['name']}")
blocked = re.compile(r"CONTROLLER_SERVERS|worker_get_connection_token|/settings/connections|"
                     r"/v1/platform/auth/token|agentskit_integrations::typesafe|"
                     r"agentskit_capabilities::leased_cleanup")
for path in (root / "src").rglob("*.rs"):
    if match := blocked.search(path.read_text()):
        raise SystemExit(f"{path}: hosted protocol leaked into runtime: {match[0]}")
print(f"PASS portable runtime with Agentskit at {revision}")
