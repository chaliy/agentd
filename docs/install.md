# Install

agentd is one binary. It is both the server and the command line client.

## Homebrew

For Apple Silicon and Linux (x86-64 or ARM64).

```sh
brew tap everruns/tap
brew install everruns/tap/agentd
agentd --version
```

If you installed from the old tap, run `brew update` first. Check
`brew info agentd` for the source tap. If it still lists the old one, stop the
server, back up the data directory, then run `brew uninstall agentd` and
install from `everruns/tap` above. Start the server with the same data directory.

Now run the [quickstart](quickstart.md).

## Docker

Version 0.1.2 predates the move to Everruns. Its image and Helm chart
remain under `ghcr.io/chaliy`. The Everruns platform image at
`ghcr.io/everruns/agentd` follows a separate release schedule.

```sh
export AGENTD_API_KEY="$(openssl rand -hex 24)"
docker run -d --name agentd -p 127.0.0.1:7700:7700 \
  -e AGENTD_API_KEYS="app:$AGENTD_API_KEY" -v agentd-data:/data \
  ghcr.io/chaliy/agentd:0.1.2
curl http://127.0.0.1:7700/health
```

It answers `ok`. `AGENTD_API_KEY` is the password your app sends. Sessions are
in the `agentd-data` volume.

Use the [matching API contract](api.md) with the packaged image. The [application walkthrough](app.md) uses the current source build.

## Coding agent

Paste this into a coding agent that can use your terminal.

```text
Set up agentd locally using https://github.com/everruns/agentd/blob/main/skills/agentd/SKILL.md and verify it works.
```

It checks the install with a simulated reply, so it needs no model key.

## Other ways

**Binary.** Download the archive for your platform and `SHA256SUMS` from
[GitHub Releases](https://github.com/everruns/agentd/releases). Linux needs glibc
2.39 or later, as in Ubuntu 24.04.

**Source.** You need rustup, a C/C++ toolchain, CMake and pkg-config.

```sh
git clone https://github.com/everruns/agentd.git
cargo install --locked --path agentd
```

**Servers.** See [Production](production.md) for Docker Compose and
[Kubernetes](kubernetes.md) for the Helm chart.

## Upgrade

Stop the server and copy its data directory, including `dp.key`. Then upgrade
and start it again from the same folder.

```sh
brew update && brew upgrade everruns/tap/agentd
```

With Docker, pull the new image, remove the container and run the command above
again with the same API key. The volume keeps your sessions.
