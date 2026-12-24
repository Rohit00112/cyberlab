// Records or checks the API contract.
//   node tests/contract/run.mjs record FILE   write a transcript
//   node tests/contract/run.mjs check FILE    replay and compare with a transcript
// Settings: API (default http://127.0.0.1:8000), ISSUER (default the test issuer on port 18080).
// The database must hold only the seeded catalogue, and Redis must be empty.
import { readFileSync, writeFileSync } from "node:fs";
import { scenario } from "./scenario.mjs";

const [mode, file] = process.argv.slice(2);
const API = process.env.API ?? "http://127.0.0.1:8000";
const ISSUER = process.env.ISSUER ?? "http://127.0.0.1:18080/realms/cyberlab";
const here = (name) => new URL(name, import.meta.url);
const legacy = JSON.parse(readFileSync(here("openapi-legacy.json"), "utf8"));
const operations = Object.entries(legacy.paths).flatMap(([path, methods]) =>
  Object.keys(methods).map((method) => ({ method: method.toUpperCase(), path: path.replace("/api/v1", "") })));

const special = {
  expired: "who=student&ttl=-60",
  "wrong-issuer": `who=student&claims=${encodeURIComponent('{"iss":"https://elsewhere.test"}')}`,
  "wrong-audience": `who=student&claims=${encodeURIComponent('{"aud":"other"}')}`,
  "no-audience": `who=student&claims=${encodeURIComponent('{"aud":null}')}`,
  limited: "sub=sub-limited&roles=student",
  "m-none": "sub=sub-m-none&roles=",
  "m-student": "sub=sub-m-student&roles=student",
  "m-faculty": "sub=sub-m-faculty&roles=faculty",
  "m-organizer": "sub=sub-m-organizer&roles=competition_organizer",
  "m-labadmin": "sub=sub-m-labadmin&roles=lab_admin",
  "m-researcher": "sub=sub-m-researcher&roles=researcher",
};
const tokens = new Map([["garbage", "not.a.token"]]);
async function token(who) {
  if (!tokens.has(who)) tokens.set(who, await (await fetch(`${ISSUER}/mint?${special[who] ?? `who=${who}`}`)).text());
  return tokens.get(who);
}

// Generated values become stable labels, numbered by first appearance.
const labels = new Map();
const label = (kind, value) => {
  const key = `${kind}:${value}`;
  if (!labels.has(key)) labels.set(key, `<${kind}-${[...labels.keys()].filter((k) => k.startsWith(`${kind}:`)).length + 1}>`);
  return labels.get(key);
};
const scrub = (text) => text
  .replace(/lab-[0-9a-f]{8}-[0-9a-f]{8}/g, "<container>")
  .replace(/\bfake-[0-9a-f]{12}\b/g, "<provider-ref>")
  .replace(/cyberlab-[0-9a-f]{8}\b/g, "<network>")
  .replace(/10\.99\.0\.\d+/g, "<lab-ip>")
  .replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g, (id) => label("id", id))
  .replace(/\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:?\d\d)?/g, "<time>")
  .replace(/-[0-9a-f]{6}(?=$|["\s,])/g, (suffix) => (/\d/.test(suffix) || /^-[a-f]{6}$/.test(suffix) ? "-<suffix>" : suffix))
  .replace(/\b[0-9a-f]{16,128}\b/g, "<hex>")
  .replace(/PrivateKey = \S+/g, "PrivateKey = <key>");
function normal(value, key = "") {
  if (typeof value === "string") return key === "provider" ? "<provider>" : scrub(value);
  if (Array.isArray(value)) return value.map((item) => normal(item));
  if (value && typeof value === "object") return Object.fromEntries(Object.keys(value).sort().map((k) => [scrub(k), normal(value[k], k)]));
  if (typeof value === "number" && /(seconds|days)$/.test(key) && !/expiry/.test(key)) return "<duration>";
  return typeof value === "number" ? Number(value.toFixed(9)) : value;
}

// Graph and dataset rows have no defined order.
const unordered = (path) => path === "/research/graph" || path.includes("/download?format=json") || path.endsWith("/download");
const plain = (value) => JSON.stringify(value).replace(/<id-\d+>/g, "<id>");
function sorted(value) {
  if (typeof value === "string") { const [head, ...rows] = value.split("\r\n"); return [head, ...rows.sort((a, b) => (plain(a) < plain(b) ? -1 : 1))].join("\r\n"); }
  if (Array.isArray(value)) return value.map(sorted).sort((a, b) => (plain(a) < plain(b) ? -1 : 1));
  if (value && typeof value === "object") {
    const result = Object.fromEntries(Object.entries(value).map(([k, v]) => [k, typeof v === "string" ? v : sorted(v)]));
    // "Solved together" has no direction.
    if (/^co_/.test(result.relation) && result.source > result.target) [result.source, result.target] = [result.target, result.source];
    return result;
  }
  return value;
}

// Edges name their nodes by label, so that they can be compared without IDs.
function named(graph) {
  if (!graph?.nodes) return;
  const names = new Map(graph.nodes.map((node) => [node.id, `${node.type}:${node.label}`]));
  for (const edge of graph.edges) for (const end of ["source", "target"]) edge[end] = names.get(edge[end]) ?? edge[end];
}

const log = [];
let part = "";
async function call(who, method, path, body, { statusOnly = false } = {}) {
  const headers = {};
  if (who) headers.authorization = `Bearer ${await token(who)}`;
  if (body !== undefined) headers["content-type"] = "application/json";
  const response = await fetch(`${API}/api/v1${path}`, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  const text = await response.text();
  let data = text;
  try { data = JSON.parse(text); } catch { /* CSV, configuration files and event streams stay text */ }
  const entry = { section: part, who, request: `${method} ${scrub(path)}`, status: response.status };
  if (!statusOnly) {
    entry.type = (response.headers.get("content-type") ?? "").split(";")[0];
    // Validation messages may be worded differently; the fields they point at may not.
    entry.body = response.status === 422 && Array.isArray(data?.detail)
      ? { fields: [...new Set(data.detail.map((d) => d.loc.join(".")))].sort() }
      : unordered(path) ? sorted(normal(data)) : normal(data);
  }
  log.push(entry);
  return data;
}

await scenario({ call, section: (name) => { part = name; }, operations });

const lines = log.map((entry) => JSON.stringify(entry));
if (mode === "record") {
  writeFileSync(file, `${lines.join("\n")}\n`);
  const failed = log.filter((entry) => entry.status >= 500);
  console.log(`recorded ${log.length} exchanges, ${failed.length} with a server error`);
  for (const entry of failed) console.log(`  ${entry.status} ${entry.who} ${entry.request}`);
} else {
  const { accepted } = await import("./differences.mjs");
  const expected = readFileSync(file, "utf8").trim().split("\n").map((line) => JSON.parse(line));
  let bad = 0;
  let known = 0;
  // An accepted difference can create one record more or less, which shifts all later numbers.
  // So a label is equal when it stands for the same partner everywhere.
  const partners = new Map();
  const same = (a, b) => {
    const [left, right] = [a, b].map((text) => text.match(/<id-\d+>/g) ?? []);
    const bare = (text) => text.replace(/<id-\d+>/g, "<id>");
    if (bare(a) !== bare(b)) return false;
    return left.every((name, i) => {
      if (!partners.has(name) && ![...partners.values()].includes(right[i])) partners.set(name, right[i]);
      return partners.get(name) === right[i];
    });
  };
  const paths = (a, b, at = "") => {
    if (a === b) return [];
    if (typeof a === "string" && typeof b === "string" && same(a, b)) return [];
    if (a && b && typeof a === "object" && typeof b === "object" && Array.isArray(a) === Array.isArray(b)) {
      return [...new Set([...Object.keys(a), ...Object.keys(b)])].flatMap((k) => paths(a[k], b[k], `${at}.${k}`));
    }
    return [`${at || "."}: expected ${JSON.stringify(a)?.slice(0, 160)}, got ${JSON.stringify(b)?.slice(0, 160)}`];
  };
  for (let i = 0; i < Math.max(expected.length, log.length); i += 1) {
    const actual = log[i] && JSON.parse(lines[i]);
    const path = expected[i]?.request.split(" ")[1] ?? "";
    if (path === "/research/graph") for (const entry of [expected[i], actual]) named(entry?.body);
    if (unordered(path)) for (const entry of [expected[i], actual]) if (entry?.body) entry.body = sorted(entry.body);
    const found = paths(expected[i], actual);
    if (!found.length) continue;
    const reason = accepted(expected[i], actual, found);
    if (reason) { known += 1; if (process.env.VERBOSE) console.log(`known ${reason}: ${expected[i].who} ${expected[i].request}`); continue; }
    bad += 1;
    if (bad <= Number(process.env.SHOW ?? 40)) console.log(`#${i} [${expected[i]?.section}] ${expected[i]?.who} ${expected[i]?.request}\n    ${found.slice(0, 6).join("\n    ")}`);
  }
  console.log(`${log.length} exchanges, ${known} known differences, ${bad} unexpected differences`);
  process.exitCode = bad ? 1 : 0;
}
