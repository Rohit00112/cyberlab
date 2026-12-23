#!/usr/bin/env bash
set -euo pipefail

# IIC CyberLab restore (PRD §52). Usage:  ./deploy/backup/restore.sh <backup-dir>
#
# Restores the CyberLab database and platform configuration. The Keycloak
# database is restored by Docker on next boot from realm-export.json; use the
# Keycloak admin UI/API if you need user-level state from the dump.

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

SRC="${1:?usage: restore.sh <backup-dir>}"
[ -f "$SRC/cyberlab.dump" ] || { echo "cyberlab.dump not found in $SRC"; exit 1; }

echo "-> restoring cyberlab database"
docker compose exec -T postgres pg_restore -U cyberlab -d cyberlab --clean --if-exists < "$SRC/cyberlab.dump"

if [ -f "$SRC/config.tgz" ]; then
    echo "-> restoring configuration"
    contents="$(tar -tzf "$SRC/config.tgz")"
    if grep -qx "docker-compose.yml" <<<"$contents"; then
        echo "   archive uses the old layout: restoring only .env and challenges."
        echo "   add COMPOSE_FILE to the restored .env (see README.md)."
        tar -xzf "$SRC/config.tgz" -C "$REPO_ROOT" .env challenges
    else
        tar -xzf "$SRC/config.tgz" -C "$REPO_ROOT"
    fi
    echo "   note: review restored .env secrets before booting."
fi

echo "-> done. Rebuild and boot:"
echo "   docker compose up -d --build"
echo "   keycloak state: re-import realm-export.json if needed."