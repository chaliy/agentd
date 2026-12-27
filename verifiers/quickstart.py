"""Run the published Bash walkthrough with and without authentication."""
import json
import os
from pathlib import Path
import re
import runpy
import secrets
import socket
import subprocess
import tempfile
import time
from urllib.error import URLError
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
GUIDE = (ROOT / "docs/quickstart.md").read_text()


def commands(section):
    body = GUIDE.split(f"## {section}\n", 1)[1].split("\n## ", 1)[0]
    return re.findall(r"```bash\n(.*?)```", body, re.S)


HEALTH, CONNECT = commands("Connect to the server")
EMBER, OPENAI, CLAUDE, OFFLINE, BIND = commands("Choose one model")
FILE, PUSH, PUT = commands("1. Register the agent")
RUN, CHAT, CREATE, SEND = commands("2. Start a conversation")
RESUME, = commands("3. Read the conversation after a restart")
FIRST_PROMPT = json.loads(re.findall(r"-d '([^']+)'", SEND)[-1])["text"]


def check_models():
    """Check shell selection against the demo defaults without calling a provider."""
    providers = runpy.run_path(str(ROOT / "examples/providers.py"))["PROVIDERS"]
    guide = (ROOT / "docs/examples/demo.md").read_text()
    for name, block in (("ember", EMBER), ("openai", OPENAI), ("claude", CLAUDE)):
        driver, key, override, model = providers[name]
        values = subprocess.check_output(
            ["bash", "-eu", "-c", block + 'echo "$driver $model $key"'],
            env={"PATH": os.environ["PATH"], key: "test-only"}, text=True,
        )
        if values.strip() != f"{driver} {model} test-only" or not all(
            value in guide for value in (key, override, model)
        ):
            raise RuntimeError(f"check {name} in quickstart and demo guide")
    package = json.loads((ROOT / "examples/demo/agent.json").read_text())
    if package["model"]["model"] != providers["ember"][3]:
        raise RuntimeError("demo package and provider defaults diverged")


def verify(dev):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    env = {
        "PATH": f"{ROOT / 'target/debug'}:{os.environ['PATH']}",
        "AGENTD_URL": f"http://{address}",
    }
    if not dev:
        env["AGENTD_API_KEY"] = secrets.token_hex(24)
        env["AGENTD_API_KEYS"] = "app:" + env["AGENTD_API_KEY"]
    with tempfile.TemporaryDirectory() as directory:
        env["HOME"] = directory
        cmd = [ROOT / "target/debug/agentd", "serve", "--data", directory, "--listen", address]
        if dev:
            cmd.append("--dev")
        # Each interface has to work on its own on a clean install.
        register = PUSH + RUN if dev else PUT
        first = CONNECT + OFFLINE + BIND + FILE + register + CREATE + SEND
        first += 'echo "$session" > session-id\n'
        second = CONNECT + 'session=$(cat session-id)\n' + RESUME
        for script, resumed in ((first, False), (second, True)):
            server = subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL)
            try:
                for _ in range(150):
                    if server.poll() is not None:
                        raise RuntimeError("server quit during startup")
                    try:
                        with urlopen(f"http://{address}/health", timeout=2):
                            break
                    except (URLError, TimeoutError):
                        time.sleep(0.2)
                else:
                    raise TimeoutError("server did not start")
                health = subprocess.check_output(
                    ["bash", "-ec", HEALTH.replace("127.0.0.1:7700", address)], env=env, text=True,
                )
                if health.strip() != "ok":
                    raise RuntimeError(f"unexpected health response {health!r}")
                script = script.replace("127.0.0.1:7700", address)
                output = subprocess.check_output(
                    ["bash", "-eo", "pipefail", "-c", script], cwd=directory,
                    env=env, timeout=90, text=True,
                )
                if "simulated LLM response" not in output:
                    raise RuntimeError(output)
                if not resumed:
                    revision = "demo (revision 1)" if dev else '"changed":true'
                    for expected in (revision, "completed"):
                        if expected not in output:
                            raise RuntimeError(output)
                    if output.count("simulated LLM response") != (2 if dev else 1):
                        raise RuntimeError(output)
                if resumed and FIRST_PROMPT not in output:
                    raise RuntimeError("previous conversation missing")
            finally:
                server.terminate()
                try:
                    server.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()
    print("PASS quickstart through restart", "development" if dev else "authenticated")


if __name__ == "__main__":
    check_models()
    verify(True)
    verify(False)
