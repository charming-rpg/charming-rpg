const { expect, test } = require("@playwright/test");
const { api, play, signedIn, table } = require("./helpers");

// A player's turn on a phone (see A phone in Playing in docs/page/playing.md): a header of
// one row, the map and the actions on one screen, a dock at the foot with the
// turn's state, and what cannot be done now said in a line. `duel_phone` has
// Red on a map, with a Lunge for a Feint and three drills for two, which
// a turn does not give.
test.describe("a player's turn on a phone", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 } });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const box = async (locator) => (await locator.boundingBox());

  test("the header is one row, and the map and the first action are on one screen on the player's turn", async () => {
    const { page } = player;
    // Red's turn, the GM passing turns on until it is
    for (let i = 0; i < 6; i++) {
      if (await page.locator(".turn-dock.mine").count()) {
        break;
      }
      await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      await page.waitForTimeout(400);
    }
    const dock = page.locator(".turn-dock.mine");
    await expect(dock).toBeVisible();
    await expect(dock).toContainText("Your turn");
    await expect(dock.getByRole("button", { name: "End turn" })).toBeVisible();
    // One row: a button's height and its padding, not four rows of them
    expect((await box(page.locator("header.bar"))).height).toBeLessThanOrEqual(64);
    // The actions are over the lower part of the map, open as the turn begins
    const sheet = page.locator(".actions-sheet.open");
    await expect(sheet).toBeVisible();
    const first = await box(sheet.getByRole("button").first());
    const stage = await box(page.locator(".map-stage"));
    const view = page.viewportSize();
    expect(first.y).toBeGreaterThanOrEqual(0);
    expect(first.y + first.height).toBeLessThanOrEqual(view.height);
    expect(stage.y).toBeGreaterThanOrEqual(0);
    // The map is in sight above the actions, a part of it big enough to use
    expect(stage.height).toBeGreaterThanOrEqual(120);
    // and the sheet over its lower part, the map neither moved nor shrunk
    // under it (see turn-still.spec.js), the part above it big enough too
    expect((await box(sheet)).y - stage.y).toBeGreaterThanOrEqual(120);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/play-phone-turn.png` });
    // What costs part of the turn is first
    await expect(sheet.getByRole("heading", { name: "Feints" })).toBeVisible();
  });

  test("what costs more than the turn has is left out in a line which says why, not a closed fold", async () => {
    const { page } = player;
    const sheet = page.locator(".actions-sheet.open");
    // Lunge costs a Feint, which the turn gives; the three drills cost two
    const line = sheet.locator(".not-now");
    await line.scrollIntoViewIfNeeded();
    await expect(line).toBeVisible();
    await expect(line).toContainText("Sweep the legs");
    await expect(line).toContainText("Thrust high");
    await expect(line).toContainText("Spin about");
    await expect(line).toContainText("needs 2 feints, has 1");
    // Said where it is seen: the line is in the list, not behind a fold
    expect(await line.evaluate((n) => !n.closest("details"))).toBe(true);
    await expect(sheet.getByRole("button", { name: /^Sweep the legs/ })).toBeHidden();
  });

  test("the rest of the header is in Menu, and the sheet goes away and comes back from the dock", async () => {
    const { page } = player;
    await expect(page.getByRole("button", { name: "Log", exact: true })).toBeHidden();
    await page.locator("header.bar summary", { hasText: "Menu" }).click();
    await expect(page.getByRole("button", { name: "Log", exact: true })).toBeVisible();
    await expect(page.getByRole("button", { name: "Leave", exact: true })).toBeVisible();
    await page.locator("header.bar summary", { hasText: "Menu" }).click();
    const dock = page.locator(".turn-dock");
    await dock.getByRole("button", { name: "Hide actions" }).click();
    await expect(page.locator(".actions-sheet.open")).toHaveCount(0);
    // The map takes the screen again
    expect((await box(page.locator(".map-stage"))).height).toBeGreaterThan(250);
    await dock.getByRole("button", { name: "Actions", exact: true }).click();
    await expect(page.locator(".actions-sheet.open")).toBeVisible();
  });

  test("End turn is in the dock, and the turn is passed", async () => {
    const { page } = player;
    await page.locator(".turn-dock").getByRole("button", { name: "End turn" }).click();
    await expect(page.locator(".turn-dock.mine")).toHaveCount(0);
    // Not their turn: the sheet is shut, and the dock says who is up
    await expect(page.locator(".actions-sheet.open")).toHaveCount(0);
    await expect(page.locator(".turn-dock")).toContainText("Up:");
  });

  test("a wide screen has no dock, and End turn in the header", async () => {
    const { page } = player;
    await page.setViewportSize({ width: 1366, height: 768 });
    await expect(page.locator(".turn-dock")).toHaveCount(0);
    await expect(page.locator(".bar-menu")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Log", exact: true })).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator(".turn-dock")).toBeVisible();
  });
});
