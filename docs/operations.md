# Guarantees & Operations

This page covers what `agentd` guarantees about your sessions and data, what
each failure mode costs, how to monitor a cluster with Prometheus, and how to
run point-in-time restores.

A server has these parts. `agentd serve` runs all of them in one process.

| Role | Does | Keeps state |
| --- | --- | --- |
| Cell node (`shard`) | Owns a slice of sessions: messages, events, workspace files, and SQLite databases. Each cell is 1 node locally, or 3 nodes replicating via Raft in HA. *(Called `shard` in CLI flags and Prometheus metrics.)* | Its local data directory (`/data`) and object storage (S3) |
| Executor | Runs turns: calls models and tools, committing each step back to the session's cell. | None; another executor picks up the turn if it stops |
| Gateway | Serves the HTTP API and `/v1/stream`, and routes each request to its session's cell. | None |
| File service (`fsd`) | Serves `/v1/fsd/`, which sandboxes mount session files from (see [File service (fsd)](fsd.md)). `agentd serve` and install gateways run it in process. | None; contents go to the object store and the cell records each change |

Start with the [quickstart](quickstart.md) for a single server or the
[Kubernetes guide](kubernetes.md) for a cluster.

## What agentd promises

When `agentd` answers a call (a message sent, a session created, a file
written), the write is **committed**: written and fsynced to disk on the
shard's node, or on two of its three nodes. `agentd` never answers before that,
and nobody (a stream, a listing, or the API) ever sees an uncommitted write.

After commit, the shard copies its log to the **object store** (S3, an
S3-compatible store, or a directory) every 10 seconds. The object store is the
disaster copy used to rebuild a shard when all disks are lost and to serve
point-in-time restores.

A node that finds a corrupt committed record in its local log refuses to start
from that log rather than silently dropping an acknowledged write. Recover it
from a healthy replica or a restore point; do not remove its log files to force
startup. File blobs are verified against their SHA-256 names on read, and a
mismatch fails the read.

What a failure costs depends on shard replication and where the object store
lives:

| Failure | One-node shard | Three-node shard |
| --- | --- | --- |
| `agentd` restarts or crashes | Nothing lost | Nothing lost; another node takes over within seconds |
| One node's disk is lost | Last 10 seconds of writes, at most 30 | Nothing lost |
| Two nodes' disks are lost | | Usually nothing: the third node's disk holds what it received |
| Every disk of the shard is lost | Last 10 seconds of writes, at most 30 | Last 10 seconds of writes, at most 30 |
| The object store is on the lost disk or machine | Everything | Everything |

The 30-second bound is enforced: a shard whose object-store shipping falls more
than 30 seconds behind stops accepting new turns until it catches up.

Three writes are never in that 10-to-30-second window, because losing them
would break session invariants or duplicate side effects: a session's creation,
every step of a session move between shards, and the `tool.started` record of a
tool call that must not run twice. `agentd` answers these **ship-first** writes
only once the object store holds them. Consequently:

- **A tool call that must run at most once never runs twice**, through any
  failure that leaves one disk or the object store. If the call's outcome was
  lost, the agent is told the outcome is unknown; the call is not replayed on
  its own. Each call carries a stable idempotency key across attempts (see
  [Durable execution](https://everruns.com/docs/explanation/durable-execution/#guarantees)).
- **A session is never lost from the directory** that locates its shard.

What else holds:

- **One writer per session.** An executor that lost its turn lease (stalled or
  session moved) cannot commit further writes to it.
- **Turns survive crashes.** A turn continues after its executor stops or its
  shard leader changes, directly from the session's log.
- **Streams have no gaps.** A session's event stream resumes from `since_id`
  with no gap and no duplicate across restarts and shard moves.
- **File and SQL reads are linearizable.** A read after a write sees the write,
  whichever replica answers.
- **Spend stays within balance.** With the control plane unreachable, running
  turns use their local allowance and then wait.
- **Overload is shed, not crashed into.** Near its memory limit a shard stops
  accepting new sessions (level 1), answers new messages with `429` and
  `Retry-After` (level 2), and at 95% stops starting new turns while running
  turns finish (level 3). At 98% a node cleanly restarts itself (exit code 75)
  only while every other voter is healthy and catching up is clear. An executor
  admits turns against free memory and hands off its newest turns at 95%.
- **Large payloads stay out of memory.** Messages, inputs, and event payloads
  over 256 KB live in the object store and are loaded on demand.

What `agentd` does **not** promise:

- That an already-visible normal write survives losing every disk of a shard:
  it may fall within the last 10 seconds (at most 30).
- That a tool declaring itself idempotent runs only once: after a crash it runs
  again and should forward its idempotency key so the repeat is harmless.
- Latency bounds. `agentd` reports its latency histograms via Prometheus but
  does not enforce a latency SLA.

## Choose a setup

- **Keep the object store off the shard's machine.** Set
  `AGENTD_STORE=s3://bucket/prefix` or configure the [Kubernetes chart](kubernetes.md)
  with `store` and `storeEnvSecret`.
- **Run three shard nodes to survive a lost node or disk** while retaining quorum.
  Spread the nodes across three zones and allow for leader election delays.
- **Give shard nodes memory headroom.** Set container memory limits to roughly
  1.5× `AGENTD_MEMORY_BUDGET_MB` (`ha.shard.memoryBudgetMb`) so
  snapshots have working room.
- **Verify a new object store before relying on it:**

  ```bash
  docker compose run --rm --no-deps agentd admin store-check
  ```

  `store-check` exercises the exact object-store semantics restores rely on
  under a temporary prefix it removes afterward, prints JSON, and exits
  non-zero on any failure.

## Watch it

Each shard node and executor exposes Prometheus metrics at `/metrics`. Key
alerts:

| Metric | Meaning | Alert when |
| --- | --- | --- |
| `agentd_shard_slo_ship_lag_p99_seconds` | Age of the oldest write not yet in the object store | Above 15 s (at 30 s the shard stops taking new turns) |
| `agentd_shard_slo_admit_p99_seconds` | Time to commit an incoming message | Above 100 ms |
| `agentd_shard_slo_ship_first_p99_seconds` | Time to commit ship-first writes | Above 100 ms |
| `agentd_shard_overload_level` | `0` normal, `1` full, `2` shedding (429), `3` emergency | Sustained at 2 or higher: add memory or another shard |
| `agentd_memory_actions_total{action="restart"}` | Self-restarts at the memory limit (executors exit 75) | Any: memory budget is too tight for load |
| `agentd_memory_oom_kills_total` | Kernel OOM restarts | Any |
| `agentd_memory_bytes{source}` | Memory breakdown: `events`, `raft_log` (capped by `agentd_memory_cap_bytes`), `unaccounted`, `fragmentation` | `unaccounted` above 15% of limit |
| `agentd_shard_commit_stalled` | `1` while Raft writes cannot commit | Lasts minutes: quorum lost, partition, or disk stall |
| `agentd_shard_catching_up` | `1` while a replica replays log after restart | Lasts long: reduced fault tolerance until caught up |

Inspect live shards and sessions (read-only):

```bash
# Against a standalone install gateway
export AGENTD_URL=https://agentd.example.com AGENTD_API_KEY=...
agentd inspect shards
agentd inspect session <session-id>
agentd watch <session-id>

# Or inside Docker Compose
docker compose exec -e AGENTD_API_KEY agentd agentd inspect shards
docker compose exec -e AGENTD_API_KEY agentd agentd inspect session <session-id>
```

### Read health from the stream

`GET /v1/stream` carries `Health` records with metrics per namespace.

Health records normally keep their existing inline `orgs` array. A large
population above the inline budget returns `413 Payload Too Large` with directions
to retry using `?health=references-v1`; the refused record does not advance the
cursor. If it is encountered after SSE headers were sent, an `error` event carries
`health_population_reference_required` without an event id, then closes the stream.
Reconnect from the last delivered cursor with the reference mode enabled.

In reference mode, the oversized record has the distinct type
`HealthPopulationReferenceV1`, its original primary position and global metrics,
and a `population` descriptor. It does not masquerade as a Health record with an
empty population. The descriptor identifies its shard source, incarnation, index,
ordinal, org count, population digest, and a relative `population_url`.

Follow that URL using the same install credential in the Authorization header.
`GET /v1/stream/health-population` returns one bounded `HealthPopulationPageV1`:
up to 1,024 org rows, the unchanged primary identity and population digest, the
part's digest, and `next_part` (null at the end). Replace the URL's `part` value
with `next_part` to continue. These part numbers do not create new feed ordinals
or repeat the primary Health counters. Reference pages require the install's
normal API-key, mTLS or admin-JWT authorization; no credential appears in the URL.
References expire with archive retention and return `410 Gone` when trimmed.

## Rehearse a local upgrade

This procedure is for one stopped server using the local store inside
`--data`. A separate store, external key or application database needs its
own coordinated backup. For replicated deployments use the [restore
procedure](#restore) and rehearse in an isolated cluster.

To test a build before touching your data, download the [0.1.2 binary](https://github.com/everruns/agentd/releases/tag/v0.1.2)
for your platform, check the archive against `SHA256SUMS` and extract it.
From a source checkout, run the following with the path to that binary.

```bash
cargo build --locked --bin agentd
python3 verifiers/upgrade.py /path/to/agentd-0.1.2
```

The verifier creates a temporary conversation on 0.1.2, continues it on a
copy with the new build, then reopens the original with 0.1.2. It uses a
simulated model. Rehearse with your own data separately.

1. Record `agentd --version`, the image digest or binary checksum and the
   [matching API contract](api.md). Save your configuration and key references.
   Stop new work and let active turns finish. Stop the process completely.
2. Copy the **whole** directory to a new restricted location, including
   `dp.key` if present. The following commands assume `./agentd-data`
   and a separate, protected backup volume mounted at `/mnt/backups`.

```bash
umask 077
backup="$(mktemp -d /mnt/backups/agentd.XXXXXXXX)" &&
  cp -a ./agentd-data "$backup/data"
```

3. Keep that copy immutable. In an isolated environment without production
   network access, start the candidate version against a second copy.
   Use a fresh test API key and the original encryption key. Schedules and
   queued work can resume as soon as the process starts.

```bash
testdir="$(mktemp -d)" &&
  cp -a "$backup/data" "$testdir/data" &&
  export AGENTD_API_KEY="$(openssl rand -hex 24)" &&
  AGENTD_API_KEYS="check:$AGENTD_API_KEY" agentd serve \
    --listen 127.0.0.1:17700 --data "$testdir/data"
```

4. Check `curl -fsS http://127.0.0.1:17700/health`. With that test key
   and `AGENTD_URL=http://127.0.0.1:17700`, read a known session with
   `agentd history SESSION_ID`. Check a test write using a simulated
   provider. Stop the candidate before switching traffic.
5. Keep writes paused until the decision. To roll back, start the old
   binary with the untouched old directory and original configuration.
   Do not assume an older binary can open upgraded data. Once new writes
   start, restoring the older copy loses those writes.

## Rotate provider credentials

For a named provider, replace the value under its existing secret name.
This preserves the provider's endpoint and request settings. Check
`agentd secrets list` for other users of the same secret first. Retain the
old value in a secret manager for rollback. In a shell with the new
credential supplied by that manager, run the following for the default
namespace on a current build.

```bash
agentd secrets set openai-key --from-env NEW_OPENAI_API_KEY
agentd providers check openai
```

Allow for cached keys and in-flight turns. Verify a fresh test turn and
confirm use of the new key with the vendor before revoking the old one.
Listing models alone cannot prove which key served a turn. Inspect any
[session or agent overrides](models.md#a-different-key-for-one-agent)
separately. If the check fails, restore the old value under the same name.
This procedure does not rotate the daemon's API or data encryption keys.

## When requests slow down

| Signal | First response |
| --- | --- |
| HTTP 429 and rising overload level | Honor Retry-After, limit new work and check RSS against the configured budget and container limit. |
| Busy executor slots and normal memory | Check upstream latency and model quota before increasing concurrency. |
| Model unavailable | Check the namespace, provider and overrides, then refresh the catalog. |
| A client lost its connection | Read session history and follow events before deciding whether to resubmit. |
| Recovery lag growing | Check object-store errors and available disk space before restarting nodes. |

## Restore

The object store keeps every point in the last 7 days restorable
(`AGENTD_RESTORE_WINDOW_HOURS` changes the window). A restore rebuilds the
shard into empty data directories as a new incarnation; late messages from
before the rebuild are rejected.

Stop the shard's nodes and executors first. Always inspect with `--dry-run`
before writing.

### Archive compatibility

Current source builds stream archived snapshots into memory as shard state.
During recovery, leave temporary disk space for the decoded snapshot and
the new checkpoint. A small compressed file can expand substantially.

The daemon continues to write plain snapshots. Rust embedders can opt into
zstd archive copies on a local Unix file store with
[`Store::with_archive_encoding(ArchiveEncoding::Zstd)`](../src/storage/archive_write.rs).
Upgrade every reader before enabling this. Older binaries cannot read these
copies, and disabling compression only changes future writes. Keep a
compatible recovery binary. Local Raft checkpoints and retention stay unchanged.

A listing alone cannot reveal a lost final log segment. If your application
records successful shipments independently, use
[`state_at_known_tip`](../src/storage/restore.rs) to check the recovered
incarnation and minimum log index against that record.

### Restore a server or shard

**Single server.** Use the same data directory and store URL as the
original `agentd serve` installation. Restore the original encryption
keys and object store first. Here the data directory is `/data` and the
backups are in S3.

```sh
agentd admin restore --single-node-data /data \
  --store s3://my-bucket/agentd --dry-run
```

Inspect the proposed recovery point before removing `--dry-run`. The
target node directory must be empty. If a stopped node survived, keep
its data separately and supply its path with `--survivor`. The rebuild
saves the local address that startup will reuse.

**Three-node shard that lost two nodes:** pass the stopped survivor's data
directory so nothing it received is lost, alongside empty directories for all
three nodes:

```bash
agentd admin restore --shard 0 --survivor /mnt/survivor-data \
  --node 1=/data/1 --node 2=/data/2 --node 3=/data/3 --dry-run
```

The survivor must still hold the object store's last shipped log entry (or have
purged exactly through it) so restore can verify snapshot continuity. If that
overlap was purged, restore stops rather than loading an unverified snapshot;
use another survivor or restore from the object store alone.

**Point-in-time restore**, for example before a bad release: add `--at` with an
RFC 3339 timestamp. Everything after that moment is discarded from the shard:

```bash
agentd admin restore --shard 0 --at 2026-11-22T14:00:00Z --node 1=/data --dry-run
```

**One namespace only**, on a running data plane, leaving all other
namespaces untouched:

```bash
agentd admin restore-org --org NAMESPACE --at 2026-11-22T14:00:00Z
```

In the standalone image the binary is `/usr/local/bin/agentd`. The HA chart sets `AGENTD_TOPOLOGY` and `AGENTD_STORE`, which restore commands also read.

## Check your deployment

The [verification guide](../verifiers/README.md) distinguishes local
restart checks from simulated failure tests. Before relying on a recovery
plan, test the object store and rehearse restoring a copy of your data in
an isolated environment. The [scale report](../verifiers/agents-75k/RESULTS.md) explains which
measurements came from upstream infrastructure.

## Local backup commands

On current builds, stop the local server first. Choose a **new** directory
on a trusted backup volume. The command holds the same exclusive lock as
`serve` and copies the local store and any local sealing key. Protect the
copy as production data. Back up external stores and keys separately.

```sh
agentd admin backup --data ./agentd-data /mnt/backups/agentd-before
agentd admin restore-local /mnt/backups/agentd-before --data ./rehearsal
```

Use an isolated environment to check history before switching to restored
data. For object stores follow [Restore](#restore).

## Rotate an API key file

Use this workflow for a private file owned by the server user and passed to
`serve --api-keys-file`. Read a new random secret of at least 24 characters
from your secret manager. Keep the existing caller ID so controller ownership
stays unchanged. Here the caller ID is `app`.

```sh
printf '%s' "$NEW_SECRET" | agentd admin keys rotate --file keys/api-keys app
```

Restart the server with that file. Switch clients to the new secret and
verify access. Keep the old key until every client has switched.

```sh
AGENTD_API_KEY="$NEW_SECRET" agentd doctor
printf '%s' "$NEW_SECRET" | agentd admin keys rotate --file keys/api-keys app --retire-old
```

Restart again and confirm the old credential is refused. Remove any copies
from `AGENTD_API_KEYS`, which adds keys independently of the file.

## Monitoring assets

Import the [Grafana dashboard](../infra/monitoring/agentd.json), select a
Prometheus data source and add the [alert rules](../infra/monitoring/agentd.rules.yml)
to Prometheus `rule_files`. Scrape the internal node and executor metrics
endpoints. The dashboard covers commit stalls, storage lag, admission
latency, overload, memory and OOM kills. Adjust thresholds for your workload.
