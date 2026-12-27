# Bike shop assistant

Each directory contains the same agent with a different model. Choose one
provider and load its key before starting `agentd serve --dev` on a private
machine. Keep keys out of the YAML files.

From this directory, run the matching command in another terminal.

| Model | Server environment | Register |
| --- | --- | --- |
| [Muse Ember](openrouter/bike-shop.yaml) | `OPENROUTER_API_KEY` | `agentd push openrouter` |
| [GPT-6 Luna](openai/bike-shop.yaml) | `OPENAI_API_KEY` | `agentd push openai` |
| [Claude Sonnet](anthropic/bike-shop.yaml) | `ANTHROPIC_API_KEY` | `agentd push anthropic` |

The filename sets the agent ID to `bike-shop`. Ask a question with a live
model. The call may incur charges.

```sh
agentd run bike-shop "Can I bring my bike on Monday?"
```

The command prints the answer and exits. To read a prompt from a pipe instead, use `-`.

```sh
printf '%s\n' 'Are you open Monday?' | agentd run bike-shop -
```

The shop opens Tuesday through Saturday. Try changing the opening days in
your chosen file, push the same directory again and rerun the question.
The new session uses the updated instructions.

[Full CLI quickstart](../../docs/quickstart.md)
