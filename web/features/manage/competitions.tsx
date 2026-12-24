"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState, type ReactNode } from "react";
import { Bars } from "@/components/ui/bars";
import { Button, LinkButton } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Checkbox, Field, FormError, Input, Select, Textarea } from "@/components/ui/field";
import { Figures, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Cell, Head, Table } from "@/components/ui/table";
import { RouteSign } from "@/components/ui/tag";
import { CompetitionList, StatusFilter } from "@/features/competitions/competitions-page";
import { CompetitionStatus, Phases } from "@/features/competitions/shared";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { formOf } from "@/lib/form";
import { count, duration, fromLocalInput, number, percent, toLocalInput } from "@/lib/format";

type Competition = Schema["CompetitionOut"];
const at = (competition_id: string) => ({ params: { path: { competition_id } } });
const back = { href: "/admin/competitions", label: "Competitions" };
const waiting = <div className="grid gap-4"><Skeleton className="h-9 w-72" /><Skeleton className="h-24" /><Skeleton className="h-64" /></div>;

export function ManageCompetitions() {
  const [status, setStatus] = useState("");
  const list = useApi("/api/v1/competitions", { query: { status_filter: status || undefined } }, { keepPreviousData: true });
  return (
    <>
      <PageHeader title="Run competitions" actions={<><StatusFilter drafts value={status} onChange={setStatus} /><LinkButton variant="primary" href="/admin/competitions/new">New competition</LinkButton></>} />
      <Load from={list} empty={<Empty title="No competitions here">Create one. It stays a draft until you open registration.</Empty>}>
        {(items) => <CompetitionList items={items} base="/admin/competitions" />}
      </Load>
    </>
  );
}

function CompetitionForm({ competition, onSaved, children }: { competition?: Competition; onSaved: (saved: Competition) => void; children?: ReactNode }) {
  const { busy, error, run, setError } = useAction();
  const [teams, setTeams] = useState(competition?.allow_teams ?? false);
  return (
    <form className="grid max-w-3xl gap-5 sm:grid-cols-2" onSubmit={async (event) => {
      const form = formOf(event);
      const body = {
        title: form.text("title"),
        description: form.maybe("description"),
        rules: form.maybe("rules"),
        start_at: fromLocalInput(form.text("start_at")),
        end_at: fromLocalInput(form.text("end_at")),
        registration_ends_at: fromLocalInput(form.text("registration_ends_at")),
        scoring_mode: form.text("scoring_mode"),
        allow_teams: teams,
        max_team_size: form.number("max_team_size") ?? competition?.max_team_size ?? 4,
      };
      if (body.start_at && body.end_at && body.start_at >= body.end_at) return setError("The end must be after the start.");
      const saved = await run(
        () => competition
          ? ok(api.PATCH("/api/v1/competitions/{competition_id}", { ...at(competition.id), body }))
          : ok(api.POST("/api/v1/competitions", { body })),
        { inline: true, done: competition ? "Changes saved" : "Competition created", refresh: ["/competitions"] },
      );
      if (saved) onSaved(saved);
    }}>
      <Field label="Title" className="sm:col-span-2"><Input name="title" defaultValue={competition?.title} required maxLength={200} /></Field>
      <Field label="Description" optional className="sm:col-span-2"><Textarea name="description" rows={3} defaultValue={competition?.description ?? ""} /></Field>
      <Field label="Rules" optional hint="Everybody sees them when the competition is scheduled." className="sm:col-span-2"><Textarea name="rules" defaultValue={competition?.rules ?? ""} /></Field>
      <Field label="Start" hint="In your time zone. Needed before you can schedule."><Input type="datetime-local" name="start_at" defaultValue={toLocalInput(competition?.start_at)} /></Field>
      <Field label="End"><Input type="datetime-local" name="end_at" defaultValue={toLocalInput(competition?.end_at)} /></Field>
      <Field label="Registration until" optional hint="Shown to participants. Registration closes when the competition starts."><Input type="datetime-local" name="registration_ends_at" defaultValue={toLocalInput(competition?.registration_ends_at)} /></Field>
      <Field label="Points">
        <Select name="scoring_mode" defaultValue={competition?.scoring_mode ?? "standard"}>
          <option value="standard">The points of each challenge</option>
          <option value="override">Own points for this competition</option>
        </Select>
      </Field>
      <Checkbox checked={teams} onChange={(event) => setTeams(event.target.checked)} className="self-center">People can form teams</Checkbox>
      <Field label="People per team"><Input type="number" name="max_team_size" min={1} max={10} defaultValue={competition?.max_team_size ?? 4} disabled={!teams} /></Field>
      <div className="grid gap-4 sm:col-span-2">
        <FormError>{error}</FormError>
        <div className="flex gap-2"><Button type="submit" variant="primary" busy={busy}>{competition ? "Save changes" : "Create competition"}</Button>{children}</div>
      </div>
    </form>
  );
}

export function NewCompetition() {
  const router = useRouter();
  return (
    <>
      <PageHeader back={back} title="New competition">It starts as a draft. Add challenges and open registration on the next page.</PageHeader>
      <CompetitionForm onSaved={({ id }) => router.push(`/admin/competitions/${id}`)}><LinkButton href="/admin/competitions">Cancel</LinkButton></CompetitionForm>
    </>
  );
}

type Move = Schema["CompetitionTransitionIn"]["action"];
const MOVES: Record<string, { action: Move; label: string; text: string } | undefined> = {
  draft: { action: "start_registration", label: "Open registration", text: "Everybody can see the competition and register. It cannot go back to a draft." },
  registration: { action: "schedule", label: "Schedule", text: "The challenges are locked and the rules become visible. The competition then starts by itself at its start time." },
  scheduled: { action: "start", label: "Start now", text: "Registration closes and solves count from now on. This works only after the planned start time." },
  live: { action: "finish", label: "Finish", text: "No more solves count, and the results are published. This cannot be undone." },
  finished: { action: "archive", label: "Archive", text: "The competition moves to the archive. This cannot be undone." },
};

function Steps({ competition }: { competition: Competition }) {
  const { id, status, freeze_leaderboard: frozen } = competition;
  const { busy, run } = useAction();
  // The dialog keeps the step it was opened for, while the page behind it already shows the next one.
  const [asked, setAsked] = useState(MOVES[status]);
  const [asking, setAsking] = useState(false);
  const move = MOVES[status];
  const go = async () => {
    if (asked) await run(() => ok(api.POST("/api/v1/competitions/{competition_id}/transition", { ...at(id), body: { action: asked.action } })), { done: "Phase changed", refresh: ["/competitions"] });
    setAsking(false);
  };
  const freeze = () =>
    run(() => ok(frozen ? api.POST("/api/v1/competitions/{competition_id}/unfreeze", at(id)) : api.POST("/api/v1/competitions/{competition_id}/freeze", at(id))), {
      done: frozen ? "Scoreboard shows new solves again" : "Scoreboard frozen", refresh: ["/competitions"],
    });
  return (
    <div className="panel mb-10 grid gap-6 p-5">
      <Phases competition={competition} />
      <div className="flex flex-wrap items-center gap-2">
        {move ? <Button variant="primary" disabled={busy} onClick={() => { setAsked(move); setAsking(true); }}>{move.label}</Button> : null}
        {status === "live" || status === "scheduled" ? <Button disabled={busy} onClick={() => void freeze()}>{frozen ? "Unfreeze the scoreboard" : "Freeze the scoreboard"}</Button> : null}
        {frozen ? <p className="text-sm text-muted">The scoreboard stays as it was when you froze it.</p> : null}
      </div>
      {asked ? <Confirm open={asking} onOpenChange={setAsking} title={`${asked.label}?`} action={asked.label} busy={busy} onConfirm={() => void go()}>{asked.text}</Confirm> : null}
    </div>
  );
}

function ChallengeSet({ competition }: { competition: Competition }) {
  const { id, challenges, scoring_mode, status } = competition;
  const all = useApi("/api/v1/challenges", { query: { status: "published", limit: 200 } });
  const { busy, run } = useAction();
  const open = status === "draft" || status === "registration";
  const own = scoring_mode === "override";
  const used = new Set(challenges.map(({ challenge }) => challenge.id));
  const free = all.data?.filter((challenge) => !used.has(challenge.id)) ?? [];
  return (
    <Section title="Challenges" note={open ? "You can change them until the competition is scheduled." : "Locked, because the competition is scheduled or later."}>
      {challenges.length === 0 ? <Empty title="No challenges yet">Add at least one before you schedule.</Empty> : (
        <ul className="panel divide-y divide-line">
          {challenges.map(({ challenge, points }) => (
            <li key={challenge.id} className="flex items-center gap-4 px-4 py-2.5">
              <RouteSign category={challenge.category} size="sm" />
              <span className="min-w-0 flex-1 font-bold">{challenge.title}</span>
              <span className="nums text-sm">{number(points ?? challenge.points)} points</span>
              {open ? (
                <Button size="sm" disabled={busy} aria-label={`Remove ${challenge.title}`} onClick={() => void run(() => ok(api.DELETE("/api/v1/competitions/{competition_id}/challenges/{challenge_id}", { params: { path: { competition_id: id, challenge_id: challenge.id } } })), { refresh: ["/competitions"] })}>Remove</Button>
              ) : null}
            </li>
          ))}
        </ul>
      )}
      {open && free.length > 0 ? (
        <form className="mt-4 flex flex-wrap items-end gap-3" onSubmit={async (event) => {
          const form = formOf(event);
          const body = { challenge_id: form.text("challenge_id"), points: own ? form.number("points") : null };
          const added = await run(() => ok(api.POST("/api/v1/competitions/{competition_id}/challenges", { ...at(id), body })), { refresh: ["/competitions"] });
          if (added) form.element.reset();
        }}>
          <Field label="Add a challenge" className="w-full sm:w-80">
            <Select name="challenge_id" required defaultValue="">
              <option value="" disabled>Choose one</option>
              {free.map((challenge) => <option key={challenge.id} value={challenge.id}>{challenge.title} ({challenge.points})</option>)}
            </Select>
          </Field>
          {own ? <Field label="Points here" className="w-32"><Input type="number" name="points" min={0} placeholder="Same" /></Field> : null}
          <Button type="submit" disabled={busy}>Add</Button>
        </form>
      ) : null}
    </Section>
  );
}

export function ManageCompetition({ id }: { id: string }) {
  const competition = useApi("/api/v1/competitions/{competition_id}", { path: { competition_id: id } });
  return (
    <>
      <Load from={competition} skeleton={waiting}>
        {(data) => {
          const locked = ["live", "finished", "archived"].includes(data.status);
          return (
            <>
              <PageHeader back={back} title={data.title} actions={<><LinkButton href={`/admin/competitions/${id}/analytics`}>Statistics</LinkButton><LinkButton href={`/competitions/${id}`}>Open its page</LinkButton></>}>
                {count(data.participant_count, "participant")}, {count(data.team_count, "team")}
              </PageHeader>
              <Steps competition={data} />
              <ChallengeSet competition={data} />
              <Section title="Details">
                {locked ? <p className="text-muted">They are locked, because the competition is live or over.</p> : <CompetitionForm key={data.updated_at} competition={data} onSaved={() => {}} />}
              </Section>
            </>
          );
        }}
      </Load>
    </>
  );
}

export function CompetitionStatistics({ id }: { id: string }) {
  const stats = useApi("/api/v1/competitions/{competition_id}/analytics", { path: { competition_id: id } });
  return (
    <>
      <Load from={stats} skeleton={waiting}>
        {(data) => {
          const possible = data.participant_count * data.per_challenge.length;
          return (
            <>
              <PageHeader back={{ href: `/admin/competitions/${id}`, label: data.title }} title="Statistics" actions={<CompetitionStatus status={data.status} />} />
              <Figures items={[
                { label: "Participants", value: number(data.participant_count) }, { label: "Solves", value: number(data.total_solves) },
                { label: "Of all possible solves", value: possible > 0 ? percent(data.total_solves / possible) : "–" },
              ]} />
              <Section title="Challenges">
                {data.per_challenge.length === 0 ? <Empty title="No challenges in this competition" /> : (
                  <Table label="Challenges">
                    <Head columns={["Challenge", { label: "Solves", right: true }, { label: "Solved by", right: true }, { label: "First solve after", right: true }]} />
                    <tbody>
                      {data.per_challenge.map((row) => (
                        <tr key={row.challenge_id}>
                          <Cell><Link className="link" href={`/analytics/challenges/${row.challenge_id}`}>{row.title}</Link></Cell>
                          <Cell right>{number(row.solves)}</Cell>
                          <Cell right>{percent(row.solve_rate)}</Cell>
                          <Cell right>{duration(row.time_to_first_solve_seconds)}</Cell>
                        </tr>
                      ))}
                    </tbody>
                  </Table>
                )}
              </Section>
              <Section title="Scores" note="Number of participants per range of points.">
                {data.score_distribution.length === 0 ? <Empty title="Nobody has points yet" /> : (
                  <div className="panel p-4"><Bars label="Participants per range of points" items={data.score_distribution.map(({ bucket, count: people }) => ({ key: String(bucket), name: `from ${number(bucket)}`, value: people, shown: number(people) }))} /></div>
                )}
              </Section>
            </>
          );
        }}
      </Load>
    </>
  );
}
