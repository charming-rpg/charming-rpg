const { expect, test } = require("@playwright/test");
const { api, play, signedIn, table } = require("./helpers");

// What happens to a player is said where they look (see Live in
// docs/page/playing.md): a fifth edition scenario's table of 2026-12-20 found a
// skeleton's critical hit never in the Meanwhile (a read for a quiet notice,
// a move, took it in, and its own notice was dropped as already read), a box
// kept stale for minutes by the player's own old line (their initiative),
// and a fight's start and end not said first.
test.describe("what happens to a player is said", () => {
  let gm, watcher;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    watcher = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 } });
  });

  test.afterAll(async () => {
    await gm.context.close();
    await watcher.context.close();
  });

  test("an action read in with a quiet notice's read is still said", async () => {
    const id = await table(gm, "duel_fight", [watcher]);
    await play(watcher, id, "Red");
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const entity = (name) => list.find((e) => e.name === name).id;
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const at = (await api(gm, "GET", `/worlds/${id}/maps/${maps[0].id}`)).body;
    expect(at).toBeTruthy();
    let acted = false;
    // The move's own notice finds no line to say, as a move has none; what
    // the page reads after that is the Log as it is
    let reads = 0;
    await watcher.page.route(/\/log\?after=/, (route) => (reads++ === 0 ? route.fulfill({ json: { last_entry: 0, lines: [] } }) : route.continue()));
    // The read the move's notice asks for comes after the GM's next action
    await watcher.page.route(/\/views\/play/, async (route) => {
      if (!acted) {
        acted = true;
        await api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
      }
      await route.continue();
    });
    const moved = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: entity("Blue"), map: maps[0].id, at: { x: "2", y: "2" } });
    expect(moved.status).toBe(200);
    await expect(watcher.page.locator("#app .said")).toContainText(/Meanwhile: .*Blue/, { timeout: 15000 });
    expect(acted).toBe(true);
  });

  test("a fight's end is said first, whoever the other lines name", async () => {
    const id = await table(gm, "duel_night", [watcher]);
    await play(watcher, id, "Red");
    await watcher.page.route(/\/log\?after=/, (route) =>
      route.fulfill({
        json: { last_entry: 99, lines: ["Red rolls 1d20 for initiative: 10, + 0, 10 in all.", "Blue circles.", "Blue feints.", "Blue lunges.", "The encounter ends."] },
      }));
    const done = await api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
    expect(done.body).toMatchObject({ kind: "accepted" });
    await expect(watcher.page.locator("#app .said")).toContainText(/^Meanwhile: The encounter ends\./);
  });
});
