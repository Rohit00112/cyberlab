"use client";
import { useState, type FormEvent } from "react";
import { Check, Lightbulb } from "lucide-react";
import { useSWRConfig } from "swr";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { Field, Input } from "@/components/ui/field";
import { Details, PageHeader, Section } from "@/components/ui/page";
import { Failure, Load, Skeleton } from "@/components/ui/states";
import { Difficulty, RouteSign, Tag } from "@/components/ui/tag";
import { LabView } from "@/features/labs/lab-view";
import { isActive, useLabActions, useLabs, type Lab } from "@/features/labs/use-labs";
import { ApiError, api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { useCan } from "@/lib/auth/session";
import { count, number } from "@/lib/format";

type Challenge = Schema["ChallengeOut"];
const UUID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i;

/** The address holds the short name or the ID. The API reads one challenge by ID only. */
function useChallenge(name: string) {
  const byId = UUID.test(name);
  const list = useApi(byId ? null : "/api/v1/challenges", { query: { status: "published", limit: 200 } });
  const id = byId ? name : list.data?.find((entry) => entry.slug === name)?.id;
  const one = useApi(id ? "/api/v1/challenges/{challenge_id}" : null, { path: { challenge_id: id ?? "" } });
  const missing = !byId && list.data && !id;
  return { one, error: missing ? new ApiError(404, "There is no published challenge with this name.") : list.error };
}

function HintList({ hints }: { hints: string[] }) {
  return (
    <ol className="panel divide-y divide-line">
      {hints.map((hint, index) => (
        <li key={index} className="flex gap-3 px-4 py-3">
          <Lightbulb aria-hidden className="mt-0.5 size-5 shrink-0" />
          <p className="min-w-0 break-words whitespace-pre-wrap">{hint}</p>
        </li>
      ))}
    </ol>
  );
}

function Hints({ challenge, solved }: { challenge: Challenge; solved: boolean }) {
  const { hints, hints_count: total, hints_revealed: open, hint_penalty: cost } = challenge;
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const reveal = async () => {
    await run(() => ok(api.POST("/api/v1/challenges/{challenge_id}/hints/{hint_index}/reveal", { params: { path: { challenge_id: challenge.id, hint_index: open } } })), {
      refresh: ["/challenges"],
    });
    setAsking(false);
  };
  const can = useCan();
  if (total === 0) return null;
  // The API gives editors every hint and counts no reveals for them.
  if (can("challenge.edit") || can("challenge.create")) return <Section title="Hints" note="You see all of them because you can edit challenges."><HintList hints={hints} /></Section>;
  return (
    <Section title="Hints" note={`${open} of ${total} open. ${cost > 0 ? `Each one lowers your reward by ${count(cost, "point")}.` : "They cost nothing."}`}>
      {open > 0 ? (
        <HintList hints={hints.slice(0, open)} />
      ) : null}
      {!solved && open < total ? (
        <Button className="mt-3" busy={busy} onClick={() => (cost > 0 ? setAsking(true) : void reveal())}>{open === 0 ? "Show a hint" : "Show the next hint"}</Button>
      ) : null}
      <Confirm open={asking} onOpenChange={setAsking} title="Show this hint?" action={`Show it for ${count(cost, "point")}`} busy={busy} onConfirm={() => void reveal()}>
        Your reward for this challenge gets {count(cost, "point")} lower. This cannot be undone.
      </Confirm>
    </Section>
  );
}

function FlagForm({
  challenge,
  lab,
  solved,
  earnedPoints,
  onSolved,
  onReset,
}: {
  challenge: Challenge;
  lab?: Lab;
  solved: boolean;
  earnedPoints: number;
  onSolved: (points: number) => void;
  onReset: () => void;
}) {
  const [flag, setFlag] = useState("");
  const [result, setResult] = useState<Schema["FlagSubmitResult"] | null>(null);
  const [askingReset, setAskingReset] = useState(false);
  const { busy, error, run } = useAction();
  const { mutate } = useSWRConfig();
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!flag.trim()) return;
    setResult(null);
    const answer = await run(
      () => ok(api.POST("/api/v1/challenges/{challenge_id}/submissions", { params: { path: { challenge_id: challenge.id } }, body: { flag: flag.trim(), lab_id: lab?.id } })),
      { inline: true },
    );
    if (!answer) return;
    setResult(answer);
    if (answer.correct) {
      setFlag("");
      onSolved(answer.points);
      // Points, badges, skills, labs and path steps can all change after a solve.
      void mutate(() => true);
    }
  };
  const reset = async () => {
    const answer = await run(
      () => ok(api.POST("/api/v1/challenges/{challenge_id}/reset", { params: { path: { challenge_id: challenge.id } } })),
      { done: "Challenge reset. You can solve it again." },
    );
    if (!answer) return;
    setResult(null);
    setFlag("");
    setAskingReset(false);
    onReset();
    void mutate(() => true);
  };
  if (solved) {
    return (
      <section className="panel p-5" aria-labelledby="flag-title">
        <div className="mb-3 flex items-center justify-between gap-3">
          <h2 id="flag-title">Challenge solved</h2>
          <Tag tone="good" icon={<Check aria-hidden />}>Solved</Tag>
        </div>
        <p role="status" className="flex items-start gap-2 rounded-md bg-good-soft px-3 py-2 font-bold text-good">
          <Check aria-hidden className="mt-0.5 size-5 shrink-0" />
          {earnedPoints > 0
            ? `Challenge solved. You earned ${count(earnedPoints, "point")}. This challenge and its lab are closed.`
            : "Challenge solved. This challenge and its lab are closed."}
        </p>
        {challenge.allow_reset ? (
          <>
            <Button className="mt-3 w-full" disabled={busy} onClick={() => setAskingReset(true)}>
              Reset challenge
            </Button>
            <Confirm
              open={askingReset}
              onOpenChange={setAskingReset}
              title="Reset this challenge?"
              action="Reset challenge"
              busy={busy}
              onConfirm={() => void reset()}
            >
              Your solve, revealed hints, and points earned for this challenge are cleared so you can solve it again.
            </Confirm>
          </>
        ) : null}
      </section>
    );
  }
  const correct = result?.correct;
  return (
    <section className="panel p-5" aria-labelledby="flag-title">
      <div className="mb-3 flex items-center justify-between gap-3">
        <h2 id="flag-title">Submit the flag</h2>
      </div>
      <form onSubmit={submit} className="grid gap-3">
        <Field label="Flag" hint={challenge.flag_format ? <>Format: <code className="font-mono">{challenge.flag_format}</code></> : undefined} error={error ?? (result && !correct ? result.message : null)}>
          <Input value={flag} onChange={(event) => setFlag(event.target.value)} className="font-mono" autoComplete="off" autoCapitalize="off" spellCheck={false} maxLength={500} required />
        </Field>
        <Button type="submit" variant="primary" busy={busy}>Submit flag</Button>
        {lab ? (
          <p className="text-sm text-muted">The flag is checked against your running lab.</p>
        ) : !["", "none", "static"].includes(challenge.environment_type) ? (
          <p className="text-sm text-muted">Start your lab before submitting its session flag.</p>
        ) : null}
      </form>
    </section>
  );
}

function LabSection({ challenge, labs, solved }: { challenge: Challenge; labs: ReturnType<typeof useLabs>; solved: boolean }) {
  const { busy, launch } = useLabActions();
  return (
    <section className="panel p-5" aria-labelledby="lab-title">
      <h2 id="lab-title" className="mb-3">Lab</h2>
      <Load from={labs} skeleton={<Skeleton className="h-20" />}>
        {(all) => {
          const mine = all.filter((lab) => lab.challenge_id === challenge.id);
          const lab = mine.find(isActive) ?? mine[0];
          if (solved) {
            return lab ? <LabView lab={lab} closed /> : <p className="text-sm text-muted">Challenge solved. This lab is closed.</p>;
          }
          return (
            <div className="grid gap-4">
              {lab ? <LabView lab={lab} /> : <p className="text-sm text-muted">Your own machine for this challenge. It stops by itself when its time is over.</p>}
              {!lab || ["failed", "terminated"].includes(lab.status) ? <Button className="w-fit" busy={busy} onClick={() => void launch(challenge.id)}>Start lab</Button> : null}
            </div>
          );
        }}
      </Load>
    </section>
  );
}

function Body({ challenge }: { challenge: Challenge }) {
  const can = useCan();
  const hasLab = challenge.environment_type === "docker" && can("lab.launch");
  const labs = useLabs(hasLab);
  const progress = useApi("/api/v1/submissions/status");
  const [justSolved, setJustSolved] = useState<number | null>(null);
  const status = progress.data?.[challenge.id];
  const solved = Boolean(status?.solved) || justSolved !== null;
  const earnedPoints = justSolved ?? status?.points ?? 0;
  const running = labs.data?.find((lab) => lab.challenge_id === challenge.id && lab.status === "running");
  return (
    <>
      <PageHeader back={{ href: "/challenges", label: "Challenges" }} sign={<RouteSign category={challenge.category} size="lg" />} title={challenge.title}>
        <p>{challenge.description}</p>
      </PageHeader>
      <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_21rem]">
        <div className="min-w-0">
            <Section title="Instructions">
              <div className="max-w-prose break-words whitespace-pre-wrap">{challenge.instructions || "This challenge has no more instructions."}</div>
            </Section>
            {can("submission.create") ? <Hints challenge={challenge} solved={solved} /> : null}
            {challenge.prerequisites.length > 0 ? (
              <Section title="Know this first">
                <ul className="list-disc pl-5">{challenge.prerequisites.map((item) => <li key={item}>{item}</li>)}</ul>
              </Section>
            ) : null}
        </div>
        <aside aria-label="Flag, lab and facts" className="grid content-start gap-5">
          {can("submission.create") ? <FlagForm challenge={challenge} lab={running} solved={solved} earnedPoints={earnedPoints} onSolved={setJustSolved} onReset={() => setJustSolved(null)} /> : null}
          {hasLab ? <LabSection challenge={challenge} labs={labs} solved={solved} /> : null}
          <div className="px-1">
            <Details
              items={[
                ["Points", <strong key="points" className="nums">{number(challenge.points)}</strong>],
                ["Level", <Difficulty key="level" level={challenge.difficulty} />],
                ["Category", challenge.category],
                ...(challenge.estimated_minutes ? [["Takes about", count(challenge.estimated_minutes, "minute")] as [string, string]] : []),
                ...(status?.attempts ? [["Your attempts", number(status.attempts)] as [string, string]] : []),
                ...(challenge.author?.display_name ? [["Author", challenge.author.display_name] as [string, string]] : []),
              ]}
            />
            {challenge.skills.length > 0 ? (
              <>
                <h3 className="mt-5 mb-2">Skills</h3>
                <ul className="flex flex-wrap gap-1.5">{challenge.skills.map((skill) => <li key={skill}><Tag>{skill}</Tag></li>)}</ul>
              </>
            ) : null}
          </div>
        </aside>
      </div>
    </>
  );
}

export function ChallengePage({ name }: { name: string }) {
  const { one, error } = useChallenge(name);
  if (error) return <Failure error={error} />;
  return <Load from={one} skeleton={<div className="grid gap-4"><Skeleton className="h-10 w-2/3" /><Skeleton className="h-40" /></div>}>{(challenge) => <Body challenge={challenge} />}</Load>;
}
