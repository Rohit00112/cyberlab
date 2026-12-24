/** Typed access to the Rust API. `schema.d.ts` is generated: run `pnpm api:types` after the API changes. */
import createClient from "openapi-fetch";
import type { components, paths } from "@/lib/api/schema";
import { SignedOut, authorizedFetch } from "@/lib/auth/token";

export type Schema = components["schemas"];

/** NEXT_PUBLIC_API_BASE ends with /api/v1, which the paths in the schema contain too. */
export const API_ORIGIN = (process.env.NEXT_PUBLIC_API_BASE ?? "http://localhost:8000/api/v1").replace(/\/api\/v1\/?$/, "");

export const api = createClient<paths>({ baseUrl: API_ORIGIN, fetch: authorizedFetch });

export class ApiError extends Error {
  constructor(readonly status: number, message: string) {
    super(message);
  }
}

/** The `detail` of the API is a sentence, or a list of fields for invalid input. */
export function describe(status: number, body: unknown): string {
  const detail = (body as { detail?: unknown } | null | undefined)?.detail;
  if (typeof detail === "string") return detail;
  if (Array.isArray(detail) && detail.length > 0) {
    return detail
      .map(({ loc, msg }: { loc?: unknown[]; msg?: string }) => {
        const field = loc?.slice(1).join(" ").replaceAll("_", " ");
        return field ? `${field[0].toUpperCase()}${field.slice(1)}: ${msg}` : msg;
      })
      .join(". ");
  }
  if (status === 429) return "Too many requests. Wait a minute, then try again.";
  if (status >= 500) return "The server could not do this. Try again in a moment.";
  return `The request failed (${status}).`;
}

type Answer<T> = { data?: T; error?: unknown; response: Response };

/** Returns the data of an answer, or throws an ApiError with a readable message. */
export async function ok<T>(request: Promise<Answer<T>>): Promise<T> {
  const { data, error, response } = await request;
  if (!response.ok) throw new ApiError(response.status, describe(response.status, error));
  return data as T;
}

export function message(error: unknown): string {
  if (error instanceof ApiError || error instanceof SignedOut) return error.message;
  if (error instanceof TypeError) return "The server cannot be reached. Check your connection, then try again.";
  return error instanceof Error ? error.message : "Something went wrong. Try again.";
}
