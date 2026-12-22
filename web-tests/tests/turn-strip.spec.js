const { expect, test } = require("@playwright/test");
const { api, play, signedIn, table } = require("./helpers");

// A player's turn strip, held at the top of the side column in a fight (see
// Turns for players in docs/page/playing.md): the check of batch 58 found its
// summary cut at "Up: Brannoc (you), on d..." where who is next is the part a
// player wants, and, at 1366 by 768, two scroll bars one above the other, the
// strip's own and the column's. Now the summary is two lines, and the strip
// never scrolls within itself, its opened list alone doing so.

/** The three mice go down the drain, and the rats are in the light: a fight there has them. */
async function startFight(gm, id) {
  const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
  const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
  const entity = (name) => list.find((e) => e.name === name).id;
  const cellar = maps.find((m) => m.name === "The toolshed cellar").id;
  const edits = [];
  for (const [name, [x, y]] of Object.entries({ "Nettle Whitlow": [2, 21], "Bramble Hale": [3, 21], "Tuck Pennywhistle": [2, 22] })) {
    edits.push({ kind: "place", entity: entity(name), map: cellar, at: { x: String(x), y: String(y) } });
  }
  expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "batch", reason: "Down the drain", edits })).status).toBe(200);
  expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
}

// 560 high, so the strip's 45% of the window was less than it is tall
for (const viewport of [{ width: 1366, height: 768 }, { width: 1366, height: 560 }]) {
  test.describe(`the turn strip at ${viewport.width} by ${viewport.height}`, () => {
    let gm, player;

    test.beforeAll(async ({ browser }) => {
      test.setTimeout(120000);
      gm = await signedIn(browser, "gm");
      player = await signedIn(browser, "player", { model: "window", viewport });
      const id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
      await play(player, id, "Nettle Whitlow");
      await startFight(gm, id);
    });

    test.afterAll(async () => {
      await gm.context.close();
      await player.context.close();
    });

    test("says who is next whole, and does not scroll within itself", async () => {
      const { page } = player;
      const order = page.locator(".map-side .turn-order");
      await expect(order).toBeVisible();
      const summary = order.locator("summary");
      // The words of a longer fight (the Bell's has no one on deck), as the page draws them
      await summary.evaluate((n) => {
        n.lastChild.textContent = " · Up: Brannoc (you), on deck: Wren";
      });
      const cut = await summary.evaluate((n) => ({ high: n.scrollHeight, shown: n.clientHeight, wide: n.scrollWidth, across: n.clientWidth }));
      expect(cut.high, `the summary is cut: ${JSON.stringify(cut)}`).toBeLessThanOrEqual(cut.shown + 1);
      expect(cut.wide, `the summary is cut: ${JSON.stringify(cut)}`).toBeLessThanOrEqual(cut.across + 1);
      const strip = await page.locator(".map-side > .play-panel[data-panel='turns']").evaluate((n) => ({ high: n.scrollHeight, shown: n.clientHeight }));
      expect(strip.high, `the strip scrolls within itself: ${JSON.stringify(strip)}`).toBeLessThanOrEqual(strip.shown + 1);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/turn-strip-${viewport.height}.png` });
    });
  });
}
