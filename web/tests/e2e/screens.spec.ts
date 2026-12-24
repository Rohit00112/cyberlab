import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";
import { demo, expect, signIn, test } from "./base";

/** Every screen, in both themes and at three widths: no accessibility violation, no sideways scrolling of the page. */
const PUBLIC = ["/", "/auth/error", "/no-such-page"];
const STUDENT = [
  "/dashboard", "/challenges", `/challenges/${demo.machine}`, "/labs", "/paths", `/paths/${demo.path}`, "/competitions", `/competitions/${demo.live}`,
  `/competitions/${demo.team}`, "/leaderboard", "/skills", "/badges", "/profile", "/announcements",
];
const STAFF = [
  "/analytics", `/analytics/challenges/${demo.notes}`, "/admin/challenges", "/admin/challenges/new", `/admin/challenges/${demo.machine}/edit`, "/admin/paths", "/admin/badges",
  "/admin/competitions", "/admin/competitions/new", `/admin/competitions/${demo.team}`, `/admin/competitions/${demo.live}/analytics`, "/admin/announcements",
];
const OPERATIONS = ["/admin/labs", "/admin/templates", "/admin/users", "/admin/audit", "/research", "/research/insights", "/research/graph", "/research/datasets", "/research/experiments"];
const WIDTHS = { phone: 390, tablet: 820, desktop: 1280 };

async function check(page: Page, path: string) {
  await page.goto(path);
  await expect(page.getByRole("heading", { level: 1 })).toHaveCount(1);
  await expect(page.locator(".skeleton")).toHaveCount(0);
  for (const [name, width] of Object.entries(WIDTHS)) {
    await page.setViewportSize({ width, height: 900 });
    await expect.soft(page, `${path} has a title`).toHaveTitle(/\S+.*Rangeway/);
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect.soft(wide, `${path} scrolls sideways on a ${name}`).toBeLessThanOrEqual(0);
    const { violations } = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"]).analyze();
    expect.soft(violations.map(({ id, nodes }) => `${id}: ${nodes.slice(0, 3).map(({ target }) => target.join(" ")).join(" | ")}`), `${path} on a ${name}`).toEqual([]);
  }
}

for (const colorScheme of ["light", "dark"] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme });
    test.setTimeout(90_000);
    test("public screens", async ({ page }) => { for (const path of PUBLIC) await check(page, path); });
    for (const [name, who, paths] of [["learner", "student", STUDENT], ["teaching", "admin", STAFF], ["operations", "admin", OPERATIONS]] as const) {
      test(`${name} screens`, async ({ page }) => {
        await signIn(page, who);
        for (const path of paths) await check(page, path);
      });
    }
  });
}
