// The stream's state at a glance: a mark in the bar which turns while the
// stream is dropped, and back as it comes (see The stream at a glance in
// PAGE.md).
const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

test.describe("the stream's mark", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("turns while the stream is dropped, says so once, and comes back with it", async () => {
    const { page } = gm;
    const id = await table(gm, "duel_square", []);
    // The page's clock is ours, so a stream silent for 45 seconds is cut at
    // once (an emulated offline does not cut one which is open)
    await page.clock.install();
    await enter(gm, id);
    const mark = page.locator(".bar .stream-mark");
    await expect(mark).toHaveClass(/stream-live/);
    await expect(mark).toHaveAttribute("title", /^Live/);
    await expect(page.locator(".bar .where")).toContainText("live");
    const said = page.locator("#announced");
    // The stream is cut, and what tries again is refused
    await page.route("**/events**", (route) => route.abort());
    await page.clock.fastForward(50000);
    await expect(mark).toHaveClass(/stream-offline/, { timeout: 15000 });
    await expect(page.locator(".bar .where")).toContainText("offline");
    // Not by colour alone: a ring, not a dot, and its words with when it tries again
    expect(await mark.evaluate((n) => getComputedStyle(n).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
    await expect(mark).toHaveAttribute("title", /^Offline: .*Trying again at /);
    await expect(mark).toHaveAttribute("aria-label", /^Offline/);
    await expect(said).toHaveText(/^Offline: /);
    // It comes back as the stream does
    await page.unroute("**/events**");
    await page.clock.fastForward(35000);
    await expect(mark).toHaveClass(/stream-live/, { timeout: 15000 });
    await expect(mark).toHaveAttribute("title", /^Live/);
    await expect(said).toHaveText(/^Live: /);
    await expect(page.locator(".bar .where")).toContainText("live");
  });

  test("a table display has its own mark", async () => {
    const player = await signedIn(gm.context.browser(), "player", { model: "window" });
    try {
      const id = await table(gm, "duel_square", [player]);
      await play(player, id, "Red");
      await enter(gm, id);
      await gmTab(gm, "Time");
      const [shown] = await Promise.all([
        gm.context.waitForEvent("page"),
        gm.page.getByRole("button", { name: "Table display" }).click(),
      ]);
      try {
        await expect(shown.getByRole("heading", { name: /^Table display · / })).toBeVisible();
        const mark = shown.locator(".bar .stream-mark");
        await expect(mark).toHaveClass(/stream-live/);
        await expect(mark).toHaveAttribute("title", /^Live/);
      } finally {
        await shown.close();
      }
    } finally {
      await player.context.close();
    }
  });
});
