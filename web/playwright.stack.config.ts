import { defineConfig } from "@playwright/test";

/** The running development stack (`docker compose up`) with real Keycloak and a real Docker lab. See wiki/testing.md. */
export default defineConfig({
  testDir: "tests/stack",
  outputDir: "test-results",
  workers: 2,
  fullyParallel: true,
  timeout: 240_000,
  expect: { timeout: 30_000 },
  reporter: "list",
  use: {
    baseURL: "http://localhost:3000",
    actionTimeout: 20_000,
    trace: "retain-on-failure",
    launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined },
  },
});
