---
type: Specification
title: Session ownership and execution
description: Raft groups own session state and fence stale executors across retries and moves.
tags: [raft, execution]
---

# Session ownership and execution

The gateway routes a session through the directory on shard zero. One shard
owns the writable copy. Its [hosting adapter](../../src/runtime/hosting.rs) turns engine
operations into replicated commands. The writer waits for local application
of its writes. Other replicas can lag, so a read on another node cannot
authorize a write. [Authority](../../src/raft/authority.rs) must check it at apply time.

An executor claims an epoch before advancing a turn. An old executor may
still return from a model call after reassignment. Its write must fail once
a newer epoch owns the session. A Raft leader change alone does not require
repeating the model call.

## Moving an idle session

Freeze the source at generation g. Prepare a copy at g+1. The directory
update transfers ownership, after which the target can activate and the old
copy can forward. If the target refuses, take ownership back at g+2 so a
late g+1 message cannot undo the rollback. A prepared copy alone grants
no write authority.

Keep decisions in [moves.rs](../../src/raft/moves.rs) shared by drivers and tests.
Exercise dropped replies and duplicate messages with the [protocol model](../../tests/protocol_model.rs).
See [recovery](recovery.md) for the cross-shard durability requirement.
