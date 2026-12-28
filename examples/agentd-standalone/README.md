# Track usage for two customers

[controller.py](controller.py) routes each question through a triage agent
and a support agent. It uses a separate namespace for each customer and
stores the same OpenAI key in both.

Start a dedicated development server. Each run reopens the demo namespaces
and can close them after checking usage.

```sh
agentd serve --dev --data ./controller-data
```

In a second terminal set `OPENAI_API_KEY` and run from the repository root.
The example starts four billable turns.

```sh
python3 examples/agentd-standalone/controller.py
```

Look for a topic, reply and spend total for both `acme` and `globex`.
The controller checks its $0.50 limit **after** the calls. For the model
settings see [agents](agents/). The [walkthrough](../../docs/examples/controller.md)
shows how to read the results.
