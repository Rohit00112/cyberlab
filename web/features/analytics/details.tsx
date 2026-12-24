"use client";
import Link from "next/link";
import { LinkButton } from "@/components/ui/button";
import { Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { Tag, type Tone } from "@/components/ui/tag";
import { BadgeIcon } from "@/features/learning/badge-icon";
import { SkillBars, fromScores } from "@/features/learning/skill-bars";
import { useApi } from "@/lib/api/hooks";
import { day, duration, moment, number, percent } from "@/lib/format";

const waiting = <div className="grid gap-4"><Skeleton className="h-9 w-72" /><Skeleton className="h-24" /><Skeleton className="h-64" /></div>;
const back = { href: "/analytics", label: "Analytics" };

export function StudentPage({ id }: { id: string }) {
  const student = useApi("/api/v1/analytics/students/{user_id}", { path: { user_id: id } });
  return (
    <>
      <Load from={student} skeleton={waiting}>
        {(data) => {
          const skills = fromScores(data.skills);
          return (
            <>
              <PageHeader back={back} title={data.display_name ?? "No name"} actions={<LinkButton href={`/portfolio/${id}`}>Open portfolio</LinkButton>}>{data.email}</PageHeader>
              <Figures items={[
                { label: "Points", value: number(data.total_points) }, { label: "Challenges solved", value: number(data.solved_count) },
                { label: "Flags submitted", value: number(data.attempts) }, { label: "Hints opened", value: number(data.hint_reveals) },
              ]} />
              <div className="mt-10 grid gap-10 lg:grid-cols-[minmax(0,1fr)_19rem]">
                <Section title="Skill scores" note="Out of 100." className="mt-0">{skills.length > 0 ? <SkillBars skills={skills} /> : <p className="text-muted">No solved challenge yet.</p>}</Section>
                <Section title="Badges" className="mt-0">
                  {data.badges.length === 0 ? <p className="text-muted">No badges yet.</p> : (
                    <ul className="grid gap-3">
                      {data.badges.map((badge) => (
                        <li key={badge.code} className="flex items-center gap-3"><BadgeIcon badge={badge} /><div><p className="font-bold">{badge.name}</p><p className="text-sm text-muted">{day(badge.earned_at)}</p></div></li>
                      ))}
                    </ul>
                  )}
                </Section>
              </div>
              <Section title="Challenges">
                {data.challenges.length === 0 ? <Empty title="No attempts yet" /> : (
                  <Table label="Challenges">
                    <Head columns={["Challenge", "Category", "Result", { label: "Points", right: true }, { label: "Attempts", right: true }, { label: "Hints", right: true }, "Solved on"]} />
                    <tbody>
                      {data.challenges.map((row) => (
                        <tr key={row.challenge_id}>
                          <Cell><Link className="link" href={`/analytics/challenges/${row.challenge_id}`}>{row.title}</Link></Cell>
                          <Cell>{row.category}</Cell>
                          <Cell>{row.solved ? <Tag tone="good">Solved</Tag> : <Tag>Not solved</Tag>}</Cell>
                          <Cell right>{number(row.earned_points)}</Cell>
                          <Cell right>{number(row.attempts)}</Cell>
                          <Cell right>{number(row.hints_revealed)}</Cell>
                          <Cell className="whitespace-nowrap">{moment(row.solved_at)}</Cell>
                        </tr>
                      ))}
                    </tbody>
                  </Table>
                )}
              </Section>
            </>
          );
        }}
      </Load>
    </>
  );
}

const VERDICTS: Record<string, [string, string, Tone]> = {
  too_easy: ["Too easy", "Almost everybody solves it. Raise its level or lower its points.", "warn"],
  appropriate: ["Fits its level", "Enough people solve it, and it still takes effort.", "good"],
  challenging: ["Challenging", "Many people need hints or several tries.", "info"],
  too_difficult: ["Too difficult", "Few people solve it, even with hints. Improve the instructions or raise its level.", "bad"],
  insufficient_data: ["Not enough data", "Nobody has tried it yet.", "plain"],
};

export function ChallengeAnalyticsPage({ id }: { id: string }) {
  const stats = useApi("/api/v1/analytics/challenges/{challenge_id}/difficulty", { path: { challenge_id: id } });
  return (
    <>
      <Load from={stats} skeleton={waiting}>
        {(data) => {
          const [label, advice, tone] = VERDICTS[data.verdict] ?? [data.verdict, "", "plain" as Tone];
          return (
            <>
              <PageHeader back={back} title={data.title} actions={<LinkButton href={`/challenges/${id}`}>Open the challenge</LinkButton>} />
              <div className="panel mb-6 flex flex-wrap items-center gap-x-4 gap-y-2 p-5"><Tag tone={tone} className="text-base">{label}</Tag><p>{advice}</p></div>
              <Figures items={[
                { label: "People who tried", value: number(data.distinct_students) }, { label: "People who solved it", value: number(data.solvers) },
                { label: "Solved it, of those who tried", value: percent(data.success_rate) }, { label: "Attempts per person", value: number(data.avg_attempts_per_student) },
              ]} />
              <div className="mt-4">
                <Figures items={[
                  { label: "Median time to solve", value: duration(data.median_seconds) },
                  { label: "Planned time", value: data.estimated_minutes ? `${number(data.estimated_minutes)} min` : "–" },
                  { label: "People who used hints", value: percent(data.hint_usage), note: `${number(data.hint_users)} people` },
                ]} />
              </div>
            </>
          );
        }}
      </Load>
    </>
  );
}
