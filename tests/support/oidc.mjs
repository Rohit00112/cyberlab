// Minimal OpenID Connect issuer for automated tests. Never deploy it: it signs any identity it is asked for.
import { createServer } from "node:http";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";

const PORT = Number(process.env.PORT ?? 18080);
const ISSUER = process.env.ISSUER ?? `http://127.0.0.1:${PORT}/realms/cyberlab`;
const PREFIX = new URL(ISSUER).pathname;
const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
const KID = "test-key";
const jwk = { ...publicKey.export({ format: "jwk" }), kid: KID, alg: "RS256", use: "sig" };
const codes = new Map();
const refreshTokens = new Map();

// The accounts mirror deploy/keycloak/realm-export.json so that both issuers can run the same tests.
const PEOPLE = {
  student: { sub: "sub-student", email: "student@cyberlab.local", name: "Sam Student", roles: ["student"] },
  student2: { sub: "sub-student2", email: "student2@cyberlab.local", name: "Riley Student", roles: ["student"] },
  faculty: { sub: "sub-faculty", email: "faculty@cyberlab.local", name: "Fran Faculty", roles: ["faculty"] },
  organizer: { sub: "sub-organizer", email: "organizer@cyberlab.local", name: "Ola Organizer", roles: ["competition_organizer"] },
  labadmin: { sub: "sub-labadmin", email: "labadmin@cyberlab.local", name: "Lee Labadmin", roles: ["lab_admin"] },
  researcher: { sub: "sub-researcher", email: "researcher@cyberlab.local", name: "Ren Researcher", roles: ["researcher"] },
  admin: { sub: "sub-admin", email: "admin@cyberlab.local", name: "Ash Admin", roles: ["sysadmin"] },
  norole: { sub: "sub-norole", email: "norole@cyberlab.local", name: "No Role", roles: [] },
};

const b64 = (value) => Buffer.from(JSON.stringify(value)).toString("base64url");
function mint(person, overrides = {}, ttl = 3600) {
  const now = Math.floor(Date.now() / 1000);
  const claims = {
    iss: ISSUER, sub: person.sub, aud: "account", iat: now, exp: now + ttl, typ: "Bearer", azp: "web",
    email: person.email, name: person.name, preferred_username: person.email,
    realm_access: { roles: person.roles }, ...overrides,
  };
  const input = `${b64({ alg: "RS256", typ: "JWT", kid: KID })}.${b64(claims)}`;
  return `${input}.${sign("RSA-SHA256", Buffer.from(input), privateKey).toString("base64url")}`;
}

function tokens(who) {
  const refresh = randomBytes(24).toString("base64url");
  refreshTokens.set(refresh, who);
  return { access_token: mint(PEOPLE[who]), refresh_token: refresh, expires_in: 3600, token_type: "Bearer" };
}

createServer(async (req, res) => {
  const url = new URL(req.url, ISSUER);
  const send = (status, body, headers = {}) => {
    res.writeHead(status, { "content-type": "application/json", ...headers });
    res.end(typeof body === "string" ? body : JSON.stringify(body));
  };
  const path = url.pathname.startsWith(PREFIX) ? url.pathname.slice(PREFIX.length) : url.pathname;
  if (path === "/.well-known/openid-configuration") {
    const base = `${ISSUER}/protocol/openid-connect`;
    return send(200, {
      issuer: ISSUER, jwks_uri: `${base}/certs`, authorization_endpoint: `${base}/auth`,
      token_endpoint: `${base}/token`, end_session_endpoint: `${base}/logout`,
    });
  }
  if (path === "/protocol/openid-connect/certs") return send(200, { keys: [jwk] });
  if (path === "/mint") {
    // Extra identities and broken claims for the authentication tests.
    const who = PEOPLE[url.searchParams.get("who")] ?? {
      sub: url.searchParams.get("sub"), email: null, name: null, roles: (url.searchParams.get("roles") ?? "").split(",").filter(Boolean),
    };
    return send(200, mint(who, JSON.parse(url.searchParams.get("claims") ?? "{}"), Number(url.searchParams.get("ttl") ?? 3600)), { "content-type": "text/plain" });
  }
  if (path === "/protocol/openid-connect/auth") {
    const who = url.searchParams.get("login_hint") ?? url.searchParams.get("who");
    if (!who) {
      const links = Object.keys(PEOPLE).map((p) => `<li><a href="${url.pathname}${url.search}&who=${p}">${p}</a></li>`).join("");
      return send(200, `<h1>Test sign-in</h1><ul>${links}</ul>`, { "content-type": "text/html" });
    }
    const code = randomBytes(16).toString("base64url");
    codes.set(code, { who, challenge: url.searchParams.get("code_challenge") });
    const back = new URL(url.searchParams.get("redirect_uri"));
    back.searchParams.set("code", code);
    back.searchParams.set("state", url.searchParams.get("state") ?? "");
    return send(302, "", { location: back.toString() });
  }
  if (path === "/protocol/openid-connect/token") {
    let raw = "";
    for await (const chunk of req) raw += chunk;
    const form = new URLSearchParams(raw);
    if (form.get("grant_type") === "refresh_token") {
      const who = refreshTokens.get(form.get("refresh_token"));
      return who ? send(200, tokens(who)) : send(400, { error: "invalid_grant" });
    }
    const entry = codes.get(form.get("code"));
    codes.delete(form.get("code"));
    const challenge = createHash("sha256").update(form.get("code_verifier") ?? "").digest("base64url");
    if (!entry || entry.challenge !== challenge) return send(400, { error: "invalid_grant" });
    return send(200, tokens(entry.who));
  }
  if (path === "/protocol/openid-connect/logout") {
    let raw = "";
    for await (const chunk of req) raw += chunk;
    refreshTokens.delete(new URLSearchParams(raw).get("refresh_token"));
    const back = url.searchParams.get("post_logout_redirect_uri");
    return back ? send(302, "", { location: back }) : send(204, "");
  }
  return send(404, { error: "not_found" });
}).listen(PORT, "0.0.0.0", () => console.log(`test issuer ready at ${ISSUER}`));
