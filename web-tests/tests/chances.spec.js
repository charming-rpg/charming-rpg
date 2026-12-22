const { expect, test } = require("@playwright/test");
const { asked, enter, gmTab, play, signedIn, table } = require("./helpers");

// The pool builder on the GM's screen, saved pools, and the chances of a
// roll made (see The dice pool builder in MVP44.md).
test.describe("chances of dice", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("the GM builds a pool, sees its chances, and saves it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Dice");
    const panel = gm.page.locator(".dice-panel");
    await expect(panel.getByRole("heading", { name: "Dice" })).toBeVisible();
    // The player has no pool builder.
    await expect(player.page.locator(".dice-panel")).toHaveCount(0);

    // Two d20s, by the buttons, then keeping the higher, typed
    const pool = panel.getByLabel("Dice", { exact: true });
    await panel.getByRole("button", { name: "Add a d20" }).click();
    await panel.getByRole("button", { name: "Add a d20" }).click();
    await expect(pool).toHaveValue("2d20");
    await expect(panel).toContainText("Least 2, most 40, average 21.00");
    await pool.fill("2d20kh1");
    await expect(panel).toContainText("Least 1, most 20, average 13.83");
    const bars = panel.locator(".dice-chart .bar");
    await expect(bars).toHaveCount(20);
    // A bar says its chances: 20 is 39 ways in 400
    await bars.last().focus();
    await expect(panel.locator(".dice-said")).toHaveText("20: 9.75%; at least 20: 9.75%; at most 20: 100.00%");
    await panel.getByRole("button", { name: "Take away a d20" }).click();
    await expect(pool).toHaveValue("1d20kh1");
    await panel.getByRole("button", { name: "Take away a d20" }).click();
    await expect(pool).toHaveValue("");
    // Keeping more than are left keeps them all
    await pool.fill("3d6kh2");
    await panel.getByRole("button", { name: "Take away a d6" }).click();
    await panel.getByRole("button", { name: "Take away a d6" }).click();
    await expect(pool).toHaveValue("1d6");
    await pool.fill("");

    // The game's own dice, and one symbol less another
    await panel.getByRole("button", { name: "Add a Nerve" }).click();
    await panel.getByRole("button", { name: "Add a Doubt" }).click();
    // A die only the rules throw is not offered
    await expect(panel.getByRole("button", { name: "Add a Steady" })).toHaveCount(0);
    await expect(pool).toHaveValue("1d[nerve] + 1d[doubt]");
    await panel.getByLabel("A symbol", { exact: true }).selectOption("success");
    await panel.getByLabel("Less a symbol").selectOption("failure");
    await expect(panel.getByRole("heading", { name: "success less failure" })).toBeVisible();
    // A net success: 22 ways in 64
    const net = panel.locator(".dice-chart").last().locator(".bar");
    await net.filter({ hasText: /^1: / }).focus();
    await expect(panel.locator(".dice-said").last()).toContainText("at least 1: 34.38%");

    // Saved by name, in the GM's library, and kept
    await panel.getByLabel("Pool's name").fill("Parley");
    await panel.getByRole("button", { name: "Save pool" }).click();
    await expect(panel.locator(".dice-pools")).toContainText("Parley 1d[nerve] + 1d[doubt]");
    await panel.getByRole("button", { name: "Rename Parley" }).click();
    const renaming = gm.page.getByRole("dialog");
    await renaming.getByLabel("Name").fill("Hard parley");
    await renaming.getByRole("button", { name: "Rename" }).click();
    await expect(renaming).toBeHidden();
    await expect(panel.locator(".dice-pools")).toContainText("Hard parley");
    await pool.fill("3d6");
    await expect(panel).toContainText("Least 3, most 18");
    await enter(gm, id);
    await gmTab(gm, "Dice");
    await panel.getByRole("button", { name: "Open Hard parley" }).click();
    await expect(pool).toHaveValue("1d[nerve] + 1d[doubt]");
    // The helper answers yes to "Remove the saved pool Hard parley?"
    await panel.getByRole("button", { name: "Remove Hard parley" }).click();
    await expect.poll(async () => (await asked(gm.page)).at(-1)?.text).toBe("Remove the saved pool Hard parley?");
    await expect(panel).toContainText("None saved yet.");

    // What cannot be counted says why
    await pool.fill("6d10kh3!");
    await expect(panel.locator(".dice-result .error")).toContainText("keeps the highest or lowest and explodes");
  });

  test("the GM sees the chances of a roll made", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await player.page.getByRole("button", { name: /Swing/ }).click();
    await gmTab(gm, "Log");
    const said = gm.page.locator(".log").getByText(/^Red swings: /);
    await expect(said).toBeVisible();
    const [, total] = (await said.textContent()).match(/^Red swings: (\d+),/);

    await gm.page.getByRole("button", { name: "Timeline" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("button", { name: /^Chances of entry / }).last().click();
    await expect(dialog.getByRole("heading", { name: "Chances: swing" })).toBeVisible();
    const atLeast = (((21 - Number(total)) / 20) * 100).toFixed(2);
    await expect(dialog).toContainText(`${total} on 1d20: at least ${total}, ${atLeast}%`);
    await expect(dialog.locator(".dice-chart .bar")).toHaveCount(20);
    await expect(dialog.locator(".dice-chart .bar.marked")).toHaveCount(1);
    await dialog.getByRole("button", { name: "Back to the Timeline" }).click();
    await expect(dialog.getByRole("heading", { name: "Timeline" })).toBeVisible();
  });
});
