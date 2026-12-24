// One walk through every public operation. It runs unchanged against any implementation of the API.
// `call(who, method, path, body, options)` records the exchange and returns the parsed response.
const day = 86_400_000;
const at = (offset) => new Date(Date.now() + offset).toISOString();
const NIL = "00000000-0000-4000-8000-000000000000";

export async function scenario({ call, section, operations }) {
  section("health");
  for (const path of ["/health", "/health/db", "/health/lab"]) await call(null, "GET", path);

  section("authentication");
  await call(null, "GET", "/auth/me");
  await call("garbage", "GET", "/auth/me");
  await call("expired", "GET", "/auth/me");
  await call("wrong-issuer", "GET", "/auth/me");
  await call("wrong-audience", "GET", "/auth/me");
  await call("no-audience", "GET", "/auth/me");
  const people = {};
  for (const who of ["student", "student2", "faculty", "organizer", "labadmin", "researcher", "admin", "norole"]) {
    people[who] = await call(who, "GET", "/auth/me");
  }
  await call("student", "POST", "/auth/logout");

  section("skills");
  await call(null, "GET", "/skills");
  const skill = await call("faculty", "POST", "/admin/skills", { slug: "contract-skill", name: "Contract Skill", description: "d", icon: "x" });
  await call("faculty", "POST", "/admin/skills", { slug: "contract-skill", name: "Duplicate" });
  await call("faculty", "POST", "/admin/skills", { slug: "x", name: "" });
  const child = await call("faculty", "POST", "/admin/skills", { slug: "contract-child", name: "Contract Child", parent_id: skill.id });
  await call("faculty", "POST", "/admin/skills", { slug: "contract-orphan", name: "Orphan", parent_id: NIL });
  await call("faculty", "PATCH", `/admin/skills/${child.id}`, { name: "Contract Child 2", is_active: false });
  await call("faculty", "PATCH", `/admin/skills/${child.id}`, { parent_id: child.id });
  await call("faculty", "PATCH", `/admin/skills/${child.id}`, { slug: "contract-skill" });
  await call("faculty", "PATCH", `/admin/skills/${NIL}`, { name: "x" });
  await call("faculty", "GET", "/admin/skills");

  section("challenges");
  const make = (title, extra = {}) => call("faculty", "POST", "/challenges", {
    title, description: `About ${title}`, category: "Linux", difficulty: "beginner", points: 100, flag: `IIC{${title}}`, ...extra,
  });
  const c1 = await make("Alpha One", {
    skills: ["Linux", "Contract Skill", "Unknown topic"], prerequisites: ["Shell"], hints: ["first", "second", "third"],
    hint_penalty: 10, estimated_minutes: 20, instructions: "Go", flag_format: "IIC{...}",
  });
  const c2 = await make("Alpha One", { difficulty: "advanced", category: "Web Security", points: 300, skills: ["Web Security"] });
  const c3 = await make("Bravo Lab", { environment_type: "docker", difficulty: "intermediate", points: 200, lab_config: { image: "alpine:3.20", flag_path: "/flag.txt", expiry_minutes: 30 }, skills: ["Linux CLI"] });
  const c4 = await make("Flagless", { flag: undefined });
  const c5 = await make("To delete");
  await call("faculty", "POST", "/challenges", { title: "", description: "", category: "x" });
  await make("Published on create", { status: "published" });
  await call("faculty", "GET", `/challenges/${c1.id}`);
  await call("student", "GET", `/challenges/${c1.id}`);
  await call("faculty", "PATCH", `/challenges/${c1.id}`, { title: "Alpha Renamed", estimated_minutes: null, skills: ["Linux", "Contract Skill"] });
  await call("faculty", "PATCH", `/challenges/${c1.id}`, { status: "published" });
  await call("faculty", "PATCH", `/challenges/${c1.id}`, { title: null });
  await call("faculty", "PATCH", `/challenges/${NIL}`, { title: "x" });
  await call("faculty", "POST", `/challenges/${c4.id}/publish`);
  for (const c of [c1, c2, c3]) await call("faculty", "POST", `/challenges/${c.id}/publish`);
  await call("faculty", "POST", `/challenges/${c1.id}/publish`);
  await call("faculty", "DELETE", `/challenges/${c5.id}`);
  await call("faculty", "GET", `/challenges/${c5.id}`);
  await call("faculty", "DELETE", `/challenges/${NIL}`);
  await call("student", "GET", "/challenges");
  await call("student", "GET", "/challenges?status=draft");
  await call("student", "GET", "/challenges?category=Linux&difficulty=beginner&limit=2&offset=1");
  await call("student", "GET", "/challenges?limit=0");
  await call("student", "GET", "/challenges?status=nonsense");
  await call("faculty", "GET", "/challenges?status=draft");
  await call("organizer", "GET", "/challenges?limit=3");
  await call("student", "GET", "/challenges/not-a-uuid");

  section("hints");
  const hint = (who, id, index) => call(who, "POST", `/challenges/${id}/hints/${index}/reveal`);
  await hint("student", c1.id, 1);
  await hint("student", c1.id, 0);
  await hint("student", c1.id, 0);
  await hint("student", c1.id, 1);
  await hint("student", c1.id, 9);
  await hint("student", c1.id, -1);
  await hint("student", c4.id, 0);
  await hint("student", NIL, 0);
  await hint("faculty", c1.id, 0);
  await call("student", "GET", `/challenges/${c1.id}`);
  await call("student2", "GET", `/challenges/${c1.id}`);

  section("submissions");
  const submit = (who, id, flag, extra = {}) => call(who, "POST", `/challenges/${id}/submissions`, { flag, ...extra });
  await submit("student", c1.id, "wrong");
  await submit("student", c1.id, "  IIC{Alpha One}  ");
  await submit("student", c1.id, "IIC{Alpha One}");
  await submit("student", c1.id, "");
  await submit("student", c4.id, "x");
  await submit("student", NIL, "x");
  await submit("student2", c1.id, "IIC{Alpha One}");
  await submit("student2", c2.id, "IIC{Alpha One}");
  await submit("student", c1.id, "x", { lab_id: NIL });
  await submit("faculty", c1.id, "x");
  await call("student", "GET", "/submissions/me?limit=5");
  await call("student", "GET", "/submissions/status");
  await call("student", "GET", "/submissions/stats");
  await call("norole", "GET", "/submissions/stats");
  await call("faculty", "GET", "/submissions/review?limit=4");
  await call("student", "GET", "/leaderboard");
  await call("student", "GET", "/leaderboard?limit=1");
  await call("faculty", "GET", "/analytics/summary");
  await call("student", "GET", "/skills/me");
  await call("norole", "GET", "/skills/me");
  await call("faculty", "GET", "/analytics/skills");
  await call("faculty", "GET", `/analytics/students/${people.student.id}`);
  await call("faculty", "GET", `/analytics/students/${NIL}`);
  for (const id of [c1.id, c3.id, NIL]) await call("faculty", "GET", `/analytics/challenges/${id}/difficulty`);

  section("badges");
  await call(null, "GET", "/badges");
  await call("student", "GET", "/badges/me");
  await call("norole", "GET", "/badges/me");
  const badge = await call("faculty", "POST", "/admin/badges", { code: "contract", name: "Contract", criteria: { code: "solver_n", value: 2 }, icon: "c", skill_id: skill.id });
  await call("faculty", "POST", "/admin/badges", { code: "contract", name: "Duplicate" });
  await call("faculty", "POST", "/admin/badges", { code: "c", name: "" });
  await call("faculty", "PATCH", `/admin/badges/${badge.id}`, { name: "Contract 2", description: "d", skill_id: null });
  await call("faculty", "PATCH", `/admin/badges/${badge.id}`, { is_active: false });
  await call("faculty", "GET", "/admin/badges");
  await call("faculty", "DELETE", `/admin/badges/${badge.id}`);
  await call("faculty", "DELETE", `/admin/badges/${NIL}`);
  await call("faculty", "PATCH", `/admin/badges/${NIL}`, { name: "x" });

  section("users");
  await call("student", "GET", "/users/me");
  await call("admin", "GET", "/users?limit=20");
  await call("admin", "GET", "/users?q=riley");
  await call("admin", "GET", "/users?q=STUDENT2@");
  await call(null, "GET", `/users/${people.student.id}/portfolio`);
  await call(null, "GET", `/users/${people.norole.id}/portfolio`);
  await call(null, "GET", `/users/${NIL}/portfolio`);
  await call("admin", "PATCH", `/users/${people.norole.id}`, { is_active: false });
  await call("norole", "GET", "/auth/me");
  await call("admin", "PATCH", `/users/${people.norole.id}`, { is_active: true });
  await call("norole", "GET", "/auth/me");
  await call("admin", "PATCH", `/users/${people.admin.id}`, { is_active: false });
  await call("admin", "PATCH", `/users/${people.norole.id}`, { roles: ["student"] });
  await call("admin", "PATCH", `/users/${NIL}`, { is_active: true });

  section("learning paths");
  const path = await call("faculty", "POST", "/paths", { slug: "contract-path", title: "Contract Path", description: "d", is_published: true });
  const hidden = await call("faculty", "POST", "/paths", { slug: "hidden-path", title: "Hidden" });
  await call("faculty", "POST", "/paths", { slug: "contract-path", title: "Duplicate" });
  await call("faculty", "POST", `/paths/${path.id}/steps`, { challenge_id: c1.id, step_order: 1 });
  await call("faculty", "POST", `/paths/${path.id}/steps`, { challenge_id: c2.id, step_order: 2 });
  await call("faculty", "POST", `/paths/${path.id}/steps`, { challenge_id: c3.id, step_order: 3 });
  await call("faculty", "POST", `/paths/${path.id}/steps`, { challenge_id: c3.id, step_order: 3 });
  await call("faculty", "POST", `/paths/${path.id}/steps`, { challenge_id: NIL, step_order: 4 });
  await call("faculty", "POST", `/paths/${NIL}/steps`, { challenge_id: c1.id, step_order: 1 });
  await call(null, "GET", "/paths");
  await call("faculty", "GET", "/admin/paths");
  await call(null, "GET", `/paths/${path.id}`);
  await call("student", "GET", `/paths/${path.id}`);
  await call("student2", "GET", `/paths/${path.id}`);
  await call("student", "GET", `/paths/${hidden.id}`);
  await call("faculty", "GET", `/paths/${hidden.id}`);
  await call("student", "GET", `/paths/${NIL}`);

  section("recommendations");
  await call("student", "GET", "/recommendations/challenges?limit=5");
  await call("student2", "GET", "/recommendations/challenges");
  await call("student", "GET", "/recommendations/status");

  section("announcements and notifications");
  await call("faculty", "POST", "/announcements", { title: "Maintenance", body: "Tonight" });
  await call("faculty", "POST", "/announcements", { title: "", body: "" });
  await call("student", "GET", "/announcements");
  const inbox = await call("student", "GET", "/notifications");
  if (inbox.items?.[0]) await call("student", "POST", `/notifications/${inbox.items[0].id}/read`);
  await call("student", "POST", `/notifications/${NIL}/read`);
  await call("student", "GET", "/notifications?limit=2");

  section("competitions");
  const comp = await call("organizer", "POST", "/competitions", {
    title: "Campus CTF", description: "d", rules: "Be kind", start_at: at(day), end_at: at(2 * day), allow_teams: true, max_team_size: 2,
  });
  await call("organizer", "POST", "/competitions", { title: "Campus CTF" });
  await call("organizer", "POST", "/competitions", { title: "Backwards", start_at: at(2 * day), end_at: at(day) });
  await call("organizer", "POST", "/competitions", { title: "Large", max_team_size: 99 });
  const C = `/competitions/${comp.id}`;
  await call("organizer", "PATCH", C, { description: "Updated", max_team_size: 2 });
  await call("organizer", "PATCH", C, { scoring_mode: "nonsense" });
  await call("organizer", "POST", `${C}/challenges`, { challenge_id: c1.id, points: 500 });
  await call("organizer", "POST", `${C}/challenges`, { challenge_id: c2.id });
  await call("organizer", "POST", `${C}/challenges`, { challenge_id: c2.id });
  await call("organizer", "POST", `${C}/challenges`, { challenge_id: c4.id });
  await call("organizer", "POST", `${C}/challenges`, { challenge_id: NIL });
  await call("organizer", "POST", `${C}/challenges`, { challenge_id: c3.id });
  await call("organizer", "DELETE", `${C}/challenges/${c3.id}`);
  await call("organizer", "DELETE", `${C}/challenges/${c3.id}`);
  await call("student", "GET", C);
  await call("student", "POST", `${C}/register`);
  await call("organizer", "POST", `${C}/transition`, { action: "finish" });
  await call("organizer", "POST", `${C}/transition`, { action: "start_registration" });
  await call("organizer", "POST", `${C}/transition`, { action: "nonsense" });
  await call("student", "POST", `${C}/register`);
  await call("student", "POST", `${C}/register`);
  await call("student2", "POST", `${C}/teams`, { name: "Too early" });
  await call("student2", "POST", `${C}/register`);
  await call("student", "POST", `${C}/teams`, { name: "x" });
  const mine = await call("student", "POST", `${C}/teams`, { name: "Blue Team" });
  await call("student", "POST", `${C}/teams`, { name: "Second" });
  const teamId = mine.me?.team?.id ?? NIL;
  await call("student2", "POST", `${C}/teams/${NIL}/join`);
  await call("student2", "POST", `${C}/teams/${teamId}/join`);
  await call("student2", "POST", `${C}/teams/${teamId}/join`);
  await call("student2", "POST", `${C}/unregister`);
  await call("student2", "POST", `${C}/unregister`);
  await call("student2", "POST", `${C}/register`);
  await call(null, "GET", C);
  await call("student", "GET", C);
  await call("organizer", "POST", `${C}/transition`, { action: "schedule" });
  await call("organizer", "POST", `${C}/transition`, { action: "start" });
  await call("organizer", "PATCH", C, { start_at: at(-60_000), end_at: at(day) });
  await call("organizer", "POST", `${C}/transition`, { action: "start" });
  await call("organizer", "PATCH", C, { title: "Locked" });
  await call("student", "GET", C);
  await submit("student2", c2.id, "IIC{Alpha One}");
  await call("student", "GET", `${C}/leaderboard`);
  await call("organizer", "POST", `${C}/freeze`);
  await call("organizer", "POST", `${C}/freeze`);
  await submit("student", c2.id, "IIC{Alpha One}");
  await call(null, "GET", `${C}/leaderboard`);
  await call("organizer", "POST", `${C}/unfreeze`);
  await call(null, "GET", `${C}/leaderboard`);
  await call("organizer", "GET", `${C}/results`);
  await call("organizer", "GET", `${C}/analytics`);
  await call("organizer", "POST", `${C}/transition`, { action: "finish" });
  await call("organizer", "POST", `${C}/transition`, { action: "archive" });
  await call("student", "POST", `${C}/register`);
  await call(null, "GET", "/competitions");
  await call(null, "GET", "/competitions?status_filter=archived");
  await call(null, "GET", `/competitions/${NIL}`);
  const solo = await call("organizer", "POST", "/competitions", { title: "Solo Cup", start_at: at(-1000), end_at: at(day), scoring_mode: "override" });
  await call("organizer", "POST", `/competitions/${solo.id}/transition`, { action: "start_registration" });
  await call("student", "POST", `/competitions/${solo.id}/register`);
  await call("student", "POST", `/competitions/${solo.id}/teams`, { name: "No teams here" });
  await call("student", "GET", "/badges/me");

  section("labs");
  const lab = await call("student", "POST", `/challenges/${c3.id}/lab/launch`);
  await call("student", "POST", `/challenges/${c3.id}/lab/launch`);
  await call("student", "POST", `/challenges/${c1.id}/lab/launch`);
  await call("student", "POST", `/challenges/${NIL}/lab/launch`);
  const L = `/labs/${lab.id}`;
  await call("student", "GET", "/labs");
  await call("student", "GET", `${L}/status`);
  await call("student", "GET", `${L}/logs?tail=5`);
  await call("student2", "GET", `${L}/status`);
  await call("student2", "POST", `${L}/stop`);
  await call("student", "GET", `${L}/events`);
  await call("student", "PUT", `${L}/extend`, { additional_minutes: 30 });
  await call("student", "PUT", `${L}/extend`, { additional_minutes: 1 });
  await submit("student", c3.id, "IIC{not-this-one}", { lab_id: lab.id });
  await submit("student2", c3.id, "IIC{x}", { lab_id: lab.id });
  await call("student", "POST", `${L}/reset`);
  await call("student", "POST", `${L}/stop`);
  await call("student", "POST", `${L}/stop`);
  await call("student", "PUT", `${L}/extend`, { additional_minutes: 30 });
  await submit("student", c3.id, "IIC{x}", { lab_id: lab.id });
  const lab2 = await call("student2", "POST", `/challenges/${c3.id}/lab/launch`);
  await call("student2", "POST", `/labs/${lab2.id}/expire`);
  const lab3 = await call("student2", "POST", `/challenges/${c3.id}/lab/launch`);
  await call("labadmin", "GET", "/admin/labs");
  await call("labadmin", "GET", `/admin/labs?status_filter=running&user_id=${people.student2.id}&limit=1`);
  await call("labadmin", "POST", `/admin/labs/${lab3.id}/terminate`);
  await call("labadmin", "POST", `/admin/labs/${NIL}/terminate`);
  await call("student", "GET", `/labs/${NIL}/status`);

  section("templates");
  const T = "/admin/templates";
  const template = await call("faculty", "POST", T, { slug: "contract-box", title: "Contract Box", base_image: "alpine:3.20", tags: ["a"], services: [{ name: "ssh", port: 22 }], resource_spec: { cpu: 1, memory_mb: 512 } });
  await call("faculty", "POST", T, { slug: "contract-box", title: "Duplicate", base_image: "x" });
  await call("faculty", "POST", T, { slug: "x", title: "", base_image: "" });
  await call("faculty", "GET", `${T}/contract-box`);
  await call("faculty", "GET", `${T}/${template.id}`);
  await call("faculty", "GET", `${T}/missing`);
  await call("faculty", "PUT", `${T}/contract-box`, { description: "New", max_lease_minutes: 90 });
  await call("faculty", "POST", `${T}/contract-box/validate`);
  await call("faculty", "POST", `${T}/contract-box/versions`, { image_ref: "alpine@sha256:abc", config_overrides: { extra: true } });
  await call("faculty", "POST", `${T}/contract-box/versions`, {});
  await call("faculty", "GET", `${T}/contract-box/versions`);
  for (const action of ["publish", "submit_review", "approve", "publish", "nonsense", "archive"]) await call("faculty", "POST", `${T}/contract-box/workflow`, { action });
  const bad = await call("faculty", "POST", T, { slug: "bad-box", title: "Bad Box", base_image: "alpine", max_lease_minutes: 5, resource_spec: { cpu: 0, memory_mb: 1 }, exposure_policy: "odd" });
  await call("faculty", "POST", `${T}/bad-box/validate`);
  await call("faculty", "POST", `${T}/bad-box/workflow`, { action: "submit_review" });
  await call("faculty", "GET", `${T}?status_filter=draft`);
  await call(null, "GET", "/templates");
  await call("faculty", "DELETE", `${T}/${bad.id}`);
  await call("faculty", "GET", `${T}/bad-box`);

  section("vpn");
  await call("student", "GET", "/vpn/peer");
  await call("student", "POST", "/vpn/peer", { client_public_key: "not-a-key" });
  await call("student", "POST", "/vpn/peer", { client_public_key: "xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=" });
  await call("student", "GET", "/vpn/peer");
  await call("student", "GET", "/vpn/config");
  await call("student", "GET", "/vpn/download");
  await call("student", "DELETE", "/vpn/peer");
  await call("student", "GET", "/vpn/peer");

  section("research");
  for (const kind of ["submissions", "skill_profiles", "badges", "hints", "labs", "learning_progress", "engagements", "all"]) {
    const set = await call("researcher", "POST", "/research/datasets", { name: `Set ${kind}`, kind, expires_in_days: 5 });
    await call("researcher", "GET", `/research/datasets/${set.id}/download?format=json`);
    await call("researcher", "GET", `/research/datasets/${set.id}/download`);
  }
  const sets = await call("researcher", "GET", "/research/datasets");
  await call("researcher", "POST", "/research/datasets", { name: "x", kind: "nonsense" });
  await call("researcher", "GET", `/research/datasets/${sets[0]?.id}`);
  await call("researcher", "GET", `/research/datasets/${sets[0]?.id}/download?format=xml`);
  await call("researcher", "DELETE", `/research/datasets/${sets[0]?.id}`);
  await call("researcher", "GET", `/research/datasets/${sets[0]?.id}`);
  await call("researcher", "GET", "/research/metrics");
  await call("researcher", "GET", "/research/graph");
  const exp = await call("researcher", "POST", "/research/experiments", { name: "Trial", model_ref: "gnn-v1", params: { lr: 0.01 } });
  await call("researcher", "PATCH", `/research/experiments/${exp.id}`, { status: "running" });
  await call("researcher", "PATCH", `/research/experiments/${exp.id}`, { status: "completed", metrics: { auc: 0.9 } });
  await call("researcher", "PATCH", `/research/experiments/${exp.id}`, { status: "nonsense" });
  await call("researcher", "GET", "/research/experiments");
  await call("researcher", "GET", `/research/experiments/${exp.id}`);
  await call("researcher", "DELETE", `/research/experiments/${exp.id}`);
  await call("researcher", "GET", `/research/experiments/${exp.id}`);

  section("audit");
  await call("admin", "GET", "/audit/logs?limit=200");
  await call("admin", "GET", "/audit/logs?event=submission.solve");
  await call("admin", "GET", "/audit/logs?limit=500");

  section("rate limits");
  for (let i = 0; i < 11; i += 1) await submit("limited", c1.id, "wrong");
  for (let i = 0; i < 21; i += 1) await hint("limited", c1.id, 5);

  // Every operation, for every kind of caller, against an object that does not exist.
  section("authorization matrix");
  for (const { method, path: template_ } of operations) {
    if (template_ === "/notifications/stream" || template_ === "/metrics") continue;
    const target = template_.replace("{hint_index}", "0").replace(/\{[a-z_]+\}/g, NIL);
    for (const who of [null, "m-none", "m-student", "m-faculty", "m-organizer", "m-labadmin", "m-researcher"]) {
      await call(who, method, target, method === "GET" || method === "DELETE" ? undefined : {}, { statusOnly: true });
    }
  }
}
