"use client";
import { useState } from "react";
import { CircleAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Input, Select } from "@/components/ui/field";
import { Figures, PageHeader } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { Tag } from "@/components/ui/tag";
import { Pager } from "@/features/analytics/analytics-page";
import { LabLogs } from "@/features/labs/lab-logs";
import { LabStatus } from "@/features/labs/lab-view";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { useCan, usePerson } from "@/lib/auth/session";
import { count, day, moment, number, words } from "@/lib/format";
import { useDelayed } from "@/lib/use-delayed";

const PAGE = 50;
const LAB_STATES = ["queued", "provisioning", "starting", "running", "resetting", "stopping", "stopped", "expired", "failed", "terminating", "terminated"];
const BUSY = ["provisioning", "starting", "resetting", "stopping", "terminating"];

function LabRow({ lab }: { lab: Schema["LabAdminOut"] }) {
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const [logs, setLogs] = useState(false);
  const terminate = async () => {
    await run(() => ok(api.POST("/api/v1/admin/labs/{lab_id}/terminate", { params: { path: { lab_id: lab.id } } })), { done: "Lab terminated", refresh: ["/admin/labs", "/health/lab", "/labs"] });
    setAsking(false);
  };
  return (
    <tr>
      <Cell><strong className="block">{lab.challenge_title ?? "Deleted challenge"}</strong><span className="font-mono text-muted">{lab.container_name ?? lab.id.slice(0, 8)}</span></Cell>
      <Cell><span className="block">{lab.user_display_name ?? "No name"}</span><span className="text-muted">{lab.user_email}</span></Cell>
      <Cell><LabStatus status={lab.status} />{lab.error_message ? <p className="mt-1 max-w-72 text-xs whitespace-normal text-bad">{lab.error_message}</p> : null}</Cell>
      <Cell className="whitespace-nowrap">{moment(lab.created_at)}</Cell>
      <Cell className="whitespace-nowrap">{moment(lab.expires_at)}</Cell>
      <Cell>
        <span className="flex justify-end gap-2">
          <Button size="sm" onClick={() => setLogs(true)}>Logs</Button>
          {lab.status === "terminated" || BUSY.includes(lab.status) ? null : <Button size="sm" variant="danger" disabled={busy} onClick={() => setAsking(true)}>Terminate</Button>}
        </span>
        <Confirm open={asking} onOpenChange={setAsking} title="Terminate this lab?" action="Terminate lab" busy={busy} onConfirm={() => void terminate()}>
          The machine of {lab.user_display_name ?? "this person"} is stopped and deleted with everything on it.
        </Confirm>
        {logs ? <LabLogs labId={lab.id} title={lab.challenge_title ?? "Lab"} onClose={() => setLogs(false)} /> : null}
      </Cell>
    </tr>
  );
}

export function ManageLabs() {
  const [status, setStatus] = useState("");
  const [page, setPage] = useState(0);
  const labs = useApi("/api/v1/admin/labs", { query: { status_filter: status || undefined, limit: PAGE, offset: page * PAGE } }, { keepPreviousData: true, refreshInterval: 15_000 });
  const health = useApi("/api/v1/health/lab", undefined, { refreshInterval: 30_000 });
  return (
    <>
      <PageHeader title="All labs" actions={
        <Select aria-label="State" value={status} onChange={(event) => { setStatus(event.target.value); setPage(0); }} className="w-52">
          <option value="">All states</option>{LAB_STATES.map((state) => <option key={state} value={state}>{words(state)}</option>)}
        </Select>
      }>This list refreshes every 15 seconds.</PageHeader>
      <Load from={health} skeleton={null}>
        {(data) => (
          <div className="mb-6">
            {data.docker.reachable ? null : (
              <p role="alert" className="mb-4 flex items-start gap-3 rounded-md border border-bad bg-bad-soft px-4 py-3"><CircleAlert aria-hidden className="mt-0.5 size-5 shrink-0 text-bad" />The lab host does not answer. New labs cannot start until it is back.</p>
            )}
            <Figures items={[
              { label: "Lab host", value: data.docker.reachable ? "Online" : "Offline" }, { label: "Running", value: number(data.labs.running) },
              { label: "Starting", value: number(data.labs.provisioning) }, { label: "Labs so far", value: number(data.labs.total) },
            ]} />
          </div>
        )}
      </Load>
      <Load from={labs}>
        {({ items, total }) => items.length === 0 ? <Empty title={status ? "No lab is in this state" : "No labs yet"} /> : (
          <>
            <p className="mb-2 text-sm text-muted">{count(total, "lab")}</p>
            <Table label="Labs">
              <Head columns={["Lab", "Person", "State", "Started", "Ends", { label: "Actions", hidden: true }]} />
              <tbody>{items.map((lab) => <LabRow key={lab.id} lab={lab} />)}</tbody>
            </Table>
            <Pager page={page} size={PAGE} got={items.length} onPage={setPage} />
          </>
        )}
      </Load>
    </>
  );
}

function PersonRow({ person }: { person: Schema["AdminUserOut"] }) {
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const can = useCan();
  const me = usePerson();
  const set = async (is_active: boolean) => {
    await run(() => ok(api.PATCH("/api/v1/users/{user_id}", { params: { path: { user_id: person.id } }, body: { is_active } })), { done: is_active ? "Account active again" : "Account suspended", refresh: ["/users"] });
    setAsking(false);
  };
  const name = person.display_name ?? person.email ?? "this person";
  return (
    <tr>
      <Cell><strong className="block">{person.display_name ?? "No name"}</strong><span className="text-muted">{person.email}</span></Cell>
      <Cell>{person.roles.map(words).join(", ") || "–"}</Cell>
      <Cell><Tag tone={person.is_active ? "good" : "bad"}>{person.is_active ? "Active" : "Suspended"}</Tag></Cell>
      <Cell right>{number(person.points)}</Cell>
      <Cell right>{number(person.solved_count)}</Cell>
      <Cell className="whitespace-nowrap">{day(person.created_at)}</Cell>
      <Cell className="text-right">
        {!can("user.manage") || person.id === me.id ? null : person.is_active
          ? <Button size="sm" disabled={busy} aria-label={`Suspend ${name}`} onClick={() => setAsking(true)}>Suspend</Button>
          : <Button size="sm" disabled={busy} aria-label={`Activate ${name}`} onClick={() => void set(true)}>Activate</Button>}
        <Confirm open={asking} onOpenChange={setAsking} title={`Suspend ${name}?`} action="Suspend account" busy={busy} onConfirm={() => void set(false)}>
          They lose access at once, also where they are signed in now. Points and results stay. You can activate the account again.
        </Confirm>
      </Cell>
    </tr>
  );
}

export function ManagePeople() {
  const [role, setRole] = useState("");
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const q = useDelayed(query.trim());
  const people = useApi("/api/v1/users", { query: { role: role || undefined, q: q || undefined, limit: PAGE, offset: page * PAGE } }, { keepPreviousData: true });
  return (
    <>
      <PageHeader title="People">Roles come from Keycloak and change there. A person appears here after the first sign-in.</PageHeader>
      <div role="search" className="mb-4 flex flex-wrap gap-3">
        <Input type="search" aria-label="Search by name or email" placeholder="Name or email" value={query} onChange={(event) => { setQuery(event.target.value); setPage(0); }} className="max-w-sm" />
        <Select aria-label="Role" value={role} onChange={(event) => { setRole(event.target.value); setPage(0); }} className="w-52">
          <option value="">All roles</option>
          {["student", "faculty", "competition_organizer", "lab_admin", "researcher", "sysadmin"].map((name) => <option key={name} value={name}>{words(name)}</option>)}
        </Select>
      </div>
      <Load from={people} empty={<Empty title="Nobody matches">Try another name or role.</Empty>}>
        {(items) => (
          <>
            <Table label="People">
              <Head columns={["Name", "Roles", "Account", { label: "Points", right: true }, { label: "Solved", right: true }, "Since", { label: "Actions", hidden: true }]} />
              <tbody>{items.map((person) => <PersonRow key={person.id} person={person} />)}</tbody>
            </Table>
            <Pager page={page} size={PAGE} got={items.length} onPage={setPage} />
          </>
        )}
      </Load>
    </>
  );
}

/** Written by the API and the worker. The search needs the exact name. */
const EVENTS = [
  "auth.logout", "badge.create", "badge.delete", "badge.grant", "badge.update", "challenge.create", "challenge.delete", "challenge.publish", "challenge.reset", "challenge.reset_admin", "challenge.update",
  "competition.auto_transition", "competition.challenge_add", "competition.challenge_remove", "competition.create", "competition.freeze", "competition.register",
  "competition.transition", "competition.unfreeze", "competition.unregister", "competition.update", "hint.reveal", "lab.expire", "lab.expire_auto", "lab.extend", "lab.launch",
  "lab.launch_queued", "lab.provisioning_timeout", "lab.reset", "lab.stop", "lab.terminate", "learning_path.create", "learning_path.step_add", "research.dataset.create",
  "research.dataset.delete", "research.dataset.download", "research.experiment.create", "research.experiment.delete", "research.experiment.update", "skill.create", "skill.update",
  "submission.attempt", "submission.solve", "team.create", "team.join", "template.create", "template.delete", "template.update", "template.version.create",
  "user.activate", "user.roles", "user.suspend", "vpn.peer_create", "vpn.peer_expire", "vpn.peer_revoke",
];

export function AuditLog() {
  const [event, setEvent] = useState("");
  const [page, setPage] = useState(0);
  const log = useApi("/api/v1/audit/logs", { query: { event: event || undefined, limit: PAGE, offset: page * PAGE } }, { keepPreviousData: true });
  return (
    <>
      <PageHeader title="Audit log" actions={
        <Select aria-label="Event" value={event} onChange={(change) => { setEvent(change.target.value); setPage(0); }} className="w-64">
          <option value="">All events</option>{EVENTS.map((name) => <option key={name}>{name}</option>)}
        </Select>
      }>Who changed what, newest first. Entries cannot be edited.</PageHeader>
      <Load from={log} empty={<Empty title="No entries">Nothing of this kind has happened yet.</Empty>}>
        {(items) => (
          <>
            <Table label="Audit log">
              <Head columns={["Time", "Event", "Person", "Object", "Details"]} />
              <tbody>
                {items.map((entry) => (
                  <tr key={entry.id}>
                    <Cell className="whitespace-nowrap">{moment(entry.created_at)}</Cell>
                    <Cell className="font-mono whitespace-nowrap">{entry.event}</Cell>
                    <Cell className="whitespace-nowrap">{entry.display_name ?? (entry.user_id ? "No name" : "System")}<span className="block font-mono text-xs text-muted">{entry.ip_address}</span></Cell>
                    <Cell className="max-w-44 truncate font-mono" title={entry.target_id ?? undefined}>{entry.target_id ?? "–"}</Cell>
                    <Cell className="max-w-80 min-w-52 font-mono text-xs break-all">{entry.details ? JSON.stringify(entry.details) : "–"}</Cell>
                  </tr>
                ))}
              </tbody>
            </Table>
            <Pager page={page} size={PAGE} got={items.length} onPage={setPage} />
          </>
        )}
      </Load>
    </>
  );
}
