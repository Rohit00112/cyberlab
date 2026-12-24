"use client";
import { Button, LinkButton } from "@/components/ui/button";
import { Details, Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Solves } from "@/features/account/solves";
import { copy } from "@/features/labs/lab-view";
import { BadgeIcon } from "@/features/learning/badge-icon";
import { useApi } from "@/lib/api/hooks";
import { day, number, words } from "@/lib/format";

export function ProfilePage() {
  const profile = useApi("/api/v1/users/me");
  const badges = useApi("/api/v1/badges/me");
  return (
    <Load from={profile} skeleton={<div className="grid gap-4"><Skeleton className="h-9 w-64" /><Skeleton className="h-24" /><Skeleton className="h-64" /></div>}>
      {(person) => (
        <>
          <PageHeader
            title={person.display_name ?? "Profile"}
            actions={
              <>
                <LinkButton href={`/portfolio/${person.id}`}>Open portfolio</LinkButton>
                <Button onClick={() => void copy(`${window.location.origin}/portfolio/${person.id}`, "Portfolio link")}>Copy portfolio link</Button>
              </>
            }
          >
            Your portfolio is a public page with your name, points, skills and badges. Anyone with the link can see it.
          </PageHeader>
          <Figures items={[
            { label: "Points", value: number(person.points) },
            { label: "Challenges solved", value: number(person.solved_count) },
            { label: "Flags submitted", value: number(person.attempts) },
            { label: "Badges", value: badges.data ? number(badges.data.length) : "–" },
          ]} />
          <div className="mt-10 grid gap-10 lg:grid-cols-[minmax(0,1fr)_19rem]">
            <Section title="Recent solves" className="mt-0">
              {person.recent_solves.length > 0 ? <Solves solves={person.recent_solves} /> : (
                <Empty title="Nothing solved yet" action={<LinkButton variant="primary" href="/challenges">Choose a challenge</LinkButton>} />
              )}
            </Section>
            <div>
              <Section title="Account">
                <Details items={[["Email", person.email ?? "–"], ["Roles", person.roles.map(words).join(", ")], ["Member since", day(person.created_at)]]} />
              </Section>
              <Section title="Badges" actions={<LinkButton size="sm" variant="quiet" href="/badges">All badges</LinkButton>}>
                <Load from={badges} skeleton={<Skeleton className="h-20" />} empty={<p className="text-muted">No badges yet. Solve a challenge to earn the first one.</p>}>
                  {(items) => (
                    <ul className="grid gap-3">
                      {items.map((badge) => (
                        <li key={badge.id} className="flex items-center gap-3">
                          <BadgeIcon badge={badge} />
                          <div><p className="font-bold">{badge.name}</p><p className="text-sm text-muted">Earned on {day(badge.earned_at)}</p></div>
                        </li>
                      ))}
                    </ul>
                  )}
                </Load>
              </Section>
            </div>
          </div>
        </>
      )}
    </Load>
  );
}
