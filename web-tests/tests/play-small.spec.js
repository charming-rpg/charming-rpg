// Small things of the page in play: a message put away, the pointer in hand as
// a world opens, an engine error told as one, the Time tab's field named, and
// buttons a finger can hit (see Playing in docs/page/playing.md, and The GM's screen in docs/page/gm-screen.md).
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

test.describe("small things in play", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    // Its own model, so the page's requests can be held back or answered
    gm = await signedIn(browser, "gm", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("a message can be put away, and the field of the Time tab says what it is", async () => {
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await gmTab(gm, "Time");
    // The field has its words on show, not in its placeholder alone
    await expect(gm.page.locator(".advance-label")).toContainText("Units of time to pass");
    await gm.page.getByLabel("Units of time to pass").fill("1 fortnight");
    await gm.page.getByRole("button", { name: "Pass time" }).click();
    await expect(gm.page.locator("#app .said")).toContainText("takes a number of rounds");
    await gm.page.getByRole("button", { name: "Put the message away" }).click();
    await expect(gm.page.locator("#app .said")).toHaveText("");
    await expect(gm.page.getByRole("button", { name: "Put the message away" })).toHaveCount(0);
  });

  test("a world opens with the pointer in hand, not the tool left from another", async () => {
    const first = await table(gm, "duel_square", []);
    await enter(gm, first);
    const tool = (name) => gm.page.locator(".map-toolbar").getByRole("button", { name, exact: true });
    await tool("Walls").click();
    await expect(tool("Walls")).toHaveAttribute("aria-pressed", "true");
    const second = await table(gm, "duel_square", []);
    // Not by a reload, which would forget the tool of itself
    await gm.page.getByRole("button", { name: "Leave", exact: true }).click();
    await gm.page.getByRole("button", { name: new RegExp(`^${second} \\(`) }).click();
    await expect(tool("Select")).toHaveAttribute("aria-pressed", "true");
    await expect(tool("Walls")).toHaveAttribute("aria-pressed", "false");
  });

  test("an engine error the Log tells is said as an error, in words, with no path", async () => {
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await gm.page.route(new RegExp(`/api/v1/worlds/${id}/log\\?after=`), (route) =>
      route.fulfill({
        json: { lines: ["Error: Cloak has no attribute `status` (at /srv/content/conditions.charmrpg:463:59)"] },
      }));
    // Another's change, which the page tells as "Meanwhile"
    const jab = await api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
    expect(jab.body).toMatchObject({ kind: "accepted" });
    const said = gm.page.locator("#app .said.error");
    await expect(said).toContainText("Cloak has no attribute `status`");
    await expect(said).not.toContainText("Meanwhile");
    await expect(said).not.toContainText("conditions.charmrpg");
    await expect(said).toContainText("The Log has the file and line.");
  });

  test("the small buttons of the world's list are a target of at least 24 pixels", async () => {
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await gmTab(gm, "The world");
    const small = gm.page.locator(".table-list .list-label button.small");
    expect(await small.count()).toBeGreaterThan(0);
    for (const b of await small.all()) {
      expect((await b.boundingBox()).height).toBeGreaterThanOrEqual(24);
    }
  });
});
