import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  // Every test starts a backend with an engine of its own.
  workers: 4,
  timeout: 45_000,
  forbidOnly: Boolean(process.env.CI),
  use: {
    // The window of the application uses WebKit on macOS and Linux.
    browserName: "webkit",
    viewport: { width: 1280, height: 812 },
    trace: "retain-on-failure",
  },
});
