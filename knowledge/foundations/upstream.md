---
type: Decision
title: Project boundary and upstream updates
description: The standalone library and CLI evolve here with Agentskit libraries and independent platform fixtures.
tags: [dependencies, maintenance]
---

# Project boundary and upstream updates

The starting point is [Everruns at dcb14685](https://github.com/everruns/everruns/tree/dcb14685fbc7006e06912f12dc2117675c39ff66/crates/agentd).
This is an independent copy. Everruns still builds its own runtime. A future
switch to this library must keep the dependency graph acyclic.

The package, library and executable share the name `agentd`. The engine owns
turn semantics. This repository owns [session authority](../execution/session-ownership.md), the
standalone gateway and the CLI. A Rust embedder composes a host through
[StandardHost](../../examples/agentd-assistant/main.rs). Hosted credentials,
the product catalog, platform edge and fleet testkit stay upstream.

## Distribution

[everruns/agentd](https://github.com/everruns/agentd) owns standalone releases.
The platform already publishes `ghcr.io/everruns/agentd` and
`ghcr.io/everruns/charts/agentd`. Keep standalone images and charts under
`ghcr.io/everruns/agentd/standalone` and `ghcr.io/everruns/agentd/charts/agentd`
to avoid replacing platform tags. Versions through 0.1.2 use the original
`chaliy` registry paths. Keep SDK package names stable across the transfer.

The [release workflow](../../.github/workflows/release.yml) builds the CLI from
the locked workspace. The [Everruns tap](https://github.com/everruns/homebrew-tap) owns the Homebrew formula for the native archives. The Linux
images package the same executables and store state in `/data`. The
[image verifier](../../verifiers/image.sh) replaces the container and reads
the original session from its volume. The [chart](../../charts/agentd/Chart.yaml) was extracted
from the same upstream revision as the daemon. The CLI, chart and GHCR image
use the same version without the Git tag's leading `v`. Check all roles with
the [chart verifier](../../verifiers/chart.py) before publishing through
the [chart workflow](../../.github/workflows/chart.yml).

The [docs Worker](../../site/wrangler.jsonc) serves the guides, OpenAPI and SDK
downloads at `everruns.com/agentd/`. Preserve old deep links on the original
hostname when changing [redirects](../../site/legacy/redirect.mjs).
Everruns owns the global navigation and footer. The [site build](../../site/README.md#shared-everruns-navigation)
embeds a reviewed snapshot and keeps global destinations outside agentd’s
path rewriting. The sticky product bar and guide navigation belong to agentd.

## Updating the framework

[Agentskit](https://github.com/everruns/agentskit) owns every framework crate.
Keep the nine direct dependencies in [Cargo.toml](../../Cargo.toml) at one
full Git revision. The [boundary check](../../verifiers/boundary.py) also
checks the transitive runner and macros. Duplicate contract crates can give
the host and engine incompatible Rust types.

1. Review hosting traits, session commands, seals, event payloads and durable formats.
   Keep E2B, Boxd, Modal, Cursor and native Anthropic proxy support covered.
2. Move all pins together. Review the lockfile for unrelated changes and run
   [verification](../operations/testing.md), including hosting conformance.
3. Once the daemon lands, advance the consumer fixture in Agentskit to exercise
   the new daemon on subsequent library changes.

## Updating platform fixtures

Review these independently of library upgrades. Preserve older protocol fixtures.

- Regenerate [session routes](../../tests/fixtures/session-routes.json) with
  `python3 verifiers/routes.py /path/to/everruns/docs/api/openapi.json`.
  Record the platform revision and review every changed verb against the gateway.
- Review upstream chart changes against the local templates and
  [CLI settings](../../src/cli/k8s.rs). Keep local image and chart ownership.
- The [historical workload](../../verifiers/agents-75k/README.md) uses the
  extraction baseline. Fetch its inputs separately from the build.

## Site ownership

The static site has one production publisher. The [site deployment guide](../../site/README.md)
describes both the Cloudflare Git integration and the Actions fallback.
Publishing a preview or an older branch to the production hostname would
misrepresent the API. Restrict the Actions publisher to the main branch
of this repository and check the revision served by the custom domain.

The [installation guide](../../docs/install.md) owns the copyable setup prompt.
Use the [repository skill](../../skills/agentd/SKILL.md) as its target so a new
installation can proceed even when the docs domain is unavailable. The
[site checks](../../site/check.py) compare the published skill with its source.
The CLI help links to the same repository file. The main file holds concepts,
rules and a map of tasks. Installation is one of its guides, and checks live
in their own guide and script, so an agent loads only what its task needs.
Local verification uses a simulated turn to avoid consuming a provider budget.
