"""Package the SDKs from this checkout, without publishing to a registry."""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

SITE = Path(__file__).resolve().parents[1]
SDK = SITE.parent / "sdk"
output = SITE / "dist/sdk"
output.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    # Keep packaging metadata, intermediate JS and untracked files out of the site.
    for name in ("agentd.py", "pyproject.toml"):
        shutil.copy(SDK / "python" / name, root)
    shutil.copy(SITE.parent / "LICENSE", root)
    subprocess.run([sys.executable, "-m", "pip", "wheel", "--no-deps", "--wheel-dir",
                    output, "."], cwd=root, check=True)
    for name in ("index.ts", "package.json", "README.md"):
        shutil.copy(SDK / "typescript" / name, root)
    subprocess.run([SITE / "node_modules/.bin/tsc", "--strict", "--module", "nodenext",
                    "--target", "es2022", "--declaration", "--outDir", "dist", "index.ts"],
                   cwd=root, check=True)
    subprocess.run(["npm", "pack", "--ignore-scripts", "--pack-destination", output],
                   cwd=root, check=True)

files = sorted([*output.glob("*.whl"), *output.glob("*.tgz")])
if len(files) != 2:
    raise SystemExit("Expected one Python wheel and one TypeScript archive")
(output / "SHA256SUMS").write_text("".join(
    f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n" for path in files
))
