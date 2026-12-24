"use client";
import Link from "next/link";
import { useCallback, useState } from "react";
import { ChevronLeft } from "lucide-react";
import { Button, LinkButton } from "@/components/ui/button";
import { Empty, Failure, Skeleton } from "@/components/ui/states";
import { Tag } from "@/components/ui/tag";
import { TERMINAL_STATUS, TerminalPane, type TerminalState } from "@/features/labs/lab-terminal";
import { LabStatus, TimeLeft } from "@/features/labs/lab-view";
import { useLabs } from "@/features/labs/use-labs";
import { useApi } from "@/lib/api/hooks";

/** Full-page interactive shell for a running lab container. */
export function LabTerminalPage({ labId }: { labId: string }) {
  const labs = useLabs(true);
  const progress = useApi("/api/v1/submissions/status");
  const { mutate: mutateLabs } = labs;
  const { mutate: mutateProgress } = progress;
  const [state, setState] = useState<TerminalState>("connecting");
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  const handleStateChange = useCallback(
    (next: TerminalState, nextError: string | null) => {
      setState(next);
      setError(nextError);
      if (next === "disconnected" || next === "error") {
        void mutateLabs();
        void mutateProgress();
      }
    },
    [mutateLabs, mutateProgress],
  );

  const lab = labs.data?.find((entry) => entry.id === labId);
  const backHref = lab ? `/challenges/${lab.challenge_id}` : "/labs";
  const backLabel = lab ? "Challenge" : "Labs";
  const solved = Boolean(lab && progress.data?.[lab.challenge_id]?.solved);
  const running = lab?.status === "running" && !solved;
  const badge = TERMINAL_STATUS[state];

  return (
    <div className="grid gap-4">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <Link href={backHref} className="mb-1 -ml-1 inline-flex items-center gap-1 text-sm hover:underline">
            <ChevronLeft aria-hidden className="size-4" />
            {backLabel}
          </Link>
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h1 className="truncate">{lab?.challenge_title ?? "Lab terminal"}</h1>
            {lab ? <LabStatus status={lab.status} /> : null}
            {running && lab.expires_at ? <TimeLeft until={lab.expires_at} /> : null}
          </div>
        </div>
        {running ? (
          <div className="flex items-center gap-2">
            <Tag tone={badge.tone}>{badge.label}</Tag>
            {state === "disconnected" || state === "error" ? (
              <Button size="sm" onClick={() => setAttempt((n) => n + 1)}>Reconnect</Button>
            ) : null}
          </div>
        ) : null}
      </header>

      {labs.error ? (
        <Failure error={labs.error} retry={() => void labs.mutate()} />
      ) : labs.isLoading || !labs.data ? (
        <Skeleton className="h-[calc(100dvh-12rem)] min-h-[24rem]" />
      ) : !lab ? (
        <Empty title="Lab not found" action={<LinkButton variant="primary" href="/labs">Go to Labs</LinkButton>}>
          This lab does not exist or you do not have access to it.
        </Empty>
      ) : solved || !running ? (
        <Empty
          title={solved ? "Challenge solved — lab closed" : "Lab is not running"}
          action={<LinkButton variant="primary" href={backHref}>Open challenge</LinkButton>}
        >
          {solved
            ? "This challenge is solved and its lab has been closed."
            : "Start or reset the lab to open an interactive terminal session."}
        </Empty>
      ) : (
        <>
          {error ? (
            <p role="alert" className="rounded-md border border-bad bg-bad-soft px-3 py-2 text-sm text-bad">
              {error}
            </p>
          ) : null}
          <TerminalPane
            labId={lab.id}
            attempt={attempt}
            onStateChange={handleStateChange}
            className="h-[calc(100dvh-12rem)] min-h-[24rem] w-full overflow-hidden rounded-md border border-line bg-[#141a20] p-2"
          />
        </>
      )}
    </div>
  );
}
