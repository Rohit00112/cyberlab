/**
 * The sign-in flow (OpenID Connect, authorization code with PKCE). The server reaches Keycloak at
 * KEYCLOAK_INTERNAL_ISSUER, the browser at NEXT_PUBLIC_KEYCLOAK_ISSUER.
 */
import "server-only";
import { createHash, randomBytes } from "node:crypto";

export const REFRESH_COOKIE = "cyberlab_refresh";
export const FLOW_COOKIE = "cyberlab_flow";
export const REFRESH_AGE = 7 * 24 * 3600;
export const webOrigin = process.env.NEXT_PUBLIC_WEB_ORIGIN ?? "http://localhost:3000";
export const cookieOptions = {
  httpOnly: true,
  sameSite: "lax" as const,
  secure: webOrigin.startsWith("https:"),
  path: "/",
};
const publicIssuer = process.env.NEXT_PUBLIC_KEYCLOAK_ISSUER ?? "http://localhost:8080/realms/cyberlab";
const internalIssuer = process.env.KEYCLOAK_INTERNAL_ISSUER ?? publicIssuer;
const clientId = process.env.NEXT_PUBLIC_KEYCLOAK_CLIENT_ID ?? "web";
const redirectUri = `${webOrigin}/auth/callback`;

/** Keycloak refused the grant. Any other failure means that it could not be reached. */
export class Refused extends Error {}

interface Discovery {
  authorization_endpoint: string;
  token_endpoint: string;
  end_session_endpoint?: string;
}
let cached: { at: number; value: Discovery } | undefined;

async function discovery(): Promise<Discovery> {
  if (cached && Date.now() - cached.at < 5 * 60_000) return cached.value;
  const response = await fetch(`${internalIssuer}/.well-known/openid-configuration`, {
    cache: "no-store",
    signal: AbortSignal.timeout(5_000),
  });
  if (!response.ok) throw new Error(`Keycloak discovery answered ${response.status}`);
  cached = { at: Date.now(), value: (await response.json()) as Discovery };
  return cached.value;
}

/** Keycloak lists its public address. This server uses the internal one. */
function internal(url: string) {
  const [from, to] = [new URL(publicIssuer), new URL(internalIssuer)];
  const target = new URL(url);
  if (target.host === from.host) {
    target.protocol = to.protocol;
    target.host = to.host;
  }
  return target;
}

export interface Tokens {
  access_token: string;
  refresh_token?: string;
}

async function requestTokens(form: Record<string, string>): Promise<Tokens> {
  const { token_endpoint } = await discovery();
  const response = await fetch(internal(token_endpoint), {
    method: "POST",
    body: new URLSearchParams({ client_id: clientId, ...form }),
    cache: "no-store",
    signal: AbortSignal.timeout(10_000),
  });
  if (response.status === 400 || response.status === 401) throw new Refused("Keycloak refused the grant");
  if (!response.ok) throw new Error(`Keycloak answered ${response.status}`);
  const tokens = (await response.json()) as Partial<Tokens>;
  if (!tokens.access_token) throw new Error("Keycloak sent no access token");
  return { access_token: tokens.access_token, refresh_token: tokens.refresh_token };
}

/** Only a path on this website, so a link cannot send somebody elsewhere after sign-in. */
export function safePath(value: string | null | undefined): string {
  if (!value || !value.startsWith("/") || /^\/[/\\]|[\\\u0000-\u001f]/.test(value)) return "/dashboard";
  const url = new URL(value, "http://website.invalid");
  if (url.host !== "website.invalid" || url.pathname.startsWith("/auth/")) return "/dashboard";
  return url.pathname + url.search;
}

export async function startSignIn(next: string | null) {
  const { authorization_endpoint } = await discovery();
  const [state, verifier] = [randomBytes(24).toString("base64url"), randomBytes(32).toString("base64url")];
  const url = new URL(authorization_endpoint);
  url.search = new URLSearchParams({
    client_id: clientId,
    redirect_uri: redirectUri,
    response_type: "code",
    scope: "openid profile email",
    state,
    code_challenge: createHash("sha256").update(verifier).digest("base64url"),
    code_challenge_method: "S256",
  }).toString();
  return { url, flow: JSON.stringify({ state, verifier, next: safePath(next) }) };
}

export function readFlow(cookie: string | undefined): { state: string; verifier: string; next: string } | null {
  try {
    const flow = JSON.parse(cookie ?? "") as Record<string, unknown>;
    if (typeof flow.state !== "string" || typeof flow.verifier !== "string" || typeof flow.next !== "string") return null;
    return { state: flow.state, verifier: flow.verifier, next: safePath(flow.next) };
  } catch {
    return null;
  }
}

export const exchangeCode = (code: string, verifier: string) =>
  requestTokens({ grant_type: "authorization_code", code, redirect_uri: redirectUri, code_verifier: verifier });

export const refreshTokens = (refreshToken: string) =>
  requestTokens({ grant_type: "refresh_token", refresh_token: refreshToken });

/** Ends the Keycloak session too. Otherwise the next person at this computer is signed in without a password. */
export async function endSession(refreshToken: string) {
  const { end_session_endpoint } = await discovery();
  if (!end_session_endpoint) return;
  await fetch(internal(end_session_endpoint), {
    method: "POST",
    body: new URLSearchParams({ client_id: clientId, refresh_token: refreshToken }),
    signal: AbortSignal.timeout(5_000),
  });
}
