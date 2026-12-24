import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  resolve: { alias: { "@": import.meta.dirname, "server-only": `${import.meta.dirname}/tests/unit/empty.ts` } },
  test: { environment: "jsdom", include: ["tests/unit/**/*.test.{ts,tsx}"], setupFiles: "tests/unit/setup.ts", restoreMocks: true, unstubGlobals: true },
});
