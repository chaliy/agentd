---
type: Specification
title: Durability and recovery
description: Quorum commits and shipped recovery points cover different failures.
tags: [storage, recovery]
---

# Durability and recovery

A quorum acknowledges a normal step. The local [write-ahead log](../../src/storage/wal.rs)
and snapshot let a replica restart. A one-node installation with its object
store on the same disk loses both copies if that disk fails.

The leader [ships](../../src/storage/ship.rs) contiguous applied ranges to object storage.
Batching saves requests but creates an exposure window after correlated disk
loss. Admission slows or stops when shipping falls behind. A ten-second
shipping interval alone cannot promise a ten-second recovery point.

Session creation, move steps and the start of a non-repeatable tool require
shipping before acknowledgment. Otherwise independent shard restores could
disagree about ownership or silently execute an external effect twice.
If a recorded call has an unknown outcome, reconcile against the external
system before retrying it.

[Restore](../../src/storage/restore.rs) replays the archive and can incorporate a stopped
survivor. It claims a new incarnation, drops claims, advances epochs and
protects referenced objects from collection. Preserve the encryption key
separately. Rebuilding ciphertext alone cannot recover access to secrets.
Follow the [operator procedure](../../docs/operations.md).
