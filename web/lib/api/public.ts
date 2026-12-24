/** Reads for pages that need no sign-in. They run on the server of the website. */
import "server-only";
import { API_ORIGIN, type Schema } from "@/lib/api/client";

const origin = (process.env.API_INTERNAL_BASE ?? "").replace(/\/api\/v1\/?$/, "") || API_ORIGIN;

export async function readPortfolio(id: string): Promise<Schema["StudentPortfolioOut"] | null> {
  if (!/^[0-9a-f-]{36}$/i.test(id)) return null;
  const response = await fetch(`${origin}/api/v1/users/${id}/portfolio`, { cache: "no-store", signal: AbortSignal.timeout(5_000) });
  if (response.status === 404 || response.status === 422) return null;
  if (!response.ok) throw new Error(`the API answered ${response.status} for a portfolio`);
  return (await response.json()) as Schema["StudentPortfolioOut"];
}
