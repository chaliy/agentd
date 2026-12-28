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
    kubectl get events --field-selector type=Warning | tail -15 || true
    for pod in agentd-shard-0 agentd-executor-0 deployment/agentd-gateway; do
      kubectl logs "$pod" --tail=8 | sed -E 's/[A-Za-z0-9+\/=]{36,}/[redacted]/g' || true
    done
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
kubectl run store --image=rustfs/rustfs:1.1.0@sha256:2b7ab5b97481d4670de29826b09999ec809ad94e1825cec39642023477742620 \
  --env=RUSTFS_ACCESS_KEY=agentdtest --env=RUSTFS_SECRET_KEY="$password"
kubectl expose pod store --port=9000
kubectl wait --for=condition=Ready pod/store --timeout=180s
kubectl exec store -- sh -ec '
  curl --retry 20 --retry-delay 2 --retry-all-errors -fsS http://localhost:9000/health/ready
  curl -fsS --aws-sigv4 aws:amz:us-east-1:s3 -u "$RUSTFS_ACCESS_KEY:$RUSTFS_SECRET_KEY" \
    -X PUT http://localhost:9000/testbucket
'
kubectl create secret generic seal --from-literal=dp-key="$(openssl rand -base64 32)" \
  --from-literal=link-token="$(openssl rand -hex 32)"
key=$(openssl rand -hex 24)
kubectl create secret generic api --from-literal=api-keys="app:$key"
helm install agentd charts/agentd --set ha.enabled=true --set image.repository=agentd \
  --set image.tag="$cluster" --set store=s3://testbucket/agentd --set storeEnvSecret=storage \
  --set dpKey.existingSecret=seal --set apiKeys.existingSecret=api --wait --timeout 105s
kubectl port-forward service/agentd :7700 >"$tmp/ports" 2>&1 &
forward=$!
for _ in {1..30}; do grep -q '127.0.0.1:' "$tmp/ports" && break; sleep 1; done
port=$(sed -n 's/.*127\.0\.0\.1:\([0-9]*\).*/\1/p' "$tmp/ports" | head -1)
test -n "$port"
AGENTD_API_KEY="$key" AGENTD_URL="http://127.0.0.1:$port" PYTHONPATH=examples python3 - <<'PY'
import os, subprocess, time
from demo import register, Client
c = Client(os.environ['AGENTD_URL'], os.environ['AGENTD_API_KEY'])
c.call("PUT","/v1/secrets/sim",{"value":"unused","bind":{"model":"Sim","provider_type":"llmsim"}})
c.call("PUT","/v1/agents/demo",{"name":"demo","instructions":"Answer.","model":{"provider":"Sim","model":"llmsim-default"}})
sid=c.create_session("demo")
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
