"use client";
import { useState, type ReactNode } from "react";
import { Check, CircleAlert, Copy, ExternalLink, LoaderCircle, Square, Terminal } from "lucide-react";
import { Button, LinkButton } from "@/components/ui/button";
import { Confirm } from "@/components/ui/dialog";
import { RouteLine, type Stop } from "@/components/ui/route-line";
import { Tag, type Tone } from "@/components/ui/tag";
import { toast } from "@/components/ui/toast";
import { LabLogs } from "@/features/labs/lab-logs";
import { LabTerminalDock } from "@/features/labs/lab-terminal";
import { canReset, isMoving, useLabActions, type Lab } from "@/features/labs/use-labs";
import { duration, time, words } from "@/lib/format";
import { useNow } from "@/lib/use-now";

const TONES: Record<string, Tone> = { running: "good", failed: "bad", stopped: "plain", expired: "plain", terminated: "plain" };

export function LabStatus({ status }: { status: string }) {
  const icon =
    status === "running" ? <Check aria-hidden /> : status === "failed" ? <CircleAlert aria-hidden />
    : status in TONES ? <Square aria-hidden /> : <LoaderCircle aria-hidden className="animate-spin" />;
  return <Tag tone={TONES[status] ?? "info"} icon={icon}>{words(status)}</Tag>;
}

const START = [
  ["queued", "Queued"],
  ["provisioning", "Machine is created"],
  ["starting", "Machine starts"],
  ["running", "Ready"],
] as const;

/** Where a new lab is on its way to a running machine. */
export function LabStart({ status }: { status: string }) {
  const at = Math.max(0, START.findIndex(([name]) => name === (status === "resetting" ? "provisioning" : status)));
  const stops: Stop[] = START.map(([key, label], index) => ({
    key, label, state: index < at ? "done" : index === at ? "current" : "ahead",
  }));
  return <div aria-live="polite"><RouteLine stops={stops} label="Start of the lab" /></div>;
}

export function TimeLeft({ until }: { until: string }) {
  const seconds = (new Date(until).getTime() - useNow()) / 1000;
  if (seconds <= 0) return <span>Time is up. The machine stops now.</span>;
  return (
    <span className={seconds < 600 ? "font-bold text-warn" : undefined}>
      <span className="nums">{duration(seconds)}</span> left, until {time(until)}
    </span>
  );
}

export async function copy(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast.good(`${what} copied`);
  } catch {
    toast.bad("The browser did not allow copying. Select the text and copy it.");
  }
}

export function Connection({ children }: { children: string }) {
  return (
    <div className="flex items-start gap-2 rounded-md bg-sunken p-3">
      <p className="min-w-0 flex-1 font-mono text-sm break-words whitespace-pre-wrap">{children}</p>
      <Button size="sm" square variant="quiet" aria-label="Copy the connection details" onClick={() => void copy(children, "Connection details")}>
        <Copy aria-hidden />
      </Button>
    </div>
  );
}

/** One lab with everything a person can do in its present state. */
export function LabView({ lab, extra, closed = false }: { lab: Lab; extra?: ReactNode; closed?: boolean }) {
  const { busy, stop, reset, expire, extend } = useLabActions();
  const [asking, setAsking] = useState<"reset" | "expire" | null>(null);
  const [logs, setLogs] = useState(false);
  const [terminal, setTerminal] = useState(false);
  const running = !closed && lab.status === "running";
  const finish = async (work: Promise<unknown>) => {
    await work;
    setAsking(null);
  };
  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
        <LabStatus status={lab.status} />
        {running && lab.expires_at ? <TimeLeft until={lab.expires_at} /> : null}
      </div>
      {isMoving(lab) && !["stopping", "terminating"].includes(lab.status) ? <LabStart status={lab.status} /> : null}
      {lab.status === "failed" ? (
        <p className="text-sm">{lab.error_message ?? "The machine could not be started."} Start a new lab from the challenge. If it fails again, tell your lab administrator.</p>
      ) : null}
      {running && lab.connection_hint ? <Connection>{lab.connection_hint}</Connection> : null}
      {closed ? (
        <p className="text-sm text-muted">Challenge solved. This lab is closed.</p>
      ) : lab.status === "stopped" || lab.status === "expired" ? (
        <p className="text-sm text-muted">{lab.status === "expired" ? "The time of this lab is over." : "The machine is off."} Reset it to get a new machine with a new flag.</p>
      ) : null}
      <div className="flex flex-wrap gap-2">
        {running ? <Button size="sm" variant="primary" disabled={busy} onClick={() => setTerminal((open) => !open)}><Terminal aria-hidden />{terminal ? "Hide terminal" : "Open terminal"}</Button> : null}
        {running ? <LinkButton size="sm" variant="secondary" href={`/labs/${lab.id}/terminal`} target="_blank" rel="noopener noreferrer"><ExternalLink aria-hidden />Open in new tab</LinkButton> : null}
        {running ? <Button size="sm" busy={busy} onClick={() => void extend(lab.id)}>Add 30 minutes</Button> : null}
        {running ? <Button size="sm" disabled={busy} onClick={() => void stop(lab.id)}>Stop</Button> : null}
        {!closed && canReset(lab) ? <Button size="sm" disabled={busy} onClick={() => (running ? setAsking("reset") : void reset(lab.id))}>Reset</Button> : null}
        {!closed && (running || lab.status === "stopped") ? <Button size="sm" disabled={busy} onClick={() => setAsking("expire")}>End lab</Button> : null}
        {isMoving(lab) ? null : <Button size="sm" variant="quiet" onClick={() => setLogs(true)}>Logs</Button>}
        {extra}
      </div>
      <Confirm open={asking === "reset"} onOpenChange={() => setAsking(null)} title="Reset this lab?" action="Reset lab" busy={busy} onConfirm={() => void finish(reset(lab.id))}>
        The machine is deleted with everything you changed on it. You get a new machine with a new flag.
      </Confirm>
      <Confirm open={asking === "expire"} onOpenChange={() => setAsking(null)} title="End this lab?" action="End lab" busy={busy} onConfirm={() => void finish(expire(lab.id))}>
        The machine is switched off and the lab closes before its time is over.
      </Confirm>
      {logs ? <LabLogs labId={lab.id} title={lab.challenge_title ?? "Lab"} onClose={() => setLogs(false)} /> : null}
      {terminal && running ? <LabTerminalDock labId={lab.id} title={lab.challenge_title ?? "Lab"} onClose={() => setTerminal(false)} /> : null}
    </div>
  );
}
