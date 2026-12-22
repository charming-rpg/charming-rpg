const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

// The GM's panels in windows of their own (see Windows in docs/page/gm-screen.md): opened
// from the first window, put back, and linked by the model, which the
// windows of one browser share.
test.describe("windows", () => {
  let gm, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** The panels a window of its own shows, by name. */
  const panels = (page) =>
    page.locator(".table-panel").evaluateAll((list) => list.map((p) => p.dataset.panel));

  /** The first window's tabs, by panel name (see The GM's screen in tabs in
   * docs/page/gm-screen.md). */
  const tabs = (page) => page.locator(".gm-tab").evaluateAll((list) => list.map((t) => t.dataset.tab));

  /** Opens a panel in a window, and gives that window's page. */
  async function open(label) {
    const [page] = await Promise.all([
      gm.context.waitForEvent("page"),
      gm.page.getByRole("button", { name: `Open ${label} in a window` }).click(),
    ]);
    const problems = [];
    page.on("pageerror", (e) => problems.push(e.message));
    page.on("dialog", (d) => d.accept());
    await page.waitForLoadState();
    return { page, problems };
  }

  test("a panel opens in a window, leaves the first, and comes back when it is put back", async () => {
    const turns = await open("Turns");
    await expect(turns.page.getByRole("heading", { name: `Turns · ${id}` })).toBeVisible();
    await expect(turns.page.locator(".turns-panel")).toBeVisible();
    expect(await panels(turns.page)).toEqual(["turns"]);
    expect(new URL(turns.page.url()).hash).toBe(`#world/${id}/window/turns`);
    // It has left the first window.
    await expect.poll(() => tabs(gm.page)).not.toContain("turns");

    // Starting an Encounter in its window is heard in the first.
    await turns.page.getByRole("button", { name: "Start encounter" }).click();
    await turns.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(turns.page.locator(".turns-panel ol.order > li")).toHaveCount(3);
    await expect(gm.page.locator(".bar .where")).toContainText("turn:");

    // Put back, it is in the first window again.
    await turns.page.getByRole("button", { name: "Put back" }).click();
    await expect.poll(() => tabs(gm.page)).toContain("turns");
    await gmTab(gm, "Turns");
    await expect(gm.page.locator(".turns-panel ol.order > li")).toHaveCount(3);
    expect(turns.problems).toEqual([]);
  });

  test("the GM keeps their windows, and opens them again next time", async () => {
    const turns = await open("Turns");
    await expect.poll(() => tabs(gm.page)).not.toContain("turns");
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "Keep my windows" }).click();
    await expect(gm.page.locator(".said")).toHaveText("This window's layout is kept, and the other window.");
    const kept = (await api(gm, "GET", `/worlds/${id}/layout`)).body.layout;
    expect(kept.windows).toEqual([
      { columns: [["party", "chosen", "world", "log", "time", "dice", "media"]] },
      { columns: [["turns"]] },
    ]);
    await turns.page.close();
    await expect.poll(() => tabs(gm.page)).toContain("turns");

    // Next time: the first window is as it was kept, and the others open
    // on asking, one a click.
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    expect(await tabs(gm.page)).toEqual(["party", "chosen", "world", "log", "time", "dice", "media", "turns"]);
    await gmTab(gm, "Time");
    const [again] = await Promise.all([
      gm.context.waitForEvent("page"),
      gm.page.getByRole("button", { name: "Open my windows" }).click(),
    ]);
    await expect(again.locator(".turns-panel")).toBeVisible();
    expect(new URL(again.url()).hash).toBe(`#world/${id}/window/turns`);
    await expect.poll(() => tabs(gm.page)).toEqual(["party", "chosen", "world", "log", "time", "dice", "media"]);
    await expect(gm.page.locator(".said")).toHaveText("Your windows are all open.");
    await again.close();
  });

  test("windows are linked by what is chosen and ticked", async () => {
    const list = await open("The world");
    await expect.poll(() => tabs(gm.page)).not.toContain("world");
    await expect(list.page.locator(".table-list")).toBeVisible();

    // Chosen in the world list's window, it is shown in the first.
    await list.page.locator(".table-list").getByRole("button", { name: /^Red/ }).click();
    await gmTab(gm, "Chosen");
    await expect(gm.page.locator(".detail h3").first()).toHaveText("Red");

    // Ticked there, it is what the first window's commands would run on.
    await list.page.getByRole("checkbox", { name: "Select Blue" }).check();
    const blue = await list.page.evaluate(() => charming.session.table.entities.find((e) => e.name === "Blue").id);
    await expect.poll(() => gm.page.evaluate(() => [...charming.session.selected])).toEqual([blue]);

    // A window opened later starts from what is chosen.
    const chosen = await open("Chosen");
    await expect(chosen.page.locator(".detail h3").first()).toHaveText("Red");
    expect(await gm.page.evaluate(() => charming.link.status())).toMatchObject({ windows: 3, streams: 1 });

    for (const w of [list, chosen]) {
      await w.page.close();
      expect(w.problems).toEqual([]);
    }
    await expect.poll(() => tabs(gm.page)).toEqual(["turns", "party", "chosen", "world", "log", "time", "dice", "media"]);
  });
});
