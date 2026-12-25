#!/usr/bin/env bash
# Exercise the published entrypoint, authentication and persistence as a non-root user.
set -euo pipefail
image=${1:?image name required}
key=$(openssl rand -hex 24)
volume=$(docker volume create)
container=
cleanup() {
    if [[ -n "$container" ]]; then docker rm -f "$container" >/dev/null; fi
    docker volume rm "$volume" >/dev/null
}
trap cleanup EXIT
start() {
    container=$(docker run -d -p 127.0.0.1::7700 -v "$volume:/data" \
        -e AGENTD_API_KEYS="smoke:$key" "$image")
    base="http://$(docker port "$container" 7700/tcp)"
    for i in {1..60}; do
        if curl -fs "$base/health" >/dev/null; then return; fi
        sleep 1
    done
    docker logs "$container"
    exit 1
}
api() {
    curl -fsS -H "Authorization: Bearer $key" -H 'Content-Type: application/json' "$@"
}
start
[[ $(curl -s -o /dev/null -w '%{http_code}' "$base/v1/agents") == 401 ]]
api -X PUT "$base/v1/secrets/sim" -d '{"value":"unused","bind":{"model":"Sim","provider_type":"llmsim"}}'
api -X PUT "$base/v1/agents/demo" -d '{"name":"demo","instructions":"Answer.","model":{"provider":"Sim","model":"llmsim-default"}}'
sid=$(api "$base/v1/sessions" -d '{"agent_id":"demo"}' | jq -er .id)
api "$base/v1/sessions/$sid/messages?wait=true" -d '{"text":"ping"}' | jq -e '.status == "completed"'
docker stop "$container"
docker rm "$container"
start
api "$base/v1/sessions/$sid/messages" | grep -q 'simulated LLM response'
echo "PASS authenticated container turn survived replacement"
