# Architecture

Your app talks to agentd over HTTP and remembers a session ID. The server owns
everything behind that ID: the conversation, its files, the work in progress and
the history. Any process of your app can send the next message, and any machine
of the cluster can answer it.

## The parts

![agentd horizontal scaling architecture: your app calls stateless Gateways over HTTP and reads GET /v1/stream; Gateways route each session to one of many independent Raft Cells (shards); adding Cells scales session capacity while adding stateless Executors scales concurrent turns; Cells ship logs to S3 every 10 seconds and ship-first before non-repeatable tools, while Executors page idle history on demand and call LLM providers, tools, MCP servers, and sandboxes.](assets/architecture.svg)

| Part | Does | Keeps on disk | Add more when |
| --- | --- | --- | --- |
| **Gateway** | Checks credentials and routes each request to its session's cell. Serves `/v1/stream` | Nothing | Requests or open streams pile up |
| **Cell** | Owns a share of the sessions. Commits every step | A log and snapshots | Sessions need more memory |
| **Executor** | Runs turns: calls models, tools and MCP servers | Nothing | Turns wait for a free slot |
| **Object store** | Holds old history, the event stream and restore points. S3 or a folder | Everything it is given | |

A cell is one Raft group: one node on a laptop, or three nodes that hold the same
sessions. The commands, the API and the metrics call it a **shard**.

`agentd serve` runs a gateway, one cell and one executor in a single process. A
cluster runs the same binary as separate processes. Your app calls the same API.

## What happens to a message

1. The gateway finds the cell that owns the session and passes the message on.
2. The cell writes it to disk, on two of three nodes in a cluster, and only then
   answers your app.
3. An executor takes the turn. It calls the model and the tools and sends every
   step back to the cell. Each step is committed before anyone can see it.
4. If a tool runs in your app, the turn waits. The executor is free for other
   work until your app returns the result.
5. Your app reads the answer, or follows the events as they are committed.

If an executor stops halfway, another one continues from the last committed step.
Each takeover gets a higher number, called a fence, so a delayed write from the
old executor is refused.

agentd cannot know whether an outside system finished a call that was cut off.
Tools that must not run twice are never repeated by themselves. See
[what agentd promises](operations.md#what-agentd-promises).

## On one machine

```text
Your app ── HTTP ──▶ 127.0.0.1:7700
                     agentd serve
                     ├─ gateway
                     ├─ executor ──▶ models, tools
                     └─ one cell ──▶ data directory
```

| In the data directory | Holds | Keep in mind |
| --- | --- | --- |
| `node/` | The log and snapshots | Use the same directory after a restart |
| `store/` | History, files and restore points | It is lost with the disk. Set `--store` to keep it elsewhere |
| `dp.key` | The key that protects your secrets | Without it, saved secrets cannot be read. Back it up |
| `internal.addr`, `topology.json` | Local wiring | agentd manages these. Never publish the internal port |

## In a cluster

```text
                       load balancer
                         │       │
                      gateway  gateway
                         │       │
          ┌──────────────┴───────┴─────────┐
       cell 0            cell 1        executors ──▶ models, tools
     A1  B1  C1        A2  B2  C2
          └────────────────┴───────────────┘
                     object store
```

A, B and C are separate zones, and every node has its own disk. If zone B is
lost, each cell still has two of its three nodes and goes on after a short pause.
If two zones are lost, the last node cannot commit alone. Follow
[Restore](operations.md#restore).

Only the gateway should be reachable from outside.

## How it grows

- **More sessions:** add cells. A new session goes to the least loaded one, so a
  large customer spreads over many cells.
- **More turns at once:** add executors. Each takes work from every cell.
- **More connections:** add gateways.

Idle sessions move their history to the object store and keep about 20 KB in
memory. A busy cell can hand sessions to another one between turns. Their history
is already in the object store, so little is copied, and your app sees no gap.

[Production](production.md) has the settings and [Kubernetes](kubernetes.md) the
commands.

## Choosing between Agentskit, agentd and Everruns

Use [Agentskit](https://github.com/everruns/agentskit) to run an agent inside
a Rust program. agentd hosts the same libraries behind HTTP and takes care of
durable sessions, recovery and routing. The [Everruns platform](https://everruns.com/docs/)
adds users, a web console and channels.
