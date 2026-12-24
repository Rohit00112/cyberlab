// Fills a running test stack through the public API, so that every screen has something to show.
// Used by the browser tests and for looking at the website. It needs the test issuer: see tests/stack.sh.
const { API, ISSUER } = process.env;
const root = ISSUER.replace(/\/realms\/.*/, "");
const tokens = {};
export async function token(who) {
  tokens[who] ??= await (await fetch(`${root}/mint?who=${who}`)).text();
  return tokens[who];
}
export async function call(who, method, path, body) {
  const response = await fetch(`${API}/api/v1${path}`, {
    method,
    headers: { authorization: `Bearer ${await token(who)}`, ...(body ? { "content-type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await response.text();
  if (!response.ok) throw new Error(`${who} ${method} ${path}: ${response.status} ${text}`);
  return text ? JSON.parse(text) : null;
}

const soon = (minutes) => new Date(Date.now() + minutes * 60_000).toISOString();
export const FLAG = "IIC{demo_flag}";

export async function fill() {
  for (const who of ["student", "student2", "faculty", "organizer", "labadmin", "researcher", "admin"]) await call(who, "GET", "/auth/me");
  const make = async (title, category, difficulty, points, extra = {}) => {
    const { id } = await call("faculty", "POST", "/challenges", {
      title, category, difficulty, points, description: `Practise ${category.toLowerCase()} on a small, clear target.`, flag: FLAG,
      skills: ["Linux", "Privilege Escalation"], estimated_minutes: 20, flag_format: "IIC{...}", instructions: "Read the notes.\nFind the flag in the last one.", ...extra,
    });
    return call("faculty", "POST", `/challenges/${id}/publish`);
  };
  const notes = await make("Lost notes", "Linux", "beginner", 100, { hints: ["Look at hidden files.", "Try ls -la in the home folder."], hint_penalty: 10 });
  const cookies = await make("Cookie jar", "Web Security", "intermediate", 200, { skills: ["SQL Injection"] });
  const machine = await make("Old server", "System Security", "advanced", 300, { environment_type: "docker", lab_config: { image: "nginx:alpine", expiry_minutes: 30 } });

  const path = await call("faculty", "POST", "/paths", { title: "First steps in Linux", slug: "first-steps-linux", description: "From the shell to your first root shell.", is_published: true });
  for (const [index, { id }] of [notes, cookies, machine].entries()) await call("faculty", "POST", `/paths/${path.id}/steps`, { challenge_id: id, step_order: index + 1 });

  // The start is a moment ahead: it must be reached before the competition can go live.
  const live = await call("organizer", "POST", "/competitions", {
    title: "Winter qualifier", description: "Three challenges, two hours, one scoreboard.", rules: "Do not attack the platform.\nDo not share flags.",
    start_at: new Date(Date.now() + 2_000).toISOString(), end_at: soon(120), allow_teams: false,
  });
  for (const { id } of [notes, cookies]) await call("organizer", "POST", `/competitions/${live.id}/challenges`, { challenge_id: id });
  const move = (id, action) => call("organizer", "POST", `/competitions/${id}/transition`, { action });
  await move(live.id, "start_registration");
  for (const who of ["student", "student2"]) await call(who, "POST", `/competitions/${live.id}/register`);
  await move(live.id, "schedule");
  const team = await call("organizer", "POST", "/competitions", {
    title: "Campus team cup", description: "Bring up to three friends.", start_at: soon(3 * 24 * 60), end_at: soon(3 * 24 * 60 + 240), allow_teams: true, max_team_size: 4,
  });
  await call("organizer", "POST", `/competitions/${team.id}/challenges`, { challenge_id: machine.id });
  await move(team.id, "start_registration");
  await new Promise((resolve) => setTimeout(resolve, 2_500));
  const { status } = await call("organizer", "GET", `/competitions/${live.id}`);
  if (status === "scheduled") await move(live.id, "start");

  await call("student", "POST", `/challenges/${notes.id}/submissions`, { flag: "IIC{wrong}" });
  await call("student", "POST", `/challenges/${notes.id}/submissions`, { flag: FLAG });
  await call("student2", "POST", `/challenges/${cookies.id}/submissions`, { flag: FLAG });
  await call("student2", "POST", `/challenges/${notes.id}/submissions`, { flag: FLAG });

  await call("organizer", "POST", "/announcements", { title: "Registration for the team cup is open", body: "Find up to three friends and register before Friday.\nThe rules are on the page of the competition.", target: `competition:${team.slug}` });
  await call("researcher", "POST", "/research/datasets", { name: "Submissions of this term", kind: "submissions", expires_in_days: 30 });
  await call("researcher", "POST", "/research/experiments", { name: "Next challenge, graph model", model_ref: "GNN-v1", params: { hidden: 64, epochs: 50 } });
  await call("faculty", "POST", "/admin/templates", { title: "Ubuntu workstation", slug: "ubuntu-workstation", base_image: "ubuntu:24.04", category: "general" });
  return { notes, cookies, machine, path, live, team };
}

if (process.argv[1] === new URL(import.meta.url).pathname) console.log(JSON.stringify(Object.fromEntries(Object.entries(await fill()).map(([key, { id }]) => [key, id]))));
