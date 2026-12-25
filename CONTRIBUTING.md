# Working on agentd

Use the pinned Rust toolchain via rustup. Install a C/C++ compiler, CMake,
pkg-config, Python 3.11+ and Git. The [justfile](justfile) groups common
commands. With [just](https://just.systems/) installed, run `just` to list them.

| Task | Command |
| --- | --- |
| Fast checks for formatting, dependencies and knowledge | `just check` |
| Clippy, Rust tests and a restart with a simulated model | `just verify` |
| Design and state machine models, including known bugs | `just models` |
| Build and validate the static site with Node 24 | `just docs` |

All underlying commands are in the [verifier guide](verifiers/README.md)
and [site guide](site/README.md). For targeted Rust tests use
`cargo test --locked --lib <filter>` or `cargo test --locked --test hosting_conformance`.
A full clean build can take several minutes and multiple gigabytes.
The optional `monty` feature enables the Monty capability. Reserve
`store-faults` for fault injection in test environments.

## Reviewing a change

1. Read the relevant [knowledge](knowledge/index.md) and identify the invariant
   or user-facing contract that changes.
2. Include a regression test. For concurrency failures record the seed, the
   observed order of events and the violated guarantee.
3. Update public guides for changed commands or API behavior. Update the OKF
   concept and log for changed decisions or guarantees.
4. Keep dependency updates and feature work in separate commits. Follow the
   [upstream update procedure](knowledge/upstream.md) for framework changes.

Never include live credentials, customer logs or production snapshots in
fixtures or bug reports. Use the simulator to reproduce issues where possible.

## Record the examples

Run `just examples` to build the offline host and verify both sessions.
With Pillow, DejaVu Sans Mono and FFmpeg with libx264 installed, run
`python3 scripts/record-examples.py` to capture fresh runs in `docs/assets`.
It renders the successful commands' actual stdout with pauses for reading.
The recordings contain no audio. Check the Markdown links with `just docs`.

## Release agentd

1. Update the package version and lockfile. Run `just verify`, `just docs` and
   the Release workflow on a branch to check the native builds without publishing.
2. On a green main commit, push a matching stable tag such as `v0.1.0`.
   The workflow checks native binaries, verifies recovery in both Linux
   containers and publishes the archives, checksums and GHCR manifest.
3. Check that the package is public with an anonymous pull. Download
   `SHA256SUMS` from the corresponding GitHub release, then run
   `python3 scripts/update-homebrew.py SHA256SUMS` with Python 3.11 or later.
   Check the formula diff and update the image and download versions in
   Compose, the README, the installation guide and the site.
4. Verify the Homebrew workflow on main. It installs the public tap on Apple
   Silicon and checks the installed version and CLI help.
