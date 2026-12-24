# IIC CyberLab

**Learn. Practice. Compete. Defend.**

Cybersecurity training for Itahari International College: challenges with flags and hints, isolated labs, learning paths, competitions, skill analytics and research exports.

Documentation: [`wiki/`](wiki/README.md). What the platform must do: [PROJECT_SPEC](PROJECT_SPEC.md), based on the [PRD](wiki/source/IIC_CyberLab_Proposal_PRD.md) and the [recorded decisions](wiki/open-decisions.md).

## Stack

| Layer | Technology |
| --- | --- |
| Website | Next.js, React, TypeScript, Tailwind, Base UI |
| API, background worker, command-line tools, lab gates | Rust (Axum, Tokio, SQLx) |
| Data | PostgreSQL 16, Redis 7 |
| Sign-in | Keycloak, realm `cyberlab` |
| Labs | Docker; Proxmox and libvirt as options |

## Start

You need Docker with the Compose plugin.

```bash
cp .env.example .env
```

```bash
docker pull alpine:3.20
```

```bash
docker compose up -d --build --wait
```

The first build takes several minutes. The database is created, brought to the latest version and filled with the challenge catalogue by itself. The image `alpine:3.20` is what the sample labs run in; the platform never downloads images.

| Service | Address |
| --- | --- |
| Website | http://localhost:3000 |
| API | http://localhost:8000/api/v1, description at http://localhost:8000/docs |
| Keycloak administration | http://localhost:8080/admin |
| PostgreSQL | localhost:5432 |

| Account | Password | Roles |
| --- | --- | --- |
| `admin` | `admin` | sysadmin, faculty |
| `faculty` | `faculty` | faculty |
| `labadmin` | `labadmin` | lab_admin |
| `student` | `student` | student |
| `researcher` | `researcher` | researcher |

These accounts exist in development only. Production imports a realm without accounts.

Coming from a checkout before 2026-12-24? Read [the upgrade steps](wiki/operations.md#upgrade-from-the-python-version) first.

## Repository

```text
crates/       Rust: domain (rules), store (database), labs (Docker, Proxmox, libvirt, VPN),
              api, worker, cli, gates, common
web/          website
migrations/   database versions
challenges/   challenge catalogue in YAML
deploy/       Compose files, images, Keycloak, Caddy, PostgreSQL, monitoring, backup
tests/        tests of the whole platform and checks of the repository
research/     offline research scripts in Python; the platform never runs them
wiki/         documentation
```

[Architecture](wiki/architecture.md) explains the parts and their borders.

## Work on it

The website reloads by itself. After a change in Rust, build the image again:

```bash
docker compose up -d --build api worker
```

On Linux, run `pnpm install` in `web/` before you start the stack. If you run it later, restart the website with `docker compose restart web`; otherwise its container loses its packages.

After a change of `web/package.json`:

```bash
docker compose up -d --build -V web
```

| Change | Then |
| --- | --- |
| A route or its data | `tests/check-generated.sh --write` updates the API description and the website types |
| The database | Add the next file in `migrations/`. Never edit an old one. `docker compose up -d --build migrate` applies it |
| A challenge in `challenges/` | `docker compose up -d migrate` loads it. Existing challenges are found by their slug |
| Anything | Update the wiki page it affects, in the same commit |

The usual checks:

```bash
cargo fmt --check && cargo clippy --workspace --all-targets && cargo test --workspace
```

```bash
cd web && pnpm lint && pnpm typecheck && pnpm test
```

[Testing](wiki/testing.md) lists all suites: contract, browser, accessibility, full stack and load.

## Run it for real

[Operations](wiki/operations.md) covers installation, upgrades, rollback, monitoring, backup and hardening. [The runbook](wiki/runbook.md) covers daily checks and incidents.
