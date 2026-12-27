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

[Prompt parts](../../src/storage/prompt_parts.rs) support tracing a model
request without repeating its full input in replicated events. The writer
stores new parts in a [pack](../../src/storage/prompt_packs.rs) before
publishing references. A cache miss after restart can cost another write.
It cannot be the only way to find a referenced object.

Prompt capture is best effort. When storage fails the generation event can
survive without a complete trace. Do not infer from a missing trace that a
model call never occurred.
