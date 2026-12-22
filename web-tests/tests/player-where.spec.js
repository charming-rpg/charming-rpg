const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

// What a player's header says of the world is not cut to "2 rounds · tur…":
// it has two lines, always, so it is as tall with no fight as in one, and
// "turn: Ovin Sallow" is said whole (the play-test of 2026-12-13, A 18).
test.describe("a player's header", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window" });
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  for (const [width, height] of [[1366, 768], [1440, 900]]) {
    test(`says whose turn it is whole at ${width}x${height}, in a header as tall as before the fight`, async () => {
      const id = await table(gm, "duel_night", [player]);
      await player.page.setViewportSize({ width, height });
      await play(player, id, "Red");
      await enter(gm, id);
      const bar = player.page.locator(".bar-player");
      const where = player.page.locator(".bar-player .where");
      await expect(where).toContainText("live");
      const before = (await bar.boundingBox()).height;
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
      await expect(where).toContainText("turn:");
      // As if the name were long, and the world in a session and some time on
      await player.page.evaluate(() => {
        const { session, render } = window.charming;
        const turns = session.summary.turns;
        turns.order = turns.order.map((_, i) => (i === turns.current ? "Ovin Sallow, a priest" : "Red"));
        session.summary.session = { open: true, number: 1 };
        session.summary.time = { ...session.summary.time, now: 12, text: "2 rounds" };
        render();
      });
      await expect(where).toContainText("turn: Ovin Sallow, a priest");
      // Said whole: nothing of it is cut off by the end of its two lines
      const cut = await where.evaluate((n) => n.scrollHeight - n.clientHeight);
      expect(cut, "how much of what it says is cut off").toBeLessThanOrEqual(1);
      expect((await bar.boundingBox()).height, "the header's height").toBe(before);
      expect(player.problems).toEqual([]);
    });
  }
});
