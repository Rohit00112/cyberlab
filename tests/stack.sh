#!/usr/bin/env bash
# Starts the platform for tests and runs a command against it:
#   DATABASE_URL=… REDIS_URL=… tests/stack.sh node tests/contract/run.mjs check tests/contract/legacy.jsonl
# DATABASE_URL must name an EMPTY database. It is migrated and filled with the catalogue.
# Settings: BIN (folder with the programs, default target/debug), PORT (API, default 18000), LOGS (folder).
set -euo pipefail
cd "$(dirname "$0")/.."
: "${DATABASE_URL:?}" "${REDIS_URL:?}"
bin=${BIN:-target/debug} port=${PORT:-18000} issuer_port=${ISSUER_PORT:-18080}
logs=${LOGS:-$(mktemp -d)}
issuer=http://127.0.0.1:$issuer_port/realms/cyberlab
export APP_SECRET=${APP_SECRET:-only-for-tests} LAB_PROVIDER=${LAB_PROVIDER:-fake}
export OIDC_ISSUER_URL=$issuer OIDC_WELL_KNOWN_URL=$issuer/.well-known/openid-configuration
export CORS_ORIGINS=${CORS_ORIGINS:-http://localhost:3000} RESEARCH_DATA_DIR=$logs/research
"$bin/cyberlab" migrate
"$bin/cyberlab" seed --dir challenges
trap 'kill $(jobs -p) 2>/dev/null || true; wait 2>/dev/null || true' EXIT
PORT=$issuer_port node tests/support/oidc.mjs >"$logs/issuer.log" 2>&1 &
"$bin/cyberlab-worker" >"$logs/worker.log" 2>&1 &
PORT=$port "$bin/cyberlab-api" >"$logs/api.log" 2>&1 &
export API=http://127.0.0.1:$port ISSUER=$issuer API_PID=$! API_LOG=$logs/api.log
ready=
for _ in $(seq 100); do
  if curl -sf "$API/api/v1/health/db" >/dev/null && curl -sf "http://127.0.0.1:$issuer_port/mint?who=student" >/dev/null; then ready=1; break; fi
  sleep 0.2
done
[ -n "$ready" ] || { echo "the platform did not start"; tail -20 "$logs"/*.log; exit 1; }
"$@"
