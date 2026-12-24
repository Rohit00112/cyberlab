import { NextResponse, type NextRequest } from "next/server";
import { REFRESH_COOKIE, cookieOptions, endSession } from "@/lib/auth/server";

/** POST only: a link or an image on another website must not be able to sign somebody out. */
export async function POST(request: NextRequest) {
  const refreshToken = request.cookies.get(REFRESH_COOKIE)?.value;
  if (refreshToken) {
    await endSession(refreshToken).catch((error) => console.error("the Keycloak session was not ended:", error));
  }
  const response = new NextResponse(null, { status: 204 });
  response.cookies.set(REFRESH_COOKIE, "", { ...cookieOptions, maxAge: 0 });
  return response;
}
