"""Exercise the two quickstarts against isolated servers with simulated replies."""
import json
import os
from pathlib import Path
import re
import runpy
import secrets
import shlex
import socket
import subprocess
import tempfile
import time
from urllib.error import URLError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
GUIDE = (ROOT / "docs/quickstart.md").read_text()


HTTP = (ROOT / "docs/quickstart-http.md").read_text()


def blocks(page, language):
    return re.findall(rf"```{language}\n(.*?)```", page, re.S)


SERVE, MKDIR, PUSH, RUN, CHAT, *INLINE, HISTORY = blocks(GUIDE, "bash")
FILES = blocks(GUIDE, "yaml")
HEALTH, BIND, PUT, CREATE, SEND, RESUME = blocks(HTTP, "bash")
PROMPT = json.loads(re.findall(r"--json '([^']+)'", SEND)[0])["text"]


def check_models():
    providers = runpy.run_path(str(ROOT / "examples/providers.py"))["PROVIDERS"]
    demo = (ROOT / "docs/examples/demo.md").read_text()
    for name, file, command in zip(("ember", "openai", "claude"), FILES, INLINE, strict=True):
        driver, key, _, model = providers[name]
        if not (key in GUIDE and f"provider: {driver}" in file and f"model: {model}" in file
                and f"--model {driver}/{model}" in command and model in demo and key in demo):
            raise RuntimeError(f"check {name} in quickstart and demo guide")
    package = json.loads((ROOT / "examples/demo/agent.json").read_text())
    if package["model"]["model"] != providers["ember"][3]:
        raise RuntimeError("demo package and provider defaults diverged")
    if providers["openai"][3] not in PUT or providers["openai"][1] not in BIND:
        raise RuntimeError("HTTP guide and OpenAI default diverged")


def scripts(dev):
    if dev:
        # The fixture supplies a simulated provider under the guide's provider name.
        first = MKDIR + "cat > agents/bike-shop.yaml <<'YAML'\n" + FILES[0] + "YAML\n"
        first += PUSH + INLINE[0] + RUN
        first += f'echo "{PROMPT}" | {CHAT.strip()} 2>chat-log\n'
        first += "awk '/^Session / {sub(/[.]$/, \"\", $2); print $2}' chat-log >session-id\n"
        second = re.sub(r"session_[a-z0-9]+", "$(cat session-id)", HISTORY)
    else:
        first = HEALTH + BIND.replace('"openai"', '"llmsim"')
        first += PUT.replace('"openai"', '"llmsim"').replace('"gpt-6-luna"', '"llmsim-default"')
        first += CREATE + SEND + 'echo "$messages" > messages-url\n'
        second = 'auth="Authorization: Bearer ${AGENTD_API_KEY:?}"\nmessages=$(cat messages-url)\n' + RESUME
    return first, second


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
            cmd = shlex.split(SERVE.replace("./agentd-data", directory)) + ["--listen", address]
        else:
            env["OPENAI_API_KEY"] = "simulated-only"
        first, second = scripts(dev)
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
                if dev and not resumed:
                    body = {"value": "unused", "bind": {"model": "openrouter", "provider_type": "llmsim"}}
                    request = Request(f"http://{address}/v1/secrets/test", method="PUT",
                                      headers={"Content-Type": "application/json"}, data=json.dumps(body).encode())
                    with urlopen(request, timeout=10):
                        pass
                script = script.replace("127.0.0.1:7700", address)
                output = subprocess.check_output(
                    ["bash", "-eo", "pipefail", "-c", script], cwd=directory,
                    env=env, timeout=90, text=True,
                )
                if not dev and not resumed and not output.startswith("ok"):
                    raise RuntimeError("unexpected health response")
                if "simulated LLM response" not in output:
                    raise RuntimeError(output)
                if not resumed:
                    expected_output = ("created    bike-shop (revision 1)", "unchanged  bike-shop") if dev else (
                        '"changed":true', "completed")
                    for expected in expected_output:
                        if expected not in output:
                            raise RuntimeError(output)
                    if output.count("simulated LLM response") != (2 if dev else 1):
                        raise RuntimeError(output)
                if resumed and PROMPT not in output:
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
