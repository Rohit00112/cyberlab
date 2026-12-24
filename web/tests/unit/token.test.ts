import { beforeEach, expect, it, vi } from "vitest";

const answer = (status: number, body: object = {}) => new Response(JSON.stringify(body), { status });
let token: typeof import("@/lib/auth/token");
const calls: { url: string; authorization: string | null }[] = [];

/** `api` answers the requests to the API, `session` the renewals. */
function serve(api: () => Response, session: () => Response) {
  vi.stubGlobal("fetch", async (input: Request | string) => {
    const url = typeof input === "string" ? input : input.url;
    calls.push({ url, authorization: typeof input === "string" ? null : input.headers.get("authorization") });
    return url === "/auth/session" ? session() : api();
  });
}
beforeEach(async () => {
  calls.length = 0;
  vi.resetModules();
  token = await import("@/lib/auth/token");
});

it("shares one renewal between requests at the same time", async () => {
  serve(() => answer(200), () => answer(200, { accessToken: "one" }));
  await Promise.all([1, 2, 3].map((n) => token.authorizedFetch(new Request(`http://api.test/${n}`))));
  expect(calls.filter(({ url }) => url === "/auth/session")).toHaveLength(1);
  expect(calls.filter(({ authorization }) => authorization === "Bearer one")).toHaveLength(3);
});

it("renews an expired token once and repeats the request", async () => {
  let renewals = 0;
  serve(() => answer(calls.at(-1)?.authorization === "Bearer 2" ? 200 : 401), () => answer(200, { accessToken: String(++renewals) }));
  const response = await token.authorizedFetch(new Request("http://api.test/x", { method: "POST", body: "{}" }));
  expect(response.status).toBe(200);
  expect(renewals).toBe(2);
});

it("does not repeat for ever when the API refuses every token", async () => {
  serve(() => answer(401), () => answer(200, { accessToken: "x" }));
  expect((await token.authorizedFetch(new Request("http://api.test/x"))).status).toBe(401);
  expect(calls).toHaveLength(4);
});

it("reports a missing session differently from a failure", async () => {
  serve(() => answer(200), () => answer(401));
  await expect(token.accessToken()).rejects.toBeInstanceOf(token.SignedOut);
  serve(() => answer(200), () => answer(503));
  await expect(token.accessToken()).rejects.not.toBeInstanceOf(token.SignedOut);
});
