# System context

Source: [PRD](source/IIC_CyberLab_Proposal_PRD.md) sections 1 to 9 and 12, and the role list in `crates/domain/src/permissions.rs`. This page is a summary for newcomers, not new policy. Gaps are in [open decisions](open-decisions.md).

## Purpose

Learners practise realistic cybersecurity skills in isolated environments without being able to damage production systems. The platform combines learning, an isolated cyber range, competitions and skill analytics (PRD section 1).

## People and roles

| Role | Code name | Main use |
| --- | --- | --- |
| Student | `student` | Solve challenges, run labs, join competitions, follow learning paths |
| Faculty | `faculty` | Write challenges, manage learning paths, read analytics |
| Lab administrator | `lab_admin` | Watch and stop labs |
| Competition organizer | `competition_organizer` | Create and run competitions |
| Researcher | `researcher` | Export pseudonymized datasets, record experiments |
| System administrator | `sysadmin` | All permissions |

Roles come from Keycloak. Permissions are derived from roles on the server.

## Terms

| Term | Meaning |
| --- | --- |
| Challenge | A published exercise with a flag, points, hints and optionally a lab |
| Flag | The secret text a student submits. Only its SHA-256 hash is stored |
| Lab | A disposable container or virtual machine created for one user and one challenge |
| Per-session flag | A flag generated for one lab, valid only for that lab |
| Lease | The time a lab may run before it expires |
| Provider | The backend that creates labs: `docker`, `proxmox`, `libvirt` or `fake` for tests |
| Provisioning job | The database record of the work to create a lab |
| Audit entry | The stored record of a sensitive action |
| Participant ID | A keyed hash that replaces the user's identity in research exports |

## Boundary

| Inside | Outside |
| --- | --- |
| Website, API, worker, gates, database schema, challenge catalogue | Keycloak itself, the Proxmox cluster, the WireGuard host interface, DNS and TLS certificates |

Labs are treated as untrusted and disposable (PRD sections 1 and 12). They are never backed up.
