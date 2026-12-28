# Examples

Run these from the repository root. Each needs a [model key](../docs/models.md)
for live calls. Most can also replay a scripted conversation without one.

| Example | Shows |
| --- | --- |
| [Helpdesk](../docs/examples/helpdesk.md) | A ticket API with two customers who cannot see each other |
| [Order support](../docs/examples/client-tools.md) | Tools that run inside your app |
| [Coding agent](../docs/examples/coding-agent.md) | An agent that runs tests and fixes the code |
| [Multi-tenant app](../docs/examples/controller.md) | Customers, usage and spending limits |
| [Shared room](MULTIUSER.md) | Two people in one conversation, and a third who may not read it |
| [Daytona](daytona/README.md) | The coding agent in a disposable remote sandbox |
| [Custom Rust binary](agentd-assistant/README.md) | Your own tool and model provider inside the server |
| [Packaged agent](demo/README.md) | A temporary server and one question, in one Python script |
| [Blood client](blood/README.md) | The HTTP API from Blood |

`just examples` runs the checks that need no keys.
