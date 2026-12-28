#!/usr/bin/env bash
# A throwaway kind cluster. Never use the caller's context, cluster or keys.
set -euo pipefail
umask 077
tmp=$(mktemp -d)
export KUBECONFIG="$tmp/config"
cluster=agentd-$(openssl rand -hex 6)
owned=false
cleanup() {
  if [[ -n ${forward:-} ]]; then kill "$forward" 2>/dev/null || true; fi
  if $owned; then
    kubectl get pods -o wide || true
    kind delete cluster --name "$cluster"
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT
kind create cluster --name "$cluster" --kubeconfig "$KUBECONFIG" --wait 120s
owned=true
test "$(kubectl config current-context)" = "kind-$cluster"
mkdir "$tmp/image"
cp target/debug/agentd "$tmp/image"
docker build -q -f infra/agentd/Dockerfile -t "agentd:$cluster" "$tmp/image"
kind load docker-image --name "$cluster" "agentd:$cluster"
# S3-compatible storage scoped to this cluster, with a pre-created bucket.
password=$(openssl rand -hex 24)
kubectl create secret generic storage --from-literal=AWS_ACCESS_KEY_ID=agentdtest \
  --from-literal=AWS_SECRET_ACCESS_KEY="$password" --from-literal=AWS_REGION=us-east-1 \
  --from-literal=AWS_ENDPOINT=http://store:9000 --from-literal=AWS_ALLOW_HTTP=true
kubectl run store --image=minio/minio:RELEASE.2025-09-07T16-13-09Z \
  --env=MINIO_ROOT_USER=agentdtest --env=MINIO_ROOT_PASSWORD="$password" \
  --command -- sh -ec 'mkdir -p /data/testbucket && exec minio server /data'
kubectl expose pod store --port=9000
kubectl wait --for=condition=Ready pod/store --timeout=180s
kubectl create secret generic seal --from-literal=dp-key="$(openssl rand -base64 32)" \
  --from-literal=link-token="$(openssl rand -hex 32)"
key=$(openssl rand -hex 24)
kubectl create secret generic api --from-literal=api-keys="app:$key"
helm install agentd charts/agentd --set ha.enabled=true --set image.repository=agentd \
  --set image.tag="$cluster" --set store=s3://testbucket/agentd --set storeEnvSecret=storage \
  --set dpKey.existingSecret=seal --set apiKeys.existingSecret=api --wait --timeout 5m
kubectl port-forward service/agentd :7700 >"$tmp/ports" 2>&1 &
forward=$!
for _ in {1..30}; do grep -q '127.0.0.1:' "$tmp/ports" && break; sleep 1; done
port=$(sed -n 's/.*127\.0\.0\.1:\([0-9]*\).*/\1/p' "$tmp/ports" | head -1)
test -n "$port"
AGENTD_API_KEY="$key" AGENTD_URL="http://127.0.0.1:$port" PYTHONPATH=examples python3 - <<'PY'
import os, subprocess, time
from demo import register, Client
c = Client(os.environ['AGENTD_URL'], os.environ['AGENTD_API_KEY'])
sid = c.create_session(register(c))
assert c.send(sid, 'before replacement')['status'] == 'completed'
before = c.messages(sid)
assert len(before) == 2
pod = 'agentd-shard-0'
subprocess.run(['kubectl','delete','pod',pod,'--timeout=120s'],check=True)
for attempt in range(60):
    try:
        assert c.messages(sid) == before
        break
    except OSError:
        if attempt == 59:
            raise
        time.sleep(2)
subprocess.run(['kubectl','rollout','status','statefulset/agentd-shard','--timeout=180s'],check=True)
assert c.send(sid, 'after replacement')['status'] == 'completed'
assert len(c.messages(sid)) == 4
print('PASS HA session recovered and writable after shard pod replacement')
PY
