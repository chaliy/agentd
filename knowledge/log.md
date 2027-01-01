# agentd knowledge history

## 2027-01-01

- Moved the [framework dependencies](foundations/upstream.md) to Agentskit and pinned historical workload inputs independently.

## 2026-12-31

- Integrated the [shared Everruns navigation](foundations/upstream.md) while keeping agentd guides and search local.

- Moved the [documentation and download origin](foundations/upstream.md) to everruns.com/agentd/.

- Centralized [Homebrew distribution](foundations/upstream.md) in the Everruns tap.

- Moved [standalone distribution](foundations/upstream.md) to Everruns and separated its registry paths from the platform releases.

## 2026-12-29

- Restricted [retirement and restore cleanup](security/threat-model.md) to canonical marks from the store writer, following Everruns ae91e48cc.
- Ported [verified archive recovery](execution/recovery.md), [typed replay manifests](execution/stored-objects.md) and [pack cleanup safeguards](security/threat-model.md) from Everruns through 697b30f3f. Kept compressed writes opt-in for embedders.

## 2026-12-28

- Modeled [restored branches and feed history custody](execution/recovery.md) in TLA+ and recorded that a rebuild relies on stopped members.
- Kept [daily CLI commands](protocols/http.md) flat and grouped distributed services and administration.

- Added [reconnection and key rotation checks](operations/testing.md) across disconnects and restarts.
- Documented the [Anthropic proxy backport](foundations/upstream.md) and the integrations preserved by the pin.
- Recorded [package seeding and CLI scoping](protocols/http.md), [operator file safety](security/threat-model.md) and [recovery checks](operations/testing.md).
- Added a [local upgrade rehearsal](operations/testing.md) from 0.1.2 with a separate rollback check.
- Documented [live example checks](operations/testing.md) and explicit proxy settings for Anthropic and Daytona.
- Added [SDK replay and catalog checks](protocols/http.md), [ticket ownership](security/threat-model.md) and [cold restore coverage](operations/testing.md).
- Made the HTTP contract [explain itself](protocols/http.md): plain answer text, an agent name taken from its id, and no remembered miss for a new provider.
- Reorganized the public guides by task and made [their commands the test](operations/testing.md).
- Made [model providers](protocols/http.md) their own namespace object, with key-only overrides and model listing on an executor.
- Made the [command line](protocols/http.md) read upstream packages, follow sessions and answer in JSON.
- Gave public API refusals [stable codes and actionable reasons](protocols/http.md).

## 2026-12-27

- Widened the [agentd skill](foundations/upstream.md) from setup to task guides and linked it from the CLI help.

- Separated [CLI and HTTP walkthrough checks](operations/testing.md) and covered inline registration and history.

- Moved [Helm packaging and version selection](foundations/upstream.md) into the standalone release.

- Documented [agent-assisted installation](foundations/upstream.md) and its provider-free verification.

- Distinguished [live provider evidence](operations/testing.md) from automated example checks.

- Recorded [site publication ownership](foundations/upstream.md) and production revision checks.

- Adopted the [maintenance contract](knowledge-contract.md) and domain indexes.
  Added the [HTTP boundary](protocols/http.md) and [client tool contract](protocols/client-tools.md).

- Distinguished historical fleet measurements from [offline verification](operations/testing.md) of the standalone extraction.

## 2026-12-25

- Recorded [distribution ownership](foundations/upstream.md) for native binaries, Homebrew and images.
- Organized the runtime by [subsystem](foundations/module-layout.md) and retained existing imports.

## 2026-12-24

- Established the [upstream boundary](foundations/upstream.md), [ownership rules](execution/session-ownership.md),
  [recovery guarantees](execution/recovery.md), [trust boundaries](security/threat-model.md) and
  [verification strategy](operations/testing.md) for the independent repository.
