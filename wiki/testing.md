# Testing

Source: section 16 of [PROJECT_SPEC](../PROJECT_SPEC.md) and the test files. This page says what each suite proves and how to run it. CI runs all of them (`.github/workflows/ci.yml`).

| Suite | Proves | Command | Needs |
| --- | --- | --- | --- |
| Rust unit and database tests | Rules, transactions, locks, migrations on empty and existing databases | `cargo test --workspace` | For the database part: `TEST_DATABASE_URL` |
| Docker gate test | A lab lives and ends through the gate on a real engine | Same | `TEST_DOCKER_IMAGE` (an image on the computer with `sh`), optional `TEST_DOCKER_SOCKET` |
| Contract | The Rust API answers 1,064 recorded requests as Python did, except for the listed differences | `tests/stack.sh node tests/contract/run.mjs check tests/contract/legacy.jsonl` | `DATABASE_URL` of an **empty** database, `REDIS_URL` of an empty Redis database, `cargo build` |
| Behaviour over time | Streams, rate limits, queued labs, suspension, shutdown | `tests/stack.sh node --test tests/contract/live.test.mjs` | Same |
| Website unit tests | Formats, sign-in rules, token renewal, shared parts, colour contrast | `cd web && pnpm test` | – |
| Browser tests | Journeys for each role; every screen with axe in both themes at three widths; security headers | `tests/web.sh` | Same as the contract, and a browser |
| Full stack | Real Keycloak, real Docker lab from launch to expiry, sign-out | `cd web && pnpm exec playwright test -c playwright.stack.config.ts` | `pnpm install` in `web/` first, then `docker pull alpine:3.20` and `docker compose up -d --wait` |
| Generated files | `openapi.json` and `schema.d.ts` match the code | `tests/check-generated.sh` (`--write` updates them) | – |
| Layout, compose files, backup scripts | Paths and settings fit together | `tests/check-layout.sh`, `tests/backup-paths.sh` | `.env` |
| Load | Requests per second and response times | `tests/performance/run.sh BASE LABEL` | `ab`, a filled database (`tests/performance/seed.sql`) |

A suite that needs a setting which is missing says `skipped` and passes. CI sets all of them.

The full-stack tests run in parallel against one Keycloak. Never enter a wrong password for a real account in them: two within about a second lock the account for a minute, and another test then cannot sign in. Use a name that does not exist. A test must also not rely on data that another test creates.

## Parts that the suites share

| File | Purpose |
| --- | --- |
| `tests/stack.sh` | Migrates and fills an empty database, starts the sign-in issuer, the API and the worker, and runs a command |
| `tests/support/oidc.mjs` | A small sign-in issuer for tests. It gives a token to anybody, so it is never part of an image |
| `tests/support/demo.mjs` | Fills the platform with data for the browser tests |
| `tests/contract/legacy.jsonl` | The recording of the Python API from 2026-12-24. Python is gone, so it cannot be recorded again |
| `tests/contract/differences.mjs` | Every accepted difference, with its ID in PROJECT_SPEC section 2.3 |

An installed Chromium can be used in place of the download: set `CHROMIUM_PATH`.

## Not covered

Proxmox, libvirt and WireGuard have no live test in CI. Proxmox is tested against a recorded API. See O2 and O3 in [open decisions](open-decisions.md).
