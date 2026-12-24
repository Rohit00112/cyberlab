# Rust migration plan

> **Status 2026-12-24.** Finished. All phases were carried out in one migration; see the [implementation plan](../IMPLEMENTATION_PLAN.md) and the [migration report](migration-report.md). The tables below stay as the dated record of P0 and name folders that no longer exist.

Source: the [approved design](../docs/superpowers/specs/2026-12-23-rust-backend-design.md). This page tracks progress. The design holds the reasons, contracts and rules.

## What was real on 2026-12-23

| Area | State | Evidence |
| --- | --- | --- |
| Folder layout and Cargo workspace | Real | `Cargo.toml`, `tests/check-layout.sh` |
| Internal Rust service with 38 routes | Real | `crates/security-core/src/main.rs` |
| Public API, login, background jobs, lab control | Python | `legacy/api/app/` |
| Docker and WireGuard controllers | Python | `legacy/docker-controller/`, `legacy/wireguard-controller/` |
| `domain`, `store`, `labs`, `api`, `worker`, `controllers`, `cli` crates | Not built | Start in P1 |
| Development stack starts from the new layout | Verified 2026-12-23 on the development computer | All 7 services ran; migrations applied; `scripts.seed_challenges` inserted 21; database health returned 200; a browser sign-in as the seeded student listed 21 of 21 challenges |
| Celery maintenance sweep | Partly broken, older than P0 | See [open decisions](open-decisions.md) |
| Database backup and restore | Verified 2026-12-23 with a throwaway PostgreSQL 16 container. Restore was broken before: it passed a host path into the container | `tests/backup-paths.sh`; a deleted row came back after `deploy/backup/restore.sh` |
| Green CI on GitHub | Not proven | Repaired in `.github/workflows/ci.yml`; needs a push to verify |

## Phases

| Phase | Work | Exit gate |
| --- | --- | --- |
| P0 | Repair CI, untrack build output, new layout, wiki ([plan](../docs/superpowers/plans/2026-12-23-p0-clean-structure.md)) | Baseline tests pass, the full stack starts, GitHub Actions is green |
| P1 | Rust API in front: login, users, health, metrics, proxy to Python, contract tests | Website works through Rust |
| P2 | Audit, leaderboard, skills, badges, paths, notifications, recommendations | Contract tests pass and that Python is deleted |
| P3 | Challenges, submissions, hints, scoring, rate limits | Same |
| P4 | Competitions, teams, freeze, standings, badge awards | Same |
| P5 | Labs, templates, VPN, providers, worker and controllers; Celery removed | Same, plus a real Docker lab from launch to expiry |
| P6 | Research datasets, metrics, graph, experiments, GNN serving | Pseudonyms match for the same input |
| P7 | Command-line tools, migrations, database roles; `legacy/` deleted | No Python in a runtime image; upgrade and restore tested |
