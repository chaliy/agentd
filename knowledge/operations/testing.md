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
| Engine upgrade | Dependency boundary and [hosting conformance](../../tests/hosting_conformance.rs) |
| Session commands or gateway | Route coverage and standalone run through restart |
| Move, epoch or spend rules | [Seeded simulation](../../tests/protocol_simulation.rs) and bounded model with mutations |
| Raft persistence | [Raft simulation](../../tests/raft_simulation.rs) and read compatibility with [older data](../../tests/fixtures/protocol-v1/README.md) |

The [75k verifier](../../verifiers/agents-75k/README.md) uses the pinned upstream
model and scenario checks. Its historical ledger describes upstream builds.
Only reconciled driver and streaming evidence for this deployment can support
a capacity claim. See the [results](../../docs/scale.md).

A passing model with an undetected mutation is a coverage regression. Check the
invariant named by each mutation. Compilation failure does not count as finding
the bug. Record the failing seed before minimizing a simulation failure.

## Example evidence

The [provider selector](../../examples/providers.py) binds one credential to the
chosen driver. The optional Doppler lookup requests just that key and
fails closed if the lookup fails. Keep provider calls out of unattended checks. The
[quickstart verifier](../../verifiers/quickstart.py) selects offline mode even
when the caller has provider keys. A simulated answer verifies session plumbing.
Only a completed [live demo](../../docs/examples/demo.md) with a named model
tests provider access and the answer to the opening-hours question.
