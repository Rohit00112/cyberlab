#!/usr/bin/env bash
set -euo pipefail

# IIC CyberLab restore (PRD §52).
#
#   ./deploy/backup/restore.sh <backup-dir> [--with-accounts]
#
# Replaces the CyberLab database, the configuration and the research files with
# those of the backup. --with-accounts also replaces the Keycloak database, which
# holds the accounts and passwords. A new server needs it; without it people
# cannot sign in as before.
#
# Only PostgreSQL may run meanwhile: docker compose stop api worker keycloak

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

SRC="${1:?usage: restore.sh <backup-dir> [--with-accounts]}"
case "${2:-}" in
    "") databases="cyberlab" ;;
    --with-accounts) databases="cyberlab keycloak" ;;
    *) echo "unknown option: $2"; exit 1 ;;
esac
for db in $databases; do
    [ -f "$SRC/$db.dump" ] || { echo "$db.dump not found in $SRC"; exit 1; }
done

# Rights are left out: the service database-role grants them again at the next start.
for db in $databases; do
    echo "-> restoring the $db database"
    docker compose exec -T postgres sh -c \
        'exec pg_restore -U "$POSTGRES_USER" -d "$0" --clean --if-exists --no-owner --no-privileges --single-transaction' \
        "$db" < "$SRC/$db.dump"
done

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

if [ -f "$SRC/research.tgz" ]; then
    echo "-> restoring research files"
    tar -xzf "$SRC/research.tgz" -C "$REPO_ROOT"
fi

echo "-> done. Start the platform:"
echo "   docker compose up -d --build"
