#!/usr/bin/env bash
# Guards the repository layout. Run from anywhere; needs a .env at the root.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
fail=0
bad() { echo "FAIL: $*"; fail=1; }

git ls-files | grep -qE '(^|/)target/' && bad "Rust build output is tracked"
git ls-files -s | grep -q '^160000' && bad "a nested repository is tracked"
for old in apps infrastructure docker-compose.yml; do
  [ -z "$(git ls-files "$old")" ] || bad "$old is still tracked"
done

stale=$(git grep -nE 'apps/(api|web|security-core|docker-controller|wireguard-controller)|infrastructure/|docker-compose[a-z0-9.-]*\.yml' \
  -- . ':!wiki/history' ':!wiki/source' ':!IIC_CyberLab_Proposal_PRD.md' ':!docs/superpowers' ':!tests' ':!deploy/backup/restore.sh')
[ -z "$stale" ] || bad "old paths are still referenced:"$'\n'"$stale"

[ "$(tr '\n' ' ' < .dockerignore)" = '* !Cargo.toml !Cargo.lock !crates/ ' ] || bad ".dockerignore admits more than the Rust sources"
git check-ignore -q deploy/backup/archives/x || bad "backup archives are not ignored"
grep -qx 'COMPOSE_FILE=deploy/compose.yml' .env.example || bad ".env.example lacks COMPOSE_FILE"
grep -qx 'COMPOSE_FILE=deploy/compose.yml:deploy/compose.prod.yml' .env.production.example || bad ".env.production.example lacks COMPOSE_FILE"

[ -f .env ] || { bad "no .env; run: cp .env.example .env"; exit 1; }
compose() { # expected project name, env file, compose files
  local got
  got=$(COMPOSE_PROFILES='*' COMPOSE_FILE="$3" docker compose --env-file "$2" config 2>&1) || { bad "$3: $got"; return; }
  grep -qx "name: $1" <<<"$got" || bad "$3: project name is not $1"
}
B=deploy/compose.yml
compose cyberlab .env.example "$B"
compose cyberlab .env.example "$B:deploy/compose.proxmox-ipv6.yml"
compose cyberlab-prod .env.production.example "$B:deploy/compose.prod.yml"
compose cyberlab-prod .env.production.example "$B:deploy/compose.prod.yml:deploy/compose.monitoring.yml"

[ "$fail" = 0 ] && echo "layout ok"
exit "$fail"
