# Run agentd on Kubernetes

Use this guide when your application already runs in a Kubernetes cluster.
For a local server, use [Homebrew or Docker](install.md). You can skip Kubernetes
entirely.

The [agentd chart](../charts/agentd/Chart.yaml) tells Kubernetes how to run
`ghcr.io/chaliy/agentd`. It creates an internal Service on port 7700.
Your application uses the same [HTTP API](api.md) as a local install.
No Everruns platform or account is required.

| Choose | What runs | What you need |
| --- | --- | --- |
| Single pod | One server handles requests, sessions and tool execution. | A default StorageClass for a 10 GiB volume. |
| High availability (HA) | Three nodes replicate session state, two executors run turns and two gateways serve requests. | Persistent volumes, shared S3 storage and room for seven pods. |

Choose **one** of the following installations. The CLI runs Helm for you,
creates credentials as Kubernetes Secrets and waits for the pods to be ready.
Install `kubectl`, Helm and the [agentd CLI](install.md) first.

## Check the target cluster

```sh
kubectl config current-context
kubectl get storageclass
```

Confirm that this is the cluster you intend to change. Use a fresh release
and namespace. The default for both is `agentd`. If you have a previous
Everruns chart installation, inspect its image and values before upgrading.
Use a separate namespace for an independent install.

## Start one pod

With a CLI built from the current repository, run this command and select
one pod. Decline the provider key import unless you want to copy keys from
your shell into the cluster.

```sh
agentd k8s up
```

**Using the published 0.1.0 CLI?** It predates the standalone chart.
Use this command instead to select the matching chart and image explicitly.
Keep both flags on subsequent `up` commands with that binary.

```sh
agentd k8s up \
  --chart oci://ghcr.io/chaliy/charts/agentd \
  --chart-version 0.1.0
```

The server writes sessions to its volume. A replacement pod can reopen
that volume. Loss of the volume requires a backup for recovery.

## Start a highly available installation

Start fresh for HA. Changing an existing single pod to HA in place is
unsupported because the storage layouts differ. Use a separate namespace
and a new S3 prefix if you already have a single pod.

Create the bucket first. In the target namespace provision a Secret named
`agentd-store` with `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and
`AWS_REGION`. Use your cluster's secret manager and limit access to the
intended prefix. Replace the example bucket and prefix below.

```sh
agentd k8s up --ha \
  --chart oci://ghcr.io/chaliy/charts/agentd \
  --chart-version 0.1.0 \
  --store s3://my-bucket/agentd \
  --store-secret agentd-store
```

Each of the three nodes gets a 5 GiB volume. Two nodes must be available
to commit writes. Use [affinity rules](../charts/agentd/values.yaml) to
spread replicas across failure domains. Check placement with
`kubectl -n agentd get pods -o wide`. Terminate TLS in front of the gateway
Service before exposing it outside the cluster.

## Connect from your laptop

In one terminal, keep the port forward running.

```sh
agentd k8s status
agentd k8s port-forward
```

In another terminal, load the key without printing it. Check health and
make an authenticated request.

```sh
export AGENTD_URL=http://127.0.0.1:7700
export AGENTD_API_KEY="$(agentd k8s key)"
curl -fsS "$AGENTD_URL/health"
curl -fsS -H "Authorization: Bearer $AGENTD_API_KEY" \
  "$AGENTD_URL/v1/agents"
```

Expect `ok` followed by a JSON response. Leave the port forward running and
follow the [HTTP quickstart](quickstart-http.md) from this shell. Skip the
Docker commands and the credential upload if OpenAI is already configured.
Ctrl-C ends the tunnel and leaves the cluster running.

## Manage the release

- `agentd k8s status` shows readiness. Use `agentd k8s logs --no-follow` for recent logs.
- Rerun `up` to apply settings. The current CLI selects its own version for
  the OCI chart. Pin `--chart-version` to keep a specific version.
- Back up volumes and Secrets together. Losing the key used to encrypt
  provider credentials can make those credentials unrecoverable.
- `agentd k8s uninstall` keeps volumes and CLI-managed keys.
  **`agentd k8s destroy` deletes the installation's volumes and keys.**

## Install with Helm directly

Use this alternative if you manage releases yourself. Skip `agentd k8s up`.
Create a Secret named `agentd-keys` in the `agentd` namespace first. Its
`api-keys` entry contains one `id:secret` per line with at least 24 random
characters per secret. Keep the secret for authenticated requests.

```sh
helm install agentd oci://ghcr.io/chaliy/charts/agentd \
  --namespace agentd --version 0.1.0 \
  --set apiKeys.existingSecret=agentd-keys --wait
kubectl -n agentd port-forward svc/agentd 7700:7700
```

Use the secret portion of your key as `AGENTD_API_KEY` in the second
terminal. The [chart settings](../charts/agentd/values.yaml) describe
storage, resource limits and authentication options.
