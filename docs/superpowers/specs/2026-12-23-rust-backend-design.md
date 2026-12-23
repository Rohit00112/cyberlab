# Rust backend and repository restructure

> **Status 2026-12-23.** Approved by the project owner. P0 is planned in [2026-12-23-p0-clean-structure.md](../plans/2026-12-23-p0-clean-structure.md). No code has moved.

Statements are labelled where it matters: **Decided** (by the owner), **Call** (made by the author, open to correction), and **Fact** (observed in the repository on 2026-12-23).

## 1. Intent

End the half-Python, half-Rust state. Each feature should have one implementation, in one obvious place, with one path from the browser to the database.

| Fact today | Evidence |
| --- | --- |
| Python owns all 104 public endpoints, login, background jobs and lab control | `apps/api/app/api/`, about 15,200 lines in `apps/api/app` |
| Rust is an internal helper with 38 routes and 5,845 lines | `apps/security-core/src/main.rs` |
| 33 branches choose between a Rust and a Python version of the same rule | `if get_settings().rust_core_url` in `services/`, `core/`, `tasks/` |
| Maintenance sweeps run in the API process and again in Celery | `app/main.py` lifespan, `app/worker.py` beat schedule |
| 8,311 of 8,719 tracked files are Rust build output | `git ls-files \| grep -c /target/` |
| A stray agent worktree is tracked, and its ignore rule is broken | `.claude/worktrees/…`; last line of `.gitignore` joins two patterns |

## 2. Goals, non-goals, anti-goals

**Goals**

- G1. The whole running backend is Rust: public API, worker, controllers and command-line tools.
- G2. One implementation per rule. No fallback branches and no internal HTTP hop.
- G3. A repository layout in which a newcomer can guess where a feature lives.
- G4. The website and existing data keep working at every step.

**Non-goals**

- **Decided 2026-12-23:** the website stays in Next.js. Only its folder moves.
- No new features, endpoints, screens or database tables, except migration bookkeeping.
- Keycloak, PostgreSQL, Redis and Caddy stay.
- Offline GNN training stays in Python because it depends on `torch-geometric`.
- Git history is not rewritten, so `.git` stays at about 371 MB.

**Anti-goals: these would make the work a failure**

- A long period in which the application does not run.
- Weaker isolation: the API or worker gaining the raw Docker socket or `NET_ADMIN`.
- Deleting Python behaviour before a test shows that Rust matches it.

## 3. Approaches

| Approach | Trade-off | Result |
| --- | --- | --- |
| **A. Rust in front, one area at a time** | Needs a temporary proxy. Always runnable and comparable with the old behaviour. | **Decided 2026-12-23** |
| B. Rewrite everything, then switch once | No temporary code, but nothing can be checked against real use until the end. | Rejected |
| C. Keep Python in front and grow the helper | Smallest step, but keeps the duplicate logic and the internal hop. | Rejected: does not meet G1 or G2 |

## 4. Target structure

```text
Cargo.toml            workspace; one Cargo.lock
crates/
  domain/             pure rules, no I/O
  store/              PostgreSQL queries and transactions
  labs/               lab provider trait and implementations, WireGuard client
  api/                binary cyberlab-api
  worker/             binary cyberlab-worker
  controllers/        binaries cyberlab-docker-gate, cyberlab-wireguard-gate
  cli/                binary cyberlab
web/                  Next.js application
migrations/           SQL migrations
challenges/           challenge YAML
deploy/               compose files, Dockerfile, caddy, keycloak, postgres, backup, monitoring
research/             offline Python training scripts
tests/contract/       old-versus-new comparison, removed after cutover
wiki/                 project documentation
AGENTS.md  CLAUDE.md  GEMINI.md  README.md
```

### 4.1 Crate responsibilities

| Crate | Owns | May depend on |
| --- | --- | --- |
| `domain` | Flag check, scoring, permissions, lab and competition state machines, badge and recommendation rules, pseudonyms, input validation | No workspace crate |
| `store` | SQL, row locks, audit writes, one module per area | `domain` |
| `labs` | `LabProvider` trait; Docker, Proxmox, libvirt and fake providers; guest flags; WireGuard control client | `domain` |
| `api` | HTTP routes, token checks, rate limits, live events, metrics, JSON shapes | `domain`, `store`, `labs` |
| `worker` | Provisioning jobs and scheduled sweeps | `domain`, `store`, `labs` |
| `controllers` | Request filtering in front of Docker and `wg` | No workspace crate |
| `cli` | `migrate`, `seed`, `verify-config`, `proxmox check`, `proxmox smoke` | `domain`, `store`, `labs` |

Rules:

- `domain` never performs I/O, so its rules are testable without a database.
- `labs` never touches the database. The Proxmox network lease is taken by `store` and passed in.
- `controllers` stay small and separate because they hold the privileged access.
- Inside `store` and `api`, files are grouped by area: `challenges`, `submissions`, `competitions`, `labs`, `skills`, `badges`, `paths`, `recommendations`, `research`, `notifications`, `templates`, `vpn`, `users`, `audit`. The seven `competition_*.rs` files become one `competitions/` folder.

### 4.2 Where existing files go

| From | To |
| --- | --- |
| `apps/security-core/src/*` | Rules to `crates/domain`, SQL to `crates/store` |
| `apps/api/app/api`, `schemas` | `crates/api` |
| `apps/api/app/services`, `models` | `crates/domain` and `crates/store` |
| `apps/api/app/infrastructure` | `crates/labs` |
| `apps/api/app/tasks`, `worker.py` | `crates/worker` |
| `apps/api/scripts/*.py` | `crates/cli` |
| `apps/api/scripts/proxmox_template.sh` | `deploy/proxmox/`, still a shell script |
| `apps/api/research` | `research/` |
| `apps/docker-controller`, `apps/wireguard-controller` | `crates/controllers` |
| `apps/web` | `web/` |
| `infrastructure/*`, `docker-compose*.yml` | `deploy/` |
| `docs/*`, `IIC_CyberLab_Proposal_PRD.md` | `wiki/`; the PRD is kept unedited as a source document |

During migration the remaining Python moves to `legacy/` (`api`, `docker-controller`, `wireguard-controller`). In P0 the Rust service stays whole at `crates/security-core`; P1 starts splitting it. `docs/superpowers/` keeps the working designs and plans. `legacy/` is deleted at the end.

## 5. Runtime flow

```text
Browser ─ Caddy ─┬─ web (Next.js)
                 └─ cyberlab-api ─ PostgreSQL ─ cyberlab-worker ─ docker-gate ─ Docker
                         │                             ├───────── Proxmox / libvirt
                         └─ Redis (rate limits)        └───────── wireguard-gate ─ wg
```

### 5.1 Request

1. Read the bearer token. Verify RS256 signature, issuer and audience against Keycloak keys.
2. Create or update the user record, and reject suspended accounts with 403.
3. Expand roles to permissions through `domain`.
4. Apply the rate limit, then run one `store` transaction that includes the audit entry.

Preserved details: keys are cached for 300 seconds and refreshed once on failure. The internal Keycloak URL replaces the public one for server calls. Accepted audiences are `api`, `web` and `account`. Tokens without an audience are accepted today and remain accepted; see section 10.

### 5.2 Launching a lab

1. The API checks limits, then inserts the lab and its `provisioning_jobs` row in one transaction.
2. The insert sends a PostgreSQL `NOTIFY`. The worker also polls every 5 seconds, so a lost notification only causes a delay.
3. The worker claims the job with `FOR UPDATE SKIP LOCKED`, then calls the provider outside any transaction.
4. The worker records success or failure, including any leftover resource handle, together with the audit entry.
5. The browser follows progress on `GET /labs/{id}/events`.

Rust already owns the claim, start, complete and fail transactions. They are reused.

The current response contract stays. By default (`sync=true`) the call waits for the lab and returns 201. With `?sync=false` it returns 202 at once. `X-Idempotency-Key` keeps working. **Call:** the default form also goes through the worker, and the API waits for the job. Today it provisions inside the API process, which is a second code path for the same work.

Stop, reset, expire and terminate stay synchronous in the API, as today, so the API also uses `labs`.

### 5.3 Live notifications

**Fact:** Python keeps notification subscribers in process memory. A notification created in another process, such as the worker or the second production API process, never reaches the open stream.

**Call:** the Rust stream checks the `notifications` table every 2 seconds for connected users. This works whichever process wrote the row, including legacy Python during the port. Event names and data stay the same, with a keepalive after 30 idle seconds.

### 5.4 Worker schedule

One sweep runs every 60 seconds: expire labs, advance competitions, recover stuck jobs and reconcile VPN peers. Each part fails independently. A PostgreSQL advisory lock ensures that only one worker sweeps at a time. The API no longer sweeps. Jobs keep the 15-minute limit. Celery is removed.

## 6. What must stay the same

| Contract | Rule |
| --- | --- |
| Public API | Same paths, methods, status codes and JSON fields for all 104 endpoints |
| Errors | `{"detail": "…"}`. Validation errors stay 422 with a `detail` list; message wording may differ |
| Live events | Same event names and data. Lab stream keeps its 1-second interval and 60-event limit |
| Rate limits | Flag submission 10 per minute, hint reveal 20 per minute, per user. Requests are allowed if Redis is down |
| Metrics | Same `cyberlab_*` names on `/metrics`, still not routed by Caddy |
| Pseudonyms | Same HMAC-SHA256 output, so old and new research exports still join |
| Settings | Same environment names. `RUST_CORE_*`, `SECURITY_CORE_*` and `CELERY_*` are removed at cutover. The `postgresql+asyncpg://` prefix is accepted |
| Data | Existing database volumes keep working |
| Range | The Docker gate keeps its allowlist, ownership label check, no network and read-only filesystem |

## 7. Technology calls

| Need | Call | Reason |
| --- | --- | --- |
| HTTP | `axum` 0.8 | Already used |
| Database | `tokio-postgres` with `deadpool-postgres` | Already used by the tested transactions |
| Migrations | `refinery`, plain SQL | Works with `tokio-postgres` |
| HTTP client | `reqwest` with `rustls` | Proxmox, Keycloak, legacy proxy |
| Docker | `bollard` over a Unix socket | Works through the gate |
| Tokens | `jsonwebtoken` | RS256 and JWKS |
| Redis | `redis` | Rate limits only |
| API docs | `utoipa`, off in production | Replaces FastAPI's `/docs` |
| GNN serving | `ort`, Cargo feature `gnn` | Off by default |
| libvirt | `virt`, Cargo feature `libvirt` | Needs a C library, off by default |

**Fact:** the current Python image installs neither `libvirt` nor `onnxruntime`. Neither feature runs in containers today, so optional features remove nothing.

One Dockerfile builds all Rust binaries, with a separate runtime target for each. The API and worker run as a non-root user.

### Database access

Migrations use an owner login. The API and worker use a separate login without schema rights. The current column-level roles exist because Rust was a restricted helper. They cannot survive unchanged once Rust owns every table, so they are replaced by table-level grants for each binary. This is still tighter than today's Python, which connects as the database owner.

### Migrations

- Alembic stays in charge until the last phase. No schema changes happen during the port.
- At cutover, a baseline SQL file is taken from a database at Alembic head `b7a91c2e5f60`.
- On an existing database, `cyberlab migrate` checks that exact revision, then marks the baseline as applied. On any other revision it stops with an error and changes nothing.
- A fresh database runs the baseline. A test compares both schemas.

## 8. Migration mechanism

`cyberlab-api` takes over port 8000 and serves the routes it owns. It forwards all others to the legacy Python service unchanged, including authorization headers and unbuffered event streams. The website never changes its address.

While Python still needs the helper, its token-protected `/v1` routes run on a separate internal listener. They are never reachable through Caddy or the proxy. Each route is deleted with its last Python caller.

### Proving equality

- **Contract tests** send the same requests to Python and Rust, each with an identically seeded database. They compare status, JSON and resulting rows. Generated IDs and times are normalized. A local test key issues tokens.
- **Existing Python tests** run in-process and cannot call Rust. Their cases are ported to Rust with each area.
- An area switches only when its contract tests and ported tests pass. Its Python code and proxy entry are removed in the same change.

**Baseline 2026-12-23:** 34 Rust tests, 414 Python tests and 17 opt-in live Rust/database tests pass locally. Rate-limit tests need Redis. GitHub Actions is failing on `main`, so P0 repairs it first.

## 9. Phases

This is several projects. Each phase gets its own implementation plan and leaves a working application.

| Phase | Work | Exit gate |
| --- | --- | --- |
| P0 Clean structure | Repair CI, untrack `target/` and the stray worktree, fix `.gitignore`, move folders, create the workspace and wiki, update CI and compose | All baseline tests pass and the full stack starts |
| P1 Front door | `cyberlab-api` with login, users, health, metrics and the legacy proxy; contract test harness | Website works through Rust |
| P2 Learning areas | Audit, leaderboard, skills, badges, paths, notifications, recommendations | Contract tests pass; Python for these is deleted |
| P3 Challenges | Challenges, submissions, hints, scoring, rate limits | Same |
| P4 Competitions | Competitions, teams, freeze, standings, badge awards | Same |
| P5 Labs | Labs, templates, VPN, providers, worker and both gates; Celery removed | Same, plus a real Docker lab run from launch to expiry |
| P6 Research | Datasets, metrics, graph, experiments, GNN serving | Pseudonyms match for the same input |
| P7 Cutover | Command-line tools, migrations, database roles, production compose; delete `legacy/` and temporary tests | No Python in any runtime image; upgrade and restore tested |

P5 moves as one unit. If only the launch route moved, Python's queue would not be told about new jobs, and labs would wait up to 60 seconds.

Rollback for P1 to P6 is to redeploy the previous version, because the schema does not change. P7 requires a verified backup first.

## 10. Known limits and open points

| ID | Point | Handling |
| --- | --- | --- |
| O1 | Tokens without an audience are accepted | Keep during the port so behaviour is comparable. Decide separately whether to tighten |
| O2 | libvirt and WireGuard have no verified live run | Port with the same tests and keep them marked unverified |
| O3 | Proxmox needs a live server to verify | Mock its HTTP API in CI. The live smoke test stays opt-in and is run by the owner |
| O4 | `docs/architecture/TARGET_ARCHITECTURE.md` says FastAPI stays | **Decided 2026-12-23:** superseded by this design. The wiki records it in P0 |
| O5 | Python tests build tables from models, not Alembic, so the two may differ | Compare them in P1. Alembic wins because it built the real databases |

## 11. Left to the builder

Module names inside an area, error type design, test helper layout, pool sizes and exact crate versions.
