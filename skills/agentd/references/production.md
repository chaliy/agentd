# Run agentd in production

Agree on the target with the user before changing a live system. Read the
[production guide](https://everruns.com/agentd/production/) for the version in
use.

## Before going live

- [ ] `--dev` is off, and an API key file, JWKS URL or client CA is set
- [ ] Traffic uses HTTPS, through a proxy or `--tls-cert` and `--tls-key`
- [ ] Only the HTTP API is reachable from outside, never the node ports
- [ ] Sessions are backed up to object storage on another machine
- [ ] `AGENTD_DP_KEY` comes from a secret manager and has a backup
- [ ] Memory limits are about 1.5 times `--memory-budget-mb`
- [ ] Alerts are set and a restore has been rehearsed

```sh
AGENTD_STORE=s3://my-bucket/agentd agentd serve \
  --listen 0.0.0.0:7700 --data /var/lib/agentd \
  --api-keys-file /run/secrets/agentd-api-keys \
  --tls-cert /run/secrets/tls.crt --tls-key /run/secrets/tls.key
```

The key file has one `id:secret` per line. Create `AGENTD_DP_KEY` once with
`openssl rand -base64 32` and store it before the first start. Losing it makes
every saved secret unreadable.

## One server or a cluster

| | One server | Cluster |
| --- | --- | --- |
| Process restart | Nothing lost | Nothing lost |
| Lost disk | Up to the last 30 seconds, if S3 is configured | Nothing lost |
| Lost machine | Down until restored | Another node takes over |
| Needs | A persistent disk, S3 for backups | Three nodes, executors, gateways, S3 |

Without object storage on another machine, a lost disk loses everything. Test a
new bucket with `agentd admin store-check --store s3://my-bucket/agentd`. It writes
under a temporary prefix and cleans up.

## Kubernetes

Confirm the cluster first with `kubectl config current-context`. The CLI needs
`kubectl` and Helm.

```sh
agentd k8s up                      # one pod
agentd k8s status
agentd k8s port-forward            # keep open, then use another terminal
export AGENTD_API_KEY="$(agentd k8s key)"
```

For high availability, start fresh. A single pod cannot be converted in place.

```sh
agentd k8s up --ha --store s3://my-bucket/agentd --store-secret agentd-store
```

`agentd k8s uninstall` keeps volumes and keys. **`agentd k8s destroy` deletes
them.** The [Kubernetes guide](https://everruns.com/agentd/kubernetes/) covers
the secrets, storage and plain Helm.

## Monitor

Nodes and executors serve Prometheus metrics at `/metrics`. Start with these.

| Metric | Alert when |
| --- | --- |
| `agentd_shard_slo_ship_lag_p99_seconds` | Above 15. At 30 new turns stop |
| `agentd_shard_overload_level` | 2 or higher for a while |
| `agentd_shard_commit_stalled` | 1 for minutes |
| `agentd_memory_oom_kills_total` | Any increase |

## Archive checks

The daemon writes plain copies. For a store populated by an embedder, check
whether it wrote zstd archives. Use a reader with support for that format and
allow temporary disk space for the decoded copy and target checkpoint.
Do not promise a downgrade can read compressed archives or infer that the
latest log is complete from the bucket listing alone.

## Restore

Stop the nodes and executors, keep the damaged data directory, and always run
with `--dry-run` first. The new data directory must not contain a `node/`
folder, and it needs the original encryption key.

```sh
agentd admin restore --single-node-data /data --store s3://my-bucket/agentd --dry-run
```

Show the user the proposed recovery point before running it for real. Cluster,
point-in-time and per-customer restores are in
[Guarantees and operations](https://everruns.com/agentd/operations/#restore).

## Changes to a running installation

Before upgrading, rehearse recovery with a stopped copy and a separate
test environment. Keep the original directory untouched until cutover.
For provider rotation, preserve the provider record and replace its
referenced secret, check scoped overrides and confirm the new credential
at the vendor before revoking the old one. See the
[operations runbook](https://everruns.com/agentd/operations/).

## Local operator commands

Check `agentd admin --help` first. On current builds, stop a local-store
server and use `agentd admin backup --data DATA BACKUP` followed by
`agentd admin restore-local BACKUP --data NEW`. Keep both copies private
and supply the same external key if configured. For key rotation pipe a new
secret from a secret manager to `agentd admin keys rotate --file FILE ID`.
Restart, verify the new credential with `agentd doctor`, then repeat with
`--retire-old` and restart again. Never print a secret or pass it as a flag.
