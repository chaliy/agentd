#!/usr/bin/env bash
# Previous release binaries are Linux x86-64. Pin each archive independently.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
archive=agentd-linux-amd64.tar.gz
while read -r version digest; do
    curl -fsSL --retry 3 "https://github.com/everruns/agentd/releases/download/v$version/$archive" -o "$work/$archive"
    echo "$digest  $work/$archive" | sha256sum --check
    tar -xzf "$work/$archive" -C "$work" agentd
    python3 verifiers/upgrade.py "$work/agentd"
done <<'RELEASES'
0.1.0 abff26fd4b097f4361df9d7345ae08418ad90f1a1995c63332a2129a30ca2e83
0.1.2 43fdaa57048ad2ddbdb388ff69fa391a2210c730a8aba9585d8307743178b386
RELEASES
