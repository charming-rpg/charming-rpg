// Whose turn it is, on a map other than the one a person looks at, says so
// (see Turns for players in docs/page/playing.md).
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, play, signedIn, table } = require("./helpers");

test.describe("turns on another map", () => {
  let gm, player, id;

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

  test("the turn bar names the map to the GM, and says 'another map' to a player", async () => {
    id = await table(gm, "duel_places", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    // Blue goes down to the cellar, as a stair would take them
    const maps = (await api(gm, "GET", `/worlds/${id}/maps`)).body.maps;
    const cellar = maps.find((m) => m.name === "The Cellar");
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const blue = list.find((e) => e.name === "Blue").id;
    const edits = [
      { kind: "move", entity: blue, to: "off_map" },
      { kind: "place", entity: blue, map: cellar.id, at: { x: "2", y: "2" } },
    ];
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "batch", reason: "Down the stair", edits })).status).toBe(200);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    // Blue is on another map, so not ticked; this is about a turn there, so
    // the GM ticks them
    await gm.page.getByRole("dialog").getByLabel("Blue", { exact: true }).check();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(gm.page.getByRole("button", { name: "End encounter" })).toBeVisible();
    const known = new Map(list.map((e) => [e.id, e.name]));
    for (let i = 0; i < 6; i++) {
      const who = (await api(gm, "GET", `/worlds/${id}`)).body.turns.who.map((w) => known.get(w));
      if (who.includes("Blue")) {
        break;
      }
      await gm.page.getByRole("button", { name: "End turn" }).click();
      await gm.page.waitForTimeout(250);
      const request = gm.page.getByRole("button", { name: "Approve" });
      if (await request.isVisible()) {
        await request.click();
        await gm.page.waitForTimeout(250);
      }
    }
    await gmTab(gm, "Map");
    await gmTab(gm, "Turns");
    await expect(gm.page.locator(".turns-up")).toHaveText("Up: Blue, in The Cellar");
    await enter(player, id);
    await expect(player.page.getByText("Up: Blue, on another map").first()).toBeVisible();
  });

  test("Start encounter ticks those on the map the GM has chosen, and of them those the party knows of", async ({ browser }) => {
    const other = await signedIn(browser, "gm");
    const own = await table(other, "duel_places", []);
    const names = (await api(other, "GET", `/worlds/${own}/entities`)).body.entities;
    const blue = names.find((e) => e.name === "Blue").id;
    const cellar = (await api(other, "GET", `/worlds/${own}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    const edits = [
      { kind: "move", entity: blue, to: "off_map" },
      { kind: "place", entity: blue, map: cellar.id, at: { x: "2", y: "2" } },
    ];
    expect((await api(other, "POST", `/worlds/${own}/edits`, { kind: "batch", reason: "Down the stair", edits })).status).toBe(200);
    await enter(other, own);
    await gmTab(other, "Turns");
    await other.page.getByRole("button", { name: "Start encounter" }).click();
    const dialog = other.page.getByRole("dialog");
    // The game ticks them both, as both are seats' characters; the GM looks at
    // the pit, which Blue has left
    await expect(dialog.getByLabel("Red", { exact: true })).toBeChecked();
    await expect(dialog.getByLabel("Blue", { exact: true })).not.toBeChecked();
    await other.context.close();
  });
});

test("Start encounter leaves unticked a creature on the map the party has not seen", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  const id = await table(gm, "duel_dark_cellars", []);
  await enter(gm, id);
  await gmTab(gm, "Turns");
  await gm.page.waitForTimeout(1500);
  await gm.page.getByRole("button", { name: "Start encounter" }).click();
  const dialog = gm.page.getByRole("dialog");
  await expect(dialog.getByLabel("Red", { exact: true })).toBeChecked();
  // The ogre is in the cellar's far corner, in the dark, where no one of the
  // party has seen it
  await expect(dialog.getByLabel("Ogre", { exact: true })).toBeVisible();
  await expect(dialog.getByLabel("Ogre", { exact: true })).not.toBeChecked();
  await gm.context.close();
});
