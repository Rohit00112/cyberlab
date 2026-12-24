import { demo, expect, signIn, test } from "./base";

test("sign-in returns to the page that was asked for, and sign-out ends the session", async ({ page, context }) => {
  await signIn(page, "student", "/labs");
  await expect(page.getByRole("heading", { level: 1, name: "Labs" })).toBeVisible();

  // The refresh token is out of reach for scripts, and the access token is not stored.
  const cookie = (await context.cookies()).find(({ name }) => name === "cyberlab_refresh");
  expect(cookie).toMatchObject({ httpOnly: true, sameSite: "Lax" });
  expect(await page.evaluate(() => [document.cookie, JSON.stringify(localStorage), JSON.stringify(sessionStorage)].join())).not.toMatch(/eyJ|cyberlab_refresh/);

  await page.reload();
  await expect(page.getByRole("heading", { level: 1, name: "Labs" })).toBeVisible();

  await page.getByRole("button", { name: "Account" }).click();
  await page.getByRole("menuitem", { name: "Sign out" }).click();
  await expect(page).toHaveURL("/");
  await page.goto("/labs");
  await expect(page).toHaveURL(/openid-connect\/auth/);
});

test("a callback that nobody asked for is refused", async ({ page, context }) => {
  await page.goto("/auth/callback?code=stolen&state=guessed");
  await expect(page.getByRole("heading", { name: "You were not signed in" })).toBeVisible();
  expect(await context.cookies()).toEqual([]);
});

test("the security headers are set and allow no foreign script", async ({ page, problems }) => {
  const response = await page.goto("/");
  const headers = response?.headers() ?? {};
  expect(headers["x-content-type-options"]).toBe("nosniff");
  expect(headers["x-frame-options"]).toBe("DENY");
  const policy = headers["content-security-policy"];
  expect(policy).toMatch(/script-src 'self' 'nonce-[^']+' 'strict-dynamic'(;|$)/);
  expect(policy).toContain("frame-ancestors 'none'");
  const ran = await page.evaluate(() => {
    const script = document.createElement("div");
    script.innerHTML = `<img src="x:" onerror="window.injected = true">`;
    document.body.append(script);
    return new Promise((done) => setTimeout(() => done("injected" in window), 300));
  });
  expect(ran).toBe(false);
  // The browser reports the script that it refused.
  expect(problems.splice(0).join()).toContain("Content Security Policy");
});
test.describe("without permission", () => {
  for (const path of ["/admin/users", "/admin/audit", "/analytics", "/research", "/admin/challenges/new"]) {
    test(`a student cannot open ${path}`, async ({ page }) => {
      const refused: string[] = [];
      page.on("response", (response) => { if (response.status() === 403) refused.push(response.url()); });
      await signIn(page, "student", path);
      await expect(page.getByRole("heading", { name: "You do not have access to this page" })).toBeVisible();
      await expect(page.getByRole("link", { name: "People" })).toHaveCount(0);
      expect(refused, "the page asked for data it may not have").toEqual([]);
    });
  }
});

test("the theme choice survives a reload", async ({ page }) => {
  await signIn(page, "student");
  await page.getByRole("button", { name: "Account" }).click();
  await page.getByRole("menuitem", { name: "Dark theme" }).click();
  await expect(page.locator("html")).toHaveClass(/dark/);
  await page.reload();
  await expect(page.locator("html")).toHaveClass(/dark/);
});

test("a portfolio is public, and an unknown one is a 404", async ({ page }) => {
  await signIn(page, "student2", "/profile");
  const href = await page.getByRole("link", { name: "Open portfolio" }).getAttribute("href");
  await page.context().clearCookies();
  await page.goto(href ?? "");
  await expect(page.getByRole("heading", { level: 1, name: "Riley Student" })).toBeVisible();
  await expect(page.getByText("student2@cyberlab.local")).toHaveCount(0);
  expect((await page.goto(`/portfolio/${demo.notes}`))?.status()).toBe(404);
});
