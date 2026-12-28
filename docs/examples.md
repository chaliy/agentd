# Examples

Start with the [packaged agent](examples/demo.md). All commands in these guides run from the [repository root](https://github.com/chaliy/agentd) unless stated otherwise. Live model and Daytona calls can incur charges.

## Run a conversation

- **[Bike shop CLI](quickstart.md)** · [View code ↗](https://github.com/chaliy/agentd/tree/main/examples/bike-shop) —
  Push a checked-in agent and run one prompt from a shell or pipeline.

- **[Packaged agent](examples/demo.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/demo.py) —
  Start a temporary daemon and ask about opening hours.

- **[Blood HTTP client](examples/blood.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/blood/main.blood) —
  Call the HTTP API from a compiled client.

- **[Shared session](examples/multiuser.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/multiuser.py) —
  Let two users share one conversation and deny access to a third.

## Build a coding agent

- **[Daytona coding agent](examples/daytona.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/daytona/app.py) —
  Repair a failing test in a disposable remote sandbox.

- **[Coding agent](examples/coding-agent.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/coding-agent/app.py) —
  Run tests and edit a local copy of a Python checkout function.

## Connect your application

- **[Two-customer helpdesk](examples/helpdesk.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/helpdesk/app.py) —
  Authorize ticket reads and writes, then restart your app and retrieve a conversation.

- **[Python, TypeScript and Rust clients](clients.md)** —
  Create a session, send a message and resume an event stream.

- **[Multi-tenant controller](examples/controller.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/agentd-standalone/controller.py) —
  Track usage and enforce spending limits per customer.

- **[Client-side tools](examples/client-tools.md)** · [View code ↗](https://github.com/chaliy/agentd/blob/main/examples/agentd-client-tools/app.py) —
  Look up an order and update its address inside your app.

- **[Custom Rust binary](examples/custom-binary.md)** · [View code ↗](https://github.com/chaliy/agentd/tree/main/examples/agentd-assistant) —
  Embed a provider and a native clock tool in your own binary.

## Check the examples locally

Use `just examples` with Rust and Python 3.11+ to run the offline checks.
They use a real daemon, scripted model replies and a local Daytona test
adapter. No model or sandbox keys are required.
