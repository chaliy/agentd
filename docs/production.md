# Production & High Availability

How to run a server that other people depend on: authentication, storage, keys
and scaling. For failure guarantees, alerts and restore, see
[Guarantees & Operations](operations.md).

## Before you go live

- `--dev` is off, and an API key, JWKS URL or client CA is set.
- Traffic uses HTTPS, through a proxy or `--tls-cert` and `--tls-key`.
- Sessions are backed up to an object store on another machine.
- `AGENTD_DP_KEY` comes from your secret manager and has a backup.
- Alerts are set, and you have tried a restore.

```bash
AGENTD_STORE=s3://my-bucket/agentd agentd serve \
  --listen 0.0.0.0:7700 --data /var/lib/agentd \
  --api-keys-file /run/secrets/agentd-api-keys \
  --tls-cert /run/secrets/tls.crt --tls-key /run/secrets/tls.key
```

## Docker Compose

The [Compose file](../infra/agentd/compose.yaml) reads the API key from a file
and keeps sessions in a named volume. Run this in a new directory. The container
user (UID 1000) must be able to read the key file.

```sh
mkdir -p keys
export AGENTD_API_KEY="$(openssl rand -hex 24)"
printf 'app:%s\n' "$AGENTD_API_KEY" > keys/api-keys
repo=https://raw.githubusercontent.com/everruns/agentd/main
curl -fsSLO "$repo/infra/agentd/compose.yaml"
docker compose up -d
```

Anyone who can run `docker inspect` can read a container's environment, so prefer
the key file on a shared machine.

## Where secrets come from

[Models and keys](models.md) explains providers and secrets. A secret has one of
three sources:

- **`value`**: stored encrypted under the namespace's data key; only executors open
  it, to run a turn or list a provider's models.
- **`env`**: the name of an environment variable read on the executor. Disabled
  by default outside `--dev`; enable with `--env-secrets`
  (`AGENTD_ENV_SECRETS=true`). When enabled, `agentd` also registers provider
  keys found in its environment (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`,
  `OPENROUTER_API_KEY`, `GEMINI_API_KEY`, `MISTRAL_API_KEY`) as the default
  namespace's providers.
- **`resolve`**: `{"ref": "..."}`, fetched dynamically from your own secret
  service so raw keys never rest in `agentd`. The executor calls
  `POST <resolver>/resolve` with `{"name", "ref", "group"}` (`group` is the
  namespace) and caches the
  returned `value` for `expires_in` seconds. Configure `AGENTD_RESOLVER_URL`
  (and optional `AGENTD_RESOLVER_TOKEN` bearer token) and enable with
  `--allow-secret-resolver` on `serve` (or `AGENTD_ALLOW_SECRET_RESOLVER=true`
  on standalone executors). Individual secrets cannot override the operator's
  resolver URL.

## Named MCP services

`--service catalog=https://catalog.example.com` lets agents use
`${services.catalog}/mcp` as an [MCP server's address](tools.md#an-mcp-server).
Set it on every process that runs turns: `serve`, `service shard` and `service executor`. It
supplies an address only. The usual egress rules still apply.

Operators can also replace the capability catalog with `--capability-catalog`
(`AGENTD_CAPABILITY_CATALOG`). On `serve` and `service executor`, `--turn-mcp NAME=URL`
and `--credential-mcp NAME=URL` select your own discovery and typed credential
services. Agents cannot choose these.

## Authentication and TLS

Outside `--dev`, `agentd` refuses to start unless at least one authentication
method is configured:

- **API keys**: `--api-keys-file` (one `id:secret` per line, secret at least 24
  characters) or `AGENTD_API_KEYS` (comma-separated).
- **JWKS tokens**: `AGENTD_JWKS_URL` for bearer tokens signed by your identity
  provider.
- **mTLS client certificates**: enable TLS with `--tls-cert` and `--tls-key`
  (PEM), and add `--client-ca` to require client certificates signed by that
  CA.

`/health` answers without credentials. The first authenticated caller that
pushes becomes the deployment's controller; pushes from a different caller are
refused so two apps cannot accidentally overwrite each other's agents.

Both `agentd serve` and `agentd service gateway --install` accept `--tls-cert`,
`--tls-key`, and `--client-ca`. `serve` opens its public port only after its
local cell is ready, and on `SIGTERM` or `SIGINT` drains active turns for up to
30 seconds before exiting.

## Storage and master encryption key

`--data` holds the cell's Raft write-ahead log and local snapshots, and by
default a local directory object store (`<data>/store`) for history, restore
points, and the event stream. On a single disk, losing that disk loses
everything.

For durable production storage:

1. Point `--store` (`AGENTD_STORE`) at an object store off the machine, such as
   `s3://my-bucket/agentd`. Verify the bucket before relying on it with
   `agentd admin store-check`.
2. Supply `AGENTD_DP_KEY` (32 random bytes, base64: `openssl rand -base64 32`)
   from your secret manager instead of relying on `<data>/dp.key`. It wraps
   every namespace's data key; losing it makes sealed secrets unrecoverable.

## Capacity sizing

- `--slots` (`AGENTD_SLOTS`, default `64`): concurrent turns per executor.
- `--memory-budget-mb` (`AGENTD_MEMORY_BUDGET_MB`, default `1024`): memory
  sessions may occupy in a cell node before idle sessions unload their history
  to S3. Set the container's memory limit to roughly **1.5×** this budget so
  snapshots have working headroom.

## High availability and scaling cells

`agentd serve` runs one gateway, one single-node cell, and one executor in a
single process. To retain quorum through a single node failure, run the three roles separately over one shared S3
bucket:

- **Replicated cells** (`agentd service shard`): 3 nodes per cell spread across
  availability zones, replicating session state via Raft. *(Cells are called
  `shards` in CLI commands and metrics.)* Add more cells when you need more
  total session capacity; new sessions land on the least loaded cell and hot
  cells rebalance by moving session metadata only.
- **Stateless executors** (`agentd service executor`): pull turns from all cells based
  on free memory. Add executors when you need more concurrent turns.
- **Stateless gateways** (`agentd service gateway --install`): serve the HTTP API and
  `/v1/stream`. Add gateways for HTTP and SSE connection scale.

A small deployment can skip the gateways: `agentd service shard --install` (or
`AGENTD_INSTALL=true`) makes each node serve the install's HTTP API and
`/v1/stream` on its own listener, behind the fleet link token. Put a Service
over the nodes and point your controller at it.

For Kubernetes, follow the [deployment guide](kubernetes.md) to choose between
a single pod and an HA installation with shared object storage. In HA mode,
`--slots` applies per executor and `--memory-budget-mb` per cell node.
