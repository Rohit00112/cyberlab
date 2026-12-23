# Architecture Overview

Source: the code on 2026-12-23 and the MVP design decisions. This page describes what runs today, not the target. The target is in the [approved design](../docs/superpowers/specs/2026-12-23-rust-backend-design.md). Gaps are in [open decisions](open-decisions.md).

## What runs today

| Part | Technology | Source |
| --- | --- | --- |
| Website | Next.js | `web/` |
| Public API | Python, FastAPI | `legacy/api/` |
| Background jobs | Python, Celery | `legacy/api/app/tasks/` |
| Internal security core | Rust, Axum. Called only by the Python API and worker | `crates/security-core/` |
| Docker and WireGuard controllers, production only | Python | `legacy/docker-controller/`, `legacy/wireguard-controller/` |
| Data and identity | PostgreSQL, Redis, Keycloak | `deploy/` |

## Folders

| Folder | Holds |
| --- | --- |
| `crates/` | Rust workspace |
| `legacy/` | Python that Rust replaces area by area |
| `web/` | Website |
| `challenges/` | Challenge catalogue in YAML |
| `research/` | Offline training scripts, never imported by the application |
| `deploy/` | Compose files, Dockerfile and service configuration |
| `tests/` | Checks for the repository layout and the backup scripts |
| `wiki/`, `docs/superpowers/` | Documentation; working designs and plans |

## Logical layers (MVP)

```text
Web Platform (Next.js)  ─┐
Application API (FastAPI) ┼── PostgreSQL + Redis + Keycloak
Cyber Range (Docker)     ─┘        (LabProvider abstraction → Proxmox in Phase 2)
```

## Key decisions

1. **Modular monorepo.** The original folders (`apps`, `infrastructure`) were replaced.
   **Decided 2026-12-23:** the layout is the folder table above.
2. **Identity** — Keycloak realm `cyberlab`. The web app uses the `web` (public, auth code + PKCE)
   client. The API validates JWTs with the `api` (confidential) client via OIDC discovery + JWKS.
   Users are upserted locally (keyed by Keycloak `sub`) so DB foreign keys work.
3. **Lab isolation** — Docker containers attached to a dedicated internal bridge network with
   resource limits. The API is the only holder of the Docker socket; students never reach
   infrastructure directly. `LabProvider` interface keeps business logic decoupled from the
   infrastructure backend (Proxmox later).
4. **Server-side enforcement** — flags are hashed server-side, scoring and expiry are enforced by
   the API, and all authorization is checked per-request from JWT claims — never from the client.
5. **Flags stored as salted SHA-256 hashes** (pragmatic for static flags; see PRD §19). Lab
   challenges augment this with **per-session flags**: each container is launched with a fresh
   `IIC{lab-<hex>}` written to its filesystem (`/flag.txt`), only its hash persists in
   `lab_instances.flag_hash`, and submissions can bind to a `lab_id` to validate against that
   live session (ownership + running + not-expired checks, PRD §19/§80).
6. **Development** — Docker Compose (postgres, redis, keycloak, api hot-reload, web `next dev`).
   Production build uses `standalone` output + `python:3.13-slim` multi-stage images.
7. **Challenge catalogue as data** — seeds live in `challenges/*.yaml` (per category) and are
   loaded idempotently by slug via `legacy/api/scripts/seed_challenges.py`. Only flag hashes are
   stored; YAML plaintext is dev-only.
8. **Adaptive surfaces** — recommendations (`/recommendations/challenges`), learning paths
   (sequential unlock), and difficulty analytics feed the student-facing UI (dashboard, `/skills`,
   `/paths`, `/analytics`).
9. **Research platform data governance** — researchers never touch the live database or raw
   identities. `GET /research/datasets` builds **pseudonymized** exports on demand: identities are
   replaced with HMAC-SHA256–derived `participant_id`s (keyed by app secret), PII fields are
   stripped, and every export is a **snapshot** that auto-expires (`research_dataset_expiry_days`,
   default 30). Exports are JSON/CSV artifacts on a volume under `data/research`. Recommendation
   impressions are logged to `recommendation_logs` (deduped per user/challenge/day) so researchers
   can measure recommendation quality offline.
10. **Experiments never run in the app** — the API only records an **experiment registry**
    (`ResearchExperiment`: name, model ref, params, metrics, status) and serves a live-readable
    **knowledge graph** (`/research/graph`). ML/GNN training happens fully offline in
    `research/` against exported datasets (`build_graph.py` → `features.py` →
    `train_gnn.py`), so researchers iterate without optional deps baked into the platform.
11. **Datasets are delete/expire-visible** — expired downloads return 410 Gone; deletion audits
    `research.dataset.download`/delete and is restricted to dataset owners or `user.manage`.
12. **Production posture** — a production compose profile layers Caddy TLS in front of a
    worker uvicorn API + standalone Next build; only Caddy publishes ports. Containers run
    non-root; `/docs`/`/openapi.json` are disabled and an entrypoint guard
    (`scripts/verify_config.py`) refuses placeholder secrets when `ENVIRONMENT=production`.
    Observability is dependency-light: JSON request logs with request ids plus a
    Prometheus-text `/metrics` (PRD §47). Backups cover DB + config + challenge definitions
    (PRD §51); lab instances stay disposable.
13. **Lab resource limits + expiry sweep** — every lab container runs under CPU/memory/pid caps
    enforced in the Docker provider, and expiry is enforced by a background maintenance task in
    addition to the lazy read-path (PRD §18/§44). Extended in Phase 7 to Proxmox VMs.

## Deviations from PRD recommendations (MVP record; Celery and Proxmox were added later)

| Area | PRD | MVP choice | Why |
|---|---|---|---|
| Lab orchestration | dedicated service | module within API (`app/labs`) | single-instance compose; extracted later |
| Task queue | Celery | async tasks + Redis state | dependency reduction until volume demands it |
| Proxmox | primary VM backend | Docker only | no VM infrastructure in dev; adapter-first |
| Recommendation engine | in-app GNN models | rule-based + offline research scripts | PRD §72 wants a research track; live model serving deferred (see decision 10) |