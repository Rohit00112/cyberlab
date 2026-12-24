# Runbook

Source: the code on 2026-12-24. This page helps when something is wrong or a daily task must be done. Installation, upgrades and backups are in [operations](operations.md).

## Quick checks

```bash
docker compose ps
```

```bash
docker compose logs --since 15m api worker docker-gate
```

| Question | Look at |
| --- | --- |
| Does the API answer? | `/api/v1/health` |
| Does it reach the database? | `/api/v1/health/db` |
| Can labs start? | `/api/v1/health/lab` (requires `lab.admin`); the log of `docker-gate` |
| What happened to one request? | Every answer has the header `x-request-id`. Search the ID in the API log |
| Who did it? | **Audit log** in the administration |

## Incidents

| You see | Likely cause | Do |
| --- | --- | --- |
| Compose stops at `migrate` | A setting is missing or a placeholder, or the database is unknown | `docker compose logs migrate` names it. Nothing was changed |
| `The database is at Alembic revision …` | Upgrade from an old Python version | [Upgrade steps](operations.md#upgrade-from-the-python-version) |
| Everybody gets 401 | `OIDC_ISSUER_URL` is not the address in the tokens, or the API cannot reach Keycloak | Compare it with `issuer` in `/realms/cyberlab/.well-known/openid-configuration` |
| Sign-in returns to an error page | The address of the website is not among the redirect addresses of the client `web` | Correct the client in Keycloak |
| One person gets 403 everywhere | The account is suspended | **People** in the administration |
| 429 while submitting flags | More than 10 in a minute | Wait. The answer says how long |
| A lab ends as failed at once | The image is not on the host. The platform does not download images | `docker pull` the image named in the challenge |
| Labs fail for new students only; the log says that no address pool is left | Docker has no more networks | Set `default-address-pools` ([installation, step 4](operations.md#install)) |
| A lab stays in "starting", then fails | The provider did not answer within `LAB_PROVISIONING_TIMEOUT_MINUTES` | Log of `worker` and `docker-gate`; state of Docker or Proxmox |
| Labs do not end, competitions do not start | The worker is not running | `docker compose up -d worker`. It catches up by itself |
| 409 when starting a lab | The limit of active labs is reached | Stop one, or change `LAB_MAX_INSTANCES_PER_USER` |
| Live changes do not arrive | A proxy in front holds back streams | Switch off buffering for `text/event-stream`. The notification stream sends a comment line every 30 seconds, so idle limits above one minute are fine |
| The disk fills up | Stopped, expired and failed labs are removed automatically after `LAB_GC_AFTER_HOURS` (default `24`; `0` disables). Lower it or terminate old labs under **Labs** in the administration |

## Labs

| Task | How |
| --- | --- |
| See all labs, end one | **Labs** in the administration, or `POST /api/v1/labs/{id}/terminate` |
| Web terminal | Students click **Open terminal** on a running Docker lab (`POST /api/v1/labs/{id}/terminal/ticket` + `GET /api/v1/labs/{id}/terminal` WebSocket through `docker-gate`; audited as `lab.terminal.open`) |
| Read the output of a lab | **Logs** on the lab, or `GET /api/v1/labs/{id}/logs?tail=50` |
| Change limits | `LAB_*` in `.env`, then `docker compose up -d api worker` |
| Change the provider | `LAB_PROVIDER`: `docker` or `proxmox`. `fake` is refused in production. `libvirt` needs the program `virsh`, which the images do not contain |

### Proxmox

Production refuses Proxmox labs until students are proven to be separated on the network. See [operations](operations.md#proxmox-sdn-isolated-staging-vnet-activated-staging-only). For staging:

```bash
LAB_PROVIDER=proxmox
PROXMOX_ENDPOINT=https://pve.internal:8006
PROXMOX_USER=root@pam!cyberlab
PROXMOX_TOKEN_UUID=xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
PROXMOX_NODE=pve-node1
PROXMOX_STORAGE=local-lvm
PROXMOX_BRIDGE=vmbr1
PROXMOX_VERIFY_SSL=true
LAB_IMAGE=9000
```

1. **Create API Token**: In Proxmox VE GUI, navigate to `Datacenter > Permissions > API Tokens`. Add token `cyberlab` and store its secret in `PROXMOX_TOKEN_UUID`. With privilege separation enabled, grant the token effective rights (within its underlying user's rights): `VM.Clone` on the source `/vms/<template-vmid>`; `VM.Allocate`, `VM.Config.CPU`, `VM.Config.Memory`, `VM.Config.Network`, `VM.PowerMgmt`, and `VM.GuestAgent.Unrestricted` on `/vms` for new lab VMs; `Datastore.AllocateSpace` on `/storage/<storage-id>`; and `SDN.Use` on `/sdn/zones/localnetwork/<bridge>` for the target bridge and any NIC bridge inherited from the template (or on `/sdn/zones/localnetwork` with propagation for all local bridges). The guest-agent unrestricted permission enables command execution inside each lab and should be scoped to CyberLab guests.
2. **Create storage** (if none exists): `Datacenter > Storage > Add > Directory` — e.g. storage ID `local-lvm` (LVM-Thin) or a directory storage. The configured `PROXMOX_STORAGE` must exist, otherwise clones fail.
3. **Create a Linux bridge**: `Datacenter > <node> > Network > Create > Linux Bridge`, e.g. `vmbr1` on the interface that reaches the CyberLab network. The configured `PROXMOX_BRIDGE` must exist on the node.
4. **Prepare a base template** (`qemu-guest-agent` installed, cloud-init enabled):
   - Create a VM with the Cloud-Init CPU type / assist, attach an ISO or imported disk, boot it, install the guest OS, install `qemu-guest-agent`, and enable it (`systemctl enable --now qemu-guest-agent`).
   - Add a cloud-init drive (`CloudInit Drive > Enable`), set a default IP config if desired, then **Convert to Template** (`Right-click VM > Convert to Template`).
   - Record the template's VMID.
5. **Point the platform at the template**: a challenge without its own image uses the configured one, so set
   `LAB_IMAGE=<template-vmid>` in `.env` (a numeric PVE template VMID, **not** a Docker image name like `alpine:3.20`). Per-challenge overrides are still possible via each challenge's `lab_config` JSON, e.g. `{"image": "9000", "expiry_minutes": 60}`.
6. **IP Discovery**: The provider polls the Proxmox QEMU Guest Agent for assigned IPv4 addresses, so the template must have `qemu-guest-agent` running and the VM attached to the configured bridge.
7. **Guest-agent readiness**: Enabling the QEMU Guest Agent option in Proxmox only creates the virtual interface; the package and daemon must also work inside the guest OS. On Debian/Ubuntu, install `qemu-guest-agent`, run `sudo systemctl enable --now qemu-guest-agent`, reboot if necessary, and confirm `qm guest cmd <vmid> ping` from the Proxmox host. A stopped template cannot be booted as a regular guest; clone it to a separate VM, repair/test that VM, then shut it down and convert the corrected clone into a new template. Update `LAB_IMAGE` and template-clone ACLs to the new ID.

> **Plain-HTTP gotcha**: Proxmox answers on `https://` and returns empty-body `301/308` redirects for `http://` requests. Always set `PROXMOX_ENDPOINT=https://<host>:8006` (with `PROXMOX_VERIFY_SSL=false` for self-signed certs). A missing/mismatched bridge name or storage makes launches surface as `503 No such network/storage` errors.
>
> **Isolation note**: per-user isolated bridge networks are a Docker concept. On Proxmox, VMs attach to the shared configured bridge — use Proxmox SDN VLANs at the network level if per-user isolation is required.

> Proxmox answers plain `http://` with an empty redirect. Always use `https://<host>:8006`. A wrong bridge or storage name appears as a 503 when a lab starts.

This check changes nothing and names every missing right:

```bash
docker compose run --rm api cyberlab proxmox check
```

This one creates one machine, tests the flag inside it and removes it. If the removal fails, it prints the ID, and you remove it by hand:

```bash
docker compose run --rm api cyberlab proxmox smoke
```

The template itself is built on the Proxmox host with `deploy/proxmox/proxmox_template.sh` ([steps](operations.md#proxmox-template-preparation-operator-action-staging-only)).

## Content and people

| Task | How |
| --- | --- |
| Load changed files of `challenges/` | `docker compose run --rm migrate cyberlab seed` |
| Give a role | In Keycloak: user, **Role mapping**. It works from the next token, at most 10 minutes later |
| Stop an account at once | **Suspend** under **People**. The next request is refused |
| Start or end a competition | By itself at its times, checked every minute, or by hand on its page |
| Tell everybody something | **Announcements** in the administration. It appears in the bell of each person |

## Suggestions

`RECOMMENDATION_BACKEND` is `rule` (skill gaps) or `graph` (what others solved together, and learning paths). `GET /api/v1/recommendations/status` shows the active one. The value `gnn` uses the rules and reports `healthy: false`, because no trained model exists and the platform does not run one. `research/` holds the offline experiments.
