#!/usr/bin/env bash
# Guards the repository layout. Run from anywhere; needs a .env at the root.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
fail=0
bad() { echo "FAIL: $*"; fail=1; }

git ls-files | grep -qE '(^|/)target/' && bad "Rust build output is tracked"
git ls-files -s | grep -q '^160000' && bad "a nested repository is tracked"
for old in apps infrastructure legacy docker-compose.yml; do
  [ ! -e "$old" ] || [ -z "$(git ls-files "$old")" ] || bad "$old is still tracked"
done

stale=$(git grep -nE '(^|[^a-z/])apps/(api|web|security-core)|legacy/(api|docker-controller|wireguard-controller)|infrastructure/|docker-compose[a-z0-9.-]*\.yml' \
  -- . ':!wiki/history' ':!wiki/source' ':!wiki/open-decisions.md' ':!wiki/rust-migration-plan.md' ':!PROJECT_SPEC.md' \
     ':!docs/superpowers' ':!tests' ':!deploy/backup/restore.sh')
[ -z "$stale" ] || bad "old paths are still referenced:"$'\n'"$stale"

[ "$(tr '\n' ' ' < .dockerignore)" = '* !Cargo.toml !Cargo.lock !crates/ !migrations/ ' ] || bad ".dockerignore admits more than the Rust sources and migrations"
git check-ignore -q deploy/backup/archives/x || bad "backup archives are not ignored"
grep -qx 'COMPOSE_FILE=deploy/compose.yml' .env.example || bad ".env.example lacks COMPOSE_FILE"
grep -qx 'COMPOSE_FILE=deploy/compose.yml:deploy/compose.prod.yml' .env.production.example || bad ".env.production.example lacks COMPOSE_FILE"

[ -f .env ] || { bad "no .env; run: cp .env.example .env"; exit 1; }
# Docker silently creates an empty folder for a missing mount source, so check that each one exists.
compose_check='
import json, pathlib, sys
config = json.load(sys.stdin)
root = pathlib.Path.cwd().resolve()
if config["name"] != sys.argv[1]:
    print("project name is not", sys.argv[1])
for name, service in config["services"].items():
    paths = [v["source"] for v in service.get("volumes", []) if v["type"] == "bind"]
    build = service.get("build")
    if build:
        paths += [build["context"], str(pathlib.Path(build["context"], build.get("dockerfile", "Dockerfile")))]
    for path in map(pathlib.Path, paths):
        # data/ is created when the stack first runs.
        if path.is_relative_to(root) and not path.is_relative_to(root / "data") and not path.exists():
            print(f"{name}: {path.relative_to(root)} does not exist")
'
compose() { # expected project name, env file, compose files
  local got problems
  got=$(COMPOSE_PROFILES='*' COMPOSE_FILE="$3" docker compose --env-file "$2" config --format json 2>&1) || { bad "$3: $got"; return; }
  problems=$(python3 -c "$compose_check" "$1" <<<"$got" 2>&1) || problems="compose check did not run: $problems"
  [ -z "$problems" ] || bad "$3:"$'\n'"$problems"
}
B=deploy/compose.yml
compose cyberlab .env.example "$B"
compose cyberlab .env.example "$B:deploy/compose.proxmox-ipv6.yml"
compose cyberlab-prod .env.production.example "$B:deploy/compose.prod.yml"
compose cyberlab-prod .env.production.example "$B:deploy/compose.prod.yml:deploy/compose.monitoring.yml"

# The development realm has accounts and a client secret with public values. Production must not import them.
realm=$(COMPOSE_FILE="$B:deploy/compose.prod.yml" docker compose --env-file .env.production.example config --format json | python3 -c '
import json, sys
volumes = json.load(sys.stdin)["services"]["keycloak"]["volumes"]
files = [v["source"] for v in volumes if "/data/import/" in v["target"]]
if len(files) != 1:
    sys.exit(f"production imports {len(files)} realm files, expected 1")
prod, dev = json.load(open(files[0])), json.load(open("deploy/keycloak/realm-export.json"))
if prod.get("users"):
    print("creates accounts:", ", ".join(u["username"] for u in prod["users"]))
if prod.get("registrationAllowed") is not False:
    print("production must disable open self-registration (registrationAllowed: false)")
for client in prod["clients"]:
    if not client.get("publicClient") and client.get("secret") != "${OIDC_CLIENT_SECRET}":
        print("client", client["clientId"], "does not take its secret from OIDC_CLIENT_SECRET")
    if any("localhost" in url for url in client["redirectUris"] + client["webOrigins"]):
        print("client", client["clientId"], "allows localhost")
# Everything else must match, so that the two files cannot drift apart.
for realm in (prod, dev):
    realm.pop("users", None)
    realm.pop("registrationAllowed", None)
    for client in realm["clients"]:
        for key in ("secret", "redirectUris", "webOrigins"):
            client.pop(key, None)
if prod != dev:
    print("differs from realm-export.json in more than accounts, secrets and URLs")
' 2>&1) || bad "realm check did not run: $realm"
[ -z "$realm" ] || bad "production realm:"$'\n'"$realm"

for page in wiki/README.md AGENTS.md; do [ -f "$page" ] || bad "$page is missing"; done
for file in CLAUDE.md GEMINI.md; do
  [ "$(cat "$file" 2>/dev/null)" = "@AGENTS.md" ] || bad "$file must contain only @AGENTS.md"
done
broken=$(python3 - wiki/*.md README.md AGENTS.md <<'PY'
import pathlib, re, sys
for name in sys.argv[1:]:
    page = pathlib.Path(name)
    if not page.is_file():
        continue
    text = re.sub(r"```.*?```", "", page.read_text(encoding="utf-8"), flags=re.S)
    for target in re.findall(r"\]\(([^)\s]+)\)", text):
        path = target.split("#")[0]
        if path and "://" not in path and not (page.parent / path).exists():
            print(f"{name}: {target}")
PY
) || bad "link check did not run"
[ -z "$broken" ] || bad "broken links:"$'\n'"$broken"

[ "$fail" = 0 ] && echo "layout ok"
exit "$fail"
