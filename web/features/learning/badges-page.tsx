"use client";
import { useState } from "react";
import { Search } from "lucide-react";
import { Choices } from "@/components/ui/choices";
import { Input } from "@/components/ui/field";
import { Meter, PageHeader } from "@/components/ui/page";
import { Empty, Load } from "@/components/ui/states";
import { BadgeIcon, requirement } from "@/features/learning/badge-icon";
import { useApi } from "@/lib/api/hooks";
import { cn } from "@/lib/cn";
import { day } from "@/lib/format";

export function BadgesPage() {
  const badges = useApi("/api/v1/badges");
  const mine = useApi("/api/v1/badges/me");
  const [show, setShow] = useState<"all" | "earned" | "open">("all");
  const [query, setQuery] = useState("");
  const earned = new Map(mine.data?.map((badge) => [badge.code, badge.earned_at]));
  return (
    <>
      <PageHeader title="Badges">You get a badge as soon as you meet its rule.</PageHeader>
      <Load from={badges} empty={<Empty title="No badges yet">A teacher can create them.</Empty>}>
        {(all) => {
          const text = query.trim().toLowerCase();
          const shown = all.filter((badge) =>
            (show === "all" || earned.has(badge.code) === (show === "earned")) &&
            `${badge.name} ${badge.description ?? ""} ${badge.skill_name ?? ""}`.toLowerCase().includes(text));
          const have = all.filter((badge) => earned.has(badge.code)).length;
          return (
            <>
              <div className="mb-6 grid max-w-md gap-2">
                <p className="text-sm">{have} of {all.length} earned</p>
                <Meter value={have} max={all.length} label="Earned badges" />
              </div>
              <div role="search" className="mb-5 flex flex-wrap gap-3">
                <Choices label="Show" value={show} onChange={setShow} options={[{ value: "all", label: "All" }, { value: "earned", label: "Earned" }, { value: "open", label: "Not earned" }]} />
                <span className="relative min-w-56 flex-1 sm:max-w-sm">
                  <Search aria-hidden className="absolute top-3 left-3 size-4 text-muted" />
                  <Input type="search" aria-label="Search by name or skill" placeholder="Name or skill" value={query} onChange={(event) => setQuery(event.target.value)} className="pl-9" />
                </span>
              </div>
              {shown.length === 0 ? <Empty title="No badge matches">Try another word or show all badges.</Empty> : (
                <ul className="grid gap-x-8 sm:grid-cols-2">
                  {shown.map((badge) => {
                    const at = earned.get(badge.code);
                    return (
                      <li key={badge.id} className="flex items-start gap-4 border-t border-line py-4">
                        <BadgeIcon badge={badge} locked={!at} />
                        <div className="min-w-0">
                          <h2 className="text-base">{badge.name}</h2>
                          {badge.description ? <p className="text-sm text-muted">{badge.description}</p> : null}
                          <p className={cn("mt-1 text-sm", at && "font-bold text-good")}>{at ? `Earned on ${day(at)}` : requirement(badge)}</p>
                          {badge.skill_name ? <p className="text-sm text-muted">Skill: {badge.skill_name}</p> : null}
                        </div>
                      </li>
                    );
                  })}
                </ul>
              )}
            </>
          );
        }}
      </Load>
    </>
  );
}
