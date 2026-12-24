# IIC CyberLab: project specification

> **Status 2026-12-24.** Carried out. Evidence for each task: [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md). Result, measurements and what remains: [migration report](wiki/migration-report.md).

This page is the single source of truth for the re-architecture, the Rust migration and the website redesign. Its source is the owner's brief of 2026-12-24. It builds on the [approved backend design of 2026-12-23](docs/superpowers/specs/2026-12-23-rust-backend-design.md) and replaces that design where section 21 says so. Product rules come from the [PRD](wiki/source/IIC_CyberLab_Proposal_PRD.md). Gaps and owner decisions live in [open decisions](wiki/open-decisions.md).

Labels used here: **Source** (brief, PRD or code), **Decided** (by the owner, dated), **Call** (made by the implementer with a reason, open to correction), **Fact** (observed, with evidence).

## 1. Overview and objectives

IIC CyberLab is the cybersecurity training platform of Itahari International College. Students solve challenges, run isolated labs, join competitions and build a skill profile. Faculty write the content and read analytics. Researchers export pseudonymized data.

| ID | Objective |
| --- | --- |
| G1 | The whole running backend is Rust: public API, worker, privileged gates and command-line tools |
| G2 | Each rule has one implementation, with no fallback branch and no internal HTTP hop |
| G3 | The website stays on Next.js and gets a new structure, a design system and redesigned screens |
| G4 | Existing data, sign-in, URLs and API contracts keep working |
| G5 | Every claim of "done" has a test, a command or a measurement behind it |

Not in scope: replacing Keycloak, PostgreSQL, Redis or Caddy; new product features; offline GNN training, which stays in Python under `research/` and never runs in the platform.

## 2. Existing system analysis

**Fact**, observed on 2026-12-24 at commit `5a94519`, before the migration. The folders `legacy/` and `crates/security-core` named here are gone; that commit still has them.

| Part | Today |
| --- | --- |
| Public API | Python FastAPI in `legacy/api`, 105 operations and 91 schemas in its OpenAPI document |
| Internal Rust helper | `crates/security-core`, 38 routes, 5,845 lines, called only by Python |
| Background jobs | Celery worker with an embedded scheduler |
| Privileged gates | Python Docker gate and Python WireGuard gate, production only |
| Website | Next.js 16.3.4, React 19.2, Tailwind 4, 36 screens |
| Data | PostgreSQL 16 with 31 application tables, Alembic head `b7a91c2e5f60`; Redis 7; Keycloak 26.1 |

### 2.1 Baseline checks

| Check | Result on the development computer |
| --- | --- |
| `cargo test --locked` | 34 passed |
| Python tests | 417 passed, 17 skipped (live Rust/database tests, opt-in) |
| Docker gate tests | 7 passed |
| `ruff check` | Passed |
| Website lint and build | Passed; build 12.6 s; browser JavaScript 1,620 KB raw, 422 KB gzip across all routes |

### 2.2 Baseline performance

Apple computer with 8 cores and 8 GB of memory. PostgreSQL 16 in Docker with durability off. 300 users, 21 challenges, 4,125 submissions. `ab`, 20 keep-alive clients, 1,500 requests after a warm-up. The API ran as one uvicorn process with the Rust helper in release mode.

| Request | Requests/s | p50 ms | p95 ms | p99 ms |
| --- | --- | --- | --- | --- |
| `GET /health` | 10,123 | 2 | 2 | 4 |
| `GET /auth/me` | 220 | 74 | 158 | 269 |
| `GET /challenges?limit=50` | 48 | 346 | 641 | 943 |
| `GET /leaderboard?limit=50` | 79 | 223 | 381 | 515 |
| `GET /skills` | 1,696 | 10 | 13 | 112 |
| `GET /skills/me` | 106 | 148 | 328 | 633 |
| `GET /submissions/stats` | 117 | 148 | 276 | 390 |
| `GET /recommendations/challenges?limit=6` | 105 | 165 | 274 | 301 |

Memory after the run: Python API 174 MB, Rust helper 9 MB.

### 2.3 Defects found in the existing system

| ID | Defect | Evidence | Handling |
| --- | --- | --- | --- |
| D01 | **Labs cannot be launched on a migrated database.** The code writes `provisioning_jobs.deadline`, `result`, `error_message` and `updated_at`; no migration creates them | Live run: `POST /challenges/{id}/lab/launch` returned 500, `UndefinedColumnError: column "deadline" of relation "provisioning_jobs" does not exist` | Migration `0002` adds the columns the new code uses |
| D02 | The tests cannot see D01, because they build tables from the ORM models | `legacy/api/tests/conftest.py` | All new database tests run the real migrations |
| D03 | Celery sweeps fail after the first run | `RuntimeError: Event loop is closed`, recorded in the wiki on 2026-12-23 | The Rust worker replaces Celery |
| D04 | The public portfolio fails for any user with a skill-linked solve, and its rank is only ever 1 or 2 | `services/users.py` reads the keys `name`, `solved_count` and `confidence`, which `compute_user_scores` does not return | Fixed in Rust, with tests |
| D05 | Live lab updates never work: `EventSource` cannot send the bearer token | `web/app/(app)/labs/page.tsx` | The website reads the stream with `fetch` and the token |
| D06 | Marking a broadcast notification as read marks it for everyone | One shared row in `notifications` | Per-user read state, migration `0003` |
| D07 | Live notifications reach only users connected to the process that created them | In-memory subscriber list | The API reads new rows from the database |
| D08 | A user with no attempts is listed with one attempt | Outer join with `count(*)` in the user directory | Fixed in Rust, with a test |
| D09 | The landing page claims "50+ challenges" and "24/7 lab uptime" | `web/app/page.tsx`; the catalogue holds 21 challenges | The redesign states only facts |
| D10 | Signing out clears the website cookie but not the Keycloak session | `web/app/auth/logout/route.ts` | Sign-out also ends the Keycloak session |
| D11 | Several changes and their audit entries are saved separately | Non-Rust paths in `services/` | One transaction for each change and its audit entry |
| D12 | Suspending, activating and changing the roles of a user recorded that user as the actor of the audit entry | `services/users.py` | The actor is the administrator; the changed user is the target |
| D13 | Wrong input failed with a server error or was stored: an unknown parent skill gave 500, a skill could be its own parent, a `null` challenge title gave 503 | Contract recording | 404, 400, and `null` for a required field is treated as "not sent" |
| D14 | Addresses and keys of revoked VPN peers stayed reserved for ever, so the 253 addresses run out | Unique indexes over all peers | Only active peers are unique (migration `0004`) |
| D15 | A competition scoreboard kept counting solves after the end | `services/competitions.py` | Only solves between start and end count |
| D16 | The public template list showed `flag_definitions` and `hint_config` | `GET /templates` | Both are removed from public answers |
| D17 | An unpublished learning path could be read by its ID | `GET /paths/{id}` | 404 without the permission to manage paths |
| D18 | Lab lifecycle errors, listed below as D18a to D18i | `services/labs.py`, `labs/` | See below |
| D19 | Badge lists and the quality list in research metrics had no defined order | Contract recording | Ordered by creation time and by title |
| D20 | The user directory reported D08 through the API | Contract recording | 0 attempts |
| D21 | Suggestions with equal scores changed order between calls | Contract recording | Ordered by score, points, slug |
| D22 | A competition could end before it starts | Contract recording | 400 |
| D23 | A template lost its version count in the answer to a workflow step, and `PUT` with a `status` went around the review | Contract recording | The count stays; `PUT` with a `status` gives 400 |
| D24 | The permission list of an administrator held only `*` | Contract recording | `*` and all names, so the website needs no special case |
| D25 | Research CSV files wrote whole numbers as `3.0` and evidence as Python text | Contract recording | Whole numbers and JSON |
| D26 | The Docker provider and gate use API version 1.24. Docker Engine 29 refuses it ("Minimum supported API version is 1.40"), so labs cannot start there | Probe of the local engine 29.8.1 on 2026-12-24 | Version 1.44, which needs Docker Engine 25 or newer |
| D27 | A challenge could not be opened by its ID, and the page loaded the whole list to find one | `web/app/(app)/challenges/[slug]` | One request by slug or ID |
| D28 | Links led to a missing page `/analytics/challenges/<id>` | Website | The page exists |
| D29 | The VPN file could not be downloaded: a plain link carries no token, so the API answered 401 | Website | Downloaded with the token |
| D30 | A team could be created but nobody could join one; results were never shown | Website | Join with the team code; results page |
| D31 | The administration of labs filtered with the wrong parameter and a status that does not exist | Sent `status` and `error`; the API reads `status_filter` and `failed` | Correct names from the generated types |
| D32 | Times of competitions moved by the time zone at each edit | `datetime-local` was read as UTC | Local time in the form, UTC in the request |
| D33 | Competition analytics showed empty fields, the portfolio showed scores 100 times too high | Wrong field names and units | Generated types; tests of the formats |
| D34 | A badge for a category could not be given its category | Badge form | The form asks for it |
| D35 | Errors were swallowed by empty `catch` blocks, and questions used `window.confirm` | Website | Every failure is shown; dialogs name the action |
| D36 | Production: the WireGuard controller could not hand its socket to the API | It ran with `NET_ADMIN` only and called `chown` | `CHOWN` is added. Verified with a real interface on 2026-12-24 |
| D37 | Monitoring published Prometheus and Grafana on all addresses, Grafana with a known password | `deploy/compose.monitoring.yml` | Host only; the password is required |
| D38 | Prometheus asked Caddy for metrics that it does not offer | `deploy/monitoring/prometheus.yml` | Removed |
| D39 | Keycloak allowed unlimited password guesses and plain HTTP | Realm files | Brute-force protection; TLS for all outside addresses. Existing realms need a change by hand |
| D40 | "Unpublish" and every edit of a challenge failed with 400 | The website sent `status`, which the API refused | The API accepts `draft` and `archived`; publishing keeps its own action |
| D41 | People who are not administrators saw 0 challenges for every skill | `GET /skills` counted from the wrong list | Counts published challenges for everybody |
| D42 | Production: requests from inside the stack got `http://auth.example.org:8080` addresses from Keycloak, so a session could not be renewed | `KC_HOSTNAME` held only the name | It holds the whole address. Verified behind Caddy on 2026-12-24 |
| D43 | Backup and restore worked only for the database user `cyberlab`, hid errors of the research copy, and never restored accounts | `deploy/backup/` | The user of the container; errors stop the script; `--with-accounts` |
| D44 | The development website installed all packages again at each start | `pnpm dev` in the container | It starts Next.js directly |

D18 in detail:

| ID | Before | Now |
| --- | --- | --- |
| D18a | Resetting a stopped or expired lab went around the limit of active labs | 409 when the limit is reached |
| D18b | A lab stuck in `starting` or `resetting` stayed there | The sweep marks it `failed` after the timeout |
| D18c | All libvirt labs shared one bridge and network with a route out; stopping one lost its disk record | Each lab has its own isolated /24 and a defined domain |
| D18d | Extending after a reset could shorten the lab | The end never moves backwards |
| D18e | Ending a queued lab left its job, which then created a machine nobody owned | The waiting job ends with the lab |
| D18f | Ending a lab whose container was already gone failed for ever | A missing container counts as stopped |
| D18g | `LAB_PROVIDER=fake` was accepted in production | The programs refuse to start |
| D18h | A failed synchronous launch left no audit entry | `lab.provisioning.failure` is written |
| D18i | Resetting a lab whose challenge has no lab settings gave a server error | 400 |

Smaller intended differences: a 204 answer has no content type; a 422 answer may name fewer fields; JSON in event streams has no spaces; removing a challenge that is not part of a competition writes no audit entry; learning paths, research records and experiments now write audit entries; the graph-learning suggestion backend is not ported, because no model exists (`/recommendations/status` reports `healthy: false`, as before).

The contract check accepts exactly these differences ([differences.mjs](tests/contract/differences.mjs)).

## 3. Functional requirements

**Source:** the PRD and the running API. Every requirement must keep its present behaviour, except for the defects above.

| ID | Requirement |
| --- | --- |
| FR-01 | Sign in through Keycloak; create or refresh the local user; refuse suspended users with 403 |
| FR-02 | Derive permissions from Keycloak realm roles on the server for every request |
| FR-03 | Browse, filter, create, edit, publish and delete challenges; keep drafts hidden from non-editors |
| FR-04 | Submit flags; award points once per user and challenge; subtract hint penalties |
| FR-05 | Reveal hints in order, with a penalty and an audit entry |
| FR-06 | Launch, follow, extend, stop, reset, expire and terminate isolated labs with leases and limits |
| FR-07 | Give each lab its own flag; store only its hash |
| FR-08 | Run competitions: states, registration, teams, freeze, standings, results, analytics |
| FR-09 | Global leaderboard |
| FR-10 | Skill taxonomy, skill profiles, challenge difficulty, student analytics |
| FR-11 | Badges: catalogue, criteria, automatic awards, administration |
| FR-12 | Learning paths with sequential unlocking |
| FR-13 | Recommendations by rule or graph, with impression logging |
| FR-14 | Notifications, live delivery and announcements |
| FR-15 | Machine templates with validation, workflow and immutable versions |
| FR-16 | WireGuard peers and client configuration |
| FR-17 | Research datasets, metrics, knowledge graph and experiment registry; pseudonymized by construction |
| FR-18 | User directory, suspension, public portfolio |
| FR-19 | Audit log for sensitive actions |
| FR-20 | Background work: provisioning, lease expiry, competition transitions, stuck-job recovery, VPN reconciliation |
| FR-21 | Command-line tools: migrate, seed, verify configuration, Proxmox check and smoke test |

## 4. Non-functional requirements

| ID | Requirement | Measure |
| --- | --- | --- |
| NFR-01 | Compatible API | The contract suite recorded from Python passes against Rust (section 16) |
| NFR-02 | Faster than today | Every row of section 2.2 is measured again on the same computer and data |
| NFR-03 | Small footprint | Resident memory of the API under the same load is reported |
| NFR-04 | Accessible | WCAG 2.2 AA: automated axe checks report no serious or critical issue on the tested screens |
| NFR-05 | Responsive | No horizontal page scroll at 390, 820 and 1280 pixels |
| NFR-06 | Reproducible | `docker compose up` starts the stack; lock files are enforced in CI |
| NFR-07 | Safe upgrade | An existing database at the Alembic head upgrades without data loss; the backup is restorable |
| NFR-08 | No Python in a runtime image | Compose files and Dockerfiles contain none |

## 5. Feature inventory

| Area | API operations | Website screens |
| --- | --- | --- |
| Health and metrics | 4 | None |
| Sign-in and users | 6 | Landing, sign-in error, profile, portfolio, admin users |
| Audit | 1 | Admin audit |
| Challenges | 6 | Catalogue, detail, admin list, new, edit |
| Submissions, hints, leaderboard | 8 | Challenge detail, leaderboard, analytics |
| Labs | 11 | Labs, lab panel, admin labs |
| Competitions | 17 | List, detail, admin list, new, manage, analytics |
| Skills and analytics | 8 | Skills, analytics, student analytics |
| Badges | 6 | Badges, admin badges |
| Learning paths | 5 | List, detail, admin paths |
| Recommendations | 2 | Dashboard |
| Notifications | 5 | Bell, announcements, admin announcements |
| Templates | 10 | Admin templates |
| VPN | 5 | Labs screen |
| Research | 12 | Overview, datasets, experiments, graph, insights |

The contract file `tests/contract/openapi-legacy.json` holds the exact list.

## 6. Architecture

A modular monolith with two long-running processes, plus two small privileged gates.

```text
Browser ─ Caddy ─┬─ web (Next.js)
                 └─ cyberlab-api ─── PostgreSQL ─── cyberlab-worker ─── docker-gate ─── Docker
                         │                                 ├─────────── Proxmox / libvirt
                         └─ Redis (rate limits)            └─────────── wireguard-gate ─ wg
```

| Rule | Reason |
| --- | --- |
| The API and the worker share one library stack and one database | Two processes are enough: slow provider work must not block requests |
| Only a gate touches the Docker socket or `wg`. The API and the worker reach the gates through their own sockets | A compromised API cannot reach the host |
| PostgreSQL is the job queue: one look each second, `FOR UPDATE SKIP LOCKED` | Jobs are already durable rows; a broker would be a second source of truth |
| Redis holds rate-limit counters only | They must be shared between API replicas and may be lost |
| No provider call runs inside a database transaction | A slow hypervisor must not hold row locks |

## 7. Technology

| Need | Choice | Reason |
| --- | --- | --- |
| HTTP server | `axum`, `tower-http` | Already used by the helper; typed extractors; standard middleware |
| Runtime | `tokio` | Required by the above |
| Database | `tokio-postgres`, `deadpool-postgres` | Already used by the tested transactions |
| Migrations | Plain SQL files embedded in the binary, with a small runner | One owner for adopting an Alembic database; about 150 lines instead of a framework |
| JSON | `serde`, `serde_json` | Standard |
| API description | `utoipa`, `utoipa-axum` | Routes and documentation come from one declaration, so they cannot drift |
| Tokens | `jsonwebtoken` | RS256 with JWKS |
| HTTP client | `reqwest` with rustls | Keycloak and Proxmox |
| Docker | `hyper` over the Unix socket | The gate accepts only exact paths and fields, which a general Docker client does not produce |
| Rate limits | `redis` | See section 6 |
| Logs | `tracing`, `tracing-subscriber` | Structured JSON logs |
| Website | Next.js 16, React 19, TypeScript strict, Tailwind 4 | Required by the brief and already present |
| Components | Base UI primitives in shadcn style, Lucide icons | Already present; accessible behaviour without a visual style |
| Data fetching | `openapi-typescript` (types), `openapi-fetch` (client), `swr` (cache) | Types are generated from the Rust API; a few kilobytes of runtime |
| Browser tests | Playwright with axe | Required by the brief |

Versions are pinned in `Cargo.lock` and `web/pnpm-lock.yaml`.

## 8. Directory structure

```text
Cargo.toml              Rust workspace
crates/
  common/               settings, logging, configuration check
  domain/               pure rules: no I/O
  store/                PostgreSQL: migrations runner, queries, transactions
  labs/                 lab providers, WireGuard client, lab operations
  api/                  binary cyberlab-api
  worker/               binary cyberlab-worker
  gates/                binaries cyberlab-docker-gate, cyberlab-wireguard-gate
  cli/                  binary cyberlab
migrations/             SQL migrations
web/                    Next.js application
  app/  components/  features/  lib/  tests/
challenges/             challenge catalogue (YAML)
deploy/                 compose files, Dockerfile, Caddy, Keycloak, PostgreSQL, backup, monitoring
research/               offline training scripts, never imported by the platform
tests/                  contract recordings, test sign-in issuer, layout and backup checks
wiki/  docs/            documentation
```

**Call:** the brief suggests `apps/`, `backend/` and `packages/` as a starting point to adapt. This layout keeps `crates/`, `web/` and `deploy/`, which the owner approved on 2026-12-23. There is one website and one backend, so `apps/` and `packages/` would each hold a single folder.

## 9. Rust backend

| Crate | Owns | May depend on |
| --- | --- | --- |
| `domain` | Permissions, scoring, flag rules, state machines, skill and badge rules, recommendation and graph algorithms, pseudonyms, field validation | None of the others |
| `common` | Settings from the environment, log setup, production configuration check | None of the others |
| `store` | SQL, row locks, transactions with their audit entry, one module per area | `domain`, `common` |
| `labs` | `LabProvider` trait and its implementations, lab operations that combine a provider and `store` | `domain`, `common`, `store` |
| `api` | Routes, token checks, request validation, rate limits, live events, metrics, OpenAPI | all of the above |
| `worker` | Job loop and sweeps | all except `api` |
| `gates` | Request filtering in front of Docker and `wg` | None of the others |
| `cli` | `migrate`, `seed`, `verify-config`, `openapi`, `proxmox` | all except `gates` |

Rules: no `unsafe`; no `unwrap` on input or I/O results outside tests; blocking work uses `spawn_blocking`; errors use one typed enum that maps to HTTP in one place.

## 10. Website architecture

- The Next.js server owns only the sign-in cookie flow. Every business rule and permission decision is made by the Rust API. Hiding a button is a convenience, not a control.
- `lib/api/schema.d.ts` is generated from the Rust OpenAPI document. CI fails if it is stale.
- Screens that need a signed-in user fetch in the browser through one client that adds the token and refreshes it once on 401. Public pages render on the server.
- `components/ui` holds design-system parts. `features/<area>` holds the parts of one area. `app/` holds routes only.
- Every data view has a loading, empty, error and success state.

## 11. API contracts and protocols

| Contract | Rule |
| --- | --- |
| Paths | `/api/v1`, same paths, methods, status codes and JSON fields as today |
| Errors | `{"detail": "text"}`; validation errors are 422 with a `detail` list of `{loc, msg, type}` |
| Times | RFC 3339 in UTC |
| Lists | `limit` and `offset`; totals where they exist today |
| Live events | Server-sent events with the same names and data; keepalive comments |
| Request ID | `x-request-id` is accepted or created, returned and logged |
| Idempotency | `X-Idempotency-Key` on lab launch |
| Description | `/openapi.json` and `/docs`, both off in production |

`POST /challenges/{id}/lab/launch` keeps its two forms. The default does the work in the request and returns 201. `?sync=false` leaves it to the worker and returns 202 at once.

## 12. Database and migration strategy

| Step | Rule |
| --- | --- |
| `0001_baseline.sql` | The exact schema at Alembic head `b7a91c2e5f60`, taken with `pg_dump` |
| Existing database | `cyberlab migrate` requires that exact Alembic revision, records the baseline as applied and continues. On any other revision it stops and changes nothing |
| Later migrations | Forward only and additive. All waiting files run in one transaction, so a failure changes nothing. An advisory lock prevents two runners. Released files are never edited |
| Rollback | Restore the backup taken before the upgrade. The additive migrations also let the previous release keep running |
| Roles | In production the API and the worker use `cyberlab_app`, which has table-level rights and cannot change the schema or audit entries. Only the owner changes the schema (AD-13) |

Migrations: `0002` repairs `provisioning_jobs` (D01); `0003` adds per-user notification reads (D06); `0004` makes VPN addresses and keys reusable after a revocation (D14).

## 13. Authentication and authorization

- Keycloak signs in the user with the authorization code flow and PKCE. The refresh token stays in an `HttpOnly`, `SameSite=Lax`, `Secure` cookie. The access token stays in browser memory.
- The API verifies the RS256 signature, issuer, expiry and audience. Keys are cached for 300 seconds and refreshed once on failure, at most once every 10 seconds, so that bad tokens cannot flood Keycloak.
- Tokens without an audience remain accepted (open decision O1).
- Permissions are derived from roles in `domain::permissions`. Handlers ask for a permission by type; ownership is checked in the same transaction as the change.

| Role | Main permissions |
| --- | --- |
| `student` | View and attempt challenges, launch labs, submit flags, view skills, badges and paths |
| `faculty` | Create, edit and publish challenges; manage competitions, skills, badges and paths; analytics; audit; lab administration |
| `competition_organizer` | Manage competitions and paths; analytics |
| `lab_admin` | Lab administration; analytics; audit |
| `researcher` | Analytics and research |
| `sysadmin` | Everything |

## 14. Security

| Threat | Control |
| --- | --- |
| Escape from a lab to the host | Docker gate with an exact allowlist, ownership label check, internal networks, CPU, memory and process limits; no Docker socket in the API or worker |
| Flag guessing | 10 submissions per minute and user; constant-time comparison; only hashes stored |
| Double awards | Row locks and partial unique indexes |
| Broken access control | Server-side permission and ownership checks, tested for every operation |
| Injection | Bound parameters only; dynamic column lists come from constants |
| Cross-site attacks | Bearer tokens instead of cookies for the API; exact CORS origins; security headers and a content security policy on the website |
| Leaked secrets | Secrets only from the environment; production refuses to start with placeholder values; settings are never logged |
| Resource exhaustion | Body limit, request timeout, bounded page sizes, pool limits |
| Re-identification in research data | Keyed HMAC pseudonyms; no names or email addresses in exports; exports expire |
| Vulnerable dependencies | `cargo audit` and `pnpm audit` in CI |

## 15. Performance, errors and observability

- Queries return whole result sets without one query per row. Indexes follow measured plans.
- Pools are bounded and requests time out. The API drains connections on `SIGTERM`; the worker finishes or releases its current job.
- Errors: domain errors carry their public text. Unexpected errors are logged with their cause and return `{"detail": "Internal server error"}` with the request ID.
- `/api/v1/health` is liveness, `/api/v1/health/db` readiness, `/api/v1/health/lab` provider state.
- `/metrics` keeps the `cyberlab_*` names and is not routed by Caddy.
- Logs are JSON lines with the request ID, method, route, status and duration. They never contain tokens or flags.

## 16. Testing strategy

| Level | Tool | Covers |
| --- | --- | --- |
| Unit | `cargo test` | Every rule in `domain`, provider parsing, gate allowlists |
| Database | `cargo test` with PostgreSQL | Transactions, concurrency, migrations on empty and existing databases |
| Contract | `tests/contract` | One scenario recorded from the Python API and replayed against Rust; IDs and times are normalized; intended differences are listed with their defect ID |
| Authorization | Contract scenario | Each protected operation as anonymous, wrong role and right role |
| Component | Vitest, Testing Library | Shared components, session, formatting, colour contrast |
| End to end | Playwright, axe | Sign-in, solve, lab, competition, administration, themes, three widths |
| Full stack | Playwright against `docker compose up` | Real Keycloak; a real lab from launch to expiry through the gate |
| Performance | `ab`, same data and settings as section 2.2 | Before and after |

## 17. Design system

**Subject:** a college range where people follow routes through networks. **Idea:** wayfinding. The interface uses the language of transit signs: a route has a colour and a code, a stop is done, current or ahead, and a sign says where you are.

| Element | Rule |
| --- | --- |
| Colour | Neutral surfaces and ink. Signal yellow marks the primary action and the current position only. Ten route colours identify challenge categories. Status colours are separate and always come with text or an icon |
| Type | Overpass for interface and headings, drawn from highway signs; Overpass Mono for flags, addresses, commands and timers |
| Signature | The route line: learning paths, competition phases and lab start-up are all drawn as stops on a line |
| Shape | 2 to 6 pixel corners; borders instead of shadows; shadows only on floating layers |
| Density | Tables and lists for work; cards only for separate objects |
| Themes | Light and dark from the same tokens, both checked for contrast |
| Motion | 120 to 200 ms for state changes; none that delays work; off with reduced motion |
| Words | Plain verbs, sentence case; an error says what happened and what to do |

Navigation: a side rail on wide screens, a drawer on tablets, a bottom bar with the main destinations on phones.

## 18. Deployment and infrastructure

- One Dockerfile builds every Rust binary. The API, the worker and the tools share one runtime image and run as a user without rights. Each gate has its own image.
- `deploy/compose.yml` is for development, `deploy/compose.prod.yml` for production behind Caddy.
- A `migrate` service runs before the API and the worker start.
- Setting names stay. `RUST_CORE_*`, `SECURITY_CORE_*` and `CELERY_*` are removed. The `postgresql+asyncpg://` prefix is accepted.
- CI runs format, lint, unit, database, contract, website, end-to-end, image build and audit jobs.
- Rollback: deploy the previous images. Restore the backup only if the database must also go back.

## 19. Roadmap

| Phase | Content | Exit gate |
| --- | --- | --- |
| M1 | Audit, baselines, this specification | Both root documents exist |
| M2 | Workspace, settings, migrations, sign-in, contract recorder | Contract recording from Python is stored; health and `/auth/me` pass |
| M3 | Domain rules, database, every API operation | The whole contract scenario passes |
| M4 | Providers, worker, gates, command-line tools | A real Docker lab runs from launch to expiry |
| M5 | Website structure, generated client, design system, redesigned screens | Lint, types, build and component tests pass |
| M6 | Integration, end-to-end tests, hardening, measurements | Section 20 is checked item by item |
| M7 | Legacy removal, deployment, CI, documentation, final report | No Python in a runtime image; report published |

## 20. Acceptance criteria

| ID | Criterion |
| --- | --- |
| AC-01 | Every operation of the legacy OpenAPI document exists in the Rust document with the same path and method |
| AC-02 | The recorded contract scenario passes; each difference is listed with a defect ID |
| AC-03 | A database at the Alembic head upgrades, keeps its rows and ends with the same schema as a new one |
| AC-04 | A real Docker lab is launched, solved with its own flag, extended, stopped and expired |
| AC-05 | Every website screen of section 5 exists in the new design and uses the generated client |
| AC-06 | End-to-end tests pass, including axe checks in both themes |
| AC-07 | Measurements after the migration are published next to section 2.2 |
| AC-08 | `cargo fmt`, `cargo clippy -D warnings`, `cargo test`, website lint, types, tests and build pass |
| AC-09 | Dependency audits report no known vulnerability that has a fix, or the exception is recorded |
| AC-10 | `legacy/` and `crates/security-core` are gone; no image contains Python |
| AC-11 | The full stack starts from `docker compose up` and a user can sign in through Keycloak |
| AC-12 | Wiki, README, environment examples and CI describe the new system |

## 21. Decisions and reasons

| ID | Decision | Reason | Replaces |
| --- | --- | --- | --- |
| AD-01 | Keep `crates/`, `web/`, `deploy/` | Section 8 | The brief's suggested folders, which it calls a starting point |
| AD-02 | Build the Rust API beside Python and switch when the contract suite passes; no temporary proxy | The brief asks for one continuous migration. Python stays runnable until the switch, so the proxy would be throw-away code on the sign-in path | Design section 8, mechanism only |
| AD-03 | A small migration runner instead of `refinery` | Section 7 | Design section 7 |
| AD-04 | `hyper` instead of `bollard` | The gate accepts only exact requests | Design section 7 |
| AD-05 | One database poll per API process for live notifications, shared by all its connections | Constant load, whatever the number of users | Design section 5.3 (one poll per user) |
| AD-06 | Three schema changes during the migration (`0002` to `0004`) | D01 blocks the main feature; D06 loses other users' notifications; D14 exhausts the VPN addresses | Design section 9, "the schema does not change" |
| AD-07 | The website redesign is in scope | Owner's brief of 2026-12-24 | Design section 2 and wiki index |
| AD-08 | The worker takes jobs from `provisioning_jobs` in PostgreSQL (`FOR UPDATE SKIP LOCKED`); no Celery and no queue in Redis | One source of truth: a job and its lab change in one transaction | Design section 5.2 |
| AD-09 | Sweeps run only in the worker | The API stays free of background changes, so it can run in several copies | Replaces the maintenance loop of the Python API |
| AD-10 | The programs read settings only from the environment, never from a `.env` file | One source of settings in every place; compose and the shell already load the file | Section 14 |
| AD-11 | libvirt through the `virsh` program | The Rust binding needs a C library in every image for a provider that few sites use | Section 7 |
| AD-12 | Docker API version 1.44 in one constant for the provider and one for the gate | D26 | Docker Engine 25 (January 2024) or newer |
| AD-13 | One restricted database account for the API and the worker | Both run the same library and need nearly the same rights. A second password would protect nothing | Two accounts in the first version of section 12 |
| AD-14 | The visual language is wayfinding, with one font family and one signal colour | Section 17; it fits the subject and keeps the main action visible | The former style |

## 22. Risks

| ID | Risk | Mitigation |
| --- | --- | --- |
| RK-01 | A subtle rule is lost in the port | Contract recording, ported tests, defect list instead of silent changes |
| RK-02 | Proxmox, libvirt and WireGuard cannot be tested live here | Tests against a mock API; clearly marked unverified; production Proxmox stays refused as today |
| RK-03 | An existing database differs from the baseline | The runner checks the exact revision and stops |
| RK-04 | Rounding or time formats differ between languages | Dedicated unit tests and contract comparison |
| RK-05 | The change is too large to review at once | One commit per milestone area, with tests |
| RK-06 | Keycloak behaviour differs from the test issuer | One full-stack sign-in run against real Keycloak |

## 23. Definition of done

A task is done when its code, tests and documentation are in the same change, all checks of AC-08 pass, no placeholder remains, and the plan's checkbox names its evidence. The project is done when every criterion in section 20 is met or its exception is written in the final report.
