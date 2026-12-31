# agentd for TypeScript

Use Node 22+ on a backend. Keep the daemon key off the browser.

```sh
npm install https://everruns.com/agentd/sdk/chaliy-agentd-0.1.0.tgz
```

```ts
import { Client } from "@chaliy/agentd";
const client = new Client(process.env.AGENTD_URL, process.env.AGENTD_API_KEY);
const id = await client.createSession("bike-shop");
const turn = await client.send(id, "Are you open on Monday?");
if (turn.status !== "completed") throw new Error(turn.status);
for await (const event of client.events(id)) {
  console.log(event.type);
  if (event.type === "turn.completed") break;
}
```

Run `npm ci && npm run build && node session.mjs` in this directory with
the example agent registered. The example makes one model call.
Pass an AbortSignal as the third argument to send or events to cancel the
HTTP request. A submitted turn can still complete on the server.

Use `client.follow(id, cursor, retries, signal)` for bounded reconnects and
`client.cancel(id)` to stop the server turn. For client-side tools use
`start` instead of `send`, then submit validated results via `toolResults`.
The [client guide](../../docs/clients.md) also covers files and providers.
