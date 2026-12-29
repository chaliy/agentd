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
Stop every member of the lost shard first: a [feed acknowledgement](../../src/state/mod.rs)
names no incarnation, so a late one could drop records the rebuilt shard never sent.
Follow the [operator procedure](../../docs/operations.md).

## Archive recovery

The [restore reader](../../src/storage/restore_points.rs) streams the selected
snapshot into shard state. The [transport](../../src/storage/archive_codec.rs)
accepts plain copies and a single checksummed zstd frame with a bounded
decoded length. Enforce both the frame checks and the inner snapshot
protocol and seal. A failed or cancelled read must never return usable state.
The compatibility byte API still buffers its result. Seeding stages the raw
verified body on disk to preserve unknown fields and membership information.

A listing cannot distinguish an absent final log range from an idle shard.
Use [state_at_known_tip](../../src/storage/restore.rs) with the incarnation and
last index of an independently confirmed shipment. Neither a prepared write
nor the recovered listing can supply this evidence. A mismatched incarnation
or shorter recovered log fails the check.

The [local writer](../../src/storage/archive_write.rs) defaults to plain copies.
For a Unix file store an embedder may select zstd per instance. Verify the
staged bytes with the restore reader and publish the pack reference sidecar
before linking the archive into place. Conflicts require matching readback.
Keep checkpoint and rebuild formats, archive cadence and retention unchanged.

## Restored branches and feed history

A restored session writes on a new history branch. Revisions from different
branches cannot be compared, so the branch stays [pending](../../src/state/mutable_recovery.rs)
and emits no resource or lease records until the control plane has proven it
against the live session and switched to it. The [`Restore` model](../../tests/models/data-plane-v2/Restore.tla)
checks that the mirror then matches the session and that a slow proof or a
control plane backup cannot bring an old branch back.

A feed pointer names a sequence that a restore can reuse. The events are copied
to a sealed immutable manifest before the pointer is sent, and a restore,
forward or deletion [waits](../../src/state/custody.rs) for pointers still in the
feed. The [`Custody` model](../../tests/models/data-plane-v2/Custody.tla) checks that
an accepted pointer always gives its original event.

Both models treat a move as one step and leave ownership to `Moves`. They check
the design. The protocol simulation and bounded model do not exercise these
commands, so unit tests are the evidence for the code.
