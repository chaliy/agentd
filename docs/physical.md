# Physical architecture

A **cell** is one Raft group. The CLI, metrics and code call it a **shard**.
Three replicas of a cell protect the same sessions. Three independent cells
can hold different sessions. This distinction determines how you add
capacity and which failures a deployment can tolerate.

## One machine

```text
Application ── HTTP / SSE ──▶ 127.0.0.1:7700
                              agentd serve
                              ├─ gateway and file API
                              ├─ executor ───────────▶ provider / MCP service
                              └─ one cell
                                 ├─ local log and snapshots
                                 └─ file store or remote object storage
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

```text
                        application
                             │ HTTPS
                       load balancer
                         │       │
                      gateway  gateway
                         │       │
      private network ───┴───────┴───────────────┐
          │                    │                  │
    cell 0 + directory       cell 1          executor pool
    A1    B1    C1         A2   B2   C2           │
    │     │     │          │    │    │            └─▶ models and tools
    └─────┴─────┴──────────┴────┴────┘
                  shared object store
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

If zone B disappears, each cell still has two voters. A cell that lost its
leader must elect another, so clients can see a brief interruption. If both
B and C disappear, the remaining node cannot commit alone. Preserve its disk
and consult the [recovery procedure](operations.md) before attempting a restore.

The recovery point depends on the last shipped data and any surviving replica.
A model or tool may have performed an external action immediately before the
crash. Reconcile unknown outcomes before repeating an irreversible call.

For credentials, storage configuration, sizing and Kubernetes commands,
continue to [Production and high availability](production.md).
