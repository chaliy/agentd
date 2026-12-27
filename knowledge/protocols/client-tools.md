---
type: Protocol
title: Client tool delivery
description: Applications authorize and execute client tools while agentd tracks the waiting turn.
tags: [tools, events, retries]
---

# Client tool delivery

Client tools let the caller keep privileged operations beside its own data.
Treat every model request as untrusted input. Check the user's authority,
validate arguments and dispatch only named tools. The [Daytona adapter](../../examples/daytona/app.py)
keeps sandbox credentials outside the model and limits edits to a comparison.

Use the original call ID when returning a result through the
[gateway](../../src/gateway/v1.rs). A client that waits for a terminal answer
before handling requests can strand the turn. The [example loop](../../examples/client.py)
polls recent events for short sessions. A durable consumer needs a resumable
cursor and a record of completed effects.

A crash between an external write and result submission can leave the effect
committed while the session still waits. Use the call ID as an idempotency
key where supported. Otherwise reconcile with the external system before
retrying. [Shard recovery](../execution/recovery.md) cannot roll back external writes.

[Detached server tools](../../src/execution/detach.rs) have a different
owner. The shard retains a waiting record so an executor can release its
slot during a long call. The application does not fulfill that record.
