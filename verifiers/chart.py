"""Lint, package and render the standalone release without a cluster."""
import subprocess
import tempfile
import tomllib
from pathlib import Path

import yaml

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
chart = root / "charts/agentd"
auth = "apiKeys.existingSecret=agentd-keys"
ha = "ha.enabled=true,store=s3://test/agentd,dpKey.existingSecret=agentd-dp"


def render(package, values, error=None):
    args = ["helm", "template", "agentd", package]
    if values:
        args.extend(["--set", values])
    run = subprocess.run(args, capture_output=True, text=True)
    if error:
        if not run.returncode or error not in run.stderr:
            raise SystemExit(f"expected rejection containing {error}: {run.stderr}")
        return
    if run.returncode:
        raise SystemExit(run.stderr)
    return list(yaml.safe_load_all(run.stdout))


def check(package, values, roles, image):
    workloads = {}
    for doc in render(package, values):
        if doc["kind"] not in ("StatefulSet", "Deployment"):
            continue
        spec = doc["spec"]
        pod = spec["template"]["spec"]
        container, = pod["containers"]
        assert container["image"] == image, container["image"]
        assert pod["securityContext"]["runAsUser"] == 1000
        args = container["args"]
        role = " ".join(args[:2]) if args[0] == "service" else args[0]
        workloads[role] = spec["replicas"]
    assert workloads == roles, workloads


def standalone_image(tag):
    repo = "ghcr.io/chaliy/agentd" if tag in ("0.1.0", "0.1.1", "0.1.2") else "ghcr.io/everruns/agentd/standalone"
    return f"{repo}:{tag}"


with tempfile.TemporaryDirectory() as directory:
    subprocess.run(["helm", "lint", chart, "--strict", "--set", auth], check=True)
    subprocess.run(["helm", "package", chart, "-d", directory], check=True)
    package = Path(directory) / f"agentd-{version}.tgz"
    image = standalone_image(version)
    check(package, auth, {"serve": 1}, image)
    for tag in ["0.1.2", "0.1.3", "test"]:
        roles = ({"node": 3, "executor": 2, "gateway": 2} if tag == "0.1.2" else
                 {"service shard": 3, "service executor": 2, "service gateway": 2})
        check(package, f"{auth},{ha},image.tag={tag}", roles, standalone_image(tag))
    check(package, f"{auth},image.repository=mirror/agentd,image.tag=test", {"serve": 1}, "mirror/agentd:test")
    render(package, "", "agentd needs credentials")
    render(package, f"{auth},ha.enabled=true", "ha.enabled needs store")
    render(package, f"{auth},ha.enabled=true,store=s3://test", "dpKey.existingSecret")
    render(package, f"{auth},{ha},store=file:///data", "shared object store")
print(f"PASS agentd {version} chart, image, single pod, HA and invalid configurations")
