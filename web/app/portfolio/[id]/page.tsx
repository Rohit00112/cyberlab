import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { cache } from "react";
import { Logo } from "@/components/shell/logo";
import { Figures, Section } from "@/components/ui/page";
import { Solves } from "@/features/account/solves";
import { BadgeIcon } from "@/features/learning/badge-icon";
import { SkillBars } from "@/features/learning/skill-bars";
import { readPortfolio } from "@/lib/api/public";
import { day, number } from "@/lib/format";

const read = cache(readPortfolio);
type Props = { params: Promise<{ id: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const person = await read((await params).id);
  return { title: person ? `Portfolio of ${person.display_name ?? "a member"}` : "Portfolio not found", robots: { index: false } };
}

export default async function Portfolio({ params }: Props) {
  const person = await read((await params).id);
  if (!person) notFound();
  return (
    <>
      <header className="border-b border-line bg-surface"><div className="mx-auto flex h-14 max-w-5xl items-center px-4 sm:px-6"><Link href="/" className="flex rounded-md"><Logo /></Link></div></header>
      <main className="mx-auto max-w-5xl px-4 pt-10 pb-16 sm:px-6">
        <div className="mb-8 border-l-8 border-signal pl-5">
          <h1 className="text-3xl break-words">{person.display_name ?? "Member without a name"}</h1>
          <p className="mt-2 text-muted">On the IIC cybersecurity range since {day(person.created_at)}</p>
        </div>
        <Figures items={[
          { label: "Rank", value: person.rank ? number(person.rank) : "–" }, { label: "Points", value: number(person.points) },
          { label: "Challenges solved", value: number(person.solved_count) }, { label: "Badges", value: number(person.earned_badges.length) },
        ]} />
        <div className="mt-10 grid gap-10 md:grid-cols-[minmax(0,1fr)_19rem]">
          <Section title="Skills" note="Scores out of 100, from solved challenges. Harder challenges count more." className="mt-0">
            {person.skills.length > 0 ? <SkillBars skills={person.skills.map(({ skill_id, ...skill }) => ({ id: skill_id, ...skill }))} /> : <p className="text-muted">No skill scores yet.</p>}
          </Section>
          <Section title="Badges" className="mt-0">
            {person.earned_badges.length === 0 ? <p className="text-muted">No badges yet.</p> : (
              <ul className="grid gap-4">
                {person.earned_badges.map((badge) => (
                  <li key={badge.id} className="flex items-start gap-3">
                    <BadgeIcon badge={badge} />
                    <div><p className="font-bold">{badge.name}</p>{badge.description ? <p className="text-sm">{badge.description}</p> : null}<p className="text-sm text-muted">Earned on {day(badge.earned_at)}</p></div>
                  </li>
                ))}
              </ul>
            )}
          </Section>
        </div>
        <Section title="Recent solves">
          {person.recent_solves.length > 0 ? <Solves solves={person.recent_solves} linked={false} /> : <p className="text-muted">Nothing solved yet.</p>}
        </Section>
        <p className="mt-10 border-t border-line pt-4 text-sm text-muted">This page is made from the records of the range each time it opens. Reference: <span className="font-mono">{person.verification_hash}</span></p>
      </main>
    </>
  );
}
