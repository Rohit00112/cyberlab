#!/usr/bin/env bash
# Checks that backup.sh and restore.sh match the repository layout.
# Uses a temporary root and a stub `docker`; touches no real data.
set -uo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail=0
check() { # description, command...
  local what=$1; shift
  "$@" >/dev/null 2>&1 || { echo "FAIL: $what"; fail=1; }
}
refute() { local what=$1; shift; ! "$@" >/dev/null 2>&1 || { echo "FAIL: $what"; fail=1; }; }

mkdir "$tmp/bin"
# Like the real container, the stub cannot see host files: a restore must arrive on stdin.
cat > "$tmp/bin/docker" <<'STUB'
#!/bin/sh
for last; do :; done
case "$*" in
  *pg_dump*) echo "dump of $last" ;;
  *pg_restore*) [ "$(cat)" = "dump of $last" ] || { echo "pg_restore: no archive on stdin" >&2; exit 1; } ;;
  *) echo "unexpected docker call: $*" >&2; exit 1 ;;
esac
STUB
chmod +x "$tmp/bin/docker"
export PATH="$tmp/bin:$PATH"

new_root() { # path
  mkdir -p "$1/deploy/caddy" "$1/deploy/keycloak" "$1/challenges" "$1/research" "$1/data/research"
  cp -R "$repo/deploy/backup" "$1/deploy/backup"
  rm -rf "$1/deploy/backup/archives"
  echo secret > "$1/.env"
  touch "$1/deploy/compose.yml" "$1/deploy/compose.prod.yml" "$1/deploy/keycloak/realm-export.json" \
    "$1/deploy/keycloak/realm-production.json" \
    "$1/deploy/caddy/Caddyfile" "$1/challenges/a.yaml" "$1/research/train.py" "$1/data/research/export.json"
}

# Backup contains every configuration path, also when started from elsewhere.
root="$tmp/new"; new_root "$root"
check "backup succeeds" sh -c "cd / && bash '$root/deploy/backup/backup.sh'"
archive=$(ls -d "$root"/deploy/backup/archives/*/ 2>/dev/null | head -1)
for db in cyberlab keycloak; do
  check "backup dumps the $db database" grep -qx "dump of $db" "$archive/$db.dump"
done
listing=$(tar -tzf "$archive/config.tgz" 2>/dev/null)
for path in .env deploy/compose.yml deploy/compose.prod.yml deploy/keycloak/realm-export.json \
  deploy/keycloak/realm-production.json \
  deploy/caddy/Caddyfile challenges/a.yaml research/train.py; do
  check "backup contains $path" grep -qx "$path" <<<"$listing"
done

# A missing input is an error, not a silent gap.
broken="$tmp/broken"; new_root "$broken"; rm -r "$broken/deploy/caddy"
refute "backup fails when deploy/caddy is missing" bash "$broken/deploy/backup/backup.sh"

# A new archive restores completely.
rm -f "$root/.env" "$root/deploy/caddy/Caddyfile" "$root/data/research/export.json"
check "restore succeeds" bash "$root/deploy/backup/restore.sh" "$archive" < /dev/null
check "restore brings back .env" test -f "$root/.env"
check "restore brings back the Caddyfile" test -f "$root/deploy/caddy/Caddyfile"
check "restore brings back research files" test -f "$root/data/research/export.json"
check "restore with accounts succeeds" bash "$root/deploy/backup/restore.sh" "$archive" --with-accounts < /dev/null
refute "restore refuses an unknown option" bash "$root/deploy/backup/restore.sh" "$archive" --all < /dev/null

# An archive from before the move restores only what still applies.
old="$tmp/old-source"; mkdir -p "$old/infrastructure/caddy" "$old/challenges" "$tmp/old-archive"
echo old > "$old/.env"; touch "$old/docker-compose.yml" "$old/infrastructure/caddy/Caddyfile" "$old/challenges/old.yaml"
tar -czf "$tmp/old-archive/config.tgz" -C "$old" .env docker-compose.yml infrastructure challenges
echo "dump of cyberlab" > "$tmp/old-archive/cyberlab.dump"
target="$tmp/target"; new_root "$target"
out=$(bash "$target/deploy/backup/restore.sh" "$tmp/old-archive" 2>&1 < /dev/null) || { echo "FAIL: old restore exits 0"; fail=1; }
check "old restore brings back .env" grep -qx old "$target/.env"
check "old restore brings back challenges" test -f "$target/challenges/old.yaml"
refute "old restore creates docker-compose.yml" test -e "$target/docker-compose.yml"
refute "old restore creates infrastructure/" test -e "$target/infrastructure"
check "old restore says so" grep -q "old layout" <<<"$out"

[ "$fail" = 0 ] && echo "backup paths ok"
exit "$fail"
