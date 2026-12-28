# Physical architecture

A **cell** is one Raft group. The CLI, metrics and code call it a **shard**.
Three replicas of a cell protect the same sessions. Three independent cells
can hold different sessions. This distinction determines how you add
capacity and which failures a deployment can tolerate.

## One machine

One `agentd serve` process handles requests, runs turns and stores session
state. In development, the application connects to `127.0.0.1:7700`.

```mermaid
flowchart TB
    accTitle: Standalone agentd on one machine
    accDescr: The application connects to the gateway. A single shard holds the session and the executor calls models and tools. The shard keeps a local log and archives history in a file or object store.
    app([Application]):::external -->|HTTP / SSE| api
    api["Gateway<br/>+ file API"]:::process --> shard[Single shard]:::runtime
    shard <-->|Turns| worker[Executor]:::runtime
    shard --> store[("Local log<br/>+ archive")]:::state
    worker --> model([Models + tools]):::external
```

With `agentd serve --dev --data ./agentd-data`, the gateway is the public
interface. The node uses a separate loopback listener. Keep development mode
local because it accepts anonymous requests and can import model credentials.

| Under the data directory | Purpose | Operational consequence |
| --- | --- | --- |
| `node/` | Local Raft log and snapshots | Reuse this directory on restart. A new empty volume starts without the old replica. |
| `store/` | Default archive, historical records and blobs | A disk failure also destroys this archive. Use a separate object store for disaster recovery. |
| `dp.key` | Wraps namespace data keys when no external key is configured | Back it up securely or supply the same key through `AGENTD_DP_KEY`. Data alone cannot decrypt the secrets. |
| `internal.addr` and `topology.json` | Private listener and local topology | Let the runtime manage these files. Never publish the private listener. |

The [single-node startup code](../src/install/single_node.rs) and
[serve command](../src/install/serve.rs) show how the listeners and paths are chosen.

## A replicated deployment

This deployment has two cells. Each spans three zones and can lose one
replica. Adding executors lets more turns run at once without changing
which cell owns a session.

```mermaid
flowchart TB
    accTitle: Two replicated cells behind a pair of gateways
    accDescr: A load balancer distributes HTTPS requests to two gateways. On the private network each cell has one voter in each of three zones. The cells share object storage. Executors pull turns and call models and tools.
    app([Application]):::external -->|HTTPS| lb[Load balancer]:::runtime
    lb --> g1[Gateway 1]:::process
    lb --> g2[Gateway 2]:::process
    g1 & g2 --- net[Private network]:::artifact
    net --- cells["Cell 0 + directory<br/>A1 · B1 · C1<br/><br/>Cell 1<br/>A2 · B2 · C2"]:::runtime
    net --- pool[Executors]:::runtime
    cells --> store[(Shared object store)]:::state
    pool --> tools([Models + tools]):::external
```

Here A, B and C are independent failure zones. Each node has its own persistent
volume. A1, B1 and C1 vote together. A2, B2 and C2 form the other quorum.
The directory on cell zero records the owner of each session. A client
continues using the same session ID after a move.

| Process | Placement | Scale when |
| --- | --- | --- |
| `agentd service gateway --install` | Behind TLS termination or with its own TLS listener | HTTP requests or open SSE connections saturate the gateway |
| `agentd service shard` | Stable identity and a dedicated disk per replica | Add a cell when session memory or write traffic exceeds a cell's capacity |
| `agentd service executor` | Private workers with approved outbound access | Ready turns queue while slots are busy |
| `agentd service fsd` | Optional separate file service reachable from authorized sandboxes | File transfer traffic competes with session requests |

Keep inter-node traffic private. Only expose the gateway and explicitly
authorized file access. An object store carries history and restore points.
It cannot cast a Raft vote.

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
