# Database

Source: `migrations/`, `crates/store/src/migrate.rs` and `deploy/postgres/app-role.sql`. This page explains the rules. It is not executable DDL; the files are.

## Migrations

| Rule | Detail |
| --- | --- |
| Order | Numbered SQL files in `migrations/`, built into the program `cyberlab`. The table `schema_migrations` records what ran |
| Command | `cyberlab migrate`. Compose runs it in the service `migrate` before the API and the worker start |
| All or nothing | All waiting files run in one transaction under a lock. A failure changes nothing |
| Forward only | Never edit or remove a file that was released. A mistake is repaired by the next file |
| Additive | A file must leave a schema that the previous release can use, so that a rollback needs only the old images |
| Unknown database | The program refuses a database with tables but no history, and one that is newer than itself |

| File | Purpose |
| --- | --- |
| `0001_baseline.sql` | The schema of the Python version at Alembic revision `b7a91c2e5f60` |
| `0002_repair_provisioning_jobs.sql` | Columns that the old code wrote but no migration had created, so labs could not start (D01) |
| `0003_notification_reads.sql` | Each person has their own read state (D06) |
| `0004_reuse_vpn_addresses.sql` | Addresses and keys of revoked VPN peers can be used again (D14) |
| `0005_challenge_allow_reset.sql` | Per-challenge `allow_reset` toggle (default `false`) controlling learner self-reset after solve |

A database of the Python version is adopted if it is exactly at that revision. Otherwise the program stops and names the revision it needs. Tests: `crates/store/tests/`.

## Accounts

| Account | Used by | Rights |
| --- | --- | --- |
| `POSTGRES_USER` | Migrations, catalogue, Keycloak, backup | Owner |
| `cyberlab_app` (production) | API and worker | Read and write rows. No change of the schema, no change or removal of audit entries, `schema_migrations` read-only |

The service `database-role` sets up `cyberlab_app` after every migration and can run again at any time. In development the API uses the owner account.

## Areas

| Area | Tables |
| --- | --- |
| People | `users`, `audit_logs`, `notifications`, `notification_reads`, `announcements` |
| Challenges | `challenges`, `submissions`, `hint_reveals`, `score_events` |
| Skills | `skills`, `challenge_skills`, `user_skill_profiles`, `badges`, `user_badges`, `learning_paths`, `learning_path_steps`, `recommendation_logs` |
| Competitions | `competitions`, `competition_challenges`, `competition_participants`, `teams`, `team_members` |
| Labs | `lab_instances`, `provisioning_jobs`, `machine_templates`, `machine_template_versions`, `proxmox_sdn_leases`, `vpn_peers`, `compute_nodes`, `resource_reservations` |
| Research | `research_datasets`, `research_experiments` |

## Rules for changes to data

- A change and its audit entry are in one transaction.
- Points are awarded once: the row of the user is locked, and a unique index guards the solve.
- No transaction stays open while a provider, Keycloak or the network is asked.
- Times are stored with a time zone and sent in UTC.
