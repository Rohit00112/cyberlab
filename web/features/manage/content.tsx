"use client";
import { useState } from "react";
import { Trash2 } from "lucide-react";
import { Button, LinkButton } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Checkbox, Field, FormError, Input, Select, Textarea } from "@/components/ui/field";
import { PageHeader, Section } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { Tag } from "@/components/ui/tag";
import { BadgeIcon, requirement } from "@/features/learning/badge-icon";
import { AnnouncementList } from "@/features/notifications/announcements-page";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { CATEGORIES } from "@/lib/categories";
import { formOf } from "@/lib/form";
import { slugify } from "@/lib/format";

const columns = "grid gap-10 lg:grid-cols-[21rem_minmax(0,1fr)]";

export function ManageAnnouncements() {
  const list = useApi("/api/v1/announcements", { query: { limit: 50 } });
  const competitions = useApi("/api/v1/competitions");
  const { busy, error, run } = useAction();
  return (
    <>
      <PageHeader title="Announce">Everybody who is signed in gets a notification at once.</PageHeader>
      <div className={columns}>
        <form className="grid content-start gap-5" onSubmit={async (event) => {
          const form = formOf(event);
          const body = { title: form.text("title"), body: form.text("body"), target: form.text("target") };
          if (await run(() => ok(api.POST("/api/v1/announcements", { body })), { inline: true, done: "Announcement published", refresh: ["/announcements", "/notifications"] })) form.element.reset();
        }}>
          <Field label="Title"><Input name="title" required maxLength={200} /></Field>
          <Field label="Text"><Textarea name="body" rows={6} required /></Field>
          <Field label="About" hint="A label for readers. Everybody can read every announcement.">
            <Select name="target">
              <option value="all">The whole range</option>
              {competitions.data?.map(({ slug, title }) => <option key={slug} value={`competition:${slug}`}>{title}</option>)}
            </Select>
          </Field>
          <FormError>{error}</FormError>
          <Button type="submit" variant="primary" busy={busy} className="w-fit">Publish announcement</Button>
        </form>
        <Section title="Published" className="mt-0">
          <Load from={list} empty={<Empty title="Nothing published yet" />}>{(items) => <AnnouncementList items={items} />}</Load>
        </Section>
      </div>
    </>
  );
}

function PathSteps({ path }: { path: Schema["LearningPathSummary"] }) {
  const detail = useApi("/api/v1/paths/{path_id}", { path: { path_id: path.id } });
  const challenges = useApi("/api/v1/challenges", { query: { status: "published", limit: 200 } });
  const { busy, run } = useAction();
  const steps = detail.data?.steps ?? [];
  const used = new Set(steps.map((step) => step.challenge_id));
  const last = Math.max(0, ...steps.map((step) => step.step_order));
  return (
    <li className="px-5 py-5">
      <div className="flex flex-wrap items-center gap-3">
        <h3 className="text-lg">{path.title}</h3>
        <Tag tone={path.is_published ? "good" : "warn"}>{path.is_published ? "Published" : "Draft"}</Tag>
        <LinkButton size="sm" variant="quiet" className="ml-auto" href={`/paths/${path.id}`}>Open its page</LinkButton>
      </div>
      {path.description ? <p className="mt-1 text-muted">{path.description}</p> : null}
      <ol className="mt-3 grid gap-1">
        {steps.map((step) => <li key={step.challenge_id} className="flex gap-3"><span className="nums w-6 text-right text-muted">{step.step_order}</span>{step.title}</li>)}
      </ol>
      <form className="mt-4 flex flex-wrap items-end gap-3" onSubmit={async (event) => {
        const form = formOf(event);
        const body = { challenge_id: form.text("challenge_id"), step_order: form.number("step_order") ?? last + 1 };
        if (await run(() => ok(api.POST("/api/v1/paths/{path_id}/steps", { params: { path: { path_id: path.id } }, body })), { done: "Challenge added", refresh: ["/paths"] })) form.element.reset();
      }}>
        <Field label="Add a challenge" className="w-full sm:w-72">
          <Select name="challenge_id" required defaultValue="">
            <option value="" disabled>Choose one</option>
            {challenges.data?.filter(({ id }) => !used.has(id)).map(({ id, title }) => <option key={id} value={id}>{title}</option>)}
          </Select>
        </Field>
        <Field label="Position" className="w-24"><Input key={last} type="number" name="step_order" min={1} defaultValue={last + 1} required /></Field>
        <Button type="submit" busy={busy}>Add</Button>
      </form>
    </li>
  );
}

/** A name for people and the short name for the address, which follows it until somebody changes it. */
function TitleAndSlug({ max = 120 }: { max?: number }) {
  const [title, setTitle] = useState("");
  const [slug, setSlug] = useState<string | null>(null);
  return (
    <>
      <Field label="Title"><Input name="title" value={title} onChange={(event) => setTitle(event.target.value)} required minLength={2} maxLength={200} /></Field>
      <Field label="Short name" hint="Small letters, digits and hyphens. It must be unique."><Input name="slug" className="font-mono" value={slug ?? slugify(title)} onChange={(event) => setSlug(event.target.value)} required minLength={2} maxLength={max} /></Field>
    </>
  );
}

export function ManagePaths() {
  const paths = useApi("/api/v1/admin/paths");
  const { busy, error, run } = useAction();
  const [made, setMade] = useState(0);
  return (
    <>
      <PageHeader title="Edit paths">A path is a fixed order of challenges. Each solved one opens the next.</PageHeader>
      <div className={columns}>
        <Section title="New path" className="mt-0">
          <form key={made} className="grid gap-5" onSubmit={async (event) => {
            const form = formOf(event);
            const body = { title: form.text("title"), slug: form.text("slug"), description: form.maybe("description"), is_published: form.checked("is_published") };
            if (await run(() => ok(api.POST("/api/v1/paths", { body })), { inline: true, done: "Path created", refresh: ["/admin/paths", "/paths"] })) setMade(made + 1);
          }}>
            <TitleAndSlug />
            <Field label="Description" optional><Textarea name="description" rows={3} /></Field>
            <Checkbox name="is_published" hint="Otherwise it stays a draft that only editors see.">Publish it at once</Checkbox>
            <FormError>{error}</FormError>
            <Button type="submit" variant="primary" busy={busy} className="w-fit">Create path</Button>
          </form>
        </Section>
        <Section title="Paths" className="mt-0">
          <Load from={paths} empty={<Empty title="No paths yet">Create the first one with the form.</Empty>}>
            {(items) => <ul className="panel divide-y divide-line">{items.map((path) => <PathSteps key={path.id} path={path} />)}</ul>}
          </Load>
        </Section>
      </div>
    </>
  );
}

const RULES = [
  { value: "first_solve", label: "First solved challenge" },
  { value: "solver_n", label: "Number of solved challenges", counts: "Challenges" },
  { value: "category_champion", label: "Solved challenges of one category", counts: "Challenges" },
  { value: "skill_score", label: "Score in a skill", counts: "Score" },
  { value: "lab_session", label: "First started lab" },
  { value: "ctf_participant", label: "Part in a competition" },
  { value: "ctf_winner", label: "Rank in a competition", counts: "Worst rank" },
];

function BadgeRow({ badge }: { badge: Schema["BadgeOut"] }) {
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const at = { params: { path: { badge_id: badge.id } } };
  const refresh = ["/badges", "/admin/badges"];
  const remove = async () => {
    await run(() => ok(api.DELETE("/api/v1/admin/badges/{badge_id}", at)), { done: "Badge deleted", refresh });
    setAsking(false);
  };
  return (
    <tr>
      <Cell><span className="flex items-center gap-3"><BadgeIcon badge={badge} locked={!badge.is_active} className="size-9 border-3" /><span><strong className="block">{badge.name}</strong><span className="font-mono text-muted">{badge.code}</span></span></span></Cell>
      <Cell>{requirement(badge)}</Cell>
      <Cell><Tag tone={badge.is_active ? "good" : "plain"}>{badge.is_active ? "Active" : "Off"}</Tag></Cell>
      <Cell>
        <span className="flex justify-end gap-2">
          <Button size="sm" disabled={busy} aria-label={`Turn ${badge.is_active ? "off" : "on"} ${badge.name}`} onClick={() => void run(() => ok(api.PATCH("/api/v1/admin/badges/{badge_id}", { ...at, body: { is_active: !badge.is_active } })), { refresh })}>{badge.is_active ? "Turn off" : "Turn on"}</Button>
          <Button size="sm" square variant="quiet" disabled={busy} aria-label={`Delete ${badge.name}`} onClick={() => setAsking(true)}><Trash2 aria-hidden /></Button>
        </span>
        <Confirm open={asking} onOpenChange={setAsking} title={`Delete “${badge.name}”?`} action="Delete badge" busy={busy} onConfirm={() => void remove()}>
          Everybody who earned it loses it. This cannot be undone. To stop giving it, turn it off.
        </Confirm>
      </Cell>
    </tr>
  );
}

export function ManageBadges() {
  const badges = useApi("/api/v1/admin/badges");
  const { busy, error, run } = useAction();
  const [rule, setRule] = useState("solver_n");
  const counts = RULES.find(({ value }) => value === rule)?.counts;
  return (
    <>
      <PageHeader title="Edit badges">The server gives a badge as soon as its rule is met.</PageHeader>
      <div className={columns}>
        <Section title="New badge" className="mt-0">
          <form className="grid gap-5" onSubmit={async (event) => {
            const form = formOf(event);
            const criteria: Record<string, unknown> = { code: rule };
            if (counts) criteria.value = form.number("value") ?? 1;
            if (rule === "category_champion") criteria.category = form.text("category");
            const body = { code: form.text("code"), name: form.text("name"), description: form.maybe("description"), icon: form.maybe("icon"), criteria, is_active: true };
            if (await run(() => ok(api.POST("/api/v1/admin/badges", { body })), { inline: true, done: "Badge created", refresh: ["/badges", "/admin/badges"] })) form.element.reset();
          }}>
            <Field label="Name"><Input name="name" required maxLength={120} /></Field>
            <Field label="Code" hint="Unique, for example solver_15."><Input name="code" className="font-mono" required maxLength={64} pattern="[a-z0-9_\-]+" title="Small letters, digits, _ and -" /></Field>
            <Field label="Description" optional><Textarea name="description" rows={2} /></Field>
            <Field label="Icon" optional hint="One emoji, for example 🏆."><Input name="icon" maxLength={16} className="w-24" /></Field>
            <Field label="Rule"><Select value={rule} onChange={(event) => setRule(event.target.value)}>{RULES.map(({ value, label }) => <option key={value} value={value}>{label}</option>)}</Select></Field>
            {rule === "category_champion" ? <Field label="Category"><Select name="category">{CATEGORIES.map(({ name }) => <option key={name}>{name}</option>)}</Select></Field> : null}
            {counts ? <Field label={counts}><Input key={rule} type="number" name="value" min={1} defaultValue={rule === "skill_score" ? 70 : 5} required className="w-28" /></Field> : null}
            <FormError>{error}</FormError>
            <Button type="submit" variant="primary" busy={busy} className="w-fit">Create badge</Button>
          </form>
        </Section>
        <Section title="Badges" className="mt-0">
          <Load from={badges} empty={<Empty title="No badges yet">Create one, or load the standard set with the command “cyberlab seed”.</Empty>}>
            {(items) => (
              <Table label="Badges">
                <Head columns={["Badge", "Rule", "State", { label: "Actions", hidden: true }]} />
                <tbody>{items.map((badge) => <BadgeRow key={badge.id} badge={badge} />)}</tbody>
              </Table>
            )}
          </Load>
        </Section>
      </div>
    </>
  );
}

const NEXT: Record<string, { action: string; label: string }[]> = {
  draft: [{ action: "submit_review", label: "Send to review" }],
  review: [{ action: "approve", label: "Approve" }, { action: "draft", label: "Back to draft" }],
  approved: [{ action: "publish", label: "Publish" }],
  published: [{ action: "archive", label: "Archive" }],
  archived: [{ action: "draft", label: "Back to draft" }],
};

function Template({ template }: { template: Schema["MachineTemplateOut"] }) {
  const { busy, run } = useAction();
  const [checked, setChecked] = useState<Schema["MachineTemplateValidationResult"] | null>(null);
  const [asking, setAsking] = useState(false);
  const at = { params: { path: { identifier: template.id } } };
  const refresh = ["/admin/templates", "/templates"];
  const remove = async () => {
    await run(() => ok(api.DELETE("/api/v1/admin/templates/{identifier}", at)), { done: "Template deleted", refresh });
    setAsking(false);
  };
  const validate = async () => setChecked((await run(() => ok(api.POST("/api/v1/admin/templates/{identifier}/validate", at)))) ?? null);
  return (
    <li className="grid gap-3 px-5 py-5">
      <div className="flex flex-wrap items-center gap-3">
        <h3 className="text-lg">{template.title}</h3>
        <Tag tone={template.status === "published" ? "good" : template.status === "archived" ? "plain" : "warn"}>{template.status === "review" ? "In review" : template.status.charAt(0).toUpperCase() + template.status.slice(1)}</Tag>
        <Tag>{template.latest_version ? `Version ${template.latest_version}` : "No version"}</Tag>
      </div>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        <dt className="text-muted">Short name</dt><dd className="font-mono break-all">{template.slug}</dd>
        <dt className="text-muted">Image</dt><dd className="font-mono break-all">{template.base_image}</dd>
        <dt className="text-muted">System</dt><dd>{template.os_type}, {template.architecture}</dd>
        <dt className="text-muted">Reachable</dt><dd>{EXPOSURE[template.exposure_policy] ?? template.exposure_policy}</dd>
      </dl>
      {checked ? (
        <div role="status" className="rounded-md bg-sunken px-3 py-2 text-sm">
          <p className="font-bold">{checked.is_valid ? "The template is complete." : "The template has mistakes."}</p>
          <ul className="list-disc pl-5">{[...checked.errors, ...checked.warnings].map((text) => <li key={text}>{text}</li>)}</ul>
        </div>
      ) : null}
      <div className="flex flex-wrap gap-2">
        <Button size="sm" disabled={busy} onClick={() => void validate()}>Check</Button>
        <Button size="sm" disabled={busy} onClick={() => void run(() => ok(api.POST("/api/v1/admin/templates/{identifier}/versions", { ...at, body: {} })), { done: "Version saved", refresh })}>Save a version</Button>
        {(NEXT[template.status] ?? []).map(({ action, label }) => (
          <Button key={action} size="sm" disabled={busy} onClick={() => void run(() => ok(api.POST("/api/v1/admin/templates/{identifier}/workflow", { ...at, body: { action } })), { done: "Status changed", refresh })}>{label}</Button>
        ))}
        <Button size="sm" variant="quiet" square disabled={busy} aria-label={`Delete ${template.title}`} onClick={() => setAsking(true)}><Trash2 aria-hidden /></Button>
      </div>
      <Confirm open={asking} onOpenChange={setAsking} title={`Delete “${template.title}”?`} action="Delete template" busy={busy} onConfirm={() => void remove()}>
        All its versions are deleted too. This cannot be undone. To stop using it, archive it.
      </Confirm>
    </li>
  );
}
const EXPOSURE: Record<string, string> = { vpn_only: "Only through the VPN", internal: "Only inside the lab network", restricted_public: "From the internet, with limits" };

export function ManageTemplates() {
  const templates = useApi("/api/v1/admin/templates", { query: { limit: 200 } });
  const { busy, error, run } = useAction();
  const [made, setMade] = useState(0);
  return (
    <>
      <PageHeader title="Machine templates">A template describes a lab machine. A saved version never changes, so labs stay the same.</PageHeader>
      <div className={columns}>
        <Section title="New template" className="mt-0">
          <form key={made} className="grid gap-5" onSubmit={async (event) => {
            const form = formOf(event);
            const body = {
              title: form.text("title"), slug: form.text("slug"), base_image: form.text("base_image"), description: form.text("description"),
              category: form.text("category"), os_type: form.text("os_type"), architecture: form.text("architecture"), exposure_policy: form.text("exposure_policy"),
            };
            if (await run(() => ok(api.POST("/api/v1/admin/templates", { body })), { inline: true, done: "Template created", refresh: ["/admin/templates"] })) setMade(made + 1);
          }}>
            <TitleAndSlug />
            <Field label="Image" hint="A container image or the path of a disk image."><Input name="base_image" className="font-mono" required maxLength={512} /></Field>
            <Field label="Description" optional><Textarea name="description" rows={2} /></Field>
            <Field label="Category"><Input name="category" defaultValue="general" required maxLength={60} /></Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label="System"><Select name="os_type"><option value="linux">Linux</option><option value="windows">Windows</option><option value="freebsd">FreeBSD</option><option value="custom">Other</option></Select></Field>
              <Field label="Processor"><Select name="architecture"><option>x86_64</option><option>arm64</option></Select></Field>
            </div>
            <Field label="Reachable"><Select name="exposure_policy">{Object.entries(EXPOSURE).map(([value, label]) => <option key={value} value={value}>{label}</option>)}</Select></Field>
            <FormError>{error}</FormError>
            <Button type="submit" variant="primary" busy={busy} className="w-fit">Create template</Button>
          </form>
        </Section>
        <Section title="Templates" className="mt-0">
          <Load from={templates} empty={<Empty title="No templates yet">Create the first one with the form.</Empty>}>
            {(items) => <ul className="panel divide-y divide-line">{items.map((template) => <Template key={template.id} template={template} />)}</ul>}
          </Load>
        </Section>
      </div>
    </>
  );
}
