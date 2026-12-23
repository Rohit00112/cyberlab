# IIC CyberLab technical wiki

IIC CyberLab is a cybersecurity training platform for Itahari International College: challenges, isolated labs, competitions, skill analytics and research exports. On 2026-12-23 it runs as a Python API with an internal Rust service behind a Next.js website. The backend is being ported fully to Rust; see the [migration plan](rust-migration-plan.md).

## Start here

1. [System context](system-context.md): purpose, people, terms and boundaries.
2. [Architecture](architecture.md): what runs today, folders and design decisions.
3. [Rust migration plan](rust-migration-plan.md): phases, exit gates and what is real today.
4. [Open decisions](open-decisions.md): gaps and conflicts that must not be silently implemented.

## Feature references

- [Operations](operations.md): deployment, Proxmox setup, monitoring, backup and hardening.
- [Runbook](runbook.md): day-to-day checks and incident response.
- [Rust backend design](../docs/superpowers/specs/2026-12-23-rust-backend-design.md): the approved target structure and contracts.
- [PRD version 1.0](source/IIC_CyberLab_Proposal_PRD.md): the source document, kept unedited.
- [Existing system audit](history/audit/EXISTING_SYSTEM_AUDIT.md), [feature gap analysis](history/audit/FEATURE_GAP_ANALYSIS.md) and [Rust migration log](history/migration/RUST_MIGRATION_STATUS.md): dated records.

## How to use this wiki

The authority is the [PRD](source/IIC_CyberLab_Proposal_PRD.md). Dated decisions in [open decisions](open-decisions.md) override it. Pages under `history/` describe the past, use old folder names and are not rules. A proposed test is not a passed test. When a rule is missing or contradictory, check [open decisions](open-decisions.md) and ask before implementing the dependent behaviour.

Working designs and plans live in `docs/superpowers/`.

Out of scope during the migration: new features, new endpoints, database schema changes before phase P7, and a rewrite of the website.
