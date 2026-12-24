"use client";
import Link from "next/link";
import { LinkButton } from "@/components/ui/button";
import { Meter, PageHeader } from "@/components/ui/page";
import { RouteLine } from "@/components/ui/route-line";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { Tag } from "@/components/ui/tag";
import { useApi } from "@/lib/api/hooks";

export function PathsPage() {
  const paths = useApi("/api/v1/paths");
  return (
    <>
      <PageHeader title="Learning paths">Challenges in a fixed order. Each one you solve opens the next.</PageHeader>
      <Load from={paths} empty={<Empty title="No learning paths yet" action={<LinkButton href="/challenges">Open the catalogue</LinkButton>}>Until a teacher publishes one, choose challenges yourself.</Empty>}>
        {(all) => (
          <ul className="panel divide-y divide-line">
            {all.map((path) => (
              <li key={path.id} className="relative px-5 py-5 hover:bg-ground">
                <div className="flex items-center gap-3">
                  <h2><Link href={`/paths/${path.id}`} className="after:absolute after:inset-0">{path.title}</Link></h2>
                  {path.is_published ? null : <Tag tone="warn">Draft</Tag>}
                </div>
                {path.description ? <p className="mt-1 max-w-prose text-muted">{path.description}</p> : null}
              </li>
            ))}
          </ul>
        )}
      </Load>
    </>
  );
}

export function PathPage({ id }: { id: string }) {
  const path = useApi("/api/v1/paths/{path_id}", { path: { path_id: id } });
  return (
    <>
      <Load from={path} skeleton={<div className="grid gap-4"><Skeleton className="h-9 w-72" /><Skeleton className="h-80" /></div>}>
        {({ title, description, steps }) => {
          const done = steps.filter((step) => step.status === "completed").length;
          const next = steps.find((step) => step.status === "unlocked");
          return (
            <>
              <PageHeader back={{ href: "/paths", label: "Learning paths" }} title={title}
                actions={next ? <LinkButton variant="primary" href={`/challenges/${next.challenge_id}`}>{done > 0 ? "Continue" : "Start"}</LinkButton> : null}>
                {description}
              </PageHeader>
              {steps.length === 0 ? <Empty title="This path has no challenges yet">Come back when a teacher has added them.</Empty> : (
                <div className="max-w-2xl">
                  <div className="mb-8 grid gap-2">
                    <p className="text-sm">{done === steps.length ? `You solved all ${steps.length}. This path is complete.` : `${done} of ${steps.length} solved`}</p>
                    <Meter value={done} max={steps.length} label="Solved challenges of this path" />
                  </div>
                  <RouteLine
                    label={`Challenges of ${title}`}
                    stops={steps.map((step) => ({
                      key: step.challenge_id,
                      label: step.title,
                      state: step.status === "completed" ? "done" : step === next ? "current" : "ahead",
                      href: step.status === "locked" ? undefined : `/challenges/${step.challenge_id}`,
                      detail: step.status === "completed" ? "Solved" : step.status === "locked" ? "Opens after the one before it" : "Open",
                    }))}
                  />
                </div>
              )}
            </>
          );
        }}
      </Load>
    </>
  );
}
