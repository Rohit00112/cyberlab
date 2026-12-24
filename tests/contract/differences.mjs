// Where the Rust API answers differently from the recorded Python API on purpose.
// The IDs (D04 …) are explained in PROJECT_SPEC.md, section 2.3.
const every = (found, pattern) => found.every((line) => pattern.test(line));

const byRequest = [
  ["O1 tokens without an audience are rejected", /^GET \/auth\/me$/, (e, a) => e.status === 200 && a.status === 401],
  ["allow_reset added to ChallengeOut", /^(GET|POST|PATCH) \/challenges(\/[^/]+(\/publish)?)?(\?.*)?$/, (e, a, f) =>
    every(f, /allow_reset: expected undefined, got false$/)],
  ["Solved challenges reject repeat submissions with 409", /^POST \/challenges\/[^/]+\/submissions$/, (e, a) =>
    e.status === 201 && e.body?.already_solved === true && a.status === 409],
  ["GET /health/lab requires lab.admin", /^GET \/health\/lab$/, (e, a) => e.status === 200 && (a.status === 401 || a.status === 403)],
  ["D13 an unknown or circular parent skill is refused", /^(POST|PATCH) \/admin\/skills/, (e, a) =>
    (e.status === 500 && a.status === 404) || (e.status === 200 && a.status === 400)],
  ["D13 the circular parent was stored, so the path named itself", /^GET \/admin\/skills$/, (e, a, f) => every(f, /^\.body\.\d+\.path:/)],
  ["D13 a null title is ignored instead of failing", /^PATCH \/challenges\//, (e, a) => e.status === 503 && a.status === 200],
  ["D19 badges created together have no order", /^GET \/(admin\/)?badges$/, (e, a) => sameSet(e.body, a.body)],
  ["D20 a user without attempts has 0 attempts", /^(GET|PATCH) \/users/, (e, a, f) => every(f, /attempts: expected 1, got 0$/)],
  ["D04 the public portfolio failed", /\/portfolio$/, (e, a) => e.status === 500 && a.status === 200],
  ["D17 an unpublished learning path is hidden", /^GET \/paths\//, (e, a) => e.status === 200 && a.status === 404],
  ["D21 suggestions with equal scores are ordered by points", /^GET \/recommendations\/challenges/, (e, a) =>
    JSON.stringify(scores(e.body)) === JSON.stringify(scores(a.body))],
  ["D41 everybody sees how many published challenges use a skill", /^GET \/skills$/, (e, a, f) =>
    every(f, /\.challenge_count: expected 0, got \d+$/)],
  ["D22 a competition cannot end before it starts", /^POST \/competitions$/, (e, a) => e.status === 201 && a.status === 400],
  ["D22/O8 backwards and draft competitions are hidden", /^GET \/competitions$/, (e, a) =>
    sameSet(e.body.filter((item) => item.slug !== "backwards" && item.status !== "draft"), a.body)],
  ["O8 draft competitions are hidden from non-managers", /^GET \/competitions\/[^/]+$/, (e, a) =>
    e.status === 200 && e.body?.status === "draft" && a.status === 404],
  ["D25 CSV writes whole numbers without .0, and evidence as JSON", /\/download$/, (e, a) =>
    a.status === 200 && plainCsv(e.body) === plainCsv(a.body)],
  ["the JSON in an event has no spaces", /\/events$/, (e, a) => tight(e.body) === tight(a.body)],
  ["D13 the circular parent was stored, so an edge starts at itself", /^GET \/research\/graph$/, (e, a, f) =>
    every(f, /expected "skill:Contract Child 2", got "skill:Contract Skill"$/)],
  ["D19 challenge quality is ordered by title", /^GET \/research\/metrics$/, (e, a, f) =>
    every(f, /^\.body\.challenge_quality\./) && sameSet(e.body.challenge_quality, a.body.challenge_quality)],
  ["D23 a template keeps its version count after a workflow step", /^POST \/admin\/templates\/[^/]+\/workflow$/, (e, a, f) =>
    every(f, /\.(latest_version|version_count):|\.body\.detail:/)],
];
const sameSet = (a, b) => JSON.stringify(strip(a).sort()) === JSON.stringify(strip(b).sort());
const strip = (list) => list.map((item) => JSON.stringify(item).replace(/<id-\d+>/g, "<id>"));
const plainCsv = (text) => text.replace(/<id-\d+>/g, "<id>").replace(/(\d)\.0(?=,)/g, "$1").replace(/"\{.*?\}"/g, "<json>")
  .split("\r\n").sort().join("\n");
const tight = (text) => text.replace(/<id-\d+>/g, "<id>").replace(/([:,]) (?=["n{[\d])/g, "$1");
const scores = (list) => list.map((item) => item.recommendation_score);

export function accepted(expected, actual, found) {
  if (!expected || !actual) return null;
  if (expected.status === 204 && actual.status === 204 && every(found, /^\.type:/)) {
    return "an answer without a body has no content type";
  }
  // Serde stops at the first wrong field. The website checks forms itself and shows one message.
  if (expected.status === 422 && actual.status === 422 && expected.body?.fields && actual.body?.fields) {
    return actual.body.fields.every((field) => expected.body.fields.includes(field)) ? "422 names fewer fields" : null;
  }
  const rule = byRequest.find(([, request, test]) => request.test(expected.request) && test(expected, actual, found));
  if (rule) return rule[0];
  if (expected.request === "GET /auth/me" && actual.body?.permissions?.includes("*")) {
    return "D24 an administrator sees all permission names";
  }
  return null;
}
