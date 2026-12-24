# Architecture

Source: the code on 2026-12-24 and [PROJECT_SPEC](../PROJECT_SPEC.md) sections 6 to 15, which hold the full rules and reasons. This page is the map: which part does what, and where to look. Gaps are in [open decisions](open-decisions.md).

## What runs

```text
Browser ─ Caddy ─┬─ web (Next.js)
                 └─ cyberlab-api ─── PostgreSQL ─── cyberlab-worker ─── docker-gate ─── Docker
                         │                                 ├─────────── Proxmox / libvirt
                         └─ Redis (rate limits)            └─────────── wireguard-gate ─ wg
```

| Program | Does | Source |
| --- | --- | --- |
| `cyberlab-api` | Every request: checks the token, the permission and the input, runs one transaction, answers. Live events | `crates/api/` |
| `cyberlab-worker` | Starts and stops labs, ends expired ones, moves competitions on, recovers stuck jobs, repairs VPN peers | `crates/worker/` |
| `cyberlab-docker-gate` | The only program with the Docker socket. Passes on only exact, expected requests | `crates/gates/` |
| `cyberlab-wireguard-gate` | The only program that may change `wg0`. Optional | `crates/gates/` |
| `cyberlab` | Migrations, catalogue, configuration check, API description, Proxmox check | `crates/cli/` |
| `web` | Rangeway screens, landing page and sign-in cookie. Decides nothing | `web/` |

The API and the worker share one library stack in two processes. Waiting for a hypervisor blocks only the request that asked for it.

## Borders

| Crate | Owns | Never does |
| --- | --- | --- |
| `domain` | Rules: scoring, flags, permissions, states, badges, recommendations, pseudonyms, validation | Input or output of any kind |
| `store` | SQL, locks, transactions with their audit entry, migrations | Calls to Docker or Proxmox |
| `labs` | The `LabProvider` interface with Docker, Proxmox, libvirt and a fake for tests; the VPN client | HTTP answers |
| `api` | Routes, tokens, limits, live events, metrics, API description | Rules of its own |
| `common` | Settings, logs, configuration check | – |

`Cargo.toml` of each crate enforces this: `domain` cannot name `store`, because it does not depend on it.

## How a lab starts

1. The API checks the permission, the limit of active labs and the challenge. In one transaction it writes the lab and its audit entry. With `?sync=false` it also writes a job and answers 202.
2. The worker looks for waiting jobs every second and takes one with `FOR UPDATE SKIP LOCKED`, so two workers never take the same one. Without `?sync=false` the API does the next steps itself and answers 201.
3. The provider creates an isolated network and a machine with resource limits, dropped capabilities (`ALL`, with a narrow allowlist), and `no-new-privileges`. For Docker, the flag is uploaded as a verified POSIX ustar archive before start, so each image runs its own `CMD`/`ENTRYPOINT`. No transaction is open meanwhile.
4. The lab is saved as running with the hash of the flag. The website sees the change through `GET /labs/{id}/events`.
5. For Docker labs, students can open an interactive browser shell either as a docked resizable bottom terminal panel or on a standalone page at `/labs/{id}/terminal` (`POST /labs/{id}/terminal/ticket` issues a 30-second HMAC-signed ticket; `GET /labs/{id}/terminal` upgrades to a WebSocket relayed through `cyberlab-docker-gate`'s verified `/bin/sh` exec tunnel and audits `lab.terminal.open`).
6. Submitting a correct flag immediately stops/expires the student's active lab for that challenge (`close_for_challenge`) and locks the challenge and lab launch/reset for that student (`409`). Other students can still launch labs and solve the challenge. If an admin enabled `allow_reset` on the challenge, the learner can reset their own solved progress via `POST /challenges/{id}/reset`; admins and challenge editors can always reset one learner or all learners via `POST /admin/challenges/{id}/reset`. Both clear submissions, revealed hints, and score events for that challenge and close any active labs.
7. When the time is over, the sweep of the worker stops the machine. After `LAB_GC_AFTER_HOURS` (default `24`), the sweep removes stopped, expired and failed machines and any unused Docker lab network. It runs every minute.

If a program dies in step 3, the sweep marks the lab as failed after `LAB_PROVISIONING_TIMEOUT_MINUTES`, and the student can start again.

## How sign-in works

1. The website sends the browser to Keycloak with a PKCE challenge.
2. `web/app/auth/callback` exchanges the code. The refresh token goes into the `HttpOnly` cookie `cyberlab_refresh`.
3. The page asks `/auth/session` for an access token and keeps it in memory only.
4. The API checks the signature, issuer and expiry of the token on each request, refuses suspended users, and derives the permissions from the roles.
5. Signing out also ends the session in Keycloak.

## Decisions

The decisions AD-01 to AD-14, with reasons, are in [PROJECT_SPEC section 21](../PROJECT_SPEC.md#21-decisions-and-reasons). These older ones still hold:

| Topic | Decision |
| --- | --- |
| Flags | Only SHA-256 hashes are stored. A lab has its own random flag, valid for that lab only. Lab challenges require `lab_id` on submission; submitting another user's live lab flag logs `flag.shared` in `audit_logs`. Repeat submissions on a solved challenge return `409` for that student |
| Catalogue | Challenges are YAML files in `challenges/`, loaded by slug. Loading again changes nothing |
| Research data | Researchers never reach the live database. Exports replace people with a keyed hash and expire |
| Models | The platform never trains or runs a neural network. `research/` works offline on exports |
| Labs | Untrusted and disposable. They are never backed up and publish no port |

## Where to look

| Question | Page |
| --- | --- |
| Tables, migrations, accounts of the database | [Database](database.md) |
| Screens, colours, parts | [Design](design.md) |
| Which test proves what | [Testing](testing.md) |
| Install, upgrade, back up | [Operations](operations.md) |
