"use client";
import { LinkButton } from "@/components/ui/button";
import { Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Tag } from "@/components/ui/tag";
import { SkillBars, fromScores } from "@/features/learning/skill-bars";
import { useApi } from "@/lib/api/hooks";
import { number } from "@/lib/format";

export function SkillsPage() {
  const profile = useApi("/api/v1/skills/me");
  const all = useApi("/api/v1/skills");
  const badges = useApi("/api/v1/badges/me");
  return (
    <>
      <PageHeader title="Skills">Your score in a skill grows with every challenge you solve for it. Harder challenges count more.</PageHeader>
      <Load from={profile} skeleton={<Skeleton className="h-64" />}>
        {({ total_points, solved_count, skills }) => {
          const scored = fromScores(skills);
          return (
            <>
              <Figures items={[
                { label: "Points", value: number(total_points) },
                { label: "Challenges solved", value: number(solved_count) },
                { label: "Skills with a score", value: number(scored.length) },
                { label: "Badges", value: badges.data ? number(badges.data.length) : "–" },
              ]} />
              <Section title="Your scores" note="Out of 100.">
                {scored.length > 0 ? <div className="panel max-w-3xl p-5"><SkillBars skills={scored} /></div> : (
                  <Empty title="No scores yet" action={<LinkButton variant="primary" href="/challenges">Choose a challenge</LinkButton>}>Solve a challenge to get your first one.</Empty>
                )}
              </Section>
            </>
          );
        }}
      </Load>
      <Section title="All skills" note="With the number of challenges that train each one.">
        <Load from={all} skeleton={<Skeleton className="h-24" />} empty={<p className="text-muted">No skills are defined yet.</p>}>
          {(skills) => (
            <ul className="flex flex-wrap gap-2">
              {skills.map(({ id, name, challenge_count, description }) => (
                <li key={id} title={description ?? undefined}><Tag className="px-2 py-1 text-sm font-normal">{name}<strong className="nums">{challenge_count}</strong></Tag></li>
              ))}
            </ul>
          )}
        </Load>
      </Section>
    </>
  );
}
