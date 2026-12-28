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
turn already in progress. The id in the path identifies an agent, so a
definition may leave its [name](../../src/install/agent_name.rs) out. A name that
differs is kept and the push warns, except from a controller that sends a catalog
card, whose ids are its own.

A [provider](../../src/install/providers.rs) is an object of its own between an
agent and a secret: the agent names the provider, the provider names a driver
and a secret. Keys can then rotate, and endpoints change, without a new agent
revision. An agent or session may override the key and nothing else, so a
narrower key never has to repeat the endpoint it is for. An agent may be pushed
before its provider. That push warns instead of failing, since controllers
create the two in either order. An executor remembers providers briefly but
never that [one is missing](../../src/capabilities/providers.rs), because the
person who reads that error creates the provider and retries at once. Creating a provider through a secret's `bind`
is deprecated and writes the same record.

[Model listing](../../src/execution/model_listing.rs) runs on an executor, the
only role that opens secrets. Executors take no incoming calls, so the
directory shard's leader holds the request until one picks it up.

The [client libraries](../../docs/clients.md) use the public gateway. Each
event reader follows one connection so the application can commit its own
cursor alongside the work it has processed. Missing live deltas are repaired
from complete messages. Never replay a paid send on transport failure.
A CLI provider check uses fresh discovery without a generation request.
Vendor catalog visibility is weaker evidence than a successful turn. Keep
the [OpenAPI document](../../openapi.json) aligned with the standalone routes
it describes. The [upstream session fixture](../../tests/fixtures/session-routes.json)
tracks a different surface and cannot substitute for that contract.

A refusal is a [problem document](../../src/install/problem.rs) with a stable
`code` and a `detail` people can act on. Only the public listeners shape it.
Fleet links and hosted controllers keep reading the plain reason, so handlers
answer plain text and one layer wraps it. A reason must never disclose more
than the [disclosure rules](../security/threat-model.md) allow.

The [command line](../../src/cli/args.rs) is a client of the same routes, so what
it prints as an error is the API's own reason. It adds only what a server cannot
know, such as an address where nothing listens. Results go to stdout and
everything else to stderr, which lets scripts and coding agents read a result
without filtering. Its guide is the public skill plus generated command help:
there is no third text to keep in step.

An agent on disk has the upstream package format. The CLI resolves a folder into
one self-contained definition before it pushes, so the server never reads files
for a client.

A successful HTTP exchange can carry a failed turn. Check the terminal status
and retain the session ID across application restarts. A timeout leaves the
outcome unknown. Read history before issuing another request. A completed turn
carries its [answer as plain text](../../src/gateway/wait.rs), the same words
`agentd run` prints, so simple clients need no knowledge of content parts. A
provider error's [wording](../../src/runtime/error_wording.rs) is settled before
the event is committed, so every read of the conversation agrees. For turns that
need [client tools](client-tools.md), the client must keep consuming events.

The [contract test](../../verifiers/api_contract.py) verifies the packaged
agent's exchange with a running daemon. Extend its coverage when changing
that flow. Authenticate users and enforce [membership](../security/threat-model.md)
before forwarding calls.

The [CLI](../../docs/cli.md) keeps daily commands at the root alongside
`serve`. Group independently deployed processes under `service` and installation
maintenance under `admin`. These groups organize help and confer no privileges.
`usage` reads model records over HTTP. Local container statistics belong to
`admin resources`. Older Helm charts still invoke the original role names,
so retain those entry points and test them alongside the grouped names. Profiles
supply their own credentials. A namespace selects agent, secret, provider
and session collections. Check an existing session's tenant before using a
controller key on an explicitly scoped command. This client check is only
an operator safeguard. Authorization still belongs on the server.

[Session preparation](../../src/install/namespace_sessions.rs) seeds
materialized package assets after explicit session files and before
capability defaults. A later create must never overwrite a workspace edit.
SDK event readers can opt into bounded reconnection with `follow`. Resume
from the last handled sequence and never retry a paid send automatically.
