"""Run the published Bash walkthrough with and without authentication."""
import json
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import tempfile
import time
from urllib.error import URLError
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
GUIDE = (ROOT / "docs/quickstart.md").read_text().split("## 4.")[0]
REGISTER, SEND, RESUME = re.findall(r"```bash\n(.*?)```", GUIDE, re.S)
FIRST_PROMPT = json.loads(re.findall(r"-d '([^']+)'", SEND)[-1])["text"]


def verify(dev):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    env = {"MODEL_PROVIDER": "offline", "PATH": os.environ["PATH"]}
    if not dev:
        env["AGENTD_API_KEY"] = secrets.token_hex(24)
        env["AGENTD_API_KEYS"] = "app:" + env["AGENTD_API_KEY"]
    with tempfile.TemporaryDirectory() as directory:
        env["HOME"] = directory
        cmd = [ROOT / "target/debug/agentd", "serve", "--data", directory, "--listen", address]
        if dev:
            cmd.append("--dev")
        first = REGISTER + SEND + 'echo "$SESSION" > session-id\n'
        function = REGISTER.split("api /health")[0]
        second = function + 'SESSION=$(cat session-id)\n' + RESUME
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
                script = script.replace("127.0.0.1:7700", address)
                output = subprocess.check_output(
                    ["bash", "-eo", "pipefail", "-c", script], cwd=directory,
                    env=env, timeout=90, text=True,
                )
                if '"status": "completed"' not in output or "simulated LLM response" not in output:
                    raise RuntimeError(output)
                if resumed and json.dumps(FIRST_PROMPT, ensure_ascii=False) not in output:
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
    verify(True)
    verify(False)
