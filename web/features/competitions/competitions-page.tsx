"use client";
import Link from "next/link";
import { useState } from "react";
import { Select } from "@/components/ui/field";
import { PageHeader } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { CompetitionStatus, STATUSES } from "@/features/competitions/shared";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { useCan } from "@/lib/auth/session";
import { count, moment, words } from "@/lib/format";

export function StatusFilter({ value, onChange, drafts }: { value: string; onChange: (value: string) => void; drafts?: boolean }) {
  return (
    <Select aria-label="Phase" value={value} onChange={(event) => onChange(event.target.value)} className="w-52">
      <option value="">All phases</option>
      {STATUSES.filter((status) => drafts || status !== "draft").map((status) => <option key={status} value={status}>{words(status)}</option>)}
    </Select>
  );
}

export function CompetitionList({ items, base }: { items: Schema["CompetitionSummary"][]; base: string }) {
  return (
    <ul className="panel divide-y divide-line">
      {items.map((item) => (
        <li key={item.id} className="relative grid gap-x-6 gap-y-2 px-5 py-4 hover:bg-ground sm:grid-cols-[1fr_auto]">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <h2><Link href={`${base}/${item.id}`} className="after:absolute after:inset-0">{item.title}</Link></h2>
              <CompetitionStatus status={item.status} />
            </div>
            {item.description ? <p className="mt-1 line-clamp-2 max-w-prose text-muted">{item.description}</p> : null}
            <p className="mt-1.5 flex flex-wrap gap-x-5 text-sm text-muted">
              <span>{count(item.challenge_count, "challenge")}</span>
              <span>{count(item.participant_count, "participant")}</span>
              <span>{item.allow_teams ? `Teams of up to ${item.max_team_size}` : "Everyone for themselves"}</span>
            </p>
          </div>
          <dl className="grid grid-cols-[auto_1fr] content-start gap-x-3 text-sm">
            <dt className="text-muted">Starts</dt><dd>{moment(item.start_at)}</dd>
            <dt className="text-muted">Ends</dt><dd>{moment(item.end_at)}</dd>
          </dl>
        </li>
      ))}
    </ul>
  );
}

export function CompetitionsPage() {
  const [status, setStatus] = useState("");
  const list = useApi("/api/v1/competitions", { query: { status_filter: status || undefined } }, { keepPreviousData: true });
  const can = useCan();
  return (
    <>
      <PageHeader title="Competitions" actions={<StatusFilter value={status} onChange={setStatus} drafts={can("competition.manage")} />}>Timed events with their own scoreboard. Register before the start.</PageHeader>
      <Load from={list} empty={<Empty title={status ? "No competition is in this phase" : "No competitions yet"}>{status ? "Choose another phase." : "The next event appears here when registration opens."}</Empty>}>
        {(items) => <CompetitionList items={items} base="/competitions" />}
      </Load>
    </>
  );
}
