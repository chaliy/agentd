"""A coding agent with three narrow tools in a disposable workspace."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from client import session


def run(work):
    source = work / "shipping.py"
    results = []

    def read_source():
        code = source.read_text()
        print(code.rstrip())
        return {"source": code}

    def run_tests():
        test = subprocess.run(
            [sys.executable, "-E", "-s", "-m", "unittest", "test_shipping"],
            cwd=work, capture_output=True, text=True, timeout=10, env={"PATH": os.defpath},
        )
        results.append(test.returncode)
        failure = next((line for line in test.stderr.splitlines() if line.startswith("FAIL:")),
                       "ERROR running shipping tests")
        print("    " + (failure if test.returncode else "PASS  shipping tests"))
        return {"exit_code": test.returncode, "output": test.stderr}

    def set_comparison(operator):
        if operator not in (">", ">="):
            return {"error": "unsupported comparison"}
        old = source.read_text()
        new = f"def free_shipping(cents):\n    return cents {operator} 5000\n"
        print("-", old.splitlines()[-1])
        print("+", new.splitlines()[-1])
        source.write_text(new)
        results.clear()
        return {"updated": True}

    tools = dict(read_source=read_source, run_tests=run_tests, set_comparison=set_comparison)
    with session(HERE.parent / "packages/coding") as client:
        ran = client.ask("Fix free shipping for orders of exactly $50.", tools)
        if set(ran) != set(tools) or not results or results[-1] != 0:
            sys.exit("Expected an inspected, edited and tested fix")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        run(shutil.copytree(HERE / "fixture", Path(directory) / "project"))
