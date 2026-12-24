"use client";
import Link from "next/link";
import { useState } from "react";
import { Snowflake } from "lucide-react";
import { Button, LinkButton } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Field, Input } from "@/components/ui/field";
import { Details, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Rows, Skeleton } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { RouteSign, Tag } from "@/components/ui/tag";
import { You } from "@/features/competitions/leaderboard-page";
import { CompetitionStatus, Phases, registrationOpen } from "@/features/competitions/shared";
import { copy } from "@/features/labs/lab-view";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { useCan } from "@/lib/auth/session";
import { cn } from "@/lib/cn";
import { formOf } from "@/lib/form";
import { count, duration, moment, number, time } from "@/lib/format";
import { useNow } from "@/lib/use-now";

type Competition = Schema["CompetitionOut"];
const at = (competition_id: string) => ({ params: { path: { competition_id } } });

function Countdown({ competition }: { competition: Competition }) {
  const now = useNow();
  const { status, start_at, end_at } = competition;
  const target = status === "live" ? end_at : status === "registration" || status === "scheduled" ? start_at : null;
  if (!target) return null;
  const left = (new Date(target).getTime() - now) / 1000;
  const live = status === "live";
  if (left <= 0) return <p className="font-bold">{live ? "The time is over. Results follow." : "Starts in a moment"}</p>;
  return (
    <p>
      <span className="text-muted">{live ? "Ends in" : "Starts in"}</span>{" "}
      <strong className="nums text-xl font-extrabold">{duration(left)}</strong>
    </p>
  );
}

function Team({ team }: { team: Schema["TeamOut"] }) {
  return (
    <div className="grid gap-2">
      <p>You are in the team <strong>{team.name}</strong> with {count(team.member_count, "member")}.</p>
      <p className="text-sm text-muted">{team.members.join(", ")}</p>
      <div>
        <Button size="sm" onClick={() => void copy(team.id, "Team code")}>Copy the team code</Button>
        <p className="mt-1.5 text-sm text-muted">Send the code to the people who should join.</p>
      </div>
    </div>
  );
}

function Participation({ competition }: { competition: Competition }) {
  const { id, me, status, allow_teams, max_team_size } = competition;
  const { busy, error, run } = useAction();
  const [leaving, setLeaving] = useState(false);
  const can = useCan();
  const open = registrationOpen(status);
  const outcome = (done: string) => ({ done, refresh: ["/competitions"] });
  if (!me?.registered) {
    if (!open || !can("challenge.attempt")) return <p className="text-muted">{open ? "Your role cannot take part." : status === "draft" ? "Registration is not open yet." : "Registration is closed and you do not take part."}</p>;
    return (
      <div className="grid gap-3">
        <p className="text-muted">{allow_teams ? "Register first. Then create a team or join one." : "Register to take part."}</p>
        <Button variant="primary" className="w-fit" busy={busy} onClick={() => void run(() => ok(api.POST("/api/v1/competitions/{competition_id}/register", at(id))), outcome("Registered"))}>Register</Button>
      </div>
    );
  }
  const leave = async () => {
    await run(() => ok(api.POST("/api/v1/competitions/{competition_id}/unregister", at(id))), outcome("You left the competition"));
    setLeaving(false);
  };
  return (
    <div className="grid gap-5">
      {me.team ? <Team team={me.team} /> : <p>You are registered{status === "live" ? ". Solves of the challenges below count now." : "."}</p>}
      {allow_teams && !me.team && open ? (
        <div className="grid gap-4">
          <form className="grid gap-2" onSubmit={(event) => {
            const name = formOf(event).text("name");
            void run(() => ok(api.POST("/api/v1/competitions/{competition_id}/teams", { ...at(id), body: { name } })), { ...outcome("Team created"), inline: true });
          }}>
            <Field label="Create a team" hint={`Up to ${max_team_size} people.`}><Input name="name" placeholder="Name of the team" required minLength={2} maxLength={120} /></Field>
            <Button type="submit" className="w-fit" disabled={busy}>Create team</Button>
          </form>
          <form className="grid gap-2" onSubmit={(event) => {
            const team_id = formOf(event).text("code");
            void run(() => ok(api.POST("/api/v1/competitions/{competition_id}/teams/{team_id}/join", { params: { path: { competition_id: id, team_id } } })), { ...outcome("You joined the team"), inline: true });
          }}>
            <Field label="Join a team" hint="A member of the team can copy it from this page.">
              <Input name="code" placeholder="Team code" className="font-mono" required pattern="[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}" title="The code has 36 characters, like 3f2c…-…" autoComplete="off" />
            </Field>
            <Button type="submit" className="w-fit" disabled={busy}>Join team</Button>
          </form>
          {error ? <p role="alert" className="text-sm font-bold text-bad">{error}</p> : null}
        </div>
      ) : null}
      {open ? <Button size="sm" className="w-fit" disabled={busy} onClick={() => setLeaving(true)}>Leave the competition</Button> : null}
      <Confirm open={leaving} onOpenChange={setLeaving} title="Leave this competition?" action="Leave" busy={busy} onConfirm={() => void leave()}>
        You also leave your team. You can register again until the start.
      </Confirm>
    </div>
  );
}

function Scoreboard({ competition }: { competition: Competition }) {
  const live = competition.status === "live";
  const board = useApi("/api/v1/competitions/{competition_id}/leaderboard", { path: { competition_id: competition.id } }, { refreshInterval: live ? 30_000 : 0 });
  const mine = competition.me?.entity_id;
  return (
    <Section
      title="Scoreboard"
      note={competition.freeze_leaderboard ? `Frozen since ${time(competition.frozen_at)}. Later solves are not shown.` : live ? "Updates every 30 seconds." : undefined}
      actions={competition.freeze_leaderboard ? <Tag tone="info" icon={<Snowflake aria-hidden />}>Frozen</Tag> : null}
    >
      <Load from={board} skeleton={<Rows count={4} />}>
        {({ items }) => items.length === 0 ? <Empty title="No points yet">{live ? "The first solve opens the scoreboard." : "It fills when the competition is live."}</Empty> : (
          <Table label="Scoreboard" className="text-base">
            <Head columns={[{ label: "Rank", right: true }, "Name", { label: "Solved", right: true }, { label: "Points", right: true }]} />
            <tbody>
              {items.map((entry) => (
                <tr key={entry.entity_id} className={cn(entry.entity_id === mine && "font-bold")}>
                  <Cell right className={cn("w-20", entry.rank <= 3 && "text-xl font-extrabold")}>{entry.rank}</Cell>
                  <Cell>{entry.display_name}{entry.entity_id === mine ? <You /> : null}</Cell>
                  <Cell right>{number(entry.solved_count)}</Cell>
                  <Cell right className="font-bold">{number(entry.points)}</Cell>
                </tr>
              ))}
            </tbody>
          </Table>
        )}
      </Load>
    </Section>
  );
}

function Results({ id }: { id: string }) {
  const results = useApi("/api/v1/competitions/{competition_id}/results", { path: { competition_id: id } });
  return (
    <Section title="Results">
      <Load from={results} skeleton={<Rows count={4} />}>
        {({ entries }) => entries.length === 0 ? <Empty title="Nobody scored in this competition" /> : (
          <Table label="Results" className="text-base">
            <Head columns={[{ label: "Rank", right: true }, "Name", "Solved", { label: "Points", right: true }]} />
            <tbody>
              {entries.map((entry) => (
                <tr key={entry.entity_id}>
                  <Cell right className={cn("w-20", entry.rank <= 3 && "text-xl font-extrabold")}>{entry.rank}</Cell>
                  <Cell className="font-bold">{entry.display_name}</Cell>
                  <Cell className="text-sm text-muted">{entry.solved_slugs.join(", ") || "–"}</Cell>
                  <Cell right className="font-bold">{number(entry.points)}</Cell>
                </tr>
              ))}
            </tbody>
          </Table>
        )}
      </Load>
    </Section>
  );
}

export function CompetitionPage({ id }: { id: string }) {
  const competition = useApi("/api/v1/competitions/{competition_id}", { path: { competition_id: id } }, { refreshInterval: 60_000 });
  const can = useCan();
  return (
    <Load from={competition} skeleton={<div className="grid gap-4"><Skeleton className="h-9 w-72" /><Skeleton className="h-24" /><Skeleton className="h-64" /></div>}>
      {(data) => {
        const over = data.status === "finished" || data.status === "archived";
        return (
          <>
            <PageHeader back={{ href: "/competitions", label: "Competitions" }} title={data.title}
              actions={can("competition.manage") ? <LinkButton href={`/admin/competitions/${id}`}>Manage</LinkButton> : null}>
              {data.description}
            </PageHeader>
            <div className="panel mb-10 grid gap-5 p-5">
              <div className="flex flex-wrap items-center justify-between gap-3"><CompetitionStatus status={data.status} /><Countdown competition={data} /></div>
              {data.status === "draft" ? null : <Phases competition={data} />}
            </div>
            <div className="grid gap-10 lg:grid-cols-[minmax(0,1fr)_20rem]">
              <div className="min-w-0">
                {over ? <Results id={id} /> : <Scoreboard competition={data} />}
                <Section title="Challenges">
                  {data.challenges.length === 0 ? <Empty title="No challenges yet">The organiser adds them before the start.</Empty> : (
                    <ul className="panel divide-y divide-line">
                      {data.challenges.map(({ challenge, points }) => (
                        <li key={challenge.id} className="flex items-center gap-4 px-4 py-3">
                          <RouteSign category={challenge.category} />
                          <div className="min-w-0 flex-1">
                            <p className="font-bold">{data.status === "live" || over ? <Link href={`/challenges/${challenge.id}`} className="link">{challenge.title}</Link> : challenge.title}</p>
                            <p className="text-sm text-muted">{challenge.category}</p>
                          </div>
                          <p className="nums font-bold">{number(points ?? challenge.points)} points</p>
                        </li>
                      ))}
                    </ul>
                  )}
                </Section>
              </div>
              <div>
                {over ? null : <Section title="Take part"><Participation competition={data} /></Section>}
                {data.rules ? <Section title="Rules"><p className="break-words whitespace-pre-line">{data.rules}</p></Section> : null}
                <Section title="Facts">
                  <Details items={[
                    ["Starts", moment(data.start_at)], ["Ends", moment(data.end_at)],
                    ...(data.registration_ends_at ? [["Registration until", moment(data.registration_ends_at)] as [string, string]] : []),
                    ["Mode", data.allow_teams ? `Teams of up to ${data.max_team_size}` : "Single players"],
                    ["Participants", number(data.participant_count)], ...(data.allow_teams ? [["Teams", number(data.team_count)] as [string, string]] : []),
                  ]} />
                </Section>
              </div>
            </div>
          </>
        );
      }}
    </Load>
  );
}
