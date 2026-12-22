const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

// A prepared encounter's treasure, given in one press from the end of the
// fight, through the game's rules, as an ending's rewards are (see The fight's
// end in PAGE.md and Encounters in DSL.md). Duel Ambush's ambush carries a
// purse of 40 gold and a lucky charm for the prize purse.
test.describe("the treasure of a prepared encounter", () => {
  let gm, id;

  const prize = async () => {
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const row = list.find((e) => e.name === "The prize purse");
    return (await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body.attributes.GOLD.value;
  };

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    id = await table(gm, "duel_ambush", []);
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true, prepared: "ambush" })).status).toBe(200);
    await enter(gm, id);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("the fight's end gives the whole of it in one press, and says what it gave", async () => {
    await gmTab(gm, "Turns");
    // Not before it is over: the list says what there is to find, and offers it once started
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "The ambush has ended" })).toBeVisible();
    const treasure = dialog.getByRole("region", { name: "Treasure" });
    const give = treasure.getByRole("button", { name: "Give the treasure: 40 gold, a lucky charm" });
    await expect(give).toBeVisible();
    expect(await prize()).toBe("0");
    await give.click();
    // The dialog comes back, as it does after each command, with the treasure no longer in it
    await expect(dialog.getByRole("heading", { name: "The ambush has ended" })).toBeVisible();
    await expect(dialog.getByRole("region", { name: "Treasure" })).toHaveCount(0);
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toBeHidden();
    // Each thing came through the rules: the gold, and the charm
    expect(await prize()).toBe("41");
    // The Log says what was given, and so does the toast
    await expect(gm.page.locator(".notices")).toContainText("The ambush: Treasure: 40 gold, a lucky charm");
    const log = await api(gm, "GET", `/worlds/${id}/log`);
    expect(JSON.stringify(log.body)).toContain("Treasure: 40 gold, a lucky charm");
    // It is not offered again, and a second press is refused, giving nothing more
    const again = await api(gm, "POST", `/worlds/${id}/encounters/ambush/treasure`, {});
    expect(again.body.kind).toBe("rejected");
    expect(again.body.reason).toContain("has been given already");
    expect(await prize()).toBe("41");
    await gmTab(gm, "Turns");
    await expect(gm.page.locator(".prepared-treasure-given").first()).toContainText("Its treasure is given");
    await expect(gm.page.getByRole("button", { name: /Give the treasure/ })).toHaveCount(0);
  });

  test("started again, it can be given again, from the list of prepared encounters", async () => {
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true, prepared: "ambush" })).status).toBe(200);
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Give the treasure: 40 gold, a lucky charm" }).click();
    await expect.poll(prize).toBe("82");
    await expect(gm.page.getByRole("button", { name: /Give the treasure/ })).toHaveCount(0);
  });
});
