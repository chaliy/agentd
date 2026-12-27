---
type: Playbook
title: Knowledge maintenance contract
description: How contributors preserve agentd design decisions and maintain its OKF v0.2 bundle.
tags: [agentd, knowledge, okf]
---

# Knowledge maintenance contract

This bundle is the durable engineering memory of standalone agentd. It follows
[Open Knowledge Format v0.2](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md).
Start at the [index](index.md) and follow the relevant domain links.

## What to preserve

- Record the contract, why it exists, its failure modes and what evidence
  would invalidate it. Link to the enforcing code and tests. Explain rejected
  alternatives when their costs are easy to miss.
- Update affected concepts in the same change as a decision, invariant,
  constraint, threat, terminology, test strategy or operational policy change.
  Update the immediate index when moving or adding concepts. Repair incoming
  links and summarize significant changes in the [log](log.md).
- Mark future goals **Open** or **Required**. Separate targets from observed
  behavior. Keep stable identifiers when revising a contract.
- Keep exact commands in the [justfile](../justfile), wire shapes in the
  [API contract](../openapi.json), run evidence under [verifiers](../verifiers/)
  and public guidance under [docs](../docs/). Leave scratch plans, transcripts
  and build output out of the bundle.

## Layout and enforcement

The root index declares only `okf_version: "0.2"`. Each directory has an
`index.md` with headings and one relative list link per immediate concept,
subdirectory and log. Domain indexes and the root log have no frontmatter.
Group log entries by calendar date under unique `## YYYY-MM-DD` headings,
newest first.

Each concept has YAML frontmatter with a nonempty `type`, `title` and
one-sentence `description`. Use tags to help search. Link between concepts
using relative paths. Split concepts when readers need different evidence
or the underlying decisions change independently.

Run `just check-okf` after edits. It exercises the [local checker](../verifiers/okf.py)
and its [regressions](../verifiers/test_okf.py), then runs the upstream
linter when installed. [CI](../.github/workflows/ci.yml) requires both.
