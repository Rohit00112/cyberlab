# Implementation plan

> **Status 2026-12-24.** All tasks are done. Results, measurements and what remains unproven: [migration report](wiki/migration-report.md).

This plan carries out [PROJECT_SPEC.md](PROJECT_SPEC.md). A box is ticked only when its evidence exists. Milestones match section 19 of the specification.

## Dependencies

```text
M1 ─ M2 ─ M3 ─┬─ M4 ─┬─ M6 ─ M7
              └─ M5 ─┘
```

M5 needs only the OpenAPI document from M3, so it does not wait for providers.

## M1 Audit and specification

- [x] T101 Read the wiki, design, backend, helper, gates, schema, deployment and website
- [x] T102 Record test baselines (specification 2.1)
- [x] T103 Record performance baselines (specification 2.2)
- [x] T104 List defects with evidence (specification 2.3)
- [x] T105 Write the specification and this plan

## M2 Foundation

- [x] T201 Workspace with the crates of specification section 8; shared lint rules
- [x] T202 `common`: settings, logging, production configuration check
- [x] T203 `migrations/0001_baseline.sql` and the runner, with adoption of an Alembic database
- [x] T204 `api`: errors, request IDs, timeouts, CORS, shutdown, health, metrics
- [x] T205 Token verification, user upsert, permission extractors
- [x] T206 Contract scenario, recorded from Python

## M3 Domain, database and API

- [x] T301 Users, audit, portfolio
- [x] T302 Challenges and skill links
- [x] T303 Submissions, scoring, hints, rate limits, leaderboard
- [x] T304 Skills, difficulty, analytics
- [x] T305 Badges
- [x] T306 Learning paths
- [x] T307 Recommendations
- [x] T308 Notifications, announcements, live stream; `0003`
- [x] T309 Competitions, teams, standings, results, analytics
- [x] T310 Templates
- [x] T311 Research
- [x] T312 Contract scenario passes

## M4 Labs, worker, gates, tools

- [x] T401 `0002`; lab operations and leases
- [x] T402 Docker, Proxmox, libvirt and fake providers
- [x] T403 VPN peers and WireGuard client
- [x] T404 Worker: job loop, sweeps, recovery, shutdown
- [x] T405 Docker and WireGuard gates
- [x] T406 Command-line tools
- [x] T407 Real Docker lab from launch to expiry. Evidence: `web/tests/stack/stack.spec.ts`: launch, own flag, extension, stop, reset, expiry by the worker

## M5 Website

- [x] T501 Generated client, session handling, data hooks. Evidence: `web/lib/`, `tests/check-generated.sh`
- [x] T502 Tokens, themes, components, application shell. Evidence: `web/app/globals.css`, `web/components/`; [design](wiki/design.md)
- [x] T503 Public pages: landing, sign-in error, portfolio. Evidence: `web/tests/e2e/screens.spec.ts`, public screens
- [x] T504 Learner screens: dashboard, challenges, labs, paths, skills, badges, profile, announcements. Evidence: same, learner screens; `journeys.spec.ts`
- [x] T505 Competition and leaderboard screens. Evidence: same
- [x] T506 Administration screens. Evidence: same, teaching and operations screens
- [x] T507 Analytics and research screens. Evidence: same
- [x] T508 Component tests. Evidence: `web/tests/unit/`, 137 tests

## M6 Integration and hardening

- [x] T601 End-to-end tests with accessibility checks, both themes, three widths. Evidence: 30 tests in `web/tests/e2e/`
- [x] T602 Security review: headers, authorization matrix, dependency audits. Evidence: headers in `session.spec.ts`; permissions in the contract scenario; both audits clean except O11; restricted database account
- [x] T603 Performance measurements and index review. Evidence: [report](wiki/migration-report.md#measurements)
- [x] T604 Full stack in Docker with real Keycloak. Evidence: `web/playwright.stack.config.ts`, 4 tests; production stack rehearsed with TLS

## M7 Removal, deployment, documentation

- [x] T701 Dockerfile, compose files, database roles, backup scripts. Evidence: `deploy/`; backup and restore run on the production stack
- [x] T702 CI. Evidence: `.github/workflows/ci.yml`; the commands were run here (`cargo audit` as the same query to OSV); all 5 jobs pass on GitHub at commit `e8a6836` ([run](https://github.com/Rohit00112/cyberlab/actions/runs/51570414025))
- [x] T703 Delete `legacy/` and `crates/security-core`. Evidence: folders gone, `tests/check-layout.sh` guards it
- [x] T704 Wiki, README, environment examples. Evidence: eleven wiki pages, both READMEs, both examples
- [x] T705 Final migration and validation report. Evidence: [report](wiki/migration-report.md)

## Acceptance

| Criterion | Met | Evidence |
| --- | --- | --- |
| AC-01 | Yes | 105 operations in both descriptions, no difference |
| AC-02 | Yes | 1,064 exchanges, 0 unexpected differences |
| AC-03 | Yes | `a_database_of_the_python_version_is_adopted` in `crates/labs/tests/database.rs`: rows stay, same schema as a new database. Not run with real data |
| AC-04 | Yes | T407 |
| AC-05 | Yes | T503 to T507 |
| AC-06 | Yes | T601 |
| AC-07 | Yes | T603 |
| AC-08 | Yes | Report, section Results |
| AC-09 | Yes | T602, O11 |
| AC-10 | Yes | T703; Python remains only in `research/`, which no image contains |
| AC-11 | Yes | T604 |
| AC-12 | Yes | T702, T704 |
