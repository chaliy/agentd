# Set up agentd

The goal is a server that answers on `http://127.0.0.1:7700`, with data that
survives a restart. Work on the machine where the user wants it. If you only
have a remote sandbox, say so before installing there.

## Look first

```sh
uname -sm
command -v agentd brew docker
agentd --version
curl -fsS --max-time 3 http://127.0.0.1:7700/health
```

If a healthy agentd already runs, reuse it. Confirm it is agentd with
`GET /v1/agents`, using the user's key if it asks for one. If something else
holds the port, choose another with `--listen 127.0.0.1:PORT`.

## Install

Respect the user's preferred method. Otherwise use an existing binary, then
Homebrew, then Docker.

**Homebrew**, on Apple Silicon or Linux (x86-64 or ARM64)

```sh
brew tap everruns/agentd https://github.com/everruns/agentd.git
brew install everruns/agentd/agentd
```

**Docker, Compose, a release binary or a source build**: follow the
[install guide](https://github.com/everruns/agentd/blob/main/docs/install.md).
It has the current image tag. Check release archives against `SHA256SUMS`
before extracting them. Bind the port to `127.0.0.1` and use a named volume.

**Kubernetes**: see [production.md](production.md#kubernetes).

## Start

Run the server in a terminal that stays open. Use a persistent data directory
and reuse it on every start.

```sh
umask 077
agentd serve --dev --data "$HOME/agentd-data"
```

`--dev` allows requests without a key, only on a loopback address. It also
registers provider keys it finds in the environment: `OPENAI_API_KEY`,
`ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY`, `GEMINI_API_KEY` and
`MISTRAL_API_KEY`. It reads them at startup, so restart after adding one. To
start without any inherited key, use this command instead.

```sh
env -i HOME="$HOME" PATH="$PATH" agentd serve --dev --data "$HOME/agentd-data"
```

On a shared machine, leave out `--dev` and require a key. The server expects
`id:secret` and clients send only the secret, of at least 24 characters. Save
the secret in the user's secret manager.

```sh
export AGENTD_API_KEY="$(openssl rand -hex 24)"
AGENTD_API_KEYS="app:$AGENTD_API_KEY" agentd serve --data "$HOME/agentd-data"
```

Then [verify the install](verify.md) and [push an agent](agents.md).

## Stop, upgrade and remove

- **Stop** with Ctrl-C, or `docker stop agentd`. Running turns get up to 30
  seconds to finish. Start again with the same data directory or volume.
- **Upgrade**: stop the server and back up the whole data directory, including
  `dp.key`. Without that key the saved secrets cannot be read. Then run
  `brew update && brew upgrade everruns/agentd/agentd`, or replace the container
  and keep its volume.
- **Remove** the binary with `brew uninstall everruns/agentd/agentd`. Deleting
  the data directory or volume erases every session, so ask first.
