import { NextResponse, type NextRequest } from "next/server";
import {
  FLOW_COOKIE, REFRESH_AGE, REFRESH_COOKIE, Refused, cookieOptions, exchangeCode, readFlow, webOrigin,
} from "@/lib/auth/server";

export async function GET(request: NextRequest) {
  const query = request.nextUrl.searchParams;
  const flow = readFlow(request.cookies.get(FLOW_COOKIE)?.value);
  const leave = (path: string) => {
    const response = NextResponse.redirect(webOrigin + path);
    response.cookies.set(FLOW_COOKIE, "", { ...cookieOptions, maxAge: 0 });
    return response;
  };
  const code = query.get("code");
  if (!code || !flow || query.get("state") !== flow.state) return leave("/auth/error");
  try {
    const tokens = await exchangeCode(code, flow.verifier);
    if (!tokens.refresh_token) return leave("/auth/error");
    const response = leave(flow.next);
    response.cookies.set(REFRESH_COOKIE, tokens.refresh_token, { ...cookieOptions, maxAge: REFRESH_AGE });
    return response;
  } catch (error) {
    console.error("sign-in failed:", error);
    return leave(error instanceof Refused ? "/auth/error" : "/auth/error?reason=unavailable");
  }
}
