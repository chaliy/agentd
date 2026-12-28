"""Push the checked-in packages and exercise scoped CLI commands on a private server."""
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from client import Client, private_daemon

binary = Path(os.getenv("AGENTD_BIN", ROOT / "target/debug/agentd")).resolve()
with private_daemon(binary) as (url, key):
    client = Client(url, key)
    env = dict(PATH=os.environ["PATH"], AGENTD_TEST_URL=url, AGENTD_TEST_API_KEY=key)

    def cli(*args, namespace=None, fail=False):
        flags = ["--namespace", namespace] if namespace else []
        result = subprocess.run([binary, *args, "--profile", "test", "--json", *flags],
                                env=env, capture_output=True, text=True, timeout=30, cwd=ROOT)
        assert key not in result.stderr + result.stdout
        assert result.returncode == int(fail), (args, result.stderr)
        return json.loads(result.stderr if fail else result.stdout)

    for group, command in [("server", "serve"), ("client", "run"), ("service", "run"), ("admin", "chat")]:
        assert subprocess.run([binary, group, command, "--help"], capture_output=True).returncode == 2
    assert cli("status")["health"] == "ok"
    client.put_provider("openai", "llmsim")
    client.put_provider("openrouter", "llmsim")
    for folder in ["examples/packages", "examples/bike-shop"]:
        subprocess.run([binary, "validate", folder], cwd=ROOT, check=True)
        cli("push", folder)
        cli("push", folder)
    assert cli("doctor")["agents"] == 7
    assert all(row["revision"] == 1 for row in client.agents())
    for name in ("bike-shop", "research", "handbook", "support", "orders", "coding"):
        sid = client.create_session(name)
        if name == "handbook":
            assert "09:00" in client.read_file(sid, "hours.md")["content"]
        if name == "support":
            assert "purchase date" in client.read_file(sid, ".agents/skills/returns/SKILL.md")["content"]
        assert client.send(sid, "Hello")["status"] == "completed"
    # Avoid contacting an external MCP service in CI.
    assert client.agent("docs-search")
    client.call("PUT", "/v1/namespaces/acme", {"max_running_turns": 2})
    cli("providers", "set", "openrouter", "--driver", "llmsim", namespace="acme")
    cli("push", "examples/bike-shop", namespace="acme")
    assert cli("doctor", namespace="acme")["agents"] == 1
    scoped = cli("run", "bike-shop", "Hello", namespace="acme")["session_id"]
    assert cli("sessions", "show", scoped, namespace="acme")["tenant"] == "acme"
    assert cli("logs", scoped, namespace="acme") == cli("sessions", "logs", scoped, namespace="acme")
    assert cli("sessions", "show", scoped, namespace="default", fail=True)["error"]["code"] == "namespace_mismatch"
    assert "cursor" in cli("usage", namespace="acme")
    print("PASS package revisions, files, simulated turns, profiles and namespace checks")
