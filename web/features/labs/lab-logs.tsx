"use client";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Checkbox, Select } from "@/components/ui/field";
import { Failure, Skeleton } from "@/components/ui/states";
import { copy } from "@/features/labs/lab-view";
import { useApi } from "@/lib/api/hooks";
import { number, words } from "@/lib/format";

/** The console output of the machine and what its provider reports about it. */
export function LabLogs({ labId, title, onClose }: { labId: string; title: string; onClose: () => void }) {
  const [tail, setTail] = useState(100);
  const [live, setLive] = useState(false);
  const every = { refreshInterval: live ? 5000 : 0, keepPreviousData: true };
  const path = { lab_id: labId };
  const logs = useApi("/api/v1/labs/{lab_id}/logs", { path, query: { tail } }, every);
  const status = useApi("/api/v1/labs/{lab_id}/status", { path }, every);
  const text = String((logs.data as { logs?: string } | undefined)?.logs ?? "");
  const facts = Object.entries((status.data ?? {}) as Record<string, unknown>).filter(
    ([key, value]) => key !== "lab_id" && ["string", "number", "boolean"].includes(typeof value) && value !== "",
  );
  const output = useRef<HTMLPreElement>(null);
  useEffect(() => {
    output.current?.scrollTo({ top: output.current.scrollHeight });
  }, [text]);
  const read = () => void Promise.all([logs.mutate(), status.mutate()]);
  return (
    <Dialog open onOpenChange={onClose} title={`Logs of ${title}`} className="sm:w-[min(56rem,calc(100vw-2rem))]">
      <dl className="flex flex-wrap gap-x-5 gap-y-1 text-sm">
        {facts.map(([key, value]) => (
          <div key={key} className="flex gap-1.5">
            <dt className="text-muted">{words(key)}</dt>
            <dd className="font-bold">{typeof value === "number" ? number(value) : typeof value === "boolean" ? (value ? "Yes" : "No") : String(value)}</dd>
          </div>
        ))}
      </dl>
      <div className="my-3 flex flex-wrap items-center gap-x-4 gap-y-2">
        <Select aria-label="Number of lines" value={tail} onChange={(event) => setTail(Number(event.target.value))} className="w-36">
          {[50, 100, 250, 500].map((lines) => <option key={lines} value={lines}>{lines} lines</option>)}
        </Select>
        <Checkbox checked={live} onChange={(event) => setLive(event.target.checked)}>Refresh every 5 seconds</Checkbox>
        <span className="ml-auto flex gap-2">
          <Button size="sm" busy={logs.isValidating && !live} onClick={read}>Refresh</Button>
          <Button size="sm" disabled={!text} onClick={() => void copy(text, "Logs")}>Copy</Button>
        </span>
      </div>
      {logs.error ? <Failure error={logs.error} retry={read} /> : logs.data === undefined ? <Skeleton className="h-64" /> : (
        <pre ref={output} tabIndex={0} aria-label="Console output" className="max-h-[50dvh] min-h-48 overflow-auto rounded-md bg-[#141a20] p-3 font-mono text-sm break-words whitespace-pre-wrap text-[#eef2f5]">
          {text || "The machine has written nothing yet."}
        </pre>
      )}
    </Dialog>
  );
}
