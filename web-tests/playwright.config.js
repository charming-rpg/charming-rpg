// The page, against the whole stack with real Dex (see scripts/test-web.sh).
const { defineConfig } = require("@playwright/test");

module.exports = defineConfig({
  testDir: "tests",
  // One stack, whose worlds and users the tests share.
  workers: 1,
  fullyParallel: false,
  timeout: 30000,
  // A test which fails is tried once more, and one which then passes is
  // said as flaky, not failed, so a run is not lost to it: fix it all the
  // same, as the list at the end of a run names it (see Tests of the page in
  // docs/DEVELOPERS.md).
  retries: 1,
  expect: { timeout: 8000 },
  forbidOnly: true,
  reporter: [["list"]],
  use: {
    baseURL: process.env.CHARMING_WEB_URL ?? "https://localhost:17878",
    // The stack's certificates are from its own private authority. The
    // browser's own switch too, as a shared worker's requests, the page's
    // model's (see The local model in docs/page/module.md), are not covered by
    // Playwright's.
    ignoreHTTPSErrors: true,
    launchOptions: { args: ["--ignore-certificate-errors"] },
    viewport: { width: 1280, height: 860 },
    trace: "retain-on-failure",
  },
  outputDir: process.env.CHARMING_WEB_RESULTS ?? "test-results",
});
