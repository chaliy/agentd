---
type: Architecture
title: Stored objects
description: History and workspace objects preserve session state while prompt capture serves diagnostics.
tags: [storage, history, trace]
---

# Stored objects

Packing reduces object-store requests by sharing one physical write across
logical records. [History packs](../../src/storage/packs.rs) still address
individual segments. Restoration and collection must respect surviving
references even when another record in a pack expires. Apply the same
[recovery rules](recovery.md) when reviewing [workspace files](../../src/session/files.rs).

## Replay dependencies

[Replay manifests](../../src/storage/replay_manifest.rs) collect typed pack IDs
during command, shard state or log serialization. Reject opaque multipart
data and exhausted budgets rather than returning an incomplete set. Pages
are immutable and individually verified. The manifest binds the source bytes.
A cursor reads one page per call and duplicates can occur across pages.

The API does not register a garbage collection root or prove that a referenced
object exists. Ordinary writers and cleanup do not depend on it. A change to
retention would require complete coverage of all writers, including old
formats, in-flight writes, restore pins and pending feed references.

## Prompt tracing

[Prompt parts](../../src/storage/prompt_parts.rs) support tracing a model
request without repeating its full input in replicated events. The writer
stores new parts in a [pack](../../src/storage/prompt_packs.rs) before
publishing references. A cache miss after restart can cost another write.
It cannot be the only way to find a referenced object.

Prompt capture is best effort. When storage fails the generation event can
survive without a complete trace. Do not infer from a missing trace that a
model call never occurred.
