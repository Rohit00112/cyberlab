"use client";
import Link from "next/link";
import { Megaphone, X } from "lucide-react";
import { useState } from "react";
import { Button, LinkButton } from "@/components/ui/button";
import { Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Rows, Skeleton } from "@/components/ui/states";
import { Difficulty, RouteSign } from "@/components/ui/tag";
import { LabStatus, TimeLeft } from "@/features/labs/lab-view";
import { isActive, useLabs } from "@/features/labs/use-labs";
import { BadgeIcon } from "@/features/learning/badge-icon";
import { SkillBars, fromScores } from "@/features/learning/skill-bars";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { useCan, usePerson } from "@/lib/auth/session";
import { day, number } from "@/lib/format";

/** The newest announcement, until the person closes it. The closed one is remembered in this browser. */
function Notice() {
  const { data } = useApi("/api/v1/announcements", { query: { limit: 1 } });
  const [closed, setClosed] = useState(() => (typeof window === "undefined" ? null : localStorage.getItem("cyberlab-notice")));
  const item = data?.[0];
  if (!item || item.id === closed) return null;
  const close = () => {
    localStorage.setItem("cyberlab-notice", item.id);
    setClosed(item.id);
  };
  return (
    <aside aria-label="Newest announcement" className="panel mb-6 flex items-start gap-3 border-l-8 border-l-signal px-4 py-3">
      <Megaphone aria-hidden className="mt-0.5 size-5 shrink-0" />
      <div className="min-w-0 flex-1">
        <p className="font-bold">{item.title}</p>
        <p className="line-clamp-2 text-sm text-muted">{item.body}</p>
        <Link href="/announcements" className="link text-sm">Read it ({day(item.created_at)})</Link>
      </div>
      <Button variant="quiet" size="sm" square aria-label="Close the announcement" onClick={close}><X aria-hidden /></Button>
    </aside>
  );
}

function Next({ items }: { items: Schema["ChallengeRecommendationOut"][] }) {
  return (
    <ol className="panel divide-y divide-line overflow-hidden">
      {items.map((item, index) => (
        <li key={item.challenge_id} className="relative flex items-center gap-4 px-4 py-3 hover:bg-ground">
          <RouteSign category={item.category} />
          <div className="min-w-0 flex-1">
            <Link href={`/challenges/${item.slug}`} className="font-bold after:absolute after:inset-0">{item.title}</Link>
            <div className="flex flex-wrap items-center gap-x-4 text-sm text-muted">
              <Difficulty level={item.difficulty} />
              <span className="nums">{number(item.points)} points</span>
            </div>
          </div>
          {index === 0 ? <span className="rounded-md bg-signal px-3 py-1.5 text-sm font-bold text-on-signal">Start here</span> : null}
        </li>
      ))}
    </ol>
  );
}

function ActiveLabs() {
  const labs = useLabs();
  return (
    <Section title="Your labs" actions={<Link href="/labs" className="link text-sm">All labs</Link>}>
      <Load from={labs} skeleton={<Skeleton className="h-20" />}>
        {(all) => {
          const active = all.filter(isActive);
          if (active.length === 0) return <p className="text-muted">No lab is running.</p>;
          return (
            <ul className="panel divide-y divide-line">
              {active.map((lab) => (
                <li key={lab.id} className="grid gap-1 px-4 py-3">
                  <div className="flex items-start justify-between gap-3">
                    <Link href={`/challenges/${lab.challenge_id}`} className="link font-bold">{lab.challenge_title ?? "Lab"}</Link>
                    <LabStatus status={lab.status} />
                  </div>
                  {lab.status === "running" && lab.expires_at ? <p className="text-sm text-muted"><TimeLeft until={lab.expires_at} /></p> : null}
                </li>
              ))}
            </ul>
          );
        }}
      </Load>
    </Section>
  );
}

export function Dashboard() {
  const { display_name } = usePerson();
  const can = useCan();
  const stats = useApi("/api/v1/submissions/stats");
  const badges = useApi("/api/v1/badges/me");
  const skills = useApi(can("skill.view") ? "/api/v1/skills/me" : null);
  const next = useApi("/api/v1/recommendations/challenges", { query: { limit: 6 } });
  const strongest = fromScores(skills.data?.skills ?? []).sort((a, b) => b.score - a.score).slice(0, 5);
  return (
    <>
      <Notice />
      <PageHeader title={display_name ? `Hello, ${display_name}` : "Hello"} actions={<LinkButton href="/challenges">All challenges</LinkButton>} />
      <Load from={stats} skeleton={<Skeleton className="h-20" />}>
        {({ points, solved_count, attempts }) => (
          <Figures items={[
            { label: "Points", value: number(points) },
            { label: "Challenges solved", value: number(solved_count) },
            { label: "Flags submitted", value: number(attempts) },
            { label: "Badges", value: badges.data ? number(badges.data.length) : "–" },
          ]} />
        )}
      </Load>
      <div className="mt-10 grid gap-10 lg:grid-cols-[minmax(0,1fr)_21rem]">
        <Section title="Next for you" note="Chosen from your skills and the level of the challenges you solved." className="mt-0">
          <Load from={next} skeleton={<Rows count={6} />} empty={
            <Empty title="Nothing to suggest" action={<LinkButton href="/challenges">Open the catalogue</LinkButton>}>You solved every published challenge that fits you.</Empty>
          }>
            {(items) => <Next items={items} />}
          </Load>
        </Section>
        <div>
          {can("lab.launch") ? <ActiveLabs /> : null}
          {strongest.length > 0 ? (
            <Section title="Strongest skills" actions={<Link href="/skills" className="link text-sm">All skills</Link>}><SkillBars skills={strongest} /></Section>
          ) : null}
          {badges.data && badges.data.length > 0 ? (
            <Section title="Newest badges" actions={<Link href="/badges" className="link text-sm">All badges</Link>}>
              <ul className="grid gap-3">
                {[...badges.data].sort((a, b) => b.earned_at.localeCompare(a.earned_at)).slice(0, 4).map((badge) => (
                  <li key={badge.id} className="flex items-center gap-3">
                    <BadgeIcon badge={badge} />
                    <div><p className="font-bold">{badge.name}</p><p className="text-sm text-muted">{day(badge.earned_at)}</p></div>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
        </div>
      </div>
    </>
  );
}
