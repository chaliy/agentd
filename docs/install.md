# Install agentd

Run one server for your applications. It listens on port 7700 and keeps
sessions, files and execution history in a data directory. You can try
it locally without a database, a provider key or an Everruns account.

## Agent

Paste this prompt into a coding agent with terminal access on the machine
where you want to run agentd.

```text
Set up agentd locally using https://github.com/chaliy/agentd/blob/main/skills/agentd/SKILL.md and verify it works.
```

The [setup skill](../skills/agentd/SKILL.md) checks for an existing server
before installing anything. On a fresh install it starts the daemon, sends
a simulated turn and reads the saved message back. No provider key is needed.

## Homebrew

On Apple Silicon or Linux (x86-64 or ARM64), add this repository as a
tap and install the prebuilt binary.

```sh
brew tap chaliy/agentd https://github.com/chaliy/agentd.git
brew install chaliy/agentd/agentd
agentd --version
agentd serve --dev --data ./agentd-data
```

Keep the server running and open a second terminal for the
[quickstart](quickstart.md). Development mode allows anonymous access on
loopback and can import model credentials from your shell. Use a clean
shell for the simulator. For a shared machine use an API key instead.

## Docker

The image runs as a non-root user. The host port below is private to your
machine. Pass a random API key because the process listens on the container
network. The key goes in the Authorization header, without the `app:` prefix.

```sh
export AGENTD_API_KEY="$(openssl rand -hex 24)"
docker run -d --name agentd -p 127.0.0.1:7700:7700 \
  -e AGENTD_API_KEYS="app:$AGENTD_API_KEY" -v agentd-data:/data \
  ghcr.io/chaliy/agentd:0.1.0
```

Keep this shell open for the [quickstart](quickstart.md). Docker administrators
can inspect environment variables. Use a mounted key file and TLS for
[production](production.md). To stop and resume locally, run `docker stop agentd`
and `docker start agentd`. Reuse the named volume when replacing the container.

### Load an image from GitHub Releases

If you cannot pull from GHCR, download the tested image archive. Choose
`arm64` for Apple Silicon and Linux ARM64 or `amd64` for Intel or AMD Linux.
This example uses the GitHub CLI and verifies the file before loading it.

```sh
arch=arm64
file="agentd-image-linux-$arch.tar.gz"
gh release download v0.1.0 -R chaliy/agentd -p "$file" -p SHA256SUMS &&
grep -F "  $file" SHA256SUMS | shasum -a 256 -c - &&
docker load -i "$file" &&
docker tag "ghcr.io/chaliy/agentd:0.1.0-$arch" ghcr.io/chaliy/agentd:0.1.0
```

Run the Docker command above after loading the image.

### Docker Compose

Use a new directory for this install. The [Compose file](../infra/agentd/compose.yaml)
mounts the API key file read-only and persists server state in a named volume.
Make the file readable by the container user (UID 1000). On a multi-user
host, restrict access to the directory and keep the key out of Git.

```sh
mkdir -p keys
export AGENTD_API_KEY="$(openssl rand -hex 24)"
printf 'app:%s\n' "$AGENTD_API_KEY" > keys/api-keys
curl -fsSLO https://raw.githubusercontent.com/chaliy/agentd/main/infra/agentd/compose.yaml
docker compose up -d
```

## Native binaries

Download the matching archive and `SHA256SUMS` from
[GitHub Releases](https://github.com/chaliy/agentd/releases).
Linux binaries target Ubuntu 24.04 or compatible distributions with glibc 2.39+.
On macOS use the Apple Silicon archive. This example installs Linux x86-64.

```sh
file=agentd-linux-amd64.tar.gz
grep -F "  $file" SHA256SUMS | shasum -a 256 -c - &&
mkdir -p "$HOME/.local/bin" &&
tar -xzf "$file" -C "$HOME/.local/bin" agentd &&
"$HOME/.local/bin/agentd" serve --dev --data ./agentd-data
```

## Build from source

Install Git with SHA-256 repository support, rustup, a C/C++ toolchain,
CMake and pkg-config. The first build downloads pinned Everruns sources.

```sh
git clone https://github.com/chaliy/agentd.git
cd agentd
cargo install --locked --path .
agentd serve --dev --data ./agentd-data
```

## Check your installation

```sh
curl -fsS http://127.0.0.1:7700/health
```

Expect `ok`. [Run your first agent](quickstart.md) with Muse Ember, OpenAI or Claude.
To upgrade with Homebrew, stop the server, back up its full data directory
including `dp.key`, run `brew update && brew upgrade chaliy/agentd/agentd`,
then restart with the same data directory. See [physical architecture](physical.md)
for what the server stores there.

## Kubernetes with the upstream Everruns chart

`agentd k8s up` deploys the official `agentd` Helm chart (requires `kubectl`
and `helm`). In a terminal it asks which context to use, whether to run one pod
or a high-availability cluster, S3 details for HA, and whether to copy provider
keys from your shell. Pass `--yes` to skip prompts and use the current context:

```bash
agentd k8s up
agentd k8s port-forward &
export AGENTD_URL=http://127.0.0.1:7700 AGENTD_API_KEY="$(agentd k8s key)"
```

Re-run `agentd k8s up` anytime to update flags (`--store`,
`--slots`, `--memory-budget-mb`, `--set key=value`); existing keys never rotate
unexpectedly. `agentd k8s status`, `logs`, `uninstall` (keeps the volume and
keys), and `destroy` (deletes everything after confirmation) handle day-to-day
lifecycle. Or install with Helm directly:

```bash
kubectl create secret generic agentd-keys --from-file=api-keys=keys/api-keys
helm install agentd oci://ghcr.io/everruns/charts/agentd --set apiKeys.existingSecret=agentd-keys
```
