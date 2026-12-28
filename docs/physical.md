# Physical architecture

A **cell** (called a **shard** in the CLI) is a Raft group. Its replicas
vote on the same writes. Adding a second cell gives you a second group
that can own different sessions.

## One machine

With `agentd serve --dev --data ./agentd-data`, one process owns two
listeners. The application connects to `127.0.0.1:7700`. The gateway and
executor reach the shard through a separate loopback port recorded in
`internal.addr`. Only the executor needs to reach the model provider for
a turn in this example.

[![One development host. The CLI uses HTTP on port 7700. Inside one process the gateway and executor use private loopback HTTP to one shard, which writes to a local volume. The executor calls a remote model over HTTPS.](assets/physical-local.svg)](assets/physical-local.svg)

Increase `--slots` to let the executor run more turns concurrently. The
gateway, executor and shard still share the same process and fail together.
Keep development mode local because it accepts anonymous requests and
can import model credentials.

| Under the data directory | Purpose | Operational consequence |
| --- | --- | --- |
| `node/` | Local Raft log and snapshots | Reuse this directory on restart. A new empty volume starts without the old replica. |
| `store/` | Default archive, historical records and blobs | A disk failure also destroys this archive. Use a separate object store for disaster recovery. |
| `dp.key` | Wraps namespace data keys when no external key is configured | Back it up securely or supply the same key through `AGENTD_DP_KEY`. Data alone cannot decrypt the secrets. |
| `internal.addr` and `topology.json` | Private listener and local topology | Let the runtime manage these files. Never publish the private listener. |

The [single-node startup code](../src/install/single_node.rs) and
[serve command](../src/install/serve.rs) show how the listeners and paths are chosen.

## A replicated deployment

The [HA chart](../charts/agentd/templates/ha.yaml) runs seven pods by
[default](../charts/agentd/values.yaml) when HA is enabled. Two gateway pods
serve the API, two executor pods pull turns and three shard pods replicate
**one** cell. Each shard pod has its own persistent volume claim (PVC).

[![Private Kubernetes network with a gateway Deployment, an executor StatefulSet and a three-voter shard StatefulSet. Ingress forwards to port 7700. Gateways and executors use shard HTTP port 7000. Raft peers use port 7001. Each voter has a PVC and all roles share an external object store.](assets/physical-cluster.svg)](assets/physical-cluster.svg)

Arrows show who initiates each request. The shard also sends usage
events back to the gateway. The example adds a TLS ingress
and uses HTTPS for external services. The chart creates a ClusterIP Service
by default. You provide the ingress, egress rules and object store.

| Connection | Protocol and destination | Traffic |
| --- | --- | --- |
| Application → ingress → gateway | HTTPS 443, then HTTP 7700 | JSON requests and server-sent events |
| Gateway → shard | HTTP 7000 | Look up session ownership, query state and propose writes |
| Executor → shard | HTTP 7000 | [Pull turns](../src/cluster/remote.rs) and submit results |
| Shard → gateway | HTTP 7700 | Forward usage events and request spend allowances |
| Shard ↔ shard in the same cell | [Raft over HTTP](../src/cluster/network.rs) 7001 | Votes, log replication and snapshots |
| Gateway, shard and executor → object store | S3 over HTTPS 443 | Shared history, files and recovery data |
| Executor → external services | HTTPS 443 in this example | Model calls and remote tools |

Keep ports 7000 and 7001 private. Port 7000 on an executor pod is a
separate listener used for health checks. TLS at the ingress protects the
client connection. Use network policies to restrict traffic between pods.

### Scale by workload

| Scaling group | Deployment control | What changes |
| --- | --- | --- |
| Gateway Deployment | `ha.gateway.replicas` | Add pods for more HTTP requests and open streams. |
| Executor StatefulSet | `ha.executor.replicas` and `ha.executor.slots` | Two pods with 64 slots each offer 128 concurrent slots. Model quotas can still limit throughput. |
| Shard StatefulSet | `ha.shard.nodes` | Choose the voter count at deployment. A three-voter cell tolerates one lost voter. Five tolerate two. |

### Scale session capacity

The diagram below shows an **extended topology** with a second cell.
The chart configures only shard 0. Adding shard 1 requires a separate
Raft group, its own volumes and an updated topology. The directory on
shard 0 tracks which cell owns each session. Redistribute sessions to
use the new capacity.

[![Two rows of voters across three zones with one disk per voter. Zone B is down. Voters A1 and C1 retain quorum in shard 0, and A2 and C2 retain quorum in shard 1.](assets/physical-zones.svg)](assets/physical-zones.svg)

Each column is a failure zone. Each row votes independently. Configure
pod placement and volume provisioning across zones to obtain this layout.
The chart does not enforce it. The object store cannot cast a vote.

The [file service](fsd.md) normally runs in the gateway. A dedicated
`agentd service fsd` listener can isolate file transfers from API traffic.

## Walk through a failure

Suppose B1 leads cell 0 when zone B goes offline. A1 and C1 can still
reach each other. Together they have the two votes needed to elect a leader
and commit new writes. In this example A1 wins the election.

```mermaid
flowchart TB
    accTitle: How cell 0 recovers after losing its leader
    accDescr: B1 fails. A1 and C1 elect A1. Writes resume with two voters. When B1 returns it catches up as a follower.
    loss["Zone B offline<br/>Leader B1 lost"]:::external
    loss -->|Timeout| vote["A1 and C1 vote for A1"]:::runtime
    vote -->|2 of 3 votes| leader["A1 becomes leader"]:::process
    leader --> writes["Writes resume"]:::state
    writes -.->|B1 returns| rejoin["B1 rejoins as a follower"]:::runtime
```

Clients may see a brief interruption during the election. Cell 1 elects a new
leader only if it lost its own leader. If zones B and C both disappear, the
remaining replica in each cell cannot commit alone. Preserve the surviving
disks and consult the [recovery procedure](operations.md) before attempting a restore.

The recovery point depends on the last shipped data and any surviving replica.
A model or tool may have performed an external action immediately before the
crash. Reconcile unknown outcomes before repeating an irreversible call.

For credentials, storage configuration, sizing and Kubernetes commands,
continue to [Production and high availability](production.md).
