---
type: Test Strategy
title: Verification strategy
description: Match each runtime change to the failure that could invalidate its guarantees.
tags: [tests, protocols]
---

# Verification strategy

Use the [verifier commands](../../verifiers/README.md) to collect fresh evidence.

| Change | Evidence required |
| --- | --- |
| Agentskit upgrade | Dependency boundary and [hosting conformance](../../tests/hosting_conformance.rs) |
| Session commands or gateway | Route coverage and standalone run through restart |
| Move, epoch or spend rules | [Seeded simulation](../../tests/protocol_simulation.rs) and bounded model with mutations |
| Restore or feed custody rules | [Design models](../../verifiers/tla.sh) with negative controls and state tests |
| Archive transport and retention | [Streaming faults](../../src/storage/restore_points/streaming_tests/faults.rs), [rebuild and seed](../../src/raft/sm/archive_transport_tests.rs), [tail loss](../../src/storage/restore/tail_tests.rs), [manifest paging](../../src/storage/replay_manifest/tests.rs) and [pack sweep](../../src/storage/packs/tests.rs) |
| Raft persistence | [Raft simulation](../../tests/raft_simulation.rs) and read compatibility with [older data](../../tests/fixtures/protocol-v1/README.md) |

The [75k verifier](../../verifiers/agents-75k/README.md) uses the pinned upstream
model and scenario checks. Its historical ledger describes upstream builds.
Only reconciled driver and streaming evidence for this deployment can support
a capacity claim. See the [results](../../verifiers/agents-75k/RESULTS.md).

A passing model with an undetected mutation is a coverage regression. Check the
invariant named by each mutation. Compilation failure does not count as finding
the bug. Record the failing seed before minimizing a simulation failure.

## Application recovery

The [client checks](../../verifiers/clients.py) replay completed turns through
three clients and test cross-customer denial after an application restart.
The [standalone check](../../verifiers/standalone.py) opens a stopped copy in
a different directory and writes another turn there. This covers local
recovery with the same build. It cannot establish downgrade compatibility
or object-store recovery.

The [upgrade check](../../verifiers/upgrade.py) uses a trusted 0.1.2 binary
to create a session and legacy provider binding. Only the candidate opens
the copy. Rollback uses the original directory with the original binary.

## Example evidence

The [agentd skill](../../skills/agentd/SKILL.md) checks a fresh install with a
simulated session. The quickstart verifier runs [its script](../../skills/agentd/scripts/verify.py) and the
[SDK snippet](../../sdk/python/README.md) on both development and authenticated
servers. Keep their documented commands executable without external credentials.

The [provider selector](../../examples/providers.py) binds one credential to the
chosen driver. The optional Doppler lookup requests just that key and
fails closed if the lookup fails. Keep provider calls out of unattended checks. The
[quickstart verifier](../../verifiers/quickstart.py) checks model IDs and key names against
the [demo](../../examples/providers.py), then runs the published CLI and HTTP
commands in page order against isolated servers with a simulated driver behind the documented provider name.
A page whose commands cannot be run this way is not a quickstart. The [browser test](../../site/check_layout.py)
verifies that terminal prompts and replies stay out of copied commands. A simulated answer verifies session plumbing.
Only a completed [live demo](../../examples/demo/README.md) with a named model
tests provider access and the answer to the opening-hours question.

For managed networks, distinguish Anthropic Messages from the
[compatibility endpoint](../../examples/demo/README.md). A completed turn
through one cannot establish the other works. The
[Daytona example](../../examples/daytona/README.md) pins the Python SDK
because the opt-in proxy setup configures its generated client pools.
Recheck both pools on SDK updates. A successful live repair requires
the failing threshold, a constrained edit, passing tests and deletion.

The [package verifier](../../verifiers/packages.py) reads bundled files and
skills from a new session. Parsing a manifest alone cannot prove the shard
received them. The [upgrade matrix](../../verifiers/upgrade-matrix.sh) pins
the Linux archive checksums. The [cluster drill](../../verifiers/failover.sh)
uses an isolated kind cluster, its own S3-compatible service and one shard
pod replacement. It exercises session continuity across a replica restart.

The [client verifier](../../verifiers/clients.py) also closes an event stream
after one durable event and checks each SDK's next request cursor. The
[standalone verifier](../../verifiers/standalone.py) checks both credentials
during rotation and rejects the retired one after restart.
