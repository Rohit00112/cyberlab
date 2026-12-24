"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { Button, LinkButton } from "@/components/ui/button";
import { Choices } from "@/components/ui/choices";
import { Confirm } from "@/components/ui/dialog";
import { Checkbox, Field, FormError, Input, Select, Textarea } from "@/components/ui/field";
import { PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { Category, Difficulty, Tag } from "@/components/ui/tag";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { useCan } from "@/lib/auth/session";
import { CATEGORIES } from "@/lib/categories";
import { formOf } from "@/lib/form";
import { count, number, words } from "@/lib/format";

type Challenge = Schema["ChallengeOut"];
const at = (challenge_id: string) => ({ params: { path: { challenge_id } } });
const back = { href: "/admin/challenges", label: "Edit challenges" };

export const Status = ({ status }: { status: string }) => <Tag tone={status === "published" ? "good" : status === "archived" ? "plain" : "warn"}>{words(status)}</Tag>;

/** Moves between draft, published and archived. Publishing needs a flag, which the API checks. */
function useStatus(challenge: Challenge) {
  const { busy, run } = useAction();
  const change = (status: "draft" | "published" | "archived") =>
    run(() => ok(status === "published" ? api.POST("/api/v1/challenges/{challenge_id}/publish", at(challenge.id)) : api.PATCH("/api/v1/challenges/{challenge_id}", { ...at(challenge.id), body: { status } })), {
      done: { draft: "The challenge is a draft again", published: "Challenge published", archived: "Challenge archived" }[status], refresh: ["/challenges"],
    });
  return { busy, change };
}

function StatusActions({ challenge }: { challenge: Challenge }) {
  const { busy, change } = useStatus(challenge);
  const can = useCan();
  if (!can("challenge.publish")) return null;
  return (
    <>
      {challenge.status === "archived" ? null : <Button disabled={busy} onClick={() => void change("archived")}>Archive</Button>}
      {challenge.status === "draft" ? null : <Button disabled={busy} onClick={() => void change("draft")}>{challenge.status === "published" ? "Unpublish" : "Back to draft"}</Button>}
      {challenge.status === "published" ? null : <Button variant="primary" disabled={busy} onClick={() => void change("published")}>Publish</Button>}
    </>
  );
}

function Row({ challenge }: { challenge: Challenge }) {
  const { busy: removing, run } = useAction();
  const { busy: changing, change } = useStatus(challenge);
  const busy = removing || changing;
  const can = useCan();
  const [asking, setAsking] = useState(false);
  const published = challenge.status === "published";
  const remove = async () => {
    await run(() => ok(api.DELETE("/api/v1/challenges/{challenge_id}", at(challenge.id))), { done: "Challenge deleted", refresh: ["/challenges"] });
    setAsking(false);
  };
  return (
    <tr>
      <Cell className="min-w-56"><Link className="link font-bold" href={`/admin/challenges/${challenge.id}/edit`}>{challenge.title}</Link></Cell>
      <Cell><Category name={challenge.category} className="whitespace-nowrap" /></Cell>
      <Cell><Difficulty level={challenge.difficulty} /></Cell>
      <Cell right>{number(challenge.points)}</Cell>
      <Cell><span className="flex flex-wrap items-center gap-1.5"><Status status={challenge.status} />{challenge.allow_reset ? <Tag tone="info">Resettable</Tag> : null}</span></Cell>
      <Cell>
        <span className="flex justify-end gap-2">
          {can("challenge.publish") ? <Button size="sm" disabled={busy} onClick={() => void change(published ? "draft" : "published")} aria-label={`${published ? "Unpublish" : "Publish"} ${challenge.title}`}>{published ? "Unpublish" : "Publish"}</Button> : null}
          <Button size="sm" square variant="quiet" disabled={busy} onClick={() => setAsking(true)} aria-label={`Delete ${challenge.title}`}><Trash2 aria-hidden /></Button>
        </span>
        <Confirm open={asking} onOpenChange={setAsking} title={`Delete “${challenge.title}”?`} action="Delete challenge" busy={busy} onConfirm={() => void remove()}>
          All submissions, points and labs of this challenge are deleted with it. This cannot be undone. To hide it only, unpublish it.
        </Confirm>
      </Cell>
    </tr>
  );
}

export function ManageChallenges() {
  const [status, setStatus] = useState<"" | "draft" | "published" | "archived">("");
  const list = useApi("/api/v1/challenges", { query: { status: status || undefined, limit: 200 } }, { keepPreviousData: true });
  const can = useCan();
  return (
    <>
      <PageHeader title="Edit challenges" actions={can("challenge.create") ? <LinkButton variant="primary" href="/admin/challenges/new">New challenge</LinkButton> : null} />
      <Choices className="mb-4" label="Status" value={status} onChange={setStatus} options={[{ value: "", label: "All" }, { value: "draft", label: "Drafts" }, { value: "published", label: "Published" }, { value: "archived", label: "Archived" }]} />
      <Load from={list} empty={<Empty title="No challenges here">Create one, or load the catalogue with the command “cyberlab seed”.</Empty>}>
        {(items) => (
          <>
            <p className="mb-2 text-sm text-muted">{count(items.length, "challenge")}</p>
            <Table label="Challenges">
              <Head columns={["Title", "Category", "Level", { label: "Points", right: true }, "Status", { label: "Actions", hidden: true }]} />
              <tbody>{items.map((challenge) => <Row key={challenge.id} challenge={challenge} />)}</tbody>
            </Table>
          </>
        )}
      </Load>
    </>
  );
}

function HintFields({ initial }: { initial: string[] }) {
  const [hints, setHints] = useState(() => initial.map((text, key) => ({ key, text })));
  const [next, setNext] = useState(initial.length);
  return (
    <div className="grid gap-3">
      {hints.length === 0 ? <p className="text-muted">No hints.</p> : null}
      {hints.map(({ key, text }, index) => (
        <div key={key} className="flex items-start gap-2">
          <Field label={`Hint ${index + 1}`} className="flex-1"><Textarea name="hint" rows={2} defaultValue={text} /></Field>
          <Button square variant="quiet" className="mt-6.5" aria-label={`Delete hint ${index + 1}`} onClick={() => setHints(hints.filter((hint) => hint.key !== key))}><Trash2 aria-hidden /></Button>
        </div>
      ))}
      <Button size="sm" className="w-fit" onClick={() => { setHints([...hints, { key: next, text: "" }]); setNext(next + 1); }}><Plus aria-hidden />Add a hint</Button>
    </div>
  );
}

function TemplatePicker({
  templates,
  templateId,
  onTemplateChange,
  versionId,
  onVersionChange,
  initialVersionId,
}: {
  templates: Schema["MachineTemplateOut"][];
  templateId: string;
  onTemplateChange: (id: string) => void;
  versionId: string;
  onVersionChange: (id: string) => void;
  initialVersionId: string;
}) {
  const versions = useApi(
    templateId ? "/api/v1/admin/templates/{identifier}/versions" : null,
    { path: { identifier: templateId } },
  );
  const items = versions.data ?? [];
  const activeVersion = templateId
    ? items.some((v) => v.id === versionId)
      ? versionId
      : (items[0]?.id ?? "")
    : versionId;
  return (
    <>
      <Field label="Machine template" optional hint="A selected template version overrides the custom image below." className="sm:col-span-2">
        <Select
          value={templateId}
          onChange={(event) => {
            const next = event.target.value;
            onTemplateChange(next);
            if (!next) onVersionChange("");
          }}
        >
          <option value="">{initialVersionId && versionId === initialVersionId ? `Keep current (${initialVersionId.slice(0, 8)})` : "None (custom image)"}</option>
          {templates.map((t) => (
            <option key={t.id} value={t.id}>
              {t.title} ({t.slug})
            </option>
          ))}
        </Select>
      </Field>
      {templateId ? (
        <Field label="Version" className="sm:col-span-1">
          <Select value={activeVersion} onChange={(event) => onVersionChange(event.target.value)}>
            {items.length === 0 ? <option value="">No saved versions</option> : null}
            {items.map((v) => (
              <option key={v.id} value={v.id}>
                v{v.version} ({v.status})
              </option>
            ))}
          </Select>
        </Field>
      ) : initialVersionId && versionId === initialVersionId ? (
        <div className="flex items-end pb-1">
          <Button size="sm" variant="quiet" onClick={() => onVersionChange("")}>
            Clear template
          </Button>
        </div>
      ) : null}
    </>
  );
}

function ChallengeForm({ challenge, onSaved }: { challenge?: Challenge; onSaved: (saved: Challenge) => void }) {
  const { busy, error, run } = useAction();
  const [environment, setEnvironment] = useState(challenge?.environment_type ?? "none");
  const initialVersionId = challenge?.template_version_id ?? "";
  const [templateId, setTemplateId] = useState("");
  const [versionId, setVersionId] = useState(initialVersionId);
  const templates = useApi(environment === "docker" ? "/api/v1/admin/templates" : null, { query: { limit: 200 } });
  const selectedVersions = useApi(
    environment === "docker" && templateId ? "/api/v1/admin/templates/{identifier}/versions" : null,
    { path: { identifier: templateId } },
  );
  const effectiveVersionId = templateId
    ? selectedVersions.data?.some((v) => v.id === versionId)
      ? versionId
      : (selectedVersions.data?.[0]?.id ?? "")
    : versionId;
  const lab = (challenge?.lab_config ?? {}) as Record<string, unknown>;
  const category = challenge?.category ?? CATEGORIES[0].name;
  return (
    <form className="grid max-w-3xl gap-10" onSubmit={async (event) => {
      const form = formOf(event);
      const hints = new FormData(form.element).getAll("hint").map((hint) => String(hint).trim()).filter(Boolean);
      const config: Record<string, unknown> = { ...lab };
      for (const [name, value] of [["image", form.maybe("image")], ["expiry_minutes", form.number("expiry_minutes")], ["max_instances", form.number("max_instances")]] as const) {
        if (value === null) delete config[name];
        else config[name] = value;
      }
      const flag = form.maybe("flag");
      const body = {
        title: form.text("title"), description: form.text("description"), instructions: form.maybe("instructions"),
        category: form.text("category"), difficulty: form.text("difficulty"),
        points: form.number("points") ?? 0, estimated_minutes: form.number("estimated_minutes"),
        skills: form.list("skills"), prerequisites: form.text("prerequisites").split("\n").map((line) => line.trim()).filter(Boolean),
        hints, hint_penalty: form.number("hint_penalty") ?? 0, flag_format: form.maybe("flag_format"),
        environment_type: environment,
        template_version_id: environment === "docker" ? (effectiveVersionId || null) : null,
        lab_config: environment === "docker" && Object.keys(config).length > 0 ? config : null,
        allow_reset: form.checked("allow_reset"),
        ...(flag ? { flag } : {}),
      };
      const saved = await run(
        () => challenge ? ok(api.PATCH("/api/v1/challenges/{challenge_id}", { ...at(challenge.id), body })) : ok(api.POST("/api/v1/challenges", { body })),
        { inline: true, done: challenge ? "Changes saved" : "Challenge created", refresh: ["/challenges"] },
      );
      if (saved) onSaved(saved);
    }}>
      <Section title="What people see">
        <div className="grid gap-5 sm:grid-cols-3">
          <Field label="Title" className="sm:col-span-3"><Input name="title" defaultValue={challenge?.title} required maxLength={200} /></Field>
          <Field label="Category"><Select name="category" defaultValue={category}>{CATEGORIES.map(({ name }) => <option key={name}>{name}</option>)}</Select></Field>
          <Field label="Level">
            <Select name="difficulty" defaultValue={challenge?.difficulty ?? "beginner"}>{["beginner", "intermediate", "advanced"].map((level) => <option key={level} value={level}>{words(level)}</option>)}</Select>
          </Field>
          <Field label="Takes about (minutes)" optional><Input type="number" name="estimated_minutes" min={1} defaultValue={challenge?.estimated_minutes ?? ""} /></Field>
          <Field label="Description" hint="One or two sentences for the catalogue." className="sm:col-span-3"><Textarea name="description" rows={2} defaultValue={challenge?.description} required /></Field>
          <Field label="Instructions" optional className="sm:col-span-3"><Textarea name="instructions" rows={8} defaultValue={challenge?.instructions ?? ""} /></Field>
          <Field label="Skills" optional hint="Separated by commas." className="sm:col-span-3"><Input name="skills" defaultValue={challenge?.skills.join(", ")} /></Field>
          <Field label="Know this first" optional hint="One per line." className="sm:col-span-3"><Textarea name="prerequisites" rows={3} defaultValue={challenge?.prerequisites.join("\n")} /></Field>
        </div>
      </Section>
      <Section title="Flag and points">
        <div className="grid gap-5 sm:grid-cols-3">
          <Field label="Flag" optional={Boolean(challenge)} hint={challenge ? "Leave empty to keep the present flag. It cannot be shown." : environment === "docker" ? "Labs get their own flag for each session." : "Stored only as a hash."} className="sm:col-span-2">
            <Input name="flag" className="font-mono" autoComplete="off" spellCheck={false} />
          </Field>
          <Field label="Points"><Input type="number" name="points" min={0} defaultValue={challenge?.points ?? 100} required /></Field>
          <Field label="Format shown to people" optional className="sm:col-span-2"><Input name="flag_format" className="font-mono" placeholder="RW{...}" maxLength={120} defaultValue={challenge?.flag_format ?? ""} /></Field>
          <Field label="Points lost per hint"><Input type="number" name="hint_penalty" min={0} defaultValue={challenge?.hint_penalty ?? 0} /></Field>
          <Checkbox
            name="allow_reset"
            defaultChecked={challenge?.allow_reset ?? false}
            hint="When enabled, learners who solved this challenge can reset their own progress and solve it again."
            className="sm:col-span-3"
          >
            Allow learners to reset after solving
          </Checkbox>
        </div>
        <h3 className="mt-6 mb-3">Hints</h3>
        <HintFields initial={challenge?.hints ?? []} />
      </Section>
      <Section title="Lab">
        <div className="grid gap-5 sm:grid-cols-3">
          <Field label="Environment" className="sm:col-span-3 sm:max-w-sm">
            <Select value={environment} onChange={(event) => setEnvironment(event.target.value)}>
              <option value="none">None</option><option value="static">Static files</option><option value="docker">A machine for each person</option>
            </Select>
          </Field>
          {environment === "docker" ? (
            <>
              <TemplatePicker
                templates={templates.data ?? []}
                templateId={templateId}
                onTemplateChange={setTemplateId}
                versionId={versionId}
                onVersionChange={setVersionId}
                initialVersionId={initialVersionId}
              />
              <Field label="Image" optional hint="Empty: the default image of the server." className="sm:col-span-3"><Input name="image" className="font-mono" defaultValue={String(lab.image ?? "")} /></Field>
              <Field label="Runs for (minutes)" optional hint="The server keeps it between its default and its maximum."><Input type="number" name="expiry_minutes" min={1} defaultValue={String(lab.expiry_minutes ?? "")} /></Field>
              <Field label="Labs per person" optional hint="Running at the same time."><Input type="number" name="max_instances" min={1} defaultValue={String(lab.max_instances ?? "")} /></Field>
            </>
          ) : null}
        </div>
      </Section>
      <div className="grid gap-4">
        <FormError>{error}</FormError>
        <div className="flex gap-2">
          <Button type="submit" variant="primary" busy={busy}>{challenge ? "Save changes" : "Create challenge"}</Button>
          <LinkButton href="/admin/challenges">Cancel</LinkButton>
        </div>
      </div>
    </form>
  );
}

export function NewChallenge() {
  const router = useRouter();
  return (
    <>
      <PageHeader back={back} title="New challenge">It starts as a draft. Publish it on the next page.</PageHeader>
      <ChallengeForm onSaved={({ id }) => router.push(`/admin/challenges/${id}/edit`)} />
    </>
  );
}

function AdminResetSection({ challenge }: { challenge: Challenge }) {
  const can = useCan();
  const { busy, run } = useAction();
  const [userId, setUserId] = useState("");
  const [asking, setAsking] = useState(false);
  const users = useApi(can("user.view") ? "/api/v1/users" : null, { query: { limit: 200 } });
  const selected = users.data?.find((u) => u.id === userId);
  const targetLabel = selected ? (selected.display_name ?? selected.email ?? selected.id) : "all learners";
  const reset = async () => {
    await run(
      () => ok(api.POST("/api/v1/admin/challenges/{challenge_id}/reset", {
        ...at(challenge.id),
        body: { user_id: userId || null },
      })),
      {
        done: `Progress reset for ${targetLabel}`,
        refresh: ["/challenges", "/submissions", "/labs", "/admin/labs"],
      },
    );
    setAsking(false);
  };
  return (
    <Section
      title="Reset learner progress"
      note="Clears submissions, revealed hints, and points earned on this challenge, and closes active labs. Works even when self-reset is turned off."
      className="max-w-3xl border-t border-line pt-8"
    >
      <div className="flex flex-wrap items-end gap-3">
        {can("user.view") ? (
          <Field label="Learner" className="w-72">
            <Select value={userId} onChange={(event) => setUserId(event.target.value)}>
              <option value="">All learners</option>
              {(users.data ?? []).map((person) => (
                <option key={person.id} value={person.id}>
                  {person.display_name ?? person.email ?? person.id}
                </option>
              ))}
            </Select>
          </Field>
        ) : null}
        <Button variant="danger" disabled={busy} onClick={() => setAsking(true)}>
          Reset progress
        </Button>
      </div>
      <Confirm
        open={asking}
        onOpenChange={setAsking}
        title={`Reset progress for ${targetLabel}?`}
        action="Reset progress"
        busy={busy}
        onConfirm={() => void reset()}
      >
        All submissions, revealed hints, and points earned on “{challenge.title}” for {targetLabel} are deleted, and any active labs for this challenge are closed. This cannot be undone.
      </Confirm>
    </Section>
  );
}

export function EditChallenge({ id }: { id: string }) {
  const router = useRouter();
  const challenge = useApi("/api/v1/challenges/{challenge_id}", { path: { challenge_id: id } });
  return (
    <>
      <Load from={challenge} skeleton={<div className="grid gap-4"><Skeleton className="h-9 w-72" /><Skeleton className="h-96" /></div>}>
        {(data) => (
          <>
            <PageHeader back={back} title={data.title} actions={<><Status status={data.status} /><LinkButton href={`/challenges/${id}`}>Open its page</LinkButton><StatusActions challenge={data} /></>}>Version {data.version}</PageHeader>
            <ChallengeForm key={data.version} challenge={data} onSaved={() => router.push("/admin/challenges")} />
            <AdminResetSection challenge={data} />
          </>
        )}
      </Load>
    </>
  );
}
