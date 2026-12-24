import { expect, test as base, type Page } from "@playwright/test";

export const demo = JSON.parse(process.env.DEMO ?? "{}") as Record<"notes" | "cookies" | "machine" | "path" | "live" | "team", string>;
export const FLAG = "IIC{demo_flag}";
export type Who = "student" | "student2" | "faculty" | "organizer" | "labadmin" | "researcher" | "admin";

/** Every test fails on an error in the page, on a broken security policy and on a server error. */
export const test = base.extend<{ problems: string[] }>({
  problems: [async ({ page }, use) => {
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(`error: ${error.message}`));
    page.on("console", (entry) => {
      // The browser reports every answer above 399. The tests below provoke some of them.
      if (entry.type() === "error" && !entry.text().startsWith("Failed to load resource")) problems.push(`console: ${entry.text()}`);
    });
    page.on("response", (response) => { if (response.status() >= 500) problems.push(`${response.status()} ${response.url()}`); });
    await use(problems);
    expect(problems).toEqual([]);
  }, { auto: true }],
});
export { expect };

/** Through the real sign-in: website, issuer, callback, cookie, token. */
export async function signIn(page: Page, who: Who, path = "/dashboard") {
  await page.goto(path);
  await page.getByRole("link", { name: who, exact: true }).click();
  await page.waitForURL((url) => url.pathname + url.search === path);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
}
