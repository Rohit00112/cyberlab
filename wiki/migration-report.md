# Migration and validation report

> **Status 2026-12-24.** The migration is complete, and the new CI passes on GitHub. Not yet proven: an installation on the real server.

Source: test runs and measurements of 2026-12-24 on the development computer (Apple, 8 cores, 8 GB). This is a dated record, not policy. The rules are in [PROJECT_SPEC](../PROJECT_SPEC.md), the steps in the [implementation plan](../IMPLEMENTATION_PLAN.md).

## What changed

| Area | Before | Now |
| --- | --- | --- |
| Backend | Python API, Celery worker, Python Docker and WireGuard controllers, one internal Rust service | Two Rust programs, two small Rust gates, one Rust command-line tool. 13,093 lines, `unsafe` forbidden |
| API | 105 operations | The same 105, same paths and methods. The description and the website types are generated from the code |
| Jobs | Celery and Redis | A table in PostgreSQL. Redis holds rate limits only |
| Schema changes | Alembic | SQL files inside the program; databases of the Python version are adopted |
| Database rights | Owner account for the API | A restricted account that cannot change the schema or the audit log |
| Website | Next.js 16.3.4, screens with their own data code | Next.js 16.5.3, new structure, one typed client, 38 redesigned pages in light and dark, for phone, tablet and desktop ([design](design.md)) |
| Sign-in pages | A copy of the Keycloak templates | One style file on top of the standard theme, in the same design |
| Tests | Python unit tests, no browser tests | Rust, contract, live, website, browser, accessibility and full-stack suites ([testing](testing.md)) |

Removed: `legacy/`, `crates/security-core`, their database roles and settings. Commit `5a94519` still holds them.

44 defects of the old system were found and handled (D01 to D44 in [PROJECT_SPEC section 2.3](../PROJECT_SPEC.md#23-defects-found-in-the-existing-system)). The most serious: labs could not start on a migrated database (D01), publishing and editing challenges failed (D40), sessions could not be renewed in production (D42), and backups failed or hid errors (D43).

## Results

| Check | Result |
| --- | --- |
| Rust format, lint with warnings as errors | Pass |
| Rust tests, with PostgreSQL and a real Docker engine | 66 pass |
| Contract: 1,064 recorded requests | 0 unexpected differences; 35 known ones, each listed with its reason |
| The same with the restricted database account | 0 unexpected differences |
| Behaviour over time | 10 of 10 pass, also with the restricted account |
| Website lint, types, unit tests | Pass; 137 tests, most of them colour contrast |
| Browser tests | 30 of 30 pass. Every screen passes the axe rules for WCAG 2.2 AA in both themes at three widths |
| Full stack with real Keycloak and Docker | 4 of 4 pass: sign-in pages, a lab from launch to expiry, sign-out, administrator |
| Known vulnerabilities | None in 315 Rust and all website packages. Before: 33 in the website, 4 of them critical. Two notices "unmaintained" are accepted (O11) |
| CI on GitHub | All 5 jobs pass at commit `e8a6836` ([run](https://github.com/Rohit00112/cyberlab/actions/runs/51570414025)). The first run failed in the full-stack job, because it installed the website packages after the stack had started. The [first run on `main`](https://github.com/Rohit00112/cyberlab/actions/runs/51574467627) failed in the same job, because two parallel tests locked the student account in Keycloak; the tests were corrected |

Production stack, run on this computer behind Caddy with TLS from a local authority:

| Step | Result |
| --- | --- |
| First installation after the [operations](operations.md) page, first administrator, first sign-in | Works |
| Lab through the gate, sign-out | Works |
| Backup, damage, restore with accounts | Data, roles and files came back; sign-in works |
| VPN peer on a real WireGuard interface | Created; repaired by the worker after a loss; removed |
| `/docs`, `/openapi.json`, `/metrics` from outside | 404 |

## Measurements

Same computer, same kind of data (300 students, about 4,000 submissions, 21 challenges), 20 clients, 1,500 requests after a warm-up, no failed requests. Script: `tests/performance/run.sh`.

| Request | Python, requests/s | Rust, requests/s | Python p95 ms | Rust p95 ms |
| --- | --- | --- | --- | --- |
| `GET /health` | 10,123 | 90,558 | 2 | <1 |
| `GET /auth/me` | 220 | 14,565 | 158 | 3 |
| `GET /challenges?limit=50` | 48 | 5,722 | 641 | 6 |
| `GET /leaderboard?limit=50` | 79 | 4,635 | 381 | 8 |
| `GET /skills` | 1,696 | 13,595 | 13 | 3 |
| `GET /skills/me` | 106 | 5,393 | 328 | 5 |
| `GET /submissions/stats` | 117 | 12,151 | 276 | 2 |
| `GET /recommendations/challenges?limit=6` | 105 | 5,126 | 274 | 5 |

| Other | Before | Now |
| --- | --- | --- |
| Memory of the API | 174 MB, plus 9 MB for the helper | 17 to 25 MB |
| Browser JavaScript, all routes | 1,620 KB; 422 KB compressed | 1,238 KB; 405 KB compressed |

These numbers compare the two versions on one computer. They do not predict the capacity of the real server. PostgreSQL ran without durable writes in both cases, and Python ran as one process. More Python processes would have narrowed the gap.

Index review: only the leaderboard reads all submissions, which it has to. It takes 0.5 ms with this data. No index was added.

## What remains

| Topic | State |
| --- | --- |
| Real server, real domain, public certificate | Not done |
| Proxmox | Tested against a recorded API only. Production refuses it, as before |
| libvirt | Unit tests only. The images do not contain `virsh` |
| Traffic from a VPN peer to a lab | Not tested. Docker blocks it by default (O2) |
| Prometheus and Grafana | The files are valid and the metrics answer. The two programs were not started |
| Upgrade of a real installation | Tested with a database at the last Python revision, not with a copy of real data. Try it with a backup first |
| Trained recommendation model | Never existed. The setting `gnn` falls back to the rules and says so |

Risks to decide on: open registration, tokens without an audience (O1), old machines and networks (O9, O10) and the Keycloak version (O12). All are in [open decisions](open-decisions.md).
