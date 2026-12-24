import { defineConfig } from "@playwright/test";

/** Needs a running platform and a finished build. `tests/web.sh` in the repository root prepares both. */
const origin = process.env.WEB_ORIGIN ?? "http://localhost:3100";

export default defineConfig({
  testDir: "tests/e2e",
  outputDir: "test-results",
  fullyParallel: true,
  // Every worker is one more browser. More of them make a computer with 8 GB slower, not faster.
  workers: 2,
  timeout: 30_000,
  expect: { timeout: 10_000 },
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  globalSetup: "./tests/e2e/setup.ts",
  use: {
    baseURL: origin,
    trace: "retain-on-failure",
    timezoneId: "Asia/Kathmandu",
    // An installed Chromium can be used in place of the one that Playwright downloads.
    launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined },
  },
  webServer: {
    command: "node .next/standalone/server.js",
    env: { PORT: new URL(origin).port, HOSTNAME: "localhost" },
    url: origin,
    reuseExistingServer: false,
  },
});
