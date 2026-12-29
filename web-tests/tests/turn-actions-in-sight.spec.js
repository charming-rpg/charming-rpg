const { expect, test } = require("@playwright/test");
const { answerWith, api, play, settled, signedIn, table } = require("./helpers");

// A player's Actions, in sight on their turn (see Turns for players in
// docs/page/playing.md): a fifth edition scenario's table of 2026-12-20 found the
// side column left scrolled where it was, so as a turn came the sticky turn
// box was in sight and the actions above it, and with the order's list open
// the box filled the column from 158 to 672 of 768px, leaving one row. Now
// the turn brings the Actions to just under the box, and the opened list is
// short on the player's own turn.

/** The strip's bottom and what the actions show under it. */
async function measured(page) {
  return page.evaluate(() => {
    const strip = document.querySelector(".map-side > .play-panel[data-panel='turns']");
    const list = document.querySelector(".map-side section.actions");
    const stripBottom = strip.getBoundingClientRect().bottom;
    const buttons = [...list.querySelectorAll("button[data-action]")].filter((b) => b.checkVisibility());
    const inSight = buttons.filter((b) => {
      const r = b.getBoundingClientRect();
      return r.top >= stripBottom - 1 && r.bottom <= window.innerHeight;
    });
    return {
      stripBottom: Math.round(stripBottom),
      stripHigh: Math.round(strip.getBoundingClientRect().height),
      listTop: Math.round(list.getBoundingClientRect().top),
      buttons: buttons.length,
      inSight: inSight.length,
    };
  });
}

for (const [width, height] of [[1366, 768], [1440, 900]]) {
  test.describe(`a player's actions on their turn at ${width}x${height}`, () => {
    test.describe.configure({ mode: "serial" });
    let gm, player, id;

    async function turnOf(name) {
      for (let i = 0; i < 12; i++) {
        const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
        if (waiting) {
          await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
        } else if (turns.order[turns.current] === name) {
          return;
        } else {
          await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
        }
      }
    }

    test.beforeAll(async ({ browser }) => {
      test.setTimeout(120000);
      gm = await signedIn(browser, "gm");
      player = await signedIn(browser, "player", { viewport: { width, height } });
      id = await table(gm, "duel_phone", [player]);
      await play(player, id, "Red");
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    });

    test.afterAll(async () => {
      await gm.context.close();
      await player.context.close();
    });

    test("the turn comes with the column scrolled away, and the actions are in sight under the box", async () => {
      const { page } = player;
      // Not Red's turn: the column is read down to its foot, as the table left it
      await turnOf("Red");
      // Once the page shows it, not only the server: until then there is no
      // column yet, and the wait for the turn to go below would pass at once
      await expect(page.locator(".turn-order.theirs")).toBeVisible();
      await expect(page.locator(".map-side")).toHaveCount(1);
      await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      await expect(page.locator(".turn-order.theirs")).toHaveCount(0);
      await page.locator(".map-side").evaluate((n) => {
        n.scrollTop = n.scrollHeight;
      });
      await turnOf("Red");
      await expect(page.locator(".turn-order.theirs")).toBeVisible();
      await settled(page);
      const m = await measured(page);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/turn-actions-${width}.png` });
      expect(m.listTop, JSON.stringify(m)).toBeGreaterThanOrEqual(m.stripBottom - 1);
      expect(m.inSight, JSON.stringify(m)).toBeGreaterThanOrEqual(Math.min(3, m.buttons));
    });

    test("with the turn order opened, the box leaves the actions room", async () => {
      const { page } = player;
      await page.locator(".turn-order summary").click();
      await expect(page.locator(".turn-order .order")).toBeVisible();
      await settled(page);
      const m = await measured(page);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/turn-actions-open-${width}.png` });
      expect(m.stripHigh, JSON.stringify(m)).toBeLessThanOrEqual(Math.round(height * 0.55));
      expect(m.inSight, JSON.stringify(m)).toBeGreaterThanOrEqual(Math.min(2, m.buttons));
    });
  });
}

test.describe("the End turn question when the turn passes meanwhile", () => {
  test("is withdrawn, not left open to say it is not their turn", async ({ browser }) => {
    test.setTimeout(120000);
    const gm = await signedIn(browser, "gm");
    const player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    try {
      const id = await table(gm, "duel_phone", [player]);
      await play(player, id, "Red");
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
      for (let i = 0; i < 12; i++) {
        const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
        if (waiting) {
          await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
        } else if (turns.order[turns.current] === "Red") {
          break;
        } else {
          await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
        }
      }
      const { page } = player;
      const red = (await api(gm, "GET", `/worlds/${id}`)).body.turns.current;
      // The question stays open until something closes it: the helpers would
      // answer it yes at once, and the test would race that answer
      await answerWith(page, "hold");
      await page.locator(".turn-order.theirs .turn-buttons").getByRole("button", { name: "End turn" }).click();
      await expect(page.locator("#ask-dialog")).toBeVisible();
      // The GM passes the turn on while the question is open
      expect((await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" })).status).toBe(200);
      await expect(page.locator("#ask-dialog")).toBeHidden();
      await expect(page.locator(".turn-order.theirs")).toHaveCount(0);
      // Withdrawn, so answered no: only the GM's End turn was sent, and the
      // turn is the one after Red's, not the one after that
      expect((await api(gm, "GET", `/worlds/${id}`)).body.turns.current).toBe(red + 1);
    } finally {
      await gm.context.close();
      await player.context.close();
    }
  });
});
