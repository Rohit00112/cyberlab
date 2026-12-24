# Operations

Source: the files in `deploy/`, and PRD sections 47 to 53. This page tells an operator how to install, upgrade, watch and back up the platform. Daily checks and incidents are in the [runbook](runbook.md). The Proxmox part records staging work of 2026 and is not a permission to offer virtual machines to students.

## Install

One host with Docker Engine 25 or newer and the Compose plugin, two host names that point to it, and open ports 80 and 443.

1. Prepare the settings. Every value in angle brackets needs a real one. `openssl rand -hex 32` makes a good password.

   ```bash
   cp .env.production.example .env
   ```

2. Replace `cyberlab.example.org` and `auth.example.org` in `deploy/compose.prod.yml`, `deploy/caddy/Caddyfile`, `deploy/keycloak/realm-production.json` and `.env`. The website contains its addresses, so a later change needs a new build.

3. Create the folder for research exports. It belongs to the user of the API.

   ```bash
   sudo install -d -o 10001 -g 10001 -m 750 data/research
   ```

4. Give Docker enough addresses. Each student gets an own network, and the default is enough for about 30 of them. Put this into `/etc/docker/daemon.json` and restart Docker. The range is the one that the VPN files name.

   ```json
   { "default-address-pools": [{ "base": "10.100.0.0/16", "size": 26 }] }
   ```

5. Download the image of the sample labs. The platform never downloads images by itself.

   ```bash
   docker pull alpine:3.20
   ```

6. Build and start.

   ```bash
   docker compose up -d --build --wait
   ```

7. Load the challenge catalogue.

   ```bash
   docker compose run --rm migrate cyberlab seed
   ```

8. [Create the first administrator](#create-the-first-administrator).

What happens at the start, in this order:

| Service | Does | Stops everything if |
| --- | --- | --- |
| `migrate` | Checks the settings, then brings the database to the latest version | A secret is missing, short or a placeholder, or a migration fails |
| `database-role` | Sets up the restricted account `cyberlab_app` ([database](database.md#accounts)) | The password is missing |
| `api`, `worker` | Start with that account | – |
| `web`, `caddy` | Start when the API is healthy | – |

Only Caddy publishes ports. The programs run without root rights, with a read-only file system and without Linux capabilities. `/docs`, `/openapi.json` and `/metrics` are not reachable from outside.

### Create the first administrator

Production imports `deploy/keycloak/realm-production.json`, which has no
accounts. The `api` client takes its secret from `OIDC_CLIENT_SECRET` in `.env`.
Open a shell in the Keycloak container:

```bash
docker compose exec keycloak bash
```

In that shell, set the administrator's email address and run the commands. The
first `kcadm.sh` command asks for `KEYCLOAK_ADMIN_PASSWORD`. The last one asks
for a new temporary password.

```text
cd /opt/keycloak/bin
ADMIN=person@example.org
./kcadm.sh config credentials --server http://localhost:8080 --realm master --user "$KC_BOOTSTRAP_ADMIN_USERNAME"
./kcadm.sh create users -r cyberlab -s username="$ADMIN" -s email="$ADMIN" -s firstName=First -s lastName=Admin -s enabled=true -s emailVerified=true
./kcadm.sh add-roles -r cyberlab --uusername "$ADMIN" --rolename sysadmin
./kcadm.sh set-password -r cyberlab --username "$ADMIN" --temporary
exit
```

The administrator must choose a new password at the first sign-in.

> **Warning for existing installations:** Keycloak does not import a realm that
> already exists, so this file changes nothing there. If the installation was
> created before 2026-12-23, it has the accounts `admin`, `faculty`, `labadmin`,
> `student` and `researcher` with public passwords, and an `api` client with a
> public secret. Create your own administrator, then delete those accounts and
> regenerate the client secret.

### Keycloak

- Keycloak runs in `start` mode behind Caddy with a strict public host name.
- Keycloak reads the realm file only when the realm does not exist yet. On an installation from before 2026-12-24, set these by hand in the administration page: **Realm settings, Login, Require SSL: External requests**, **User registration: off**, and **Security defenses, Brute force detection: on**.
- Both the `web` and `api` clients carry the `api-audience` mapper (`included.client.audience: api`, access token claim on) so minted access tokens include `"aud": "api"`. On installations upgraded from before 2026-12-24, add this Audience mapper to both clients in Keycloak Admin so the API accepts tokens.
- The sign-in pages use the theme in `deploy/keycloak/themes/cyberlab`. Keycloak keeps themes in memory, so restart it after a change.
- Version 26.8.4 is pinned. Upgrading an existing Keycloak 26.1 database changes it for good, so back it up first (O12 in [open decisions](open-decisions.md)).

## Upgrade

1. Make a [backup](#backup-and-restore).
2. Get the new version of the repository and read its notes.
3. Choose a name for the new images, so that the old ones stay available: set `CYBERLAB_VERSION` in `.env`, for example to the date.
4. Start it.

   ```bash
   docker compose up -d --build --remove-orphans --wait
   ```

### Upgrade from the Python version

This applies once, to an installation from before 2026-12-24.

1. The database must be at Alembic revision `b7a91c2e5f60`, the last one of the Python version. Run `alembic upgrade head` with the old version if it is not. The new version refuses any other state and changes nothing.
2. Make a backup with the old version.
3. Update `.env`:

   | Setting | Change |
   | --- | --- |
   | `APP_DB_PASSWORD` | New and required in production |
   | `GF_SECURITY_ADMIN_PASSWORD` | New, required for Grafana |
   | `APP_SECRET` | Keep it. Research pseudonyms are made with it. Production needs at least 32 characters |
   | `RUST_CORE_*`, `SECURITY_CORE_*`, `CELERY_*`, `DEBUG`, `WEB_CLIENT_ID`, `LABS_NETWORK_NAME`, `GNN_MODEL_PATH` | Remove. Nothing reads them |

4. In production, give the research folder to the new user: `sudo chown -R 10001:10001 data/research`.
5. Start with `--remove-orphans` as above. This removes the containers of the Python API, Celery and the old controllers.
6. Everybody signs in again, because the cookies have new names.

In development the exports of the Python version stay in `data/research`; the new version uses the Docker volume `research_data`.

### Roll back

The migrations only add to the schema, so the previous images keep working with the new database.

1. Set `CYBERLAB_VERSION` back to the previous name and run `docker compose up -d --no-build`.
2. Restore the backup only if the data itself is damaged. Everything after the backup is lost then.

To go back to the Python version, check out its commit and start it with its own `.env`. One limit: migration `0004` lets a VPN address be used again, which the old unique index did not allow.

## Watch it

| What | Where |
| --- | --- |
| Logs | `docker compose logs -f api worker`. One JSON line for each request with ID, method, route, status and time. The same ID is in the `x-request-id` header of the answer. Tokens and flags are never logged |
| Alive | `GET /api/v1/health` |
| Ready | `GET /api/v1/health/db` checks the database |
| Labs | `GET /api/v1/health/lab` checks the provider (requires `lab.admin`) |
| Metrics | `GET /metrics` on the API, inside the Docker network only: requests, times, active requests, labs by state, failed starts |
| Sensitive actions | Table `audit_logs`, shown under **Audit log** in the administration |

Prometheus and Grafana are optional. Add `deploy/compose.monitoring.yml` to `COMPOSE_FILE` in `.env`:

```bash
docker compose up -d prometheus grafana
```

They listen on the host only, on ports 9090 and 3001. From elsewhere, use an SSH tunnel.

## Backup and restore

A backup holds both databases (platform and Keycloak), the settings with their secrets, the catalogue and the research exports. Labs are disposable and not included.

```bash
./deploy/backup/backup.sh
```

The archive is in `deploy/backup/archives/<time>/`, readable only for its owner. Copy it to another place and encrypt it there; that and the rotation are the job of the operator. At most the time between two backups can be lost.

To restore, stop everything that writes, then name the archive:

```bash
docker compose stop api worker keycloak
```

```bash
./deploy/backup/restore.sh deploy/backup/archives/<time>/ --with-accounts
```

```bash
docker compose up -d --build
```

`--with-accounts` also replaces the Keycloak database with its accounts and passwords. A new server needs it. Without it, only the platform data and the settings come back.

Try a restore on another computer before you need one.

## Check before opening it to students

| Control | How it is enforced |
| --- | --- |
| Each lab has its own network without a route out, and publishes no port | Docker provider and gate; `crates/gates/tests/docker.rs` |
| Memory, processor and process limits | Same |
| Labs end on time | Sweep of the worker every minute |
| Only hashes of flags are stored; a lab flag works only for its own running lab | `crates/store/src/submissions.rs`, contract tests |
| Only the gate has the Docker socket | `deploy/compose.yml` |
| No development accounts, placeholders or localhost addresses in production | `cyberlab verify-config`, `tests/check-layout.sh` |

The operator checks: a firewall that opens only 80 and 443 (and the WireGuard port if used), updates of the host, off-site backups, and a real sign-in as a student.

## Optional parts

### WireGuard

The gate changes peers of an interface that already exists. It does not create keys, routes or firewall rules. Set the four `WIREGUARD_` values in `.env`, then:

```bash
docker compose --profile wireguard up -d
```

Peers must reach the lab networks and nothing else; that is a rule of the host firewall.

### Proxmox template preparation (operator action, staging only)

The repository script `deploy/proxmox/proxmox_template.sh` must be copied to
and run **on the Proxmox node**, not on the Mac API host. It is a new-template
builder, not an in-place repair tool: choose a fresh numeric `PVMID` and an
approved isolated `PM_BRIDGE`. **Do not run it with an existing VMID** (in the
current lab, previous VMs `9000`, `108` and `111` were removed; staging VM
`9002` may already exist). Confirm the live cluster inventory, capacity,
storage and isolation first.

The host needs `guestfs-tools` (`virt-customize`), `qm`, `pvesm`, `ip`,
`curl` and `sha512sum`. Use an SSH public key as the temporary Cloud-Init login
method, or explicitly supply `PM_CI_PASS` for console login. With neither,
the script refuses to create a VM. Avoid inherited/static template passwords
for production labs; review or replace clone credentials as part of rollout.

```bash
# Run on the Proxmox node, from the folder containing the current script:
sudo PVMID=YOUR_UNUSED_VMID PM_BRIDGE=YOUR_ISOLATED_BRIDGE \
  PM_SSH_KEY=/root/.ssh/id_ed25519.pub \
  ./proxmox_template.sh
```

The script copies the upstream Debian cloud image before modifying it, bakes
in `qemu-guest-agent`, imports and resizes the disk, boots the unique VM, and
requires a successful `qm guest cmd <UNUSED_VMID> ping`. It waits for Cloud-Init,
clears per-instance Cloud-Init state, machine identity and SSH host keys via
the verified guest-agent channel, shuts down, then converts the VM to a
template. If any check fails, **no template is created**, and the newly
allocated VM is left available for manual, ownership-verified inspection; it
will not delete or overwrite another guest. Set `PM_IMAGE_SHA512` to a trusted
pinned image hash to validate the downloaded image; without one the script
warns, and its default image URL uses HTTPS.

Proxmox defaults to `ciupgrade=1`, which triggers `apt-get dist-upgrade` on
first boot. The builder explicitly sets `--ciupgrade 0` so isolated lab
networks without DHCP or package-mirror access do not fail Cloud-Init due to
automatic upgrades. This is **not** a substitute for patching the image in a
controlled build pipeline. For a previously failed staging VM, inspect
`cloud-init status --long` with `qm guest exec`, set `qm set <VMID> --ciupgrade 0`,
regenerate its Cloud-Init drive, and rerun Cloud-Init only on that disposable
VM before considering manual template conversion. Never retry the builder
against an existing VMID.

After a successful build, set `LAB_IMAGE` to the new template VMID in `.env`
and run the read-only check `docker compose run --rm api cyberlab proxmox check`.
Only after the intended bridge, API token permissions and guest isolation are
verified should an operator run `docker compose run --rm api cyberlab proxmox smoke`.
That test creates one disposable clone and then attempts to remove it.

### Proxmox endpoint accessible only over IPv6

If a Proxmox hostname works with `curl -6` but hangs with `curl -4`, the API
container may be selecting an unusable IPv4 route. CyberLab normally uses the
default dual-stack behavior and an IPv4 Compose bridge. The
optional `deploy/compose.proxmox-ipv6.yml` overlay adds a separate IPv6 bridge
to only the API and worker, preserving the default IPv4 inter-service network
and DNS aliases. It also sets `PROXMOX_FORCE_IPV6=true` on those two services.
Both are required: enabling an IPv6 network alone does not force the client
away from a broken IPv4 address. TLS verification remains controlled by
`PROXMOX_VERIFY_SSL`, and must remain enabled in production.

Validate the configuration without modifying running services:

```bash
COMPOSE_FILE=deploy/compose.yml:deploy/compose.proxmox-ipv6.yml docker compose config --quiet
```

Applying the overlay with `COMPOSE_FILE=deploy/compose.yml:deploy/compose.proxmox-ipv6.yml
docker compose up -d` **recreates the API and worker** but
should leave the default Compose network and other services unchanged. Confirm
the proposed changes and arrange a short API maintenance window. Removing the
overlay and running the base Compose file again returns those two services to
their usual network configuration. When using a
different network or an IPv6-only internal endpoint, ensure Docker hosts and
upstream firewalls have outbound IPv6 routing before enabling this option.

On a cold clone, Cloud-Init and the guest operating system can take time to
start the QEMU guest agent, especially on an isolated bridge without DHCP.
`PROXMOX_AGENT_WAIT_SECONDS` defaults to 300 seconds (30–900 supported),
matching the template builder's default. A timeout still fails provisioning;
it does not mean a nonresponsive guest flag was successfully installed.

Proxmox flag provisioning waits for a QEMU guest-agent ping, then writes the
per-lab flag using the guest-agent `file-write` API and verifies the exact
contents using `file-read`. This avoids relying on short-lived guest-exec
process IDs. The target directory must already exist in the template and be
writable by the guest agent. Missing permissions, a failed write, mismatched
read-back, or a guest-agent timeout abort provisioning; the lab must never be
reported ready without a verified flag. The Proxmox API token must have the
guest-agent file operation permissions (`VM.GuestAgent.Unrestricted` on PVE 9).

Staging network verification (October 31): template VMID `9002` uses
`ipconfig0=ip=dhcp`. An earlier disposable guest on the isolated `vmbr1` had
no assigned IP (`pending`), but its guest-agent flag verification passed and
its VMID was removed. After activating the SDN VNet below, a new disposable
guest on `clabnet1` received `10.210.0.100`, passed guest-agent flag
`file-write`/`file-read` verification, and was removed with VMID `103`
confirmed absent. This proves guest address allocation on the staging VNet,
**not** VPN reachability or per-student security isolation. Do not attach the
isolated bridge to a public interface to provide connectivity.

### Proxmox SDN isolated staging VNet (activated, staging only)

The operator created and applied zone `clabzone` and VNet `clabnet1` on node
`com`. The node reports `clabnet1` with gateway `10.210.0.1/24`; systemd
reports `dnsmasq@clabzone` active. The live authenticated readiness check
passed for the zone, applied bridge, template, storage and SDN token ACLs.
The application supports an optional existing VNet via `PROXMOX_SDN_VNET`
(default empty, preserving the working `PROXMOX_BRIDGE`). It verifies the
cluster VNet, the zone's `available` status on the node and the applied bridge
at `/nodes/{node}/sdn/zones/{zone}/bridges` before allocating a guest, then
uses the VNet for `net0`. Readiness also requires `SDN.Use` permission for the
VNet and the template's original bridge. The application does **not** create
or apply SDN resources automatically.

Applied staging configuration (verify no overlap with management LANs, VPN
ranges, other networks or existing routes before widening access):

1. In **Datacenter → SDN → Zones**, create a **Simple** zone `clabzone` scoped
   to node `com`; use built-in PVE IPAM, and enable the `dnsmasq` DHCP backend
   only after installing and preparing `dnsmasq` on the node according to the
   Proxmox SDN guide.
2. Under **VNets**, create `clabnet1` in zone `clabzone` (Proxmox VNet
   identifiers are limited to eight characters).
3. Define a non-overlapping subnet; candidate **10.210.0.0/24** with gateway
   `10.210.0.1` and DHCP pool `10.210.0.100`–`10.210.0.199`. Keep it
   isolated, with SNAT/public routing disabled for the initial test.
4. The operator applied the cluster-wide SDN configuration. A read-only
   readiness check and one isolated `proxmox smoke` were
   successful (with the earlier Python tool) using temporary `PROXMOX_SDN_VNET=clabnet1` overrides. To opt
   in persistently, set `PROXMOX_SDN_VNET=clabnet1` in the API and worker
   environment after reviewing the rollout and restart plan.

Proxmox's built-in SDN DHCP/IPAM integration is still designated **tech
preview**. Confirm the installed version's backend and implement monitoring
and a recovery plan before relying on DHCP for production labs. Crucially,
one staging VNet **is a shared L2 segment**; it is **not** production-grade
per-student isolation. Multiple untrusted students must use separately
isolated lab networks or a fully validated firewall policy, with VPN routing
restricted to each assigned lab and no access to Proxmox management.
The current Proxmox provider now deliberately rejects production-mode lab
provisioning until this isolation and routing enforcement is implemented; its
staging connection hint explicitly identifies the VNet as shared. Do not
interpret successful SDN DHCP or guest flag installation as authorization to
enable student-facing VMs.

#### Opt-in pool of operator-created staging VNets

The application also supports `PROXMOX_SDN_VNET_POOL=clab001,clab002` as an
**alternative** to the shared `PROXMOX_SDN_VNET` setting (never set both).
These example VNet IDs do not exist until an operator creates, configures and
applies them. Each requires its own non-overlapping subnet, IPAM/DHCP range,
appropriate SDN.Use token ACL, and an independently checked host firewall and
VPN routing policy. In particular, separate L2 VNets do **not** by themselves
prevent routing between their IP subnets on the Proxmox host.

When a pool is configured, a PostgreSQL transaction-scoped advisory lock
serializes reservations by user across all processes. The network name stored
with the lab is the chosen VNet, which the Proxmox provider verifies against
the allowed pool and live applied SDN bridges before cloning. Both queued and
synchronous launches reserve a network before committing their lab record;
subsequent labs for the same user reuse the reserved VNet. The allocator
persists reservations in `proxmox_sdn_leases`, a separate table with **no user
foreign-key cascade**. First use also backfills matching historical lab
assignments before reserving a new VNet. This ledger survives removal of lab
history and user accounts. Apply the migrations before enabling the pool.
The allocator **never automatically reuses a leased VNet**, including after
failed, expired or terminated labs, because stopped or orphaned VMs may still
exist. Exhaustion fails closed instead of reassigning another student's
network. Operators must verify that all previous guests, IPAM leases,
forwarding rules and credentials are gone before any audited manual reclaim.
Automated cleanup verification is still required for production-grade reuse.

The pool feature and `clabnet1` remain **staging-only**: the production-mode
Proxmox block stays in effect until end-to-end enforcement and negative
cross-student connectivity tests pass. Do not modify `vmbr0` or enable SNAT to
get connectivity without a reviewed access policy.

The read-only `cyberlab proxmox check` validates every configured pool VNet,
including its distinct RFC1918 IPv4 subnet, DHCP range, disabled SNAT and
`SDN.Use` ACL. The provider also checks all pool-member subnets at VM launch,
refusing the clone if a member becomes invalid or overlaps another subnet
since the readiness check. This is a configuration safeguard, not proof of
firewall or VPN isolation. For a one-VM disposable test on an approved pool
VNet, after verifying the operator-created VNet and explicit VM cleanup
authority, run:

```bash
docker compose run --rm api cyberlab proxmox smoke --vnet clab001
```

In pool mode the
smoke test refuses to clone without `--vnet` and never falls back to `vmbr0`
or the shared staging bridge. This remains a provisioning test only; it does
not establish student-to-student or WireGuard access isolation.
