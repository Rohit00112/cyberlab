"use client";
import { createContext, useContext, type ReactNode } from "react";
import { Failure } from "@/components/ui/states";
import { useApi } from "@/lib/api/hooks";
import type { Schema } from "@/lib/api/client";
import { SignedOut } from "@/lib/auth/token";

export type Person = Schema["CurrentUser"];
const Session = createContext<Person | null>(null);

/**
 * Loads the person once and shows the signed-in pages. Without a session it goes to the sign-in page.
 * Hiding a control is for comfort only: the API checks every request.
 */
export function SessionProvider({ loading, children }: { loading: ReactNode; children: ReactNode }) {
  const { data, error, mutate } = useApi("/api/v1/auth/me", undefined, {
    onError: (cause) => {
      if (cause instanceof SignedOut) {
        const here = window.location.pathname + window.location.search;
        window.location.replace(`/auth/login?next=${encodeURIComponent(here)}`);
      }
    },
  });
  if (data) return <Session value={data}>{children}</Session>;
  if (error && !(error instanceof SignedOut)) {
    return <main className="mx-auto max-w-lg px-4 py-20"><Failure error={error} retry={() => void mutate()} /></main>;
  }
  return loading;
}

export function usePerson(): Person {
  const person = useContext(Session);
  if (!person) throw new Error("usePerson needs a SessionProvider");
  return person;
}

export function useCan() {
  const { permissions } = usePerson();
  return (permission: string | undefined) => !permission || permissions.includes("*") || permissions.includes(permission);
}

/** Pages for one permission. The API refuses the data too. */
export function Guard({ need, children }: { need: string; children: ReactNode }) {
  const can = useCan();
  if (can(need)) return children;
  return (
    <div className="panel px-5 py-8 text-center">
      <h1 className="text-xl">You do not have access to this page</h1>
      <p className="mt-2 text-muted">Your role does not include it. Ask an administrator if you need it for your work.</p>
    </div>
  );
}
