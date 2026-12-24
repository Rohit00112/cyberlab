// Behaviour over time that a recorded answer cannot show. Needs the stack: tests/stack.sh node --test tests/contract/
import assert from "node:assert/strict";
import { test } from "node:test";

const { API, ISSUER } = process.env;
const mint = async (query) => (await fetch(`${ISSUER}/mint?${query}`)).text();
const person = (name, roles = "student", more = "") => mint(`sub=live-${name}&roles=${roles}${more}`);
const call = (token, path, { method = "GET", body, headers = {}, signal } = {}) =>
  fetch(`${API}/api/v1${path}`, {
    method, signal,
    headers: { ...(token && { authorization: `Bearer ${token}` }), ...(body && { "content-type": "application/json" }), ...headers },
    body: body && JSON.stringify(body),
  });
const json = async (response, status = 200) => {
  assert.equal(response.status, status, await response.clone().text());
  return response.json();
};

async function challenge(extra = {}) {
  const faculty = await person("faculty", "faculty");
  const made = await json(await call(faculty, "/challenges", { method: "POST", body: {
    title: `Live ${Math.random()}`, description: "d", category: "Linux", difficulty: "beginner", points: 10, flag: "IIC{live}", ...extra,
  } }), 201);
  return json(await call(faculty, `/challenges/${made.id}/publish`, { method: "POST" }));
}

test("flag submissions are limited to 10 in a minute for each person", async () => {
  const { id } = await challenge();
  // A new minute starts a new count, so the whole test must fit in one.
  const left = 60_000 - (Date.now() % 60_000);
  if (left < 5_000) await new Promise((done) => setTimeout(done, left + 100));
  const [one, two] = [await person("limit-1"), await person("limit-2")];
  const guess = (token) => call(token, `/challenges/${id}/submissions`, { method: "POST", body: { flag: "wrong" } });
  for (let i = 0; i < 10; i += 1) assert.equal((await guess(one)).status, 201);
  const refused = await guess(one);
  assert.equal(refused.status, 429);
  assert.match((await refused.json()).detail, /slow down/);
  assert.equal((await guess(two)).status, 201);
});

test("a new announcement reaches an open stream, and the stream ends with the token", async () => {
  const reader = await person("reader", "student", "&ttl=6");
  const response = await call(reader, "/notifications/stream");
  assert.equal(response.headers.get("content-type"), "text/event-stream");
  assert.equal(response.headers.get("x-accel-buffering"), "no");
  await new Promise((done) => setTimeout(done, 1500));
  const organizer = await person("organizer", "competition_organizer");
  await json(await call(organizer, "/announcements", { method: "POST", body: { title: "Live news", body: "b" } }), 201);
  const started = Date.now();
  const text = await response.text();
  assert.ok(Date.now() - started < 9_000, "the stream outlived its token");
  assert.match(text, /^event: connected\ndata: \{\}\n\n/);
  assert.equal(text.match(/Live news/g)?.length, 1, "each notification arrives once");
});

test("a queued lab is created by the worker and its events end when it runs", async () => {
  const { id } = await challenge({ environment_type: "docker", lab_config: { image: "alpine:3.20" } });
  const student = await person("queue");
  const lab = await json(await call(student, `/challenges/${id}/lab/launch?sync=false`, { method: "POST" }), 202);
  assert.equal(lab.status, "queued");
  const events = (await (await call(student, `/labs/${lab.id}/events`)).text()).trim().split("\n\n");
  assert.equal(JSON.parse(events.at(-1).slice(6)).status, "running");
});

test("a suspended person is locked out at once", async () => {
  const token = await person("suspended");
  const { id } = await json(await call(token, "/auth/me"));
  const admin = await person("admin", "sysadmin");
  await json(await call(admin, `/users/${id}`, { method: "PATCH", body: { is_active: false } }));
  assert.equal((await call(token, "/auth/me")).status, 403);
  await json(await call(admin, `/users/${id}`, { method: "PATCH", body: { is_active: true } }));
  assert.equal((await call(token, "/auth/me")).status, 200);
});

test("a published challenge can be hidden and archived, but only published by its own action", async () => {
  const faculty = await person("faculty", "faculty");
  const draft = { title: "Hide and seek", description: "d", category: "Linux", difficulty: "beginner", points: 50, flag: "IIC{hide}" };
  const { id } = await json(await call(faculty, "/challenges", { method: "POST", body: draft }), 201);
  const patch = (status) => call(faculty, `/challenges/${id}`, { method: "PATCH", body: { status } });
  assert.deepEqual(await json(await patch("published"), 400), { detail: "Use the dedicated publish action" });
  await json(await call(faculty, `/challenges/${id}/publish`, { method: "POST" }));
  const student = await person("seeker");
  const seen = async () => (await call(student, `/challenges/${id}`)).status;
  assert.equal(await seen(), 200);
  for (const status of ["draft", "archived"]) {
    assert.equal((await json(await patch(status))).status, status);
    assert.equal(await seen(), 404);
  }
  await json(await patch("gone"), 422);
});

test("every answer has a request ID, and unsafe IDs are replaced", async () => {
  const given = await call(null, "/health", { headers: { "x-request-id": "trace-1" } });
  assert.equal(given.headers.get("x-request-id"), "trace-1");
  const unsafe = await call(null, "/health", { headers: { "x-request-id": "a b" } });
  assert.match(unsafe.headers.get("x-request-id"), /^[0-9a-f]{16}$/);
});

test("only our own website may call from a browser", async () => {
  const ask = async (origin) => (await call(null, "/auth/me", { method: "OPTIONS", headers: {
    origin, "access-control-request-method": "GET", "access-control-request-headers": "authorization",
  } })).headers.get("access-control-allow-origin");
  assert.equal(await ask("http://localhost:3000"), "http://localhost:3000");
  assert.equal(await ask("https://elsewhere.test"), null);
});

test("errors outside the routes have the same form", async () => {
  assert.deepEqual(await json(await call(null, "/nothing"), 404), { detail: "Not Found" });
  assert.deepEqual(await json(await call(null, "/health", { method: "DELETE" }), 405), { detail: "Method Not Allowed" });
  const faculty = await person("faculty", "faculty");
  const large = await call(faculty, "/challenges", { method: "POST", body: { title: "x".repeat(1_100_000) } });
  assert.deepEqual(await json(large, 413), { detail: "Request body is too large" });
  const broken = await fetch(`${API}/api/v1/challenges`, { method: "POST", headers: { authorization: `Bearer ${faculty}` }, body: "{" });
  assert.equal((await json(broken, 422)).detail[0].type, "json_invalid");
});

test("metrics count routes and not addresses", async () => {
  const text = await (await fetch(`${API}/metrics`)).text();
  assert.match(text, /cyberlab_http_requests_total\{method="POST",path="\/api\/v1\/challenges\/\{challenge_id\}\/publish",status="200"\}/);
  assert.doesNotMatch(text, /path="[^"]*[0-9a-f]{8}-[0-9a-f]{4}/);
  assert.match(text, /cyberlab_lab_instances\{status="running"\} \d+/);
});

test("zz: a stop signal ends open streams and lets the process finish", async () => {
  const stream = await call(await person("reader"), "/notifications/stream");
  process.kill(Number(process.env.API_PID), "SIGTERM");
  const started = Date.now();
  await stream.text();
  assert.ok(Date.now() - started < 5_000);
  await assert.rejects(call(null, "/health"));
});
