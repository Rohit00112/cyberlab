import { NextResponse, type NextRequest } from "next/server";
import { REFRESH_AGE, REFRESH_COOKIE, Refused, cookieOptions, refreshTokens } from "@/lib/auth/server";

/** Trades the refresh cookie for an access token, which the browser keeps in memory only. */
export async function POST(request: NextRequest) {
  const answer = (body: object, status = 200) =>
    NextResponse.json(body, { status, headers: { "cache-control": "no-store" } });
  const refreshToken = request.cookies.get(REFRESH_COOKIE)?.value;
  if (!refreshToken) return answer({ error: "signed_out" }, 401);
  try {
    const tokens = await refreshTokens(refreshToken);
    const response = answer({ accessToken: tokens.access_token });
    if (tokens.refresh_token) {
      response.cookies.set(REFRESH_COOKIE, tokens.refresh_token, { ...cookieOptions, maxAge: REFRESH_AGE });
    }
    return response;
  } catch (error) {
    if (error instanceof Refused) {
      const response = answer({ error: "signed_out" }, 401);
      response.cookies.set(REFRESH_COOKIE, "", { ...cookieOptions, maxAge: 0 });
      return response;
    }
    // Keycloak is away. The cookie stays, so the person is not signed out by a short failure.
    console.error("session could not be renewed:", error);
    return answer({ error: "unavailable" }, 503);
  }
}
