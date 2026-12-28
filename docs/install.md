# Install

agentd is one binary. It is both the server and the command line client.

## Homebrew

For Apple Silicon and Linux (x86-64 or ARM64).

```sh
brew tap chaliy/agentd https://github.com/chaliy/agentd.git
brew install chaliy/agentd/agentd
agentd --version
```

Now run the [quickstart](quickstart.md).

## Docker

```sh
export AGENTD_API_KEY="$(openssl rand -hex 24)"
docker run -d --name agentd -p 127.0.0.1:7700:7700 \
  -e AGENTD_API_KEYS="app:$AGENTD_API_KEY" -v agentd-data:/data \
  ghcr.io/chaliy/agentd:latest
curl http://127.0.0.1:7700/health
```

It answers `ok`. `AGENTD_API_KEY` is the password your app sends. Sessions are
in the `agentd-data` volume.

Use the [matching API contract](api.md) with the packaged image. The [application walkthrough](app.md) uses the current source build.

## Coding agent

Paste this into a coding agent that can use your terminal.

```text
Set up agentd locally using https://github.com/chaliy/agentd/blob/main/skills/agentd/SKILL.md and verify it works.
```

It checks the install with a simulated reply, so it needs no model key.

## Other ways

**Binary.** Download the archive for your platform and `SHA256SUMS` from
[GitHub Releases](https://github.com/chaliy/agentd/releases). Linux needs glibc
2.39 or later, as in Ubuntu 24.04.

**Source.** You need rustup, a C/C++ toolchain, CMake and pkg-config.

```sh
git clone https://github.com/chaliy/agentd.git
cargo install --locked --path agentd
```

**Servers.** See [Production](production.md) for Docker Compose and
[Kubernetes](kubernetes.md) for the Helm chart.

## Upgrade

Stop the server and copy its data directory, including `dp.key`. Then upgrade
and start it again from the same folder.

```sh
brew update && brew upgrade chaliy/agentd/agentd
```

With Docker, pull the new image, remove the container and run the command above
again with the same API key. The volume keeps your sessions.
