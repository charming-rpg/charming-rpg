const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, play, signedIn, table, worldList } = require("./helpers");

// Prepared encounters on the GM's screen (see The `encounter` block in
// MVP44.md): started in one step, its creatures made as it starts, and
// added to a fight already running.
test.describe("prepared encounters", () => {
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

  // The map shown is the GM's current map: its encounters first, the rest
  // folded (see The GM's screen in tabs in docs/page/gm-screen.md)
  test("those on the map shown come first, and the rest are folded by map", async () => {
    const id = await table(gm, "duel_traps", [player]);
    await enter(gm, id);
    await expect(gm.page.locator(".token").first()).toBeVisible();
    await gmTab(gm, "Turns");
    await gmTab(gm, "Turns");
    const prepared = gm.page.locator(".turns-panel .prepared");
    await expect(prepared.locator("h4")).toHaveText("Prepared encounters on Trap Pit");
    await expect(prepared.locator(":scope > ul")).toContainText("The ambush");
    await expect(prepared.locator("details.prepared-elsewhere")).toHaveCount(0);

    // On the cellar, the ambush is on another map
    await gmTab(gm, "Map");
    await gm.page.getByRole("combobox", { name: "Map", exact: true }).selectOption({ label: "The Cellar" });
    await expect(gm.page.locator(".map-head h2")).toHaveText("The Cellar");
    await gmTab(gm, "Turns");
    await expect(prepared.locator("h4")).toHaveText("Prepared encounters on The Cellar");
    await expect(prepared).toContainText("None on this map.");
    await expect(prepared.locator("details.prepared-elsewhere > summary")).toHaveText("On other maps (1)");
  });

  test("the GM starts one, leaving a creature out", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel");
    const prepared = panel.locator(".prepared");
    await expect(prepared).toContainText("Goblin rush in Arena");
    await expect(prepared).toContainText("Goblin, Troll");
    // Two creatures of one kind are counted together
    await expect(prepared.locator("li").filter({ hasText: "Goblin pair" })).toContainText("2 × Goblin");
    await expect(prepared.locator("li").filter({ hasText: "Goblin pair" })).not.toContainText("Goblin, Goblin");
    await expect(prepared).toContainText("They come over the wall, the troll last.");
    // Its treasure is for after it has started
    await expect(prepared).not.toContainText("Treasure");

    await prepared.getByRole("button", { name: "Start Goblin rush" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Start Goblin rush" })).toBeVisible();
    // What to read out, set apart, and what there is to find
    await expect(dialog.locator(".read-aloud")).toContainText("Read aloud");
    await expect(dialog.locator(".read-aloud blockquote")).toHaveText("A horn sounds. Shapes drop from the top of the wall.");
    await expect(dialog).toContainText("Treasure: A goblin's purse: 12 silver.");
    const difficulty = dialog.locator(".difficulty");
    await expect(difficulty).toHaveText(/^Difficulty: /);
    const before = await difficulty.textContent();
    // What its creatures are worth, against the budget of those beside
    // them (see What a creature is worth in MVP44.md)
    const worth = dialog.locator(".worth");
    await expect(worth).toHaveText(/^Bounty 60, of a budget of Fair \d+, Hard \d+$/);
    // Nothing is made to say how hard it is
    const names = async () => (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.map((e) => e.name);
    expect(await names()).not.toContain("Goblin");
    await dialog.getByLabel("Troll", { exact: true }).uncheck();
    await expect(difficulty).not.toHaveText(before);
    await expect(worth).toHaveText(/^Bounty 10, /);
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(dialog).toBeHidden();

    // The goblin is made and takes part; the troll was left out
    const order = panel.locator("ol.order");
    await expect(order).toContainText("Goblin");
    await expect(order).not.toContainText("Troll");
    await expect((await worldList(gm))).toContainText("Goblin");
    await gmTab(gm, "Turns");

    // While it runs, it can be added to the fight again, as more come, and
    // says so, as it has started: the troll joins it, and the goblin already
    // there stays. Started before, it asks first, which the helpers accept
    await expect(prepared.getByRole("button", { name: "Add Goblin rush to the fight", exact: true })).toHaveCount(0);
    await prepared.getByRole("button", { name: "Add Goblin rush to the fight again" }).click();
    await expect(dialog.getByRole("heading", { name: "Add Goblin rush to the fight" })).toBeVisible();
    await dialog.getByLabel("Goblin", { exact: true }).first().uncheck();
    await dialog.getByRole("button", { name: "Add to the fight" }).click();
    await expect(dialog).toBeHidden();
    await expect(order).toContainText("Troll");
    await expect(order.locator("li").filter({ hasText: "Goblin" })).toHaveCount(1);
    // The Log says it joined
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Goblin rush: more creatures join the fight.");

    // One not yet started is added to the fight as it is
    await gmTab(gm, "Turns");
    await prepared.getByRole("button", { name: "Add Goblin pair to the fight", exact: true }).click();
    // Those already in the fight are not offered to take part again
    await expect(dialog.locator("label.pick").filter({ hasText: "Red" })).toHaveCount(0);
    await dialog.getByRole("button", { name: "Add to the fight" }).click();
    await expect(dialog).toBeHidden();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Goblin pair: more creatures join the fight.");
    await gmTab(gm, "Turns");
    await expect(prepared.getByRole("button", { name: "Add Goblin pair to the fight again" })).toBeVisible();
  });

  // A creature whose number is rolled as it starts (see The `encounter`
  // block in MVP44.md): its dice in the list, weighed at their mean, and the
  // GM's number in their place
  test("the GM sets how many come, or leaves it to the dice", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel");
    const prepared = panel.locator(".prepared");
    await expect(prepared.locator("li").filter({ hasText: "Goblin band" })).toContainText("1d4 × Goblin");

    await prepared.getByRole("button", { name: "Start Goblin band" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText("1d4 × Goblin");
    const howMany = dialog.getByRole("spinbutton", { name: "How many Goblin, or empty to roll 1d4" });
    await expect(howMany).toHaveValue("");
    // 1d4 at its mean, 2.5, is three goblins of Bounty 10
    const worth = dialog.locator(".worth");
    await expect(worth).toHaveText(/^Bounty 30, /);
    await howMany.fill("2");
    await howMany.press("Tab");
    await expect(worth).toHaveText(/^Bounty 20, /);
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(dialog).toBeHidden();
    const order = panel.locator("ol.order");
    await expect(order.locator("li").filter({ hasText: "Goblin" })).toHaveCount(2);
    // Nothing was rolled for it
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).not.toContainText("Goblin band: 1d4");

    // Started again with the field empty, the dice say how many, and the
    // Log says what they rolled
    await gmTab(gm, "Turns");
    await prepared.getByRole("button", { name: "Add Goblin band to the fight again" }).click();
    await expect(howMany).toHaveValue("");
    await dialog.getByRole("button", { name: "Add to the fight" }).click();
    await expect(dialog).toBeHidden();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log").getByText(/^Goblin band: 1d4 Goblin: [1-4]\.$/)).toBeVisible();
  });
});
