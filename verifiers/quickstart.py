"""Run the commands of the quickstart and of "Call it from your app" as published.

A simulated driver answers under the documented provider name, so no model key is
used and the replies prove the plumbing, not the answers on the pages.
"""
from contextlib import contextmanager
import json
import tomllib
import os
from pathlib import Path
import re
import runpy
import secrets
import shlex
import socket
import subprocess
import sys
import tempfile
import time
from urllib.error import URLError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
GUIDE = (ROOT / "docs/quickstart.md").read_text()
APP = (ROOT / "docs/app.md").read_text()
SDK = (ROOT / "sdk/python/README.md").read_text()
README = (ROOT / "README.md").read_text()
SIMULATED = "simulated LLM response"


def blocks(page, language):
    return re.findall(rf"```{language}\n(.*?)```", page, re.S)


SERVE, PUSH, RUN, CHAT = blocks(GUIDE, "bash")
CONNECT, SETUP, CREATE, SEND, READ = blocks(APP, "bash")
FOLLOW_UP = re.search(r"^> (.+)$", GUIDE, re.M)[1]
QUESTION, = re.findall(r'"([^"]+\?)"', RUN)


def require(condition, problem):
    if not condition:
        raise RuntimeError(problem)


def check_pages():
    providers = runpy.run_path(str(ROOT / "examples/providers.py"))["PROVIDERS"]
    for name, (driver, key, _, model) in providers.items():
        require(key in GUIDE and f"{driver}/{model}" in GUIDE, f"quickstart and examples differ on {name}")
    package = tomllib.loads((ROOT / "examples/bike-shop/agent.toml").read_text())
    require(package["model"]["model"] == providers["openrouter"][3], "demo package and provider defaults differ")
    require(f'"model": "{providers["openai"][3]}"' in SETUP, "app guide and OpenAI default differ")
    for command in (SERVE, PUSH, RUN):
        require(command in README, f"README and quickstart differ: {command}")


@contextmanager
def server(command, env, directory, address):
    child = subprocess.Popen(command, env=env, cwd=directory, stdout=subprocess.DEVNULL)
    try:
        for _ in range(150):
            require(child.poll() is None, "server quit during startup")
            try:
                with urlopen(f"http://{address}/health", timeout=2):
                    break
            except (URLError, TimeoutError):
                time.sleep(0.2)
        else:
            raise TimeoutError("server did not start")
        yield
    finally:
        child.terminate()
        try:
            child.wait(timeout=20)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


@contextmanager
def machine():
    """An empty home folder and a free port, with nothing inherited but PATH."""
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = f"127.0.0.1:{sock.getsockname()[1]}"
    with tempfile.TemporaryDirectory() as directory:
        yield directory, address, {
            "PATH": f"{ROOT / 'target/debug'}:{os.environ['PATH']}",
            "AGENTD_URL": f"http://{address}",
            "PYTHONPATH": str(ROOT / "sdk/python"),
            "HOME": directory,
        }


def shell(script, env, directory):
    done = subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=directory, env=env,
                          timeout=90, text=True, capture_output=True)
    require(done.returncode == 0, f"{script}\n{done.stdout}\n{done.stderr}")
    return done.stdout, done.stderr


def python(source, args, expected, env, directory):
    output = subprocess.check_output([sys.executable, *args], env=env, cwd=directory, text=True, timeout=100)
    require(all(text in output for text in expected), f"unexpected output from {source}: {output}")


def verify_quickstart():
    # The page's key is a placeholder. Without it the simulated provider stays.
    export, serve = SERVE.strip().splitlines()
    require(export.startswith("export OPENAI_API_KEY="), "the quickstart sets no key")
    with machine() as (directory, address, env):
        command = shlex.split(serve) + ["--listen", address]
        with server(command, env, directory, address):
            request = Request(f"http://{address}/v1/providers/openai", method="PUT",
                              headers={"Content-Type": "application/json"}, data=b'{"driver": "llmsim"}')
            urlopen(request, timeout=10).close()
            created, warnings = shell(PUSH, env, directory)
            require(created == "created    bike-shop (revision 1)\n" and created in GUIDE, created)
            require("provider" not in warnings, warnings)
            answer, progress = shell(RUN, env, directory)
            require(SIMULATED in answer, answer)
            session = re.search(r"session_[a-z0-9]+", progress)
            require(session, f"run names no session: {progress}")
            python("the skill's check", [str(ROOT / "skills/agentd/scripts/verify.py")],
                   ["Verified simulated session session_"], env, directory)
            snippet, = blocks(SDK, "python")
            python("the SDK README", ["-c", snippet], ["completed", SIMULATED], env, directory)
        with server(command, env, directory, address):
            chat = re.sub(r"session_[a-z0-9]+", session[0], CHAT)
            answer, _ = shell(f"echo {shlex.quote(FOLLOW_UP)} | {chat}", env, directory)
            require(SIMULATED in answer, answer)
            history, _ = shell(f"agentd history {session[0]}", env, directory)
            require(QUESTION in history and FOLLOW_UP in history and history.count(SIMULATED) == 2, history)
    print("PASS quickstart, continued after a restart")


def verify_app():
    key = secrets.token_hex(24)
    with machine() as (directory, address, env):
        env.update(AGENTD_API_KEY=key, AGENTD_API_KEYS="app:" + key, OPENAI_API_KEY="simulated-only")
        command = ["agentd", "serve", "--data", directory, "--listen", address]
        connect = CONNECT.replace("127.0.0.1:7700", address)
        setup = SETUP.replace('"driver": "openai"', '"driver": "llmsim"')
        with server(command, env, directory, address):
            output, _ = shell(connect + setup, env, directory)
            require(blocks(APP, "json")[0].strip() in output and "simulated-only" not in output, output)
            output, _ = shell(connect + CREATE + SEND + 'echo "$session" > session', env, directory)
            answer = json.loads(output)
            require(answer["status"] == "completed" and SIMULATED in answer["text"], output)
            snippet, = blocks(APP, "python")
            python("the app guide", ["-c", snippet.replace("127.0.0.1:7700", address)],
                   ["completed", SIMULATED], env, directory)
        with server(command, env, directory, address):
            output, _ = shell(connect + "session=$(cat session)\n" + READ, env, directory)
            require(output.startswith("user: " + QUESTION) and SIMULATED in output, output)
    # A development server has no key, and the page says to leave it empty.
    with machine() as (directory, address, env):
        with server(["agentd", "serve", "--dev", "--listen", address], env, directory, address):
            connect = CONNECT.replace("127.0.0.1:7700", address)
            output, _ = shell(connect + setup.replace("env.OPENAI_API_KEY", '"unused"') + CREATE + SEND,
                              env, directory)
            require(SIMULATED in output, output)
    print("PASS app guide with a key, through a restart, and without one")


if __name__ == "__main__":
    check_pages()
    verify_quickstart()
    verify_app()
