const { expect, test } = require("@playwright/test");
const { play, signedIn, table } = require("./helpers");

// A phone's dock and the cells beside the player (see A phone in Playing in
// docs/page/playing.md): a fifth edition scenario's table of 2026-12-20 found a
// session's start and end told over the hit points and the Actions button,
// and a tap on the player's token opening its hover card over the cells
// beside it, with no Close.
test.describe("a phone's dock, and the map by the player", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true });
    const id = await table(gm, "duel_fight", [player]);
    await play(player, id, "Red");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("a session's start is told above the dock, not over it", async () => {
    const { page } = player;
    await expect(page.locator(".turn-dock")).toBeVisible();
    // As `heardTold` makes it
    await page.evaluate(() => {
      const bar = document.createElement("div");
      bar.id = "told";
      bar.className = "told";
      const note = document.createElement("div");
      note.className = "told-note";
      const words = document.createElement("span");
      words.textContent = "Session 1 of The Cellar has started.";
      const away = document.createElement("button");
      away.type = "button";
      away.textContent = "Put away";
      note.append(words, away);
      bar.append(note);
      document.body.append(bar);
    });
    const dock = await page.locator(".turn-dock").boundingBox();
    const note = await page.locator(".told .told-note").boundingBox();
    expect(note.y + note.height, `the note ${JSON.stringify(note)} over the dock ${JSON.stringify(dock)}`).toBeLessThanOrEqual(dock.y + 1);
  });

  test("a tap on the player's token opens no hover card", async () => {
    const { page } = player;
    await page.evaluate(() => document.getElementById("told")?.remove());
    const token = page.locator(`.token[data-name="Blue"]`);
    await expect(token).toBeVisible();
    const box = await token.boundingBox();
    await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
    // Held for a while: the card is made from an answer of the engine, which comes after a moment, and none may come
    await page.waitForTimeout(600);
    await expect(page.locator(".map-card")).toBeHidden();
  });
});
