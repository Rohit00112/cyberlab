"use client";
import { useCallback, useRef, useState } from "react";
import useSWR, { mutate, type SWRConfiguration } from "swr";
import type { PathsWithMethod } from "openapi-typescript-helpers";
import { ApiError, api, message, ok } from "@/lib/api/client";
import type { paths } from "@/lib/api/schema";
import { SignedOut } from "@/lib/auth/token";
import { toast } from "@/components/ui/toast";

type GetPath = PathsWithMethod<paths, "get">;
type Operation<P extends GetPath> = paths[P]["get"];
type Data<P extends GetPath> =
  Operation<P> extends { responses: { 200: { content: { "application/json": infer T } } } } ? T : never;
type Params<P extends GetPath> =
  Operation<P> extends { parameters: infer T } ? Omit<T, "header" | "cookie"> : never;

/** Reads from the API and keeps the answer for other parts of the page. A `null` path waits. */
export function useApi<P extends GetPath>(path: P | null, params?: Params<P>, options?: SWRConfiguration<Data<P>, Error>) {
  return useSWR<Data<P>, Error>(
    path && [path, params ?? null],
    // The types above already tie the parameters and the answer to the path.
    () => ok(api.GET(path as never, { params } as never)) as Promise<Data<P>>,
    {
      revalidateOnFocus: false,
      shouldRetryOnError: (error) => !(error instanceof SignedOut) && !(error instanceof ApiError && error.status < 500),
      ...options,
    },
  );
}

/** Reads again everything whose path starts with one of these. */
export const refresh = (...prefixes: string[]) =>
  mutate((key) => Array.isArray(key) && prefixes.some((prefix) => String(key[0]).startsWith(`/api/v1${prefix}`)));

interface Outcome<T> {
  /** Shown when it worked. */
  done?: string | ((result: T) => string);
  /** Paths to read again. */
  refresh?: string[];
  /** Shows the error where the person is working, not in a notice. */
  inline?: boolean;
}

/** Runs one change at a time and reports the result. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const running = useRef(false);
  const run = useCallback(async <T,>(work: () => Promise<T>, outcome: Outcome<T> = {}): Promise<T | undefined> => {
    if (running.current) return undefined;
    running.current = true;
    setBusy(true);
    setError(null);
    try {
      const result = await work();
      if (outcome.refresh) await refresh(...outcome.refresh);
      const { done } = outcome;
      if (done) toast.good(typeof done === "function" ? done(result) : done);
      return result;
    } catch (cause) {
      if (outcome.inline) setError(message(cause));
      else toast.bad(message(cause));
      return undefined;
    } finally {
      running.current = false;
      setBusy(false);
    }
  }, []);
  return { busy, error, run, setError };
}
