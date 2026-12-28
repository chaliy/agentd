# Agent packages

Build the current CLI and start a local server with the model key in its
environment. Each directory contains an Everruns manifest and instructions.
Review its tools before pushing. From the repository root, try one package.

```sh
agentd validate examples/packages
agentd push examples/packages/research
agentd run research "Compare these two notices. A says open Monday. B says closed Monday."
```

| Package | Model key and additional requirements | Try |
| --- | --- | --- |
| [Bike shop](../bike-shop/agent.toml) | OpenRouter | Ask for Monday hours |
| [Research](research/agent.toml) | OpenAI, supply sources in the prompt | Compare two notices |
| [Support](support/agent.toml) | OpenAI, bundled returns skill | Ask to return an opened item |
| [Handbook](handbook/agent.toml) | OpenAI, bundled file | Ask when to collect a parcel |
| [Docs search](docs-search/agent.toml) | OpenAI, outbound access to Microsoft Learn MCP | Ask for Azure Storage documentation |
| [Orders](orders/agent.toml) | OpenAI, implement the lookup in your [application](../../docs/tools.md) | Ask about order 104 |
| [Coding](coding/agent.toml) | OpenAI, run the [Daytona client](../daytona/README.md) with a Daytona key | Repair the shipping threshold |

For client-side tools, a plain prompt alone cannot complete the turn. The
application must answer requests. The daemon never receives a Daytona key.
Run `python3 verifiers/packages.py` for registration and offline checks.
