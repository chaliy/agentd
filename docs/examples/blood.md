# Call agentd from Blood

> **[View example code on GitHub ↗](https://github.com/chaliy/agentd/blob/main/examples/blood/main.blood)** · [Package manifest](../../examples/blood/package.blood)

Ask a bike shop whether Monday works for a repair. The [Blood](https://github.com/anomalyco/blood)
program creates one session, submits one question and prints the session ID,
turn status and text. The model key stays on the daemon.

## Register the agent

Follow [steps 1 and 2 of the CLI quickstart](../quickstart.md) to start a
private development server with your provider key and register `bike-shop`.
Leave agentd running. Blood creates its own session and sends a billable
question over unauthenticated loopback HTTP.

## Run the client

Install [Blood 0.0.25](https://github.com/anomalyco/blood/releases/tag/v0.0.25)
and use the following commands from the agentd checkout.

```sh
cd examples/blood
blood pkg lock
blood test
blood run
```

Look for `Status: completed` and an answer explaining that the shop opens
Tuesday. Here is an example with a live model.

```text
Session: session_…
Status: completed
We're closed Monday. Try Tuesday.
```

To inspect the saved conversation, substitute the printed session ID.

```sh
curl -fsS http://127.0.0.1:7700/v1/sessions/SESSION_ID/messages | jq
```

## Follow the requests

1. `start()` posts `{"agent_id":"bike-shop"}` to `/v1/sessions` and decodes the
   server-generated ID into a Blood struct.
2. `ask()` uses Blood's JSON encoder for the question. The request goes to
   `/v1/sessions/{id}/messages?wait=true` so the client can read the reply
   in the same HTTP response. Check the turn status even on HTTP success.
3. Call `ask()` again with the same session to keep the conversation going.
   Each new `blood run` starts a separate conversation.

## Check without spending credits

After dependency setup, `blood test` uses Blood's HTTP stub to check the
session path, wait parameter and response decoding without a daemon.
