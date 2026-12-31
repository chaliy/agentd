# Working on agentd

Use the pinned Rust toolchain via rustup. Install a C/C++ compiler, CMake,
pkg-config, Python 3.11+ and Git. The [justfile](justfile) groups common
commands. With [just](https://just.systems/) installed, run `just` to list them.

| Task | Command |
| --- | --- |
| Fast checks for formatting, dependencies and knowledge | `just check` |
| Knowledge indexes, links, history and validator tests | `just check-okf` |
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
   or user-facing contract that changes. Follow the [maintenance contract](knowledge/knowledge-contract.md).
2. Include a regression test. For concurrency failures record the seed, the
   observed order of events and the violated guarantee.
3. Update public guides for changed commands or API behavior. Update the OKF
   concept and log for changed decisions or guarantees.
4. Keep dependency updates and feature work in separate commits. Follow the
   [upstream update procedure](knowledge/foundations/upstream.md) for framework changes.

Never include live credentials, customer logs or production snapshots in
fixtures or bug reports. Use the simulator to reproduce issues where possible.

## Check the examples

Run `just examples` for the package demo, room access checks, client tools
and the local Daytona adapter tests. Use `just docs` to check the guides.
Live provider and sandbox runs are opt-in and can incur charges.

## Release agentd

1. Update the package version, lockfile and both version fields in
   `charts/agentd/Chart.yaml`. Run `just check-chart` with Helm and PyYAML. Run `just verify`, `just docs` and
   the Release workflow on a branch to check the native builds without publishing.
2. Once CI passes, tag the tested commit with the package version prefixed
   by `v` and push that tag. For example, to publish version `X.Y.Z`, run
   `git tag vX.Y.Z <tested-commit>` and `git push origin vX.Y.Z`.
   The workflow checks native binaries, verifies recovery in both Linux
   containers and publishes the archives, checksums and GHCR manifest.
   The Helm workflow then publishes the chart to GHCR and attaches it and
   its checksum to the release. A manual run on main can add a missing chart
   to an existing release of the same version. Verify anonymous access with
   `helm show chart oci://ghcr.io/everruns/agentd/charts/agentd --version VERSION`.
3. Check that the package is public with an anonymous pull. Download
   `SHA256SUMS` from the corresponding GitHub release, then run
   `python3 scripts/update-homebrew.py SHA256SUMS ../homebrew-tap` with Python 3.11
   or later and a checkout of [the tap](https://github.com/everruns/homebrew-tap).
   Submit the generated formula there and merge after audit and style pass.
   Update the image and download versions in
   Compose, the README, the installation guide and the site.
4. Dispatch the Homebrew workflow on main after the tap update. It installs the public tap on Apple
   Silicon and checks the installed version and CLI help.

## Publish an SDK

SDK releases are independent of daemon tags. Update the selected package
version and lockfile, run `just clients`, and check the SDK paths on the
site. On green main, dispatch **Publish one SDK** with publishing disabled
to check packaging. To publish that version, run it again with publishing
enabled. The GitHub environment `sdk` needs the selected registry's scoped
secret (`PYPI_API_TOKEN`, `NPM_TOKEN` or `CARGO_REGISTRY_TOKEN`). Check
package ownership before the initial upload. No daemon build publishes SDKs.
