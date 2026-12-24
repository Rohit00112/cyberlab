"use client";
import Link from "next/link";
import { usePathname, useSearchParams } from "next/navigation";
import { Check, FlaskConical, Search } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Choices } from "@/components/ui/choices";
import { Input, Select } from "@/components/ui/field";
import { PageHeader } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { Difficulty, RouteSign, Tag } from "@/components/ui/tag";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { CATEGORIES } from "@/lib/categories";
import { count, number } from "@/lib/format";

type Challenge = Schema["ChallengeOut"];
const LEVELS = [
  { value: "", label: "All levels" },
  { value: "beginner", label: "Beginner" },
  { value: "intermediate", label: "Intermediate" },
  { value: "advanced", label: "Advanced" },
];

/** Filters live in the address, so a filtered list can be shared and survives going back. */
function useFilters() {
  const params = useSearchParams();
  const path = usePathname();
  const get = (name: string) => params.get(name) ?? "";
  const set = (changes: Record<string, string>) => {
    const next = new URLSearchParams(params);
    for (const [name, value] of Object.entries(changes)) {
      if (value) next.set(name, value);
      else next.delete(name);
    }
    window.history.replaceState(null, "", next.size > 0 ? `${path}?${next}` : path);
  };
  return { get, set };
}

function Row({ challenge, status }: { challenge: Challenge; status?: Schema["ChallengeSubmissionStatus"] }) {
  return (
    <li className="relative grid grid-cols-[auto_1fr_auto] items-start gap-x-4 px-4 py-3.5 transition-colors focus-within:bg-ground hover:bg-ground">
      <RouteSign category={challenge.category} className="mt-0.5" />
      <div className="min-w-0">
        <h2 className="text-base">
          <Link href={`/challenges/${challenge.slug}`} className="outline-none after:absolute after:inset-0 focus-visible:after:outline-3 focus-visible:after:-outline-offset-3 focus-visible:after:outline-[var(--focus)]">
            {challenge.title}
          </Link>
        </h2>
        <p className="line-clamp-2 text-sm text-muted">{challenge.description}</p>
        <div className="mt-1.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
          <span className="text-muted">{challenge.category}</span>
          <Difficulty level={challenge.difficulty} />
          {challenge.environment_type === "docker" ? <span className="inline-flex items-center gap-1.5"><FlaskConical aria-hidden className="size-4" />Lab</span> : null}
          {status?.solved ? <Tag tone="good" icon={<Check aria-hidden />}>Solved</Tag> : status?.attempts ? <Tag>{count(status.attempts, "attempt")}</Tag> : null}
        </div>
      </div>
      <p className="nums text-right text-lg leading-6 font-extrabold">
        {number(challenge.points)}<span className="block text-xs font-normal text-muted">points</span>
      </p>
    </li>
  );
}

export function Catalogue() {
  const challenges = useApi("/api/v1/challenges", { query: { status: "published", limit: 200 } });
  const progress = useApi("/api/v1/submissions/status");
  const { get, set } = useFilters();
  const [query, category, level, environment] = [get("q"), get("category"), get("level"), get("environment")];
  const filtered = Boolean(query || category || level || environment);
  const clear = () => set({ q: "", category: "", level: "", environment: "" });
  const matches = ({ title, description, skills, ...challenge }: Challenge) =>
    `${title} ${description} ${skills.join(" ")}`.toLowerCase().includes(query.trim().toLowerCase()) &&
    (!category || challenge.category === category) &&
    (!level || challenge.difficulty === level) &&
    (!environment || (environment === "lab") === (challenge.environment_type === "docker"));
  return (
    <>
      <PageHeader title="Challenges">Find the flag, submit it and earn its points. Hints cost points on some challenges.</PageHeader>
      <div role="search" className="mb-5 flex flex-wrap gap-3">
        <span className="relative min-w-56 flex-1">
          <Search aria-hidden className="absolute top-3 left-3 size-4 text-muted" />
          <Input type="search" aria-label="Search by title, text or skill" placeholder="Title, text or skill" value={query} onChange={(event) => set({ q: event.target.value })} className="pl-9" />
        </span>
        <Select aria-label="Category" value={category} onChange={(event) => set({ category: event.target.value })} className="w-full sm:w-52">
          <option value="">All categories</option>
          {CATEGORIES.map(({ name }) => <option key={name}>{name}</option>)}
        </Select>
        <Select aria-label="Environment" value={environment} onChange={(event) => set({ environment: event.target.value })} className="w-full sm:w-44">
          <option value="">Lab or not</option>
          <option value="lab">With a lab</option>
          <option value="none">Without a lab</option>
        </Select>
        <Choices label="Level" value={level} options={LEVELS} onChange={(value) => set({ level: value })} />
      </div>
      <Load from={challenges} empty={<Empty title="No challenges yet">Challenges appear here when a teacher publishes them.</Empty>}>
        {(all) => {
          const shown = all.filter(matches);
          const solved = Object.values(progress.data ?? {}).filter((entry) => entry.solved).length;
          return (
            <>
              <p aria-live="polite" className="mb-2 flex flex-wrap items-center gap-x-4 text-sm text-muted">
                <span>{filtered ? `${shown.length} of ${count(all.length, "challenge")}` : count(all.length, "challenge")}{solved > 0 ? `, ${solved} solved by you` : ""}</span>
                {filtered ? <button type="button" className="link text-ink" onClick={clear}>Clear the filters</button> : null}
              </p>
              {shown.length === 0 ? (
                <Empty title="No challenge matches" action={<Button onClick={clear}>Clear the filters</Button>}>Try another word or fewer filters.</Empty>
              ) : (
                <ul className="panel divide-y divide-line overflow-hidden">
                  {shown.map((challenge) => <Row key={challenge.id} challenge={challenge} status={progress.data?.[challenge.id]} />)}
                </ul>
              )}
            </>
          );
        }}
      </Load>
    </>
  );
}
