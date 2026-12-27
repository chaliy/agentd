# What the 75k verifier measures

The verifier tests how [cells and executors](architecture.md) scale together.
The goal is 75,000 sessions across three shards, with one turn per session
every six minutes. That implies about 208 turns per second at steady state.
The full test also checks streaming clients, failures, recoverability and
cost. A count of created sessions alone cannot establish that capacity.

## Historical results

The [upstream ledger](../verifiers/agents-75k/results.jsonl) contains 39
records from Everruns, including 11 imported fleet runs. The last import,
run `46783004249` on December 2, 2026, recorded the following observations.

| Metric | Historical observation |
| --- | ---: |
| Sessions reported | 74,790 |
| Peak sessions | 82,271 |
| Turns completed | 598,320 |
| Throughput | 86.7 turns/s |
| Reported errors | 0 |
| Peak node RSS | 4,457 MB |

The historical gate counted 95% of the target as a full-size attempt.
The current verifier excludes this import because it lacks driver
reconciliation. The run also omitted the coding workload and did not
measure an hour of steady memory use. **This standalone release has no
verified 75k capacity result.**

## Reproduce the offline check

Use Python 3.11+, Git, tar and the pinned Everruns dependency fetched by
Cargo. Run from the agentd repository root.

```sh
cargo fetch --locked
just verify-75k
```

The [runner](../verifiers/agents-75k/verify) executes the pinned verifier's
model and coding workload checks, mapping watched runtime files to this
checkout. The offline run scored **9.32/100** and credited zero proven
sessions. Its 11 coding scenarios differed from the reference profile by
at most 1.9% against a 10% tolerance. The score measures available evidence.
Zero credited sessions means the qualifying evidence is missing.

Read `target/verifiers/agents-75k/<time>/report.md` and `report.json` for
exclusions and assumptions. The reports include upstream commands that
require the Everruns workspace. The local runner cannot dispatch a fleet.
A new capacity claim needs a measured deployment of this exact build,
reconciled driver totals and concurrent stream evidence. See the
[full verifier](https://github.com/everruns/everruns/tree/dcb14685fbc7006e06912f12dc2117675c39ff66/verifiers/agents-75k).
