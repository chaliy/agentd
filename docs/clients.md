# Connect an application

Register [bike-shop](quickstart.md) first. Each example sends one prompt
to its configured model. Use the session ID as a foreign key in your app.
Keep the controller credential on the backend. The [helpdesk example](examples/helpdesk.md)
shows how to authorize each read and write.

These downloads track the main branch. Use a current source build for
provider management. For reproducible builds save the packages and
[checksums](https://everruns.com/agentd/sdk/SHA256SUMS) together.

## Python

[Source and example ↗](../sdk/python/README.md) · Python 3.10 or later

```sh
python3 -m pip install https://everruns.com/agentd/sdk/chaliy_agentd-0.2.0-py3-none-any.whl
```

The distribution is called `chaliy-agentd`. Use a fresh virtual environment
to avoid collisions with other packages exporting `agentd`.

```python
import os
from contextlib import closing
from agentd import Client

client = Client(os.getenv("AGENTD_URL", "http://127.0.0.1:7700"),
                os.getenv("AGENTD_API_KEY"))
sid = client.create_session("bike-shop")
turn = client.send(sid, "Are you open Monday?")
if turn["status"] != "completed":
    raise RuntimeError(turn["status"])
with closing(client.events(sid)) as events:
    for event in events:
        print(event["type"])
        if event["type"] == "turn.completed":
            break
```

## TypeScript

[Runnable example ↗](../sdk/typescript/session.mjs) · Node 22 or later

```sh
npm install https://everruns.com/agentd/sdk/chaliy-agentd-0.1.0.tgz
```

```ts
import { Client } from "@chaliy/agentd";

const client = new Client(process.env.AGENTD_URL, process.env.AGENTD_API_KEY);
const id = await client.createSession("bike-shop");
const turn = await client.send(id, "Are you open Monday?");
if (turn.status !== "completed") throw new Error(turn.status);
console.log(await client.messages(id));
```

## Rust

[Runnable example ↗](../sdk/rust/examples/session.rs) · Rust 2024 edition

From your application's directory, point Cargo at the SDK in a local checkout.
This blocking client depends on reqwest and serde_json. Run it on a worker
thread in an async service.

```sh
cargo add agentd-client --path ../agentd/sdk/rust
```

```rust
use agentd_client::{Client, Error};

fn main() -> Result<(), Error> {
    let key = std::env::var("AGENTD_API_KEY").ok();
    let client = Client::new("http://127.0.0.1:7700", key)?;
    let id = client.create_session("bike-shop")?;
    let turn = client.send(&id, "Are you open Monday?")?;
    println!("{}", turn["status"]);
    Ok(())
}
```

## Watch a running session

The Python example replays a completed turn. For live updates, follow a
session while another client is sending messages. In a second terminal,
run `agentd chat --session SESSION_ID` and ask a follow-up question.

| Client | Follow from the last saved sequence | Stop |
| --- | --- | --- |
| Python | `client.events(sid, after_sequence=cursor)` | Close the generator |
| TypeScript | `client.events(id, cursor, signal)` | Break the loop or abort the signal |
| Rust | `client.events(&id, cursor, callback)` | Return false from the callback |

Start at sequence zero for replay. These methods open one [SSE connection](api.md).
After processing each durable event, persist its sequence. Reopen from that
number on disconnect. Text deltas can be transient, so use the complete
message for storage. A connection timeout does not cancel the turn. Read
history before retrying a send to avoid billing the same request twice.

## Client operations

| Action | Python and Rust | TypeScript |
| --- | --- | --- |
| List, read, write and remove agents | `agents`, `agent`, `push`, `delete_agent` | `agents`, `agent`, `push`, `deleteAgent` |
| Manage provider access | `put_secret`, `put_provider`, `providers`, `models`, `delete_provider` | `putSecret`, `putProvider`, `providers`, `models`, `deleteProvider` |
| Start a turn without waiting and submit tool results | `start`, `tool_results` | `start`, `toolResults` |
| Stop a running turn | `cancel` | `cancel` |
| Session files | `read_file`, `write_file`, `delete_file` | `readFile`, `writeFile`, `deleteFile` |
| Resume events automatically | `follow` | `follow` |

Pass a session ID, path and text to write a file. Pass a fourth boolean
to replace an existing file (in Python, `replace=True`). Omit it to create
a new file in Python or TypeScript. Rust requires an explicit boolean.

For [client tools](tools.md), use `start` then `follow`. Validate the tool
and arguments before invoking application code. Save the result by call ID
before acknowledging it with a list of `{tool_call_id, result}` objects.
Stop reading at the terminal event. Only the event reader reconnects, and
its retry count is bounded. Store the cursor separately for process restarts.
