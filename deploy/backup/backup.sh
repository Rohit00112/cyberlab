#!/usr/bin/env bash
set -euo pipefail

# IIC CyberLab backup (PRD §51). Backs up the PostgreSQL databases, platform
# configuration, challenge definitions, and research artifacts. Lab instances
# are disposable and deliberately NOT backed up.
#
# Run from the repo root:  ./deploy/backup/backup.sh
# Archives land in deploy/backup/archives/<timestamp>/.

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
DEST="$REPO_ROOT/deploy/backup/archives/$STAMP"
# The archive holds secrets and personal data.
umask 077
mkdir -p "$DEST"

cd "$REPO_ROOT"

echo "-> dumping PostgreSQL databases"
# The container knows the name of the database owner (POSTGRES_USER).
for db in cyberlab keycloak; do
    docker compose exec -T postgres sh -c 'exec pg_dump -U "$POSTGRES_USER" -Fc "$0"' "$db" >"$DEST/$db.dump"
done

echo "-> configuration & challenge definitions"
tar -czf "$DEST/config.tgz" \
    .env deploy/compose.yml deploy/compose.prod.yml \
    deploy/keycloak/realm-export.json deploy/keycloak/realm-production.json \
    deploy/caddy \
    challenges research

if [ -d data/research ]; then
    echo "-> research artifacts"
    tar -czf "$DEST/research.tgz" -C "$REPO_ROOT" data/research
fi

echo "-> done: $DEST"
echo "   rotate these archives off-host (encrypted) for a complete backup."
