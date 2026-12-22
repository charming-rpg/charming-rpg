const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

// Turns handed on, as popcorn Initiative: whoever ends their turn chooses
// who goes next, of those yet to act this round (see Turns handed on in
// MVP36.md).
test.describe("turns handed on", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("the GM hands a turn on to one yet to act", async () => {
    const id = await table(gm, "tryout_turns", [], "tryout");
    await enter(gm, id);
    const summary = async () => (await api(gm, "GET", `/worlds/${id}`)).body;
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect.poll(async () => (await summary()).turns?.slots.length).toBe(3);
    const { turns } = await summary();
    expect(turns.handed_on).toBe(true);
    const last = turns.slots[2];
    await gm.page.getByRole("button", { name: "Hand on..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Next").selectOption(String(last));
    await dialog.getByRole("button", { name: "Hand on" }).click();
    await expect.poll(async () => (await summary()).turns.who).toEqual([last]);
    expect(gm.problems).toEqual([]);
  });

  test("the rules taking a turn with nothing to do say why", async () => {
    const id = await table(gm, "tryout_turns", [], "tryout");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gm.page.getByRole("button", { name: "Rules take it" }).first().click();
    await gmTab(gm, "Log");
    const did = gm.page.getByRole("region", { name: "What the rules did" });
    await expect(did.locator(".rules-turn")).toHaveCount(1);
    await expect(did.locator(".rules-turn .why")).toContainText("this game names no event for a turn");
    await expect(did.locator(".rules-turn .why")).not.toHaveText("Nothing to say.");
    expect(gm.problems).toEqual([]);
  });

  test("the rules taking a turn with nothing to do say so where the GM is looking, not on Turns alone", async () => {
    const id = await table(gm, "tryout_turns", [], "tryout");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gmTab(gm, "Log");
    await gm.page.locator(".to-hand-turn").getByRole("button", { name: "Rules take it" }).click();
    await expect(gm.page.locator(".said")).toContainText("The rules have nothing to do for");
    expect(gm.problems).toEqual([]);
  });
});
