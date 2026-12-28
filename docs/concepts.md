# Concepts

## One server, many sessions

Install agentd once. Register an agent by name, then create a session each
time a user starts a conversation. Your app stores the session ID alongside
the user or ticket that owns it. Send the next message to that same session
from any authorized application instance.

For example, a shop wants an assistant to answer “Where is my order?” and let customers
change delivery addresses before dispatch. The shop owns the customer login
and its order database. The assistant needs a conversation that can survive
a restart and a way to ask the shop for current information.

## What the application sends to agentd

| Concept | Example | Lifetime |
| --- | --- | --- |
| Namespace | `bike-shop` | The shop's isolation boundary for agents, providers, secrets and sessions |
| Agent | `orders` | A named definition containing instructions, a model and tools |
| Revision | `3` | The version of that definition selected for a session |
| Provider | `openai` | The model vendor an agent names: a driver, its settings and a secret |
| Secret | `shop-model` | A credential that a provider uses, managed independently of the agent |
| Session | A customer's support conversation | Persists across messages, turns and process restarts |
| Label | `channel=web` | Application metadata for filtering and reporting |

Start by deriving the namespace from the authenticated customer. A label can
help you find sessions, but anyone able to choose a label can copy its value.
Check access before forwarding requests or returning events.

Pushing an identical agent definition keeps its revision. An edit creates
a new revision. Existing sessions keep their original definition, so testing
a new tool on an old conversation can give surprising results. Start a new
session when evaluating a changed definition.

## What happens during one turn

1. The application posts a **message**. The owning cell commits it to the
   session inbox. An accepted message can still be waiting for an executor.
2. An executor claims the session for an **epoch**. This is its permission
   to write. A new owner gets a higher fence number, so a delayed reply from
   an earlier executor cannot replace newer work.
3. The model requests `lookup_order`. The **client-side tool** runs in the
   shop application. The turn waits while the app checks the customer's
   access to the order and returns a result with the original tool call ID.
4. The executor continues the same turn with that result. A completed turn
   leaves an answer and usage data. The next customer message opens another
   turn in the same session.

The [client tools walkthrough](examples/client-tools.md) implements this loop.
An **event** records one transition, such as a tool request or completion.
A turn can produce many events, and one session can contain many turns.

## Which stream should I read?

Use a session's event endpoint for one conversation. Use the installation
stream at `GET /v1/stream` for a controller collecting usage across sessions.
The session sequence orders events within a session. The installation
cursor tracks progress across shards and must be treated as opaque.

For a billing consumer, store a usage record and the corresponding cursor in
one transaction. After a crash, resume at the saved cursor. If the downstream
system cannot participate in that transaction, make the consumer idempotent
so redelivery cannot charge twice. Handle an expired cursor explicitly.

## Where to look next

- [Architecture](architecture.md) follows writes through the runtime.
- [Physical architecture](physical.md) maps each responsibility to a process and disk.
- [HTTP API](api.md) lists request shapes and error responses.
