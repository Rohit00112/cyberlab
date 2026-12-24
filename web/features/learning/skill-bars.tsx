import type { Schema } from "@/lib/api/client";
import { Meter } from "@/components/ui/page";
import { count } from "@/lib/format";

type Entry = Pick<Schema["SkillScore"], "score" | "solved_count"> & { id: string; name: string };

/** Scores from 0 to 100, highest first. Every bar has its number next to it. */
export function SkillBars({ skills }: { skills: Entry[] }) {
  return (
    <ul className="grid gap-4">
      {[...skills].sort((a, b) => b.score - a.score).map(({ id, name, score, solved_count }) => (
        <li key={id} className="grid grid-cols-[1fr_auto] items-baseline gap-x-4 gap-y-1">
          <span className="font-bold">{name}</span>
          <span className="nums text-sm"><span className="text-muted">{count(solved_count, "solve")}</span> <strong className="ml-2 text-base">{score}</strong></span>
          <Meter value={score} label={`${name}, score out of 100`} className="col-span-2" />
        </li>
      ))}
    </ul>
  );
}

export const fromScores = (skills: Schema["SkillScore"][]): Entry[] =>
  skills.filter(({ score }) => score > 0).map(({ skill, score, solved_count }) => ({ id: skill.id, name: skill.name, score, solved_count }));
