# IIC CyberLab technical wiki

IIC CyberLab is a cybersecurity training platform for Itahari International College: challenges, isolated labs, competitions, skill analytics and research exports. Since 2026-12-24 its backend is Rust and its website is a redesigned Next.js application. The [migration report](migration-report.md) says what was proven and what was not.

## Start here

1. [System context](system-context.md): purpose, people, terms and boundaries.
2. [Architecture](architecture.md): the programs, their borders, how a lab and a sign-in work.
3. [Testing](testing.md): what each suite proves and how to run it.
4. [Open decisions](open-decisions.md): gaps and conflicts that must not be silently implemented.

## Feature references

- [Database](database.md): migrations, accounts, tables and rules for changes.
- [Design system](design.md): idea, rules, tokens and parts of the website.
- [Operations](operations.md): installation, upgrade, rollback, monitoring, backup, Proxmox and WireGuard.
- [Runbook](runbook.md): daily tasks and incidents.
- [Migration report](migration-report.md): results and measurements of 2026-12-24.
- [Rust migration plan](rust-migration-plan.md): the finished plan of 2026-12-23.
- [Rust backend design](../docs/superpowers/specs/2026-12-23-rust-backend-design.md): the approved first design. [PROJECT_SPEC](../PROJECT_SPEC.md) section 21 lists what changed.
- [PRD version 1.0](source/IIC_CyberLab_Proposal_PRD.md): the source document, kept unedited.
- [Existing system audit](history/audit/EXISTING_SYSTEM_AUDIT.md), [feature gap analysis](history/audit/FEATURE_GAP_ANALYSIS.md) and [Rust migration log](history/migration/RUST_MIGRATION_STATUS.md): dated records.

## How to use this wiki

The authority is the [PRD](source/IIC_CyberLab_Proposal_PRD.md). Dated decisions in [open decisions](open-decisions.md) override it. Pages under `history/` describe the past, use old folder names and are not rules. A proposed test is not a passed test. When a rule is missing or contradictory, check [open decisions](open-decisions.md) and ask before implementing the dependent behaviour.

Working designs and plans live in `docs/superpowers/`.

The platform is specified in [PROJECT_SPEC](../PROJECT_SPEC.md). The [implementation plan](../IMPLEMENTATION_PLAN.md) holds the evidence for each task.

Out of scope during the migration: new product features. **Decided 2026-12-24:** the website redesign is in scope.
