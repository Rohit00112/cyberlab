"use client";
import { useEffect } from "react";
import { api, ok, type Schema } from "@/lib/api/client";
import { useAction, useApi } from "@/lib/api/hooks";
import { follow } from "@/lib/api/stream";

export type Lab = Schema["LabOut"];
/** These states change by themselves, so the page follows them. */
const MOVING = ["queued", "provisioning", "starting", "resetting", "stopping", "terminating"];
export const isMoving = (lab: { status: string }) => MOVING.includes(lab.status);
export const isActive = (lab: { status: string }) => lab.status === "running" || isMoving(lab);
export const canReset = (lab: { status: string }) => ["running", "stopped", "expired"].includes(lab.status);

const id = (lab_id: string) => ({ params: { path: { lab_id } } });

/** The labs of this person. While one of them changes, its events are followed. */
export function useLabs(enabled = true) {
  const labs = useApi(enabled ? "/api/v1/labs" : null, undefined, { refreshInterval: 60_000 });
  const { mutate } = labs;
  const moving = (labs.data ?? []).filter(isMoving).map((lab) => lab.id).join(" ");
  useEffect(() => {
    if (!moving) return;
    const stop = new AbortController();
    const again: ReturnType<typeof setTimeout>[] = [];
    for (const lab of moving.split(" ")) {
      const apply = (data: unknown) => {
        const change = data as Partial<Lab> & { id: string };
        void mutate((known) => known?.map((entry) => (entry.id === change.id ? { ...entry, ...change } : entry)), { revalidate: false });
      };
      // The stream ends after a minute. If the lab still changes, reading the list starts a new one.
      follow(`/labs/${lab}/events`, apply, stop.signal)
        .catch(() => {})
        .then(() => {
          if (!stop.signal.aborted) again.push(setTimeout(() => void mutate(), 2000));
        });
    }
    return () => {
      stop.abort();
      again.forEach(clearTimeout);
    };
  }, [moving, mutate]);
  return labs;
}

export function useLabActions() {
  const action = useAction();
  const change = <T,>(work: () => Promise<T>, done: string) => action.run(work, { done, refresh: ["/labs", "/admin/labs"] });
  return {
    ...action,
    launch: (challenge_id: string) =>
      change(() => ok(api.POST("/api/v1/challenges/{challenge_id}/lab/launch", { params: { path: { challenge_id } } })), "Lab requested"),
    stop: (lab: string) => change(() => ok(api.POST("/api/v1/labs/{lab_id}/stop", id(lab))), "Lab stopped"),
    reset: (lab: string) => change(() => ok(api.POST("/api/v1/labs/{lab_id}/reset", id(lab))), "Lab reset with a new machine"),
    expire: (lab: string) => change(() => ok(api.POST("/api/v1/labs/{lab_id}/expire", id(lab))), "Lab ended"),
    extend: (lab: string) =>
      change(() => ok(api.PUT("/api/v1/labs/{lab_id}/extend", { ...id(lab), body: { additional_minutes: 30 } })), "30 minutes added"),
  };
}

