---
type: Threat Model
title: Trust boundaries
description: Protect credentials and isolate tenants across public and internal listeners.
tags: [security, namespaces]
---

# Trust boundaries

- **Anonymous traffic.** Development mode accepts unauthenticated loopback
  requests and can import provider keys from the environment. Never proxy it
  publicly. [Startup](../../src/install/serve.rs) must reject a non-loopback development
  address and a normal install without credentials.
- **Cross-customer access.** The application authenticates its users and
  chooses their namespace. Derive it from trusted identity. Labels filter a
  stream and do not authorize access. Scope agent definitions, sessions and
  model secrets to the selected namespace.
- **Credential disclosure.** Keep API keys, sealing keys and model keys
  separate. Never log request bodies containing secrets. Provider reads show
  header names without values, and a vendor's error is redacted before it is
  returned. Restrict shard,
  executor and file-service listeners to trusted peers. Review the
  [production guide](../../docs/production.md) before exposing a gateway.
- **Product coupling.** A generic executor cannot assume access to a hosted
  token exchange. Inject services explicitly and check the [boundary](../foundations/upstream.md)
  when adding providers.

The [standalone verifier](../../verifiers/standalone.py) rejects missing and
invalid credentials. It does not exercise network policy or certificate rotation.

## Customer ticket access

The [helpdesk](../../examples/helpdesk/app.py) selects a namespace using
the authenticated customer's identity. It looks up tickets by owner and
ticket together before using the privileged daemon credential. A guessed
ticket must not reveal whether another customer owns it.

## Shared sessions

A namespace can contain private and shared conversations. A session ID or
speaker prefix is insufficient to authorize a room member. The application
must authenticate the principal and check membership on reads, writes, event
subscriptions and tool actions. Keep install credentials on the server.
The [room example](../../examples/multiuser.py) tests read and write denial
with fixed identities. Identity verification and revocation during a live
stream remain the embedding application's responsibility.

## Operator files

[Local snapshots](../../src/cli/snapshot.rs) hold the server lease, reject
links and publish a private directory. Use trusted volumes and keep external
sealing keys separately. [Key rotation](../../src/cli/rotation.rs) keeps the
caller ID stable and reads a replacement from stdin. Retire older keys only
after verifying the staged key. Both phases require a restart.

## Archive boundaries

[Pack cleanup](../../src/storage/packs.rs) compares the entire object key to
the canonical key for its parsed identity before computing the first pack
timestamp or deleting anything. Staging paths, nested keys and alternative
numeric spellings cannot establish ownership. The [regression tests](../../src/storage/packs/tests.rs)
exercise deletion and the legacy snapshot cutoff on both memory and file stores.
Keep local archive directories private. Size temporary space for decoded copies
and never rely on compression as an integrity check.

[Legacy segment retirement](../../src/storage/restore_points.rs) uses the same
complete-key rule. Both expiry and restore cleanup reconstruct the exact mark
from the store prefix, hour, session and segment before acting on it. An
unrecognized mark must leave live events and context intact without blocking
expiry of unrelated canonical marks. [Retirement tests](../../src/storage/restore_points/retirement_tests.rs)
exercise both paths with prefixed and unprefixed stores.
