const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// Changing an action as it is chosen (see Action modifiers on the page in
// docs/page/playing.md): Duel's Heavy, a switch above the actions, lists Jab as it
// changes it, and is turned off once taken.
test.describe("action modifiers", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("a modifier lists the actions it changes, and is taken with them", async () => {
    const page = player.page;
    const stance = page.getByRole("group", { name: "Stance" });
    const heavy = stance.getByRole("button", { name: "Heavy" });
    await expect(heavy).toHaveAttribute("aria-pressed", "false");
    await expect(page.getByRole("button", { name: /^Jab$/ })).toBeVisible();

    await heavy.click();
    await expect(heavy).toHaveAttribute("aria-pressed", "true");
    // Only what it changes, as it changes it
    await expect(page.getByRole("button", { name: /Jab, Heavy/ })).toBeVisible();
    await expect(page.getByRole("button", { name: /Swing/ })).toHaveCount(0);

    await page.getByRole("button", { name: /Jab, Heavy/ }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab! Heavy!");
    // Taken, it is off, and the actions are as written
    await expect(heavy).toHaveAttribute("aria-pressed", "false");
    await expect(page.getByRole("button", { name: /Swing/ })).toBeVisible();
  });
});
