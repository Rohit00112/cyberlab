"use client";
import type { ReactNode } from "react";
import { CircleAlert } from "lucide-react";
import type { SWRResponse } from "swr";
import { Button } from "@/components/ui/button";
import { ApiError, message } from "@/lib/api/client";
import { SignedOut } from "@/lib/auth/token";
import { cn } from "@/lib/cn";

export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={cn("skeleton h-5", className)} />;
}

export function Rows({ count = 5, className }: { count?: number; className?: string }) {
  return (
    <div className="panel divide-y divide-line">
      {Array.from({ length: count }, (_, index) => (
        <div key={index} className="flex items-center gap-4 px-4 py-3.5">
          <Skeleton className={cn("w-10", className)} />
          <Skeleton className="flex-1" />
          <Skeleton className="w-16" />
        </div>
      ))}
    </div>
  );
}

/** An empty place says what belongs here and how to get it. */
export function Empty({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="rounded-lg border-2 border-dashed border-line px-6 py-10 text-center">
      <p className="font-bold">{title}</p>
      {children ? <div className="mx-auto mt-1 max-w-prose text-muted">{children}</div> : null}
      {action ? <div className="mt-4 flex justify-center">{action}</div> : null}
    </div>
  );
}

export function Failure({ error, retry }: { error: unknown; retry?: () => void }) {
  const [title, text] =
    error instanceof SignedOut ? ["You are signed out", "Sign in again to continue."]
    : error instanceof ApiError && error.status === 403 ? ["You do not have access", "Your role does not include this page."]
    : error instanceof ApiError && error.status === 404 ? ["Not found", error.message]
    : ["This could not be loaded", message(error)];
  return (
    <div role="alert" className="panel flex items-start gap-3 border-l-4 border-l-bad px-4 py-4">
      <CircleAlert aria-hidden className="mt-0.5 size-5 shrink-0 text-bad" />
      <div>
        <p className="font-bold">{title}</p>
        <p className="mt-0.5 text-sm text-muted">{text}</p>
        {retry && !(error instanceof ApiError && error.status < 500) ? (
          <Button size="sm" className="mt-3" onClick={retry}>Try again</Button>
        ) : null}
      </div>
    </div>
  );
}

/** The four states of a read: loading, failed, empty and ready. */
export function Load<T>({ from, skeleton = <Rows />, empty, children }: {
  from: SWRResponse<T, Error>; skeleton?: ReactNode; empty?: ReactNode; children: (data: T) => ReactNode;
}) {
  const { data, error, mutate } = from;
  if (data === undefined) {
    if (error) return <Failure error={error} retry={() => void mutate()} />;
    return <div role="status" aria-label="Loading">{skeleton}</div>;
  }
  if (empty && Array.isArray(data) && data.length === 0) return empty;
  return children(data);
}
