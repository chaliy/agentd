#!/usr/bin/env bash
# Exercise the actual state machine. Mutations run in disposable source copies.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
run_model() {
    cargo test --locked --profile model --test protocol_model -- --test-threads=1 --nocapture
}
run_model
if [[ ${1:-} != --mutate ]]; then exit 0; fi

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
# `agentd guide` compiles the skill in, so the copy needs it to build.
cp -R Cargo.toml Cargo.lock rust-toolchain.toml src tests examples skills "$scratch/"
cd "$scratch"
for patch in tests/protocol_model_bugs/*.patch; do
    case "$patch" in
        *late-freeze-retargets.patch|*late-thaw.patch) expected="one owner" ;;
        *revoke-on-driver-clock.patch) expected="lost acknowledged write" ;;
        *) echo "Missing invariant for $patch" >&2; exit 1 ;;
    esac
    git apply "$patch"
    if run_model >run.log 2>&1 || ! grep -Fq "$expected" run.log; then
        tail -60 run.log >&2
        echo "$patch failed to trigger $expected" >&2
        exit 1
    fi
    echo "PASS $patch triggered $expected"
    git apply -R "$patch"
done
