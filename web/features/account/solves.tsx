import Link from "next/link";
import type { Schema } from "@/lib/api/client";
import { Tag } from "@/components/ui/tag";
import { day, number } from "@/lib/format";

export function Solves({ solves, linked = true }: { solves: Schema["ProfileSolve"][]; linked?: boolean }) {
  return (
    <ul className="panel divide-y divide-line">
      {solves.map((solve) => (
        <li key={solve.challenge_id} className="flex items-start justify-between gap-4 px-4 py-3">
          <div className="min-w-0">
            <p className="font-bold">{linked ? <Link href={`/challenges/${solve.slug}`} className="link">{solve.title}</Link> : solve.title}</p>
            <ul className="mt-1.5 flex flex-wrap gap-1.5">{solve.skills.map((skill) => <li key={skill}><Tag className="font-normal">{skill}</Tag></li>)}</ul>
          </div>
          <div className="shrink-0 text-right">
            <p className="nums font-bold">{number(solve.points)} points</p>
            <p className="text-sm text-muted">{day(solve.solved_at)}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}
