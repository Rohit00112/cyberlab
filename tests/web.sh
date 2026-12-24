#!/usr/bin/env bash
# Browser tests against the whole platform:
#   DATABASE_URL=… REDIS_URL=… tests/web.sh [arguments for playwright test]
# DATABASE_URL must name an EMPTY database. Settings: see tests/stack.sh, and WEB_PORT (default 3100).
set -euo pipefail
cd "$(dirname "$0")/.."
export WEB_ORIGIN=http://localhost:${WEB_PORT:-3100} PORT=${PORT:-18000} ISSUER_PORT=${ISSUER_PORT:-18080}
export CORS_ORIGINS=$WEB_ORIGIN NEXT_PUBLIC_WEB_ORIGIN=$WEB_ORIGIN NEXT_TELEMETRY_DISABLED=1
export NEXT_PUBLIC_API_BASE=http://127.0.0.1:$PORT/api/v1 NEXT_PUBLIC_KEYCLOAK_ISSUER=http://127.0.0.1:$ISSUER_PORT/realms/cyberlab
# A made-up VPN server: files can be created, nothing connects to it.
export WIREGUARD_ENDPOINT=${WIREGUARD_ENDPOINT:-vpn.test:51820}
export WIREGUARD_SERVER_PUBLIC_KEY=${WIREGUARD_SERVER_PUBLIC_KEY:-$(printf '%032d' 7 | base64)}
cd web
[ -n "${SKIP_BUILD:-}" ] || pnpm build
rm -rf .next/standalone/.next/static
cp -R .next/static .next/standalone/.next/static
cd ..
exec tests/stack.sh bash -c 'cd web && pnpm exec playwright test "$@"' playwright "$@"
