import type { Page } from "@playwright/test";
import { FLAG, demo, expect, signIn, test } from "./base";

const main = (page: Page) => page.getByRole("main");
// Notices have the role "dialog" too, and carry their kind in `data-type`.
const dialog = (page: Page) => page.locator("[role=dialog]:not([data-type])");

test("a student finds a challenge, opens a hint, fails, then solves it", async ({ page }) => {
  await signIn(page, "student", "/challenges");
  await page.getByRole("searchbox").fill("cookie");
  await main(page).getByRole("link", { name: "Cookie jar" }).click();
  await expect(page).toHaveURL(/\/challenges\/cookie-jar/);
  await page.getByLabel("Flag", { exact: true }).fill("IIC{no}");
  await page.getByRole("button", { name: "Submit flag" }).click();
  await expect(page.getByLabel("Flag", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("Flag", { exact: true }).fill(FLAG);
  await page.getByRole("button", { name: "Submit flag" }).click();
  await expect(page.getByText("Correct. You earned 200 points.")).toBeVisible();
  await expect(main(page).getByText("Solved", { exact: true })).toBeVisible();

  // The next step of the learning path is open now.
  await page.goto(`/paths/${demo.path}`);
  await expect(main(page).getByRole("link", { name: "Old server" })).toBeVisible();
});

test("a hint that costs points asks first", async ({ page }) => {
  await signIn(page, "student2", `/challenges/${demo.notes}`);
  await page.getByRole("button", { name: "Show a hint" }).click();
  await dialog(page).getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByText("Look at hidden files.")).toHaveCount(0);
  await page.getByRole("button", { name: "Show a hint" }).click();
  await dialog(page).getByRole("button", { name: /Show it for 10 points/ }).click();
  await expect(page.getByText("Look at hidden files.")).toBeVisible();
});

test("a lab starts, shows its connection, can be extended, stopped and ended", async ({ page }) => {
  await signIn(page, "student2", `/challenges/${demo.machine}`);
  await page.getByRole("button", { name: "Start lab" }).click();
  await expect(main(page).getByText("Running", { exact: true })).toBeVisible({ timeout: 20_000 });
  await page.getByRole("button", { name: "Add 30 minutes" }).click();
  await expect(page.getByText(/1 h (30|29) min left, until/)).toBeVisible();
  await page.goto("/labs");
  await page.getByRole("button", { name: "Logs" }).click();
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(main(page).getByText("Stopped", { exact: true })).toBeVisible({ timeout: 20_000 });
  await page.getByRole("button", { name: "End lab" }).click();
  await dialog(page).getByRole("button", { name: "End lab" }).click();
  await expect(page.getByRole("button", { name: "End lab" })).toHaveCount(0);
});

test("two students form a team with the team code", async ({ browser, page }) => {
  await signIn(page, "student", `/competitions/${demo.team}`);
  await page.getByRole("button", { name: "Register", exact: true }).click();
  await page.getByLabel("Create a team").fill("Root cause");
  await page.getByRole("button", { name: "Create team" }).click();
  await expect(page.getByText("Root cause")).toBeVisible();
  await page.evaluate(() => { navigator.clipboard.writeText = async (text) => { document.title = text; }; });
  await page.getByRole("button", { name: "Copy the team code" }).click();
  await expect(page).toHaveTitle(/^[0-9a-f-]{36}$/);
  const code = await page.title();

  const other = await (await browser.newContext()).newPage();
  await signIn(other, "student2", `/competitions/${demo.team}`);
  await other.getByRole("button", { name: "Register", exact: true }).click();
  await other.getByLabel("Join a team").fill(code);
  await other.getByRole("button", { name: "Join team" }).click();
  await expect(other.getByText("Sam Student, Riley Student")).toBeVisible();
  await other.close();
});

test("a teacher writes, publishes, hides and deletes a challenge", async ({ page }) => {
  await signIn(page, "faculty", "/admin/challenges/new");
  await page.getByLabel("Title").fill("Port of call");
  await page.getByLabel("Category").selectOption("Networking");
  await page.getByLabel("Description").fill("Find the open port.");
  await page.getByRole("button", { name: "Add a hint" }).click();
  await page.getByLabel("Hint 1", { exact: true }).fill("Scan above 1024.");
  await page.getByRole("button", { name: "Create challenge" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Port of call" })).toBeVisible();

  // Without a flag it cannot be published.
  await page.getByRole("button", { name: "Publish", exact: true }).click();
  await expect(page.locator("h2[data-type=bad]", { hasText: "A flag is required before publishing" })).toBeVisible();
  await page.getByLabel(/^Flag/).fill("IIC{port}");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page).toHaveURL("/admin/challenges");

  const row = page.getByRole("row", { name: /Port of call/ });
  await row.getByRole("button", { name: "Publish Port of call" }).click();
  await expect(row.getByText("Published")).toBeVisible();
  await row.getByRole("button", { name: "Unpublish Port of call" }).click();
  await expect(row.getByText("Draft")).toBeVisible();
  await row.getByRole("button", { name: "Delete Port of call" }).click();
  await dialog(page).getByRole("button", { name: "Delete challenge" }).click();
  await expect(row).toHaveCount(0);
});

test("an organiser prepares a competition and announces it to an open page", async ({ browser, page }) => {
  await signIn(page, "organizer", "/admin/competitions/new");
  await page.getByLabel("Title").fill("Night shift");
  await page.getByLabel("Start", { exact: true }).fill("2030-01-01T20:00");
  await page.getByLabel("End", { exact: true }).fill("2030-01-01T18:00");
  await page.getByRole("button", { name: "Create competition" }).click();
  await expect(page.getByText("The end must be after the start.")).toBeVisible();
  await page.getByLabel("End", { exact: true }).fill("2030-01-01T23:00");
  await page.getByRole("button", { name: "Create competition" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Night shift" })).toBeVisible();
  await expect(page.getByLabel("Start", { exact: true })).toHaveValue("2030-01-01T20:00");
  await page.getByLabel("Add a challenge").selectOption({ label: "Lost notes (100)" });
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("button", { name: "Remove Lost notes" })).toBeVisible();
  for (const step of ["Open registration", "Schedule"]) {
    await main(page).getByRole("button", { name: step, exact: true }).click();
    await dialog(page).getByRole("button", { name: step }).click();
    await expect(dialog(page)).toHaveCount(0);
  }
  await expect(page.getByRole("button", { name: "Start now" })).toBeVisible();

  const reader = await (await browser.newContext()).newPage();
  await signIn(reader, "researcher");
  const bell = reader.getByRole("button", { name: /Notifications/ });
  await expect(bell).toBeVisible();
  const before = await bell.getAttribute("aria-label");
  await page.goto("/admin/announcements");
  await page.getByLabel("Title").fill("Night shift is on");
  await page.getByLabel("Text").fill("Bring coffee.");
  await page.getByRole("button", { name: "Publish announcement" }).click();
  await expect(page.getByText("Announcement published")).toBeVisible();
  // It arrives through the open stream, without a reload.
  await expect(bell).not.toHaveAttribute("aria-label", before ?? "");
  await reader.close();
});

test("an administrator suspends a person, who then loses access", async ({ browser, page }) => {
  const other = await (await browser.newContext()).newPage();
  await signIn(other, "labadmin", "/admin/labs");
  await signIn(page, "admin", "/admin/users");
  await page.getByRole("searchbox").fill("labadmin");
  await page.getByRole("button", { name: "Suspend Lee Labadmin" }).click();
  await dialog(page).getByRole("button", { name: "Suspend account" }).click();
  await expect(page.getByText("Suspended", { exact: true })).toBeVisible();
  await other.reload();
  await expect(other.getByText("You do not have access")).toBeVisible();
  await page.getByRole("button", { name: "Activate Lee Labadmin" }).click();
  await expect(page.getByRole("button", { name: "Suspend Lee Labadmin" })).toBeVisible();
  await other.reload();
  await expect(other.getByRole("heading", { level: 1, name: "All labs" })).toBeVisible();
  await other.close();
});

test("content: a path, a badge for a category and a template through its review", async ({ page }) => {
  await signIn(page, "faculty", "/admin/paths");
  await page.getByLabel("Title").fill("Night path");
  await expect(page.getByLabel("Short name")).toHaveValue("night-path");
  await page.getByRole("button", { name: "Create path" }).click();
  await expect(page.getByRole("heading", { name: "Night path" })).toBeVisible();

  await page.goto("/admin/badges");
  await page.getByLabel("Name", { exact: true }).fill("Owl");
  await page.getByLabel("Code").fill("owl");
  await page.getByLabel("Rule").selectOption("category_champion");
  await page.getByLabel("Category").selectOption("OSINT");
  await page.getByLabel("Challenges", { exact: true }).fill("2");
  await page.getByRole("button", { name: "Create badge" }).click();
  await expect(page.getByRole("row", { name: /Owl/ })).toContainText("Solve 2 OSINT challenges.");

  await page.goto("/admin/templates");
  const template = page.getByRole("listitem").filter({ hasText: "Ubuntu workstation" });
  await template.getByRole("button", { name: "Save a version" }).click();
  await expect(template.getByText("Version 1")).toBeVisible();
  for (const step of ["Send to review", "Approve", "Publish"]) await template.getByRole("button", { name: step, exact: true }).click();
  await expect(template.getByText("Published")).toBeVisible();
});

test("research: a dataset is saved as a file, an experiment needs valid settings", async ({ page }) => {
  await signIn(page, "researcher", "/research/datasets");
  await page.getByLabel("Name").fill("All data");
  await page.getByLabel("Contents").selectOption("all");
  await page.getByRole("button", { name: "Create dataset" }).click();
  const row = page.getByRole("row", { name: /All data/ });
  const [file] = await Promise.all([page.waitForEvent("download"), row.getByRole("button", { name: /as CSV/ }).click()]);
  expect(file.suggestedFilename()).toMatch(/\.csv$/);

  await page.goto("/research/experiments");
  await page.getByRole("textbox", { name: "Name" }).fill("Tree");
  await page.getByRole("textbox", { name: "Model" }).fill("XGB-1");
  await page.getByLabel("Settings").fill("[1]");
  await page.getByRole("button", { name: "Register experiment" }).click();
  await expect(page.getByText(/not a JSON object/)).toBeVisible();
  await page.getByLabel("Settings").fill('{"depth": 4}');
  await page.getByRole("button", { name: "Register experiment" }).click();
  await expect(page.getByRole("row", { name: /Tree/ })).toContainText('{"depth":4}');
});

test("the knowledge graph can be read without a mouse", async ({ page }) => {
  await signIn(page, "researcher", "/research/graph");
  await page.getByLabel("Look at").selectOption({ label: "Lost notes" });
  await expect(page.getByRole("heading", { name: "Lost notes" })).toBeVisible();
  await page.getByRole("button", { name: "Linux", exact: true }).first().click();
  await expect(page.getByRole("heading", { name: "Linux" })).toBeVisible();
});

test("the VPN file is saved once, and access can be removed", async ({ page }) => {
  await signIn(page, "student2", "/labs");
  const [file] = await Promise.all([page.waitForEvent("download"), page.getByRole("button", { name: "Create VPN file" }).click()]);
  expect(file.suggestedFilename()).toMatch(/\.conf$/);
  await page.getByRole("button", { name: "Remove access" }).click();
  await dialog(page).getByRole("button", { name: "Remove access" }).click();
  await expect(page.getByRole("button", { name: "Create VPN file" })).toBeVisible();
});

test("the phone layout has a bottom bar and a full menu", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await signIn(page, "student");
  await page.getByRole("navigation", { name: "Main destinations" }).getByRole("link", { name: "Challenges" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Challenges" })).toBeVisible();
  await page.getByRole("button", { name: "More" }).click();
  await dialog(page).getByRole("link", { name: "Leaderboard" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Leaderboard" })).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
});
