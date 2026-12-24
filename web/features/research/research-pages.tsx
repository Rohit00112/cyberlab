"use client";
import Link from "next/link";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Field, FormError, Input, Select, Textarea } from "@/components/ui/field";
import { Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { Tag } from "@/components/ui/tag";
import { download } from "@/features/labs/vpn";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { formOf } from "@/lib/form";
import { day, duration, moment, number, percent, slugify, words } from "@/lib/format";
import { useNow } from "@/lib/use-now";

const back = { href: "/research", label: "Research" };
const columns = "grid gap-10 lg:grid-cols-[21rem_minmax(0,1fr)]";
const TOOLS = [
  { href: "/research/insights", title: "Insights", text: "Learning, engagement, the quality of challenges and of recommendations." },
  { href: "/research/graph", title: "Knowledge graph", text: "How categories, challenges and skills hang together." },
  { href: "/research/datasets", title: "Datasets", text: "Exports for your own analysis. People appear under a pseudonym." },
  { href: "/research/experiments", title: "Experiments", text: "A register of models that you train outside the range." },
];

export function ResearchPage() {
  const metrics = useApi("/api/v1/research/metrics");
  return (
    <>
      <PageHeader title="Research">Data about learning on the range, without names.</PageHeader>
      <Load from={metrics} skeleton={<Skeleton className="h-20" />}>
        {({ learning, engagement, recommendations }) => (
          <Figures items={[
            { label: "People with a skill score", value: number(learning.assessed_users) }, { label: "Active this week", value: number(engagement.weekly_active_users) },
            { label: "Challenges recommended", value: number(recommendations.served) }, { label: "Attempted challenges solved", value: percent(learning.completion_rate) },
          ]} />
        )}
      </Load>
      <ul className="panel mt-8 divide-y divide-line">
        {TOOLS.map(({ href, title, text }) => (
          <li key={href} className="relative px-5 py-4 hover:bg-ground"><h2><Link href={href} className="after:absolute after:inset-0">{title}</Link></h2><p className="text-muted">{text}</p></li>
        ))}
      </ul>
    </>
  );
}

export function InsightsPage() {
  const metrics = useApi("/api/v1/research/metrics");
  return (
    <>
      <PageHeader back={back} title="Insights">{metrics.data ? `Calculated ${moment(metrics.data.generated_at)}.` : null}</PageHeader>
      <Load from={metrics} skeleton={<div className="grid gap-4"><Skeleton className="h-20" /><Skeleton className="h-20" /><Skeleton className="h-64" /></div>}>
        {({ learning, engagement, recommendations, challenge_quality }) => (
          <>
            <Section title="Learning">
              <Figures items={[
                { label: "People with a skill score", value: number(learning.assessed_users) }, { label: "Attempted challenges solved", value: percent(learning.completion_rate) },
                { label: "Average gain in skill score", value: number(learning.avg_skill_delta) }, { label: "People who came back", value: percent(learning.retention_rate) },
                { label: "Median time to competency", value: learning.median_days_to_competency == null ? "–" : `${number(learning.median_days_to_competency)} d` },
              ]} />
            </Section>
            <Section title="Engagement">
              <Figures items={[
                { label: "Active this week", value: number(engagement.weekly_active_users) }, { label: "Challenges attempted", value: number(engagement.challenges_attempted) },
                { label: "Hints opened", value: number(engagement.hints_used) }, { label: "Median time until return", value: engagement.median_return_days == null ? "–" : `${number(engagement.median_return_days)} d` },
              ]} />
            </Section>
            <Section title="Recommendations">
              <Figures items={[
                { label: "Shown", value: number(recommendations.served) }, { label: "Tried", value: number(recommendations.accepted), note: percent(recommendations.acceptance_rate) },
                { label: "Solved", value: number(recommendations.solved), note: percent(recommendations.completion_rate) },
              ]} />
              {recommendations.per_source.length > 0 ? (
                <div className="mt-4">
                  <Table label="Recommendations by method">
                    <Head columns={["Method", { label: "Shown", right: true }, { label: "Tried", right: true }, { label: "Solved", right: true }, { label: "Tried, share", right: true }, { label: "Solved, share", right: true }]} />
                    <tbody>
                      {recommendations.per_source.map((row) => (
                        <tr key={row.source}><Cell>{words(row.source)}</Cell><Cell right>{number(row.served)}</Cell><Cell right>{number(row.accepted)}</Cell><Cell right>{number(row.solved)}</Cell><Cell right>{percent(row.acceptance_rate)}</Cell><Cell right>{percent(row.completion_rate)}</Cell></tr>
                      ))}
                    </tbody>
                  </Table>
                </div>
              ) : null}
            </Section>
            <Section title="Quality of challenges">
              {challenge_quality.length === 0 ? <Empty title="No published challenges yet" /> : (
                <Table label="Quality of challenges">
                  <Head columns={["Challenge", { label: "Solved, of those who tried", right: true }, { label: "Median time to solve", right: true }, { label: "Gave up", right: true }]} />
                  <tbody>
                    {challenge_quality.map((row) => (
                      <tr key={row.challenge_id}><Cell><Link className="link" href={`/analytics/challenges/${row.challenge_id}`}>{row.title}</Link></Cell><Cell right>{percent(row.success_rate)}</Cell><Cell right>{duration(row.median_solve_seconds)}</Cell><Cell right>{percent(row.abandonment_rate)}</Cell></tr>
                    ))}
                  </tbody>
                </Table>
              )}
            </Section>
          </>
        )}
      </Load>
    </>
  );
}

const KINDS: Record<string, string> = {
  submissions: "Submissions", skill_profiles: "Skill scores", badges: "Badges", hints: "Opened hints", labs: "Labs",
  learning_progress: "Progress in learning paths", engagements: "Shown recommendations", all: "Everything in one file",
};

function DatasetRow({ item }: { item: Schema["ResearchDatasetOut"] }) {
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const now = useNow(60_000);
  const expired = item.expires_at != null && new Date(item.expires_at).getTime() < now;
  const save = (format: "csv" | "json") => run(() => download(`/research/datasets/${item.id}/download?format=${format}`, `${slugify(item.name) || "dataset"}.${format}`));
  const remove = async () => {
    await run(() => ok(api.DELETE("/api/v1/research/datasets/{dataset_id}", { params: { path: { dataset_id: item.id } } })), { done: "Dataset deleted", refresh: ["/research/datasets"] });
    setAsking(false);
  };
  return (
    <tr>
      <Cell><strong className="block">{item.name}</strong><span className="block text-muted">{item.description}</span><span className="text-muted">Created on {day(item.created_at)}</span></Cell>
      <Cell>{KINDS[item.kind] ?? words(item.kind)}</Cell>
      <Cell right>{number(item.row_count)}</Cell>
      <Cell className="whitespace-nowrap">{expired ? <Tag>Expired</Tag> : day(item.expires_at)}</Cell>
      <Cell>
        <span className="flex justify-end gap-2">
          {expired ? null : <><Button size="sm" disabled={busy} aria-label={`Save ${item.name} as CSV`} onClick={() => void save("csv")}>CSV</Button><Button size="sm" disabled={busy} aria-label={`Save ${item.name} as JSON`} onClick={() => void save("json")}>JSON</Button></>}
          <Button size="sm" variant="danger" disabled={busy} aria-label={`Delete ${item.name}`} onClick={() => setAsking(true)}>Delete</Button>
        </span>
        <Confirm open={asking} onOpenChange={setAsking} title={`Delete “${item.name}”?`} action="Delete dataset" busy={busy} onConfirm={() => void remove()}>The files are deleted from the server. This cannot be undone.</Confirm>
      </Cell>
    </tr>
  );
}

export function DatasetsPage() {
  const list = useApi("/api/v1/research/datasets");
  const { busy, error, run } = useAction();
  return (
    <>
      <PageHeader back={back} title="Datasets">Every person has a pseudonym that stays the same in all exports. Names and email addresses are not included.</PageHeader>
      <div className={columns}>
        <Section title="New dataset" className="mt-0">
          <form className="grid gap-5" onSubmit={async (event) => {
            const form = formOf(event);
            const body = { name: form.text("name"), kind: form.text("kind"), description: form.maybe("description"), expires_in_days: form.number("days") };
            if (await run(() => ok(api.POST("/api/v1/research/datasets", { body })), { inline: true, done: ({ row_count }) => `Dataset ready with ${number(row_count)} rows`, refresh: ["/research/datasets"] })) form.element.reset();
          }}>
            <Field label="Name"><Input name="name" required maxLength={200} /></Field>
            <Field label="Contents"><Select name="kind">{Object.entries(KINDS).map(([value, label]) => <option key={value} value={value}>{label}</option>)}</Select></Field>
            <Field label="Description" optional><Textarea name="description" rows={2} /></Field>
            <Field label="Keep for (days)" optional hint="After that the files are deleted."><Input type="number" name="days" min={1} max={365} defaultValue={30} className="w-28" /></Field>
            <FormError>{error}</FormError>
            <Button type="submit" variant="primary" busy={busy} className="w-fit">Create dataset</Button>
          </form>
        </Section>
        <Section title="Your exports" className="mt-0">
          <Load from={list} empty={<Empty title="No datasets yet">Create the first one with the form.</Empty>}>
            {(items) => (
              <Table label="Datasets">
                <Head columns={["Name", "Contents", { label: "Rows", right: true }, "Until", { label: "Actions", hidden: true }]} />
                <tbody>{items.map((item) => <DatasetRow key={item.id} item={item} />)}</tbody>
              </Table>
            )}
          </Load>
        </Section>
      </div>
    </>
  );
}

function parseObject(text: string): Record<string, unknown> | null {
  if (!text) return null;
  const value: unknown = JSON.parse(text);
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error("not an object");
  return value as Record<string, unknown>;
}

function ExperimentRow({ item }: { item: Schema["ResearchExperimentOut"] }) {
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const at = { params: { path: { experiment_id: item.id } } };
  const remove = async () => {
    await run(() => ok(api.DELETE("/api/v1/research/experiments/{experiment_id}", at)), { done: "Experiment deleted", refresh: ["/research/experiments"] });
    setAsking(false);
  };
  const json = (value: object | null | undefined) => (value && Object.keys(value).length > 0 ? JSON.stringify(value) : "–");
  return (
    <tr>
      <Cell><strong className="block">{item.name}</strong><span className="text-muted">{item.description}</span></Cell>
      <Cell className="font-mono">{item.model_ref}</Cell>
      <Cell><Tag>{words(item.status)}</Tag></Cell>
      <Cell className="max-w-60 font-mono text-xs break-words">{json(item.params)}</Cell>
      <Cell className="max-w-60 font-mono text-xs break-words">{json(item.metrics)}</Cell>
      <Cell className="whitespace-nowrap">{day(item.created_at)}</Cell>
      <Cell className="text-right">
        <Button size="sm" variant="danger" disabled={busy} aria-label={`Delete ${item.name}`} onClick={() => setAsking(true)}>Delete</Button>
        <Confirm open={asking} onOpenChange={setAsking} title={`Delete “${item.name}”?`} action="Delete experiment" busy={busy} onConfirm={() => void remove()}>The entry with its settings and results is deleted. This cannot be undone.</Confirm>
      </Cell>
    </tr>
  );
}

export function ExperimentsPage() {
  const list = useApi("/api/v1/research/experiments");
  const { busy, error, run, setError } = useAction();
  return (
    <>
      <PageHeader back={back} title="Experiments">Write down what you train outside the range, so that others can repeat it. Nothing runs here.</PageHeader>
      <Section title="Register an experiment">
        <form className="grid max-w-3xl gap-5 sm:grid-cols-2" onSubmit={async (event) => {
          const form = formOf(event);
          let params: Record<string, unknown> | null;
          try {
            params = parseObject(form.text("params"));
          } catch {
            return setError('The settings are not a JSON object. Example: {"hidden": 64}');
          }
          const body = { name: form.text("name"), model_ref: form.text("model_ref"), description: form.maybe("description"), params };
          if (await run(() => ok(api.POST("/api/v1/research/experiments", { body })), { inline: true, done: "Experiment registered", refresh: ["/research/experiments"] })) form.element.reset();
        }}>
          <Field label="Name"><Input name="name" required maxLength={200} /></Field>
          <Field label="Model"><Input name="model_ref" required maxLength={200} placeholder="GNN-v1" /></Field>
          <Field label="Description" optional><Textarea name="description" rows={3} /></Field>
          <Field label="Settings" optional hint="As a JSON object."><Textarea name="params" rows={3} className="font-mono text-sm" placeholder='{"hidden": 64, "epochs": 50}' spellCheck={false} /></Field>
          <div className="grid gap-4 sm:col-span-2"><FormError>{error}</FormError><Button type="submit" variant="primary" busy={busy} className="w-fit">Register experiment</Button></div>
        </form>
      </Section>
      <Section title="Register">
        <Load from={list} empty={<Empty title="No experiments yet" />}>
          {(items) => (
            <Table label="Experiments">
              <Head columns={["Name", "Model", "Status", "Settings", "Results", "Created", { label: "Actions", hidden: true }]} />
              <tbody>{items.map((item) => <ExperimentRow key={item.id} item={item} />)}</tbody>
            </Table>
          )}
        </Load>
      </Section>
    </>
  );
}
