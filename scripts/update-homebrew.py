#!/usr/bin/env python3
"""Generate Formula/agentd.rb in a checkout of everruns/homebrew-tap."""
from pathlib import Path
import re
import sys
import tomllib

if len(sys.argv) != 3:
    raise SystemExit("Usage: update-homebrew.py SHA256SUMS PATH_TO_HOMEBREW_TAP")
target = Path(sys.argv[2]) / "Formula/agentd.rb"
if not target.is_file():
    raise SystemExit("Expected an existing agentd formula in the Everruns tap")

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    raise SystemExit("Expected a stable version")
sums = {}
for line in Path(sys.argv[1]).read_text().splitlines():
    digest, filename = line.split()
    if not re.fullmatch("[0-9a-f]{64}", digest) or filename in sums:
        raise SystemExit(f"Bad checksum entry for {filename}")
    sums[filename] = digest

release = f"https://github.com/everruns/agentd/releases/download/v{version}"
formula = f'''class Agentd < Formula
  desc "Run agents and keep durable sessions over HTTP"
  homepage "https://github.com/everruns/agentd"
  license "MIT"

  on_macos do
    depends_on arch: :arm
    on_arm do
      url "{release}/agentd-darwin-arm64.tar.gz"
      sha256 "{sums["agentd-darwin-arm64.tar.gz"]}"
    end
  end

  on_linux do
    on_arm do
      url "{release}/agentd-linux-arm64.tar.gz"
      sha256 "{sums["agentd-linux-arm64.tar.gz"]}"
    end
    on_intel do
      url "{release}/agentd-linux-amd64.tar.gz"
      sha256 "{sums["agentd-linux-amd64.tar.gz"]}"
    end
  end

  def install
    bin.install "agentd"
  end

  test do
    assert_equal "agentd #{{version}}", shell_output("#{{bin}}/agentd --version").strip
    assert_match "--data", shell_output("#{{bin}}/agentd serve --help")
  end
end
'''
target.write_text(formula)
