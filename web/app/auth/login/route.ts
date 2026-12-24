import { NextResponse, type NextRequest } from "next/server";
import { FLOW_COOKIE, cookieOptions, startSignIn, webOrigin } from "@/lib/auth/server";

export async function GET(request: NextRequest) {
  try {
    const { url, flow } = await startSignIn(request.nextUrl.searchParams.get("next"));
    const response = NextResponse.redirect(url);
    response.cookies.set(FLOW_COOKIE, flow, { ...cookieOptions, maxAge: 600 });
    return response;
  } catch (error) {
    console.error("sign-in could not start:", error);
    return NextResponse.redirect(`${webOrigin}/auth/error?reason=unavailable`);
  }
}
