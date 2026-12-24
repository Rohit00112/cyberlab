/** The access token of this browser tab. It is never stored. */
let current: string | null = null;
let renewal: Promise<string> | null = null;

export class SignedOut extends Error {}

/** Gets a new token. Callers at the same time share one request, because Keycloak may accept a refresh token once. */
export function renewToken(): Promise<string> {
  renewal ??= (async () => {
    try {
      const response = await fetch("/auth/session", { method: "POST" });
      if (response.status === 401) {
        current = null;
        throw new SignedOut("You are signed out.");
      }
      if (!response.ok) throw new Error("The sign-in service did not answer. Try again in a moment.");
      current = ((await response.json()) as { accessToken: string }).accessToken;
      return current;
    } finally {
      renewal = null;
    }
  })();
  return renewal;
}

export const accessToken = () => (current ? Promise.resolve(current) : renewToken());

/** `fetch` with the token. An expired token is renewed once. */
export async function authorizedFetch(input: Request): Promise<Response> {
  const again = input.clone();
  const send = (request: Request, token: string) => {
    request.headers.set("authorization", `Bearer ${token}`);
    return fetch(request);
  };
  const response = await send(input, await accessToken());
  return response.status === 401 ? send(again, await renewToken()) : response;
}
