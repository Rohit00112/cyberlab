"use client";
import Link from "next/link";
import { useState } from "react";
import { Check, X } from "lucide-react";
import { Bars } from "@/components/ui/bars";
import { Button } from "@/components/ui/button";
import { Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Rows, Skeleton } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { Tag } from "@/components/ui/tag";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { useCan } from "@/lib/auth/session";
import { duration, moment, number, percent } from "@/lib/format";

export function Outcome({ correct }: { correct: boolean }) {
  return correct ? <Tag tone="good" icon={<Check aria-hidden />}>Correct</Tag> : <Tag icon={<X aria-hidden />}>Wrong</Tag>;
}

export function Pager({ page, size, got, onPage }: { page: number; size: number; got: number; onPage: (page: number) => void }) {
  if (page === 0 && got < size) return null;
  return (
    <nav aria-label="Pages" className="mt-3 flex items-center gap-2">
      <Button size="sm" disabled={page === 0} onClick={() => onPage(page - 1)}>Newer</Button>
      <Button size="sm" disabled={got < size} onClick={() => onPage(page + 1)}>Older</Button>
      <span className="text-sm text-muted">Page {page + 1}</span>
    </nav>
  );
}

function Submissions() {
  const [page, setPage] = useState(0);
  const size = 20;
  const list = useApi("/api/v1/submissions/review", { query: { limit: size, offset: page * size } }, { keepPreviousData: true });
  return (
    <Section title="Submissions" note="Newest first. The submitted text is never stored.">
      <Load from={list} empty={<Empty title="No submissions yet" />}>
        {(items) => (
          <>
            <Table label="Submissions">
              <Head columns={["Person", "Challenge", "Result", { label: "Points", right: true }, "Time"]} />
              <tbody>
                {items.map((item) => (
                  <tr key={item.id}>
                    <Cell><Link className="link" href={`/analytics/students/${item.user_id}`}>{item.display_name ?? "No name"}</Link></Cell>
                    <Cell><Link className="link" href={`/analytics/challenges/${item.challenge_id}`}>{item.challenge_title ?? "Deleted challenge"}</Link></Cell>
                    <Cell><Outcome correct={item.is_correct} /></Cell>
                    <Cell right>{item.is_correct ? number(item.earned_points) : "–"}</Cell>
                    <Cell className="whitespace-nowrap">{moment(item.created_at)}</Cell>
                  </tr>
                ))}
              </tbody>
            </Table>
            <Pager page={page} size={size} got={items.length} onPage={setPage} />
          </>
        )}
      </Load>
    </Section>
  );
}

function ChallengeRow({ row }: { row: Schema["PerChallengeStat"] }) {
  const { data } = useApi("/api/v1/analytics/challenges/{challenge_id}/difficulty", { path: { challenge_id: row.challenge_id } });
  return (
    <tr>
      <Cell><Link className="link" href={`/analytics/challenges/${row.challenge_id}`}>{row.title}</Link></Cell>
      <Cell right>{number(row.attempts)}</Cell>
      <Cell right>{number(row.solves)}</Cell>
      <Cell right>{row.attempts > 0 ? percent(row.solves / row.attempts) : "–"}</Cell>
      <Cell right>{data ? duration(data.median_seconds) : "…"}</Cell>
      <Cell right>{data ? percent(data.hint_usage) : "…"}</Cell>
    </tr>
  );
}

export function AnalyticsPage() {
  const summary = useApi("/api/v1/analytics/summary");
  const skills = useApi("/api/v1/analytics/skills");
  const can = useCan();
  return (
    <>
      <PageHeader title="Analytics">How people use the range and where they get stuck.</PageHeader>
      <Load from={summary} skeleton={<div className="grid gap-4"><Skeleton className="h-20" /><Skeleton className="h-64" /></div>}>
        {(data) => (
          <>
            <Figures items={[
              { label: "People", value: number(data.total_users) },
              { label: "Submissions", value: number(data.total_submissions) },
              { label: "Solves", value: number(data.total_solves) },
              { label: "Correct submissions", value: percent(data.success_rate) },
              { label: "Points awarded", value: number(data.total_points_awarded) },
            ]} />
            <Section title="Most used challenges">
              {data.top_challenges.length === 0 ? <Empty title="No activity yet" /> : (
                <Table label="Most used challenges">
                  <Head columns={["Challenge", { label: "Attempts", right: true }, { label: "Solves", right: true }, { label: "Correct", right: true }, { label: "Median time to solve", right: true }, { label: "People who used hints", right: true }]} />
                  <tbody>{data.top_challenges.map((row) => <ChallengeRow key={row.challenge_id} row={row} />)}</tbody>
                </Table>
              )}
            </Section>
            <Section title="People with the most points">
              {data.top_students.length === 0 ? <Empty title="Nobody has points yet" /> : (
                <Table label="People with the most points">
                  <Head columns={[{ label: "Rank", right: true }, "Name", { label: "Solved", right: true }, { label: "Points", right: true }]} />
                  <tbody>
                    {data.top_students.map((row) => (
                      <tr key={row.user_id}>
                        <Cell right className="w-16">{row.rank}</Cell>
                        <Cell><Link className="link" href={`/analytics/students/${row.user_id}`}>{row.display_name ?? "No name"}</Link></Cell>
                        <Cell right>{number(row.solved_count)}</Cell>
                        <Cell right className="font-bold">{number(row.points)}</Cell>
                      </tr>
                    ))}
                  </tbody>
                </Table>
              )}
            </Section>
          </>
        )}
      </Load>
      <Section title="Skill coverage" note="People with at least one solve that trains the skill.">
        <Load from={skills} skeleton={<Rows />} empty={<Empty title="No skills are defined yet" />}>
          {(items) => {
            const used = [...items].filter((item) => item.students_with_evidence > 0).sort((a, b) => b.students_with_evidence - a.students_with_evidence);
            return (
              <>
                {used.length > 0 ? (
                  <div className="panel mb-4 p-4">
                    <Bars label="People per skill, the ten highest" items={used.slice(0, 10).map((item) => ({ key: item.skill.id, name: item.skill.name, value: item.students_with_evidence, shown: number(item.students_with_evidence), hint: `${item.skill.name}: average score ${number(item.avg_score)}, ${number(item.total_solves)} solves` }))} />
                  </div>
                ) : null}
                <details className="group">
                  <summary className="link w-fit text-sm">All {items.length} skills with average scores</summary>
                  <div className="mt-3">
                    <Table label="All skills">
                      <Head columns={["Skill", { label: "People", right: true }, { label: "Average score", right: true }, { label: "Solves", right: true }]} />
                      <tbody>
                        {items.map((item) => (
                          <tr key={item.skill.id}>
                            <Cell>{item.skill.name}</Cell>
                            <Cell right>{number(item.students_with_evidence)}</Cell>
                            <Cell right>{item.students_with_evidence > 0 ? number(item.avg_score) : "–"}</Cell>
                            <Cell right>{number(item.total_solves)}</Cell>
                          </tr>
                        ))}
                      </tbody>
                    </Table>
                  </div>
                </details>
              </>
            );
          }}
        </Load>
      </Section>
      {can("submission.review") ? <Submissions /> : null}
    </>
  );
}
