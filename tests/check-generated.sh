#!/usr/bin/env bash
# The API description and the website types are generated. Fails if either is older than the Rust code.
# Needs `cargo` and the packages of web/. To bring both up to date: tests/check-generated.sh --write
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
cargo run -q -p cyberlab-cli -- openapi > "$tmp/openapi.json"
(cd web && pnpm exec openapi-typescript "$tmp/openapi.json" -o "$tmp/schema.d.ts" --empty-objects-unknown >/dev/null)
if [ "${1:-}" = --write ]; then
  cp "$tmp/openapi.json" crates/api/openapi.json; cp "$tmp/schema.d.ts" web/lib/api/schema.d.ts
fi
cmp "$tmp/openapi.json" crates/api/openapi.json
cmp "$tmp/schema.d.ts" web/lib/api/schema.d.ts
echo "generated files are current"
