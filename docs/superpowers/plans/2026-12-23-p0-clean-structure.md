# P0 Clean Structure Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the repository its new folder layout, a Rust workspace, a wiki and a green CI, without changing how the application behaves.

**Architecture:** This phase only moves files and repairs the paths that point to them. Python moves to `legacy/`, Rust becomes a workspace under `crates/`, and all deployment files move to `deploy/`. Splitting the Rust service into `domain`, `store` and the other crates starts in P1.

**Tech Stack:** Cargo workspace, Docker Compose, Python 3.13 with `uv`, Next.js 16 with pnpm 11.17.0, GitHub Actions.

**Spec:** [2026-12-23-rust-backend-design.md](../specs/2026-12-23-rust-backend-design.md)

**Rehearsal 2026-12-23:** The Task 1 website fixes and the Task 3 moves were run in a scratch copy. 34 Rust tests, 414 Python tests, 17 live Rust/database tests and 7 Docker controller tests passed there. Both parity checks, the website build and the Rust image build also passed. The resolved dev and production compose files differed from the old ones only in paths. Not rehearsed: starting the full stack, the seed mount, the backup scripts and GitHub Actions itself.

## Global Constraints

- No change to URLs, JSON, database schema, settings names or runtime behaviour. The only additions are `COMPOSE_FILE` and the repaired seed command.
- Compose project names stay `cyberlab` and `cyberlab-prod`, because they own the data volumes.
- Service names stay the same, including `api`, `celery-worker` and `security-core`.
- Do not rewrite git history. Do not delete the remote branch `worktree-agent-a9c2bc5e41f182273`.
- Move files with `git mv` so that history follows them.
- Work on branch `p0-clean-structure`. Push only when the owner says so.
- Wiki pages follow `~/.agents/skills/project-wiki/SKILL.md`: plain English, relative links, absolute dates.

## Review Focus

| Risk | Expected behaviour | Pinned in |
| --- | --- | --- |
| Compose uses another project name, so data seems to vanish | Names are exactly `cyberlab` and `cyberlab-prod` | Task 3, `check-layout.sh` |
| An existing `.env` has no `COMPOSE_FILE` | The README upgrade note gives the exact line to add | Task 3, `check-layout.sh` checks both examples |
| `.env` or local data enters the Rust image build | The root `.dockerignore` admits only Cargo files and `crates/` | Task 3, `check-layout.sh` |
| A backup misses moved files without saying so | Backup fails loudly, and old archives still restore | Task 3, `backup-paths.sh` |
| Backup archives, which contain `.env`, get committed | `deploy/backup/archives/` is ignored | Task 3, `check-layout.sh` |

## File Structure

| Path | Responsibility |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Workspace root |
| `crates/security-core/` | Existing Rust service, unchanged code |
| `legacy/api/`, `legacy/docker-controller/`, `legacy/wireguard-controller/` | Python awaiting replacement |
| `web/` | Next.js application |
| `research/` | Offline Python training scripts |
| `deploy/compose*.yml` | Base, `prod`, `proxmox-ipv6` and `monitoring` files |
| `deploy/docker/rust.Dockerfile` | Rust image |
| `deploy/{caddy,keycloak,postgres,backup,monitoring,proxmox}/` | Deployment assets |
| `tests/check-layout.sh`, `tests/backup-paths.sh` | Guards for this structure |
| `wiki/` | Project documentation |

---

### Task 1: Make CI able to pass

CI has failed on `main` in at least the last six runs. Fix it before moving anything, so later failures mean something.

| Cause | Evidence |
| --- | --- |
| The Postgres service mounts a repository folder, which blocks checkout | `EACCES … rmdir '…/infrastructure/docker'` |
| Route types are not generated before `tsc` | `Cannot find name 'LayoutProps'` |
| Three rate-limit tests need Redis | They fail without it and pass with it locally |
| `next build` lacks its public URLs | `ERR_INVALID_URL` in `lib/auth/server.ts:24` |

**Files:** Modify `.github/workflows/ci.yml`, `apps/web/package.json`

**Interfaces:** Produces the script `pnpm typecheck`, used by later tasks.

- [ ] **Step 1:** Create the branch: `git switch -c p0-clean-structure`
- [ ] **Step 2:** Reproduce in `apps/web`. Run `corepack pnpm install --frozen-lockfile`, then `corepack pnpm exec tsc --noEmit`. Expected on a fresh checkout: `Cannot find name 'LayoutProps'`. If corepack itself fails, use `npx -y pnpm@11.17.0` in place of `corepack pnpm` everywhere.
- [ ] **Step 3:** Add to `scripts` in `apps/web/package.json`: `"typecheck": "next typegen && tsc --noEmit"`
- [ ] **Step 4:** Edit the `web` job. Run `pnpm typecheck` in the Typecheck step. Give the Build step this environment:

```yaml
NEXT_PUBLIC_API_BASE: http://localhost:8000/api/v1
NEXT_PUBLIC_KEYCLOAK_ISSUER: http://localhost:8080/realms/cyberlab
NEXT_PUBLIC_KEYCLOAK_CLIENT_ID: web
NEXT_PUBLIC_WEB_ORIGIN: http://localhost:3000
KEYCLOAK_INTERNAL_ISSUER: http://localhost:8080/realms/cyberlab
```

- [ ] **Step 5:** Edit the `api` job:
  - Remove `volumes` from the `postgres` service.
  - Add a `redis` service: image `redis:7-alpine`, port `6379:6379`, health command `redis-cli ping`.
  - Add `REDIS_URL: redis://localhost:6379/0` to the pytest step.
  - Before the tests, add a step that runs `psql postgres://cyberlab:cyberlab@localhost:5432/cyberlab -f ../../infrastructure/docker/postgres-init/02-test-db.sql`.
  - After the tests, add a step that runs `uv run pytest -q ../docker-controller`.
- [ ] **Step 6:** Verify in `apps/web`: run `typecheck`, `lint` and `build` with the Step 4 variables. Expected: all exit 0.
- [ ] **Step 7:** Verify the Python suite with a throwaway Postgres and Redis, using the exact pytest command from CI. Expected: `414 passed, 17 skipped`, and coverage of at least 50%. If coverage is lower, stop and report it. Do not lower the limit.
- [ ] **Step 8:** Commit: `ci: repair checkout, route types, Redis and build settings`

---

### Task 2: Stop tracking generated files

**Files:** Modify `.gitignore`. Untrack `apps/security-core/target/` and `.claude/worktrees/agent-a9c2bc5e41f182273`.

- [ ] **Step 1:** Run `git ls-files | grep -c '/target/'`. Expected: `8311`.
- [ ] **Step 2:** Confirm that `.claude/worktrees/agent-a9c2bc5e41f182273` is an empty folder. If it has content, stop and ask the owner.
- [ ] **Step 3:** Untrack both and remove the regenerable build output:

```bash
git rm -r -q --cached apps/security-core/target .claude/worktrees/agent-a9c2bc5e41f182273
cargo clean --manifest-path apps/security-core/Cargo.toml
```

- [ ] **Step 4:** In `.gitignore`, replace `apps/security-core/target/` with `target/`. Replace the joined last line `.worktrees/.claude/worktrees/` with two lines: `.worktrees/` and `.claude/worktrees/`.
- [ ] **Step 5:** Run `cargo test --locked` in `apps/security-core`. Expected: 34 passed. Then `git status --short | grep '^??'` must print only documents under `docs/superpowers`, if any.
- [ ] **Step 6:** Commit: `chore: stop tracking Rust build output and a stray worktree`

---

### Task 3: Move everything to the new layout

This is one commit, because the application does not start with half the paths moved.

**Files:**
- Create: `Cargo.toml`, `.dockerignore`, `tests/check-layout.sh`, `tests/backup-paths.sh`
- Move: as listed in Step 3
- Modify: `deploy/compose*.yml`, `deploy/docker/rust.Dockerfile`, `deploy/backup/*.sh`, `.github/workflows/ci.yml`, `.gitignore`, both `.env*.example` files, `README.md`, and the path constants in Step 6

**Interfaces:**
- Consumes: `pnpm typecheck` from Task 1.
- Produces: `bash tests/check-layout.sh` and `bash tests/backup-paths.sh`, both exiting 0 on success. The Rust debug binary is at `target/debug/cyberlab-security-core`.

- [ ] **Step 1: Write the failing layout check** `tests/check-layout.sh`:

```bash
#!/usr/bin/env bash
# Guards the repository layout. Run from anywhere; needs a .env at the root.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
fail=0
bad() { echo "FAIL: $*"; fail=1; }

git ls-files | grep -qE '(^|/)target/' && bad "Rust build output is tracked"
git ls-files -s | grep -q '^160000' && bad "a nested repository is tracked"
for old in apps infrastructure docker-compose.yml; do
  [ -z "$(git ls-files "$old")" ] || bad "$old is still tracked"
done

stale=$(git grep -nE 'apps/(api|web|security-core|docker-controller|wireguard-controller)|infrastructure/|docker-compose[a-z0-9.-]*\.yml' \
  -- . ':!wiki/history' ':!wiki/source' ':!IIC_CyberLab_Proposal_PRD.md' ':!docs/superpowers' ':!tests' ':!deploy/backup/restore.sh')
[ -z "$stale" ] || bad "old paths are still referenced:"$'\n'"$stale"

[ "$(tr '\n' ' ' < .dockerignore)" = '* !Cargo.toml !Cargo.lock !crates/ ' ] || bad ".dockerignore admits more than the Rust sources"
git check-ignore -q deploy/backup/archives/x || bad "backup archives are not ignored"
grep -qx 'COMPOSE_FILE=deploy/compose.yml' .env.example || bad ".env.example lacks COMPOSE_FILE"
grep -qx 'COMPOSE_FILE=deploy/compose.yml:deploy/compose.prod.yml' .env.production.example || bad ".env.production.example lacks COMPOSE_FILE"

[ -f .env ] || { bad "no .env; run: cp .env.example .env"; exit 1; }
compose() { # expected project name, env file, compose files
  local got
  got=$(COMPOSE_PROFILES='*' COMPOSE_FILE="$3" docker compose --env-file "$2" config 2>&1) || { bad "$3: $got"; return; }
  grep -qx "name: $1" <<<"$got" || bad "$3: project name is not $1"
}
B=deploy/compose.yml
compose cyberlab .env.example "$B"
compose cyberlab .env.example "$B:deploy/compose.proxmox-ipv6.yml"
compose cyberlab-prod .env.production.example "$B:deploy/compose.prod.yml"
compose cyberlab-prod .env.production.example "$B:deploy/compose.prod.yml:deploy/compose.monitoring.yml"

[ "$fail" = 0 ] && echo "layout ok"
exit "$fail"
```

- [ ] **Step 2:** Run `cp -n .env.example .env; bash tests/check-layout.sh`. Expected: several `FAIL` lines, including `apps is still tracked`.

- [ ] **Step 3: Move the files.** If `infrastructure/backup/archives` exists locally, it moves along with its folder. Do not delete it.

```bash
mkdir -p crates legacy deploy/docker deploy/postgres deploy/proxmox wiki/history
git mv apps/security-core crates/security-core
git mv crates/security-core/Cargo.lock Cargo.lock
git mv crates/security-core/Dockerfile deploy/docker/rust.Dockerfile
git mv apps/api legacy/api
git mv apps/docker-controller legacy/docker-controller
git mv apps/wireguard-controller legacy/wireguard-controller
git mv apps/web web
git mv legacy/api/research research
git mv legacy/api/scripts/proxmox_template.sh deploy/proxmox/proxmox_template.sh
git mv docker-compose.yml deploy/compose.yml
git mv docker-compose.prod.yml deploy/compose.prod.yml
git mv docker-compose.proxmox-ipv6.yml deploy/compose.proxmox-ipv6.yml
git mv infrastructure/caddy deploy/caddy
git mv infrastructure/keycloak deploy/keycloak
git mv infrastructure/backup deploy/backup
git mv infrastructure/monitoring deploy/monitoring
git mv deploy/monitoring/docker-compose.monitoring.yml deploy/compose.monitoring.yml
git mv infrastructure/docker/postgres-init deploy/postgres/init
git mv infrastructure/docker/security-core-role.sql infrastructure/docker/verify-security-core-role.sql deploy/postgres/
printf '[workspace]\nresolver = "2"\nmembers = ["crates/*"]\n' > Cargo.toml
printf '*\n!Cargo.toml\n!Cargo.lock\n!crates/\n' > .dockerignore
```

- [ ] **Step 4: Repair the compose files and Dockerfile.** Paths inside a compose file are relative to `deploy/`.

```bash
perl -0pi -e 's#context: \./apps/security-core#context: ..\n      dockerfile: deploy/docker/rust.Dockerfile#; s#\./infrastructure/docker/postgres-init#./postgres/init#g; s#\./infrastructure/docker/#./postgres/#g; s#\./infrastructure/#./#g; s#\./apps/web#../web#g; s#\./apps/#../legacy/#g; s#\./data/#../data/#g; s#env_file: \.env#env_file: ../.env#g' deploy/compose*.yml
perl -pi -e 's#^COPY Cargo.*#COPY Cargo.toml Cargo.lock ./#; s#^COPY src .*#COPY crates ./crates#; s#--locked$#--locked -p cyberlab-security-core#' deploy/docker/rust.Dockerfile
```

  Update the usage comment at the top of `deploy/compose.prod.yml` to `docker compose up -d --build`.

- [ ] **Step 5:** Add `COMPOSE_FILE` to both example files, with the exact values checked in Step 1. Compose does not find the root `.env` when it is only given `-f deploy/compose.yml`; this setting makes plain `docker compose up` work from the root. Add the same dev line to the local `.env`.

- [ ] **Step 6: Repair path constants.** Folder depth is unchanged, so `parents[3]` still means the root.

```bash
perl -pi -e 's#apps/security-core/target#target#; s#apps/api/#legacy/api/#; s#apps/wireguard-controller#legacy/wireguard-controller#; s#cd apps/security-core && cargo build --locked#cargo build --locked#' crates/security-core/tools/*.py legacy/api/tests/test_rust_live_database.py legacy/api/tests/test_wireguard_live.py
perl -pi -e 's#parents\[1\] / "scripts" / "proxmox_template.sh"#parents[3] / "deploy/proxmox/proxmox_template.sh"#' legacy/api/tests/test_proxmox_template_script.py
```

  By hand, update the usage comments in `legacy/api/scripts/{proxmox_check,seed_badges,seed_skills}.py` and `deploy/proxmox/proxmox_template.sh`, and the paths in `research/README.md`. In `.gitignore`, change `apps/api/` to `legacy/api/` and add `deploy/backup/archives/`.

- [ ] **Step 7: Write the failing backup test** `tests/backup-paths.sh`. It copies `deploy/backup` into a temporary root and puts a stub `docker` first in `PATH` that prints `dump`. It asserts:
  - With all inputs present, `config.tgz` contains `.env`, `deploy/compose.yml`, `deploy/compose.prod.yml`, `deploy/keycloak/realm-export.json`, `deploy/caddy/`, `challenges/` and `research/`.
  - With `deploy/caddy` missing, `backup.sh` exits non-zero.
  - Restoring a new archive brings back `.env` and `deploy/caddy/Caddyfile`.
  - Restoring an old archive that contains `docker-compose.yml` and `infrastructure/` brings back `.env` and `challenges/`, creates neither old path, and prints `old layout`.

  Run it. Expected: FAIL.

- [ ] **Step 8:** Update the scripts. In `backup.sh`, list the paths above and remove `2>/dev/null || true` from the configuration archive. In `restore.sh`, extract everything from a new archive, but only `.env` and `challenges` from an old one. Replace the `-f` flags in its closing message with `docker compose up -d --build`. Run the test. Expected: PASS.

- [ ] **Step 9: Update CI.**
  - Rust job: run at the root, use `python3 crates/security-core/tools/…`, then add `cp .env.example .env`, `bash tests/check-layout.sh` and `bash tests/backup-paths.sh`.
  - API job: working directory `legacy/api`; test database file `../../deploy/postgres/init/02-test-db.sql`; build with `--manifest-path ../../Cargo.toml`; lint with `uv run ruff check app scripts tests` and `uv run ruff check --config pyproject.toml ../../research`.
  - Web job: working directory `web`; cache path `web/pnpm-lock.yaml`.

- [ ] **Step 10: Update `README.md`.** Correct the stack, layout, paths and commands. Production deploy becomes `docker compose up -d --build` after copying the production example. Add this note under "Getting started":

```markdown
**Upgrading an existing checkout:** add `COMPOSE_FILE=deploy/compose.yml` to your `.env`.
In production, use `COMPOSE_FILE=deploy/compose.yml:deploy/compose.prod.yml`.
Your database volumes are kept, because the project names did not change.
```

  Until Task 5 moves them, also replace old paths and `docker compose -f …` commands in `docs/OPERATIONS.md`, `docs/RUNBOOK.md` and `docs/ARCHITECTURE.md`. For overlays, write the full setting, for example `COMPOSE_FILE=deploy/compose.yml:deploy/compose.proxmox-ipv6.yml docker compose up -d`. Move `docs/audit`, `docs/migration` and `docs/architecture` to `wiki/history/` unedited, as they are dated records.

- [ ] **Step 11: Verify.** These are independent, so run them at the same time.

| Command | Expected |
| --- | --- |
| `bash tests/check-layout.sh` | `layout ok` |
| `cargo fmt --check && cargo test --locked` | 34 passed |
| `cargo build --locked`, then both `crates/security-core/tools/check_*.py` | 286 and 378 decisions match |
| Python suite in `legacy/api`, with Postgres and Redis | 414 passed, 17 skipped |
| `RUN_RUST_DB_INTEGRATION=1 pytest tests/test_rust_live_database.py`, after the build | 17 passed |
| `pytest` in `legacy/docker-controller` | 7 passed |
| `typecheck`, `lint` and `build` in `web` | exit 0 |
| `docker build -f deploy/docker/rust.Dockerfile .` | succeeds; took 3.5 minutes in rehearsal, so run it in the background |

- [ ] **Step 12:** Check that `apps/` and `infrastructure/` hold no files, then remove the empty folders. If any ignored file remains there, ask the owner first.
- [ ] **Step 13:** Commit: `refactor: move the project to the new workspace layout`. Then check that `git log --follow --oneline legacy/api/app/main.py` shows commits from before the move.

---

### Task 4: Repair the documented seed command

The README tells users to run `docker compose exec api uv run python -m scripts.seed_challenges`. It crashes today with `IndexError: 3`, because `/app/scripts/` has only three parent folders. The container also has no `challenges/` folder.

**Files:** Modify `legacy/api/scripts/seed_challenges.py` and `deploy/compose.yml`. Create `legacy/api/tests/test_seed_paths.py`.

**Interfaces:** Produces `challenges_root(script: Path) -> Path` in `seed_challenges.py`. `CYBERLAB_CHALLENGES_DIR` and `--dir` keep working.

- [ ] **Step 1: Write the failing tests**

```python
from pathlib import Path

from scripts.seed_challenges import DEFAULT_DIR, _load_specs, challenges_root


def test_repository_layout():
    assert challenges_root(Path("/r/legacy/api/scripts/s.py")) == Path("/r/challenges")


def test_container_layout():
    assert challenges_root(Path("/app/scripts/s.py")) == Path("/challenges")


def test_default_directory_has_the_catalogue():
    assert len(_load_specs(DEFAULT_DIR)) == 21
```

- [ ] **Step 2:** Run `pytest tests/test_seed_paths.py`. Expected: import error for `challenges_root`.
- [ ] **Step 3:** Implement `challenges_root`: use parent 3 if it exists, otherwise the filesystem root, and append `challenges`. Replace `REPO_ROOT`, and set `DEFAULT_DIR = challenges_root(Path(__file__).resolve())`.
- [ ] **Step 4:** Add `- ../challenges:/challenges:ro` to the `api` volumes in `deploy/compose.yml`. Production overrides its volumes, so it stays unchanged.
- [ ] **Step 5:** Run the new tests and `tests/check-layout.sh`. Expected: 3 passed and `layout ok`.
- [ ] **Step 6:** Commit: `fix: let the challenge seed command run inside the API container`

---

### Task 5: Create the wiki and agent files

**Files:**
- Create: `wiki/README.md`, `wiki/system-context.md`, `wiki/open-decisions.md`, `wiki/rust-migration-plan.md`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`
- Move: `docs/ARCHITECTURE.md` to `wiki/architecture.md`, `docs/OPERATIONS.md` to `wiki/operations.md`, `docs/RUNBOOK.md` to `wiki/runbook.md`, `IIC_CyberLab_Proposal_PRD.md` to `wiki/source/`
- Modify: `README.md`, `research/README.md`, `tests/check-layout.sh`

`docs/superpowers/` stays where it is. It holds working designs and plans, and the wiki links to them.

- [ ] **Step 1: Extend the layout check.** For every relative Markdown link in `wiki/*.md`, `README.md` and `AGENTS.md`, assert that the target file exists. Also assert that `CLAUDE.md` and `GEMINI.md` contain exactly `@AGENTS.md`. Run it. Expected: FAIL.
- [ ] **Step 2:** Move the files with `git mv`. Copy `AGENTS.md` from the skill's template.
- [ ] **Step 3: Write the pages** from the skill's templates, with this content:

| Page | Must contain |
| --- | --- |
| `README.md` | Current state (Python backend with a Rust helper, being ported), reading order, page list. Authority: the PRD, overridden by dated decisions |
| `system-context.md` | Purpose, the roles in the main README, terms, and what is outside the system. Source: the PRD |
| `architecture.md` | The moved page, plus today's runtime and folder table. Mark decision 1 (old folder layout) as superseded on 2026-12-23 |
| `rust-migration-plan.md` | Status banner, a "What is real today" table with evidence, phases P0 to P7 with exit gates, and links to the spec and this plan |
| `open-decisions.md` | The rows below |

- [ ] **Step 4: Record in `open-decisions.md`:**
  - **Decided 2026-12-23:** the backend moves fully to Rust. This supersedes "FastAPI remains the API framework" in `history/architecture/TARGET_ARCHITECTURE.md`.
  - **Decided 2026-12-23:** the website stays in Next.js.
  - **Decided 2026-12-23:** Rust goes in front, and areas are ported one at a time.
  - Open: O1, O2, O3 and O5 from spec section 10.
  - Open: backup scripts always use the database user `cyberlab`, but production sets `POSTGRES_USER` freely. Needed before the first production backup.
- [ ] **Step 5:** Run `tests/check-layout.sh`. Expected: `layout ok`.
- [ ] **Step 6:** Commit: `docs: create the project wiki and agent instructions`

---

### Task 6: Prove the full stack starts

**Files:** Modify `wiki/rust-migration-plan.md` with the evidence.

- [ ] **Step 1:** Check that ports 3000, 5432, 6379, 8000 and 8080 are free, and whether a volume named `cyberlab_pgdata` already exists. If a port is taken, or the volume exists, ask the owner before continuing. Never stop containers that this task did not start.
- [ ] **Step 2:** Run `docker compose up -d --build` in the background, then `docker compose exec api uv run alembic upgrade head`.
- [ ] **Step 3:** Run the README seed command. Expected: `seed_challenges: 21 inserted, 0 updated`.
- [ ] **Step 4: Check each part**

| Check | Expected |
| --- | --- |
| `docker compose ps` | All 7 services running, none restarting |
| `curl -f localhost:8000/api/v1/health/db` | HTTP 200 |
| `curl localhost:8000/api/v1/challenges` without a token | Same status as on `main` |
| Browser: sign in as the seeded dev student, open Challenges | 21 challenges listed |
| `docker compose logs celery-worker` | One maintenance sweep completes without an error |

- [ ] **Step 5:** Run `docker compose down`, without `-v`, so that the data is kept.
- [ ] **Step 6:** Record the results and date in the wiki. Commit: `docs: record P0 verification`
- [ ] **Step 7:** Ask the owner whether to push the branch and open a pull request. P0 is complete only when GitHub Actions is green, because Task 1 cannot be proven locally.
