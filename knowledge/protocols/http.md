---
type: Protocol
title: Standalone HTTP boundary
description: Applications keep session identifiers while agentd owns revisions and conversation state.
tags: [http, sdk, packages]
---

# Standalone HTTP boundary

A deployment can serve many applications without an Everruns control plane.
[Registration](../../src/install/mod.rs) validates the package against the
[runtime host](../../src/runtime/host.rs) before accepting it. Identical pushes
keep the revision. Updating an agent must leave existing conversations on
their original revision so redeploying a service cannot silently change a
turn already in progress.

The [Python client](../../sdk/python/agentd.py) uses the public gateway. Keep
the [OpenAPI document](../../openapi.json) aligned with the standalone routes
it describes. The [upstream session fixture](../../tests/fixtures/session-routes.json)
tracks a different surface and cannot substitute for that contract.

A refusal is a [problem document](../../src/install/problem.rs) with a stable
`code` and a `detail` people can act on. Only the public listeners shape it.
Fleet links and hosted controllers keep reading the plain reason, so handlers
answer plain text and one layer wraps it. A reason must never disclose more
than the [disclosure rules](../security/threat-model.md) allow.

A successful HTTP exchange can carry a failed turn. Check the terminal status
and retain the session ID across application restarts. A timeout leaves the
outcome unknown. Read history before issuing another request. For turns that
need [client tools](client-tools.md), the client must keep consuming events.

The [contract test](../../verifiers/api_contract.py) verifies the packaged
agent's exchange with a running daemon. Extend its coverage when changing
that flow. Authenticate users and enforce [membership](../security/threat-model.md)
before forwarding calls.
