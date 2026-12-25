#!/usr/bin/env python3
"""Guard the portable runtime and its single revision of Everruns."""
import json
import re
import subprocess
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "Cargo.toml").read_text())
deps = manifest["workspace"]["dependencies"]
source = deps["everruns-core"]
revision = source["rev"]
if not re.fullmatch("[0-9a-f]{40}", revision):
    raise SystemExit("Pin the full Everruns commit")
for name, dep in deps.items():
    if name == "everruns" or name.startswith("everruns-"):
        if (dep.get("git"), dep.get("rev")) != (source["git"], revision):
            raise SystemExit(f"{name} diverged from everruns-core")

graph = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root))
package, = graph["packages"]
if package["name"] != "agentd":
    raise SystemExit("The library and CLI ship as agentd")
direct = {dep["name"] for dep in package["dependencies"] if dep["kind"] is None}
if "everruns-core" not in direct:
    raise SystemExit("Expected a direct everruns-core dependency")
forbidden = {"everruns-server", "everruns-edge", "everruns-internal-protocol",
             "everruns-agentd", "everruns-agentd-hosted", "everruns-agentd-testkit"}
locked = {p["name"] for p in tomllib.loads((root / "Cargo.lock").read_text())["package"]}
if forbidden & locked:
    raise SystemExit(f"Platform packages in dependency graph: {sorted(forbidden & locked)}")
for dep in package["dependencies"]:
    if {"embedded-platform-docs", "hosted-integration-catalog"} & set(dep["features"]):
        raise SystemExit(f"Hosted features enabled on {dep['name']}")
blocked = re.compile(r"CONTROLLER_SERVERS|worker_get_connection_token|/settings/connections|"
                     r"/v1/platform/auth/token|everruns_integrations::typesafe|"
                     r"everruns_capabilities::leased_cleanup")
for path in (root / "src").rglob("*.rs"):
    if match := blocked.search(path.read_text()):
        raise SystemExit(f"{path}: hosted protocol leaked into runtime: {match[0]}")
print(f"PASS portable runtime with Everruns at {revision}")
