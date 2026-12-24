import { execFileSync } from "node:child_process";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const docker = (...parts: string[]) => execFileSync("docker", parts, { encoding: "utf8" }).trim();

/** The accounts of deploy/keycloak/realm-export.json, which exist in development only. */
async function signIn(page: Page, name: string, path: string) {
  await page.goto(path);
  await page.locator("#username").fill(name);
  await page.locator("#password").fill(name);
  await page.locator("#kc-login").click();
  await expect(page).toHaveURL(path);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
}

for (const colorScheme of ["light", "dark"] as const) {
  test(`the Keycloak pages follow the design in the ${colorScheme} theme`, async ({ browser }) => {
    const page = await (await browser.newContext({ colorScheme, viewport: { width: 390, height: 844 } })).newPage();
    await page.goto("http://localhost:3000/dashboard");
    await expect(page.locator("#kc-login")).toHaveCSS("background-color", colorScheme === "light" ? "rgb(255, 199, 44)" : "rgb(255, 203, 58)");
    await expect(page.locator("#kc-header-wrapper")).toContainText("IIC CyberLab");
    const { violations } = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
    expect(violations.map(({ id, nodes }) => `${id}: ${nodes[0].target.join(" ")}`)).toEqual([]);
    // Nobody has this name. Two wrong passwords for a real account within a second lock it for a minute.
    await page.locator("#username").fill(`nobody-${colorScheme}`);
    await page.locator("#password").fill("wrong");
    await page.locator("#kc-login").click();
    await expect(page.locator("#input-error-username, #input-error")).toBeVisible();
    await page.screenshot({ path: `test-results/keycloak-${colorScheme}.png` });
  });
}

test("a student signs in, solves a real lab with its own flag, and the lab ends", async ({ page }) => {
  await signIn(page, "student", "/challenges");
  await page.getByLabel("Environment").selectOption("lab");
  // The student may have solved some in an earlier run.
  await page.getByRole("main").getByRole("listitem").filter({ hasNotText: "Solved" }).getByRole("link").first().click();
  await page.getByRole("button", { name: "Start lab" }).click();
  const hint = page.getByText(/Container lab-\S+ is live/);
  await expect(hint).toBeVisible({ timeout: 90_000 });
  const container = /lab-[0-9a-f]+-[0-9a-f]+/.exec((await hint.textContent()) ?? "")?.[0] ?? "";

  // The machine is locked down as the gate requires, and it holds a flag that nobody else has.
  const facts = JSON.parse(docker("inspect", container))[0];
  expect(facts.HostConfig.Privileged).toBe(false);
  expect(facts.HostConfig.Memory).toBeGreaterThan(0);
  expect(facts.HostConfig.PidsLimit).toBeGreaterThan(0);
  const network = Object.keys(facts.NetworkSettings.Networks)[0];
  expect(JSON.parse(docker("network", "inspect", network))[0].Internal).toBe(true);
  const flag = docker("exec", container, "cat", "/flag.txt");

  await page.getByLabel("Flag", { exact: true }).fill(flag);
  await page.getByRole("button", { name: "Submit flag" }).click();
  await expect(page.getByText(/Correct\. You earned \d+ points\./)).toBeVisible();
  await page.getByRole("button", { name: "Add 30 minutes" }).click();
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByText("Stopped", { exact: true })).toBeVisible();
  expect(docker("inspect", "-f", "{{.State.Running}}", container)).toBe("false");

  // A reset makes a new machine with a new flag. It runs until its time is over, and the worker removes it.
  await page.getByRole("button", { name: "Reset" }).click();
  await expect(page.getByText("Running", { exact: true })).toBeVisible({ timeout: 90_000 });
  const second = /lab-[0-9a-f]+-[0-9a-f]+/.exec((await hint.textContent()) ?? "")?.[0] ?? "";
  expect(docker("exec", second, "cat", "/flag.txt")).not.toBe(flag);
  docker("compose", "-f", "../deploy/compose.yml", "exec", "-T", "postgres", "psql", "-U", "cyberlab", "-d", "cyberlab", "-c", "UPDATE lab_instances SET expires_at = now() WHERE status = 'running'");
  await expect(page.getByText("Expired", { exact: true })).toBeVisible({ timeout: 120_000 });
  expect(docker("ps", "-q", "-f", `name=${second}`)).toBe("");

  // Signing out also ends the session at Keycloak: the next sign-in asks for the password again.
  await page.getByRole("button", { name: "Account" }).click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page).toHaveURL("/");
  await page.goto("/dashboard");
  await expect(page.locator("#password")).toBeVisible();
});

test("an administrator from Keycloak has every permission", async ({ page }) => {
  await signIn(page, "admin", "/admin/users");
  await expect(page.getByRole("heading", { level: 1, name: "People" })).toBeVisible();
  // Their own row: other people appear only after their first sign-in.
  await expect(page.getByRole("row", { name: /admin@/i })).toBeVisible();
});
