# Open decisions and conflicts

This page is not a new set of rules. It lists gaps and contradictions. When a rule is missing, ask. When the owner decides, append `**Decided YYYY-MM-DD:**` to the issue and update every affected page in the same commit.

## Blocking

| Issue | Evidence and impact | Needed before |
| --- | --- | --- |
| Backup user in production | `deploy/backup/backup.sh` and `restore.sh` always connect as the database user `cyberlab`. Production sets `POSTGRES_USER` freely, so a backup fails with any other name. | First production backup |

## Non-blocking

| Issue | Evidence and impact | Needed before |
| --- | --- | --- |
| Backend language | The [PRD](source/IIC_CyberLab_Proposal_PRD.md) section 10 recommends FastAPI, and [TARGET_ARCHITECTURE](history/architecture/TARGET_ARCHITECTURE.md) says "FastAPI remains the API framework". **Decided 2026-12-23:** the whole backend moves to Rust. This supersedes both statements. Python remains in `legacy/` until each area is ported. | Settled |
| Website technology | A Rust website was considered. **Decided 2026-12-23:** the website stays in Next.js, in `web/`. | Settled |
| Migration order | One large rewrite or gradual replacement. **Decided 2026-12-23:** the Rust API goes in front, and areas are ported one at a time. See the [migration plan](rust-migration-plan.md). | Settled |
| O1: tokens without an audience | `legacy/api/app/core/oidc.py` accepts tokens that have no `aud` claim. Kept during the port so that behaviour can be compared. Tightening it could reject existing clients. | After P1 |
| O2: libvirt and WireGuard | Neither has a verified live run. The API image also does not install `libvirt`. | Production use of either |
| O3: Proxmox verification | Needs a live server. CI can only test against a mock. | P5 exit |
| O5: test tables and Alembic may differ | `legacy/api/tests/conftest.py` builds tables from the models, not from the migrations. | P1 |
