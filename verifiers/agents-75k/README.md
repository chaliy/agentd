# 75k evidence

[Results and limitations](RESULTS.md) · [Original MIT-licensed verifier and ledger](https://github.com/everruns/everruns/tree/dcb14685fbc7006e06912f12dc2117675c39ff66/verifiers/agents-75k)

Run `verifiers/agents-75k/verify --fetch` then `verifiers/agents-75k/verify --quick`.
Alternatively set `EVERRUNS_CHECKOUT` to a Git checkout containing the pinned
commit. Only Git-tracked verifier inputs from that commit are run. The wrapper
maps watched agentd sources into a scratch tree. Hosted components are absent,
so the report cannot establish freshness for those components. Passing this
command means the offline checks ran, not that the target was reached.

Keep `results.jsonl` byte-identical to the upstream ledger. On a historical baseline
update compare the new ledger, refresh the copy and update the guide together.
Keep local measurements separate.
