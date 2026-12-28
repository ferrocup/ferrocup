// The tests of the built page in real browsers. `just test-playground` runs them.

import { defineConfig, devices } from "@playwright/test";

const address = "http://127.0.0.1:4173/";

export default defineConfig({
  testDir: "browser",
  forbidOnly: process.env["CI"] !== undefined,
  // A test that passes only the second time has found something.
  retries: 0,
  reporter: "list",
  use: { baseURL: address },
  projects: [
    { name: "chromium", use: devices["Desktop Chrome"] },
    { name: "firefox", use: devices["Desktop Firefox"] },
    { name: "webkit", use: devices["Desktop Safari"] },
  ],
  webServer: {
    command: "node scripts/serve.ts",
    url: address,
    // One that runs already may serve another checkout.
    reuseExistingServer: false,
  },
});
