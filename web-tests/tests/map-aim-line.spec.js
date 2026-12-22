const { expect, test } = require("@playwright/test");
const { play, signedIn, table } = require("./helpers");

// Who an area covers, as it is aimed (see Aiming in docs/page/maps.md): the
// A fifth edition scenario's table of 2026-12-20 found "Burning Hands (DC 13): c..." at
// 1366 by 768, the line sharing its row with the marks' key and the zoom.
test("what an aimed area covers is not cut to one line", async ({ browser }) => {
  test.setTimeout(120000);
  const gm = await signedIn(browser, "gm");
  const player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  try {
    const id = await table(gm, "duel_fight", [player]);
    await play(player, id, "Red");
    const { page } = player;
    const status = page.locator(".map-status");
    await expect(status).toBeVisible();
    const said = "Burning Hands (DC 13): covers Skeleton, Skeleton 2, Skeleton 3. Click to confirm.";
    await status.evaluate((n, text) => {
      // The marks' key, which shares the row (as the scenario's has Bloodied and Dead)
      if (!n.parentElement.querySelector(".map-legend")) {
        const key = document.createElement("p");
        key.className = "map-legend";
        key.textContent = "Marks: B Bloodied (Ovin Sallow, Sesk), D Dead (Cultist, Cultist 2)";
        n.after(key);
      }
      n.textContent = text;
      n.title = text;
      n.dataset.aim = "covers";
    }, said);
    const shape = await status.evaluate((n) => ({
      high: n.scrollHeight,
      shown: n.clientHeight,
      wide: n.scrollWidth,
      across: n.clientWidth,
      lines: Math.round(n.getBoundingClientRect().height / parseFloat(getComputedStyle(n).lineHeight)),
      bar: n.closest(".map-bar").getBoundingClientRect().height,
    }));
    expect(shape.high, JSON.stringify(shape)).toBeLessThanOrEqual(shape.shown + 1);
    expect(shape.wide, JSON.stringify(shape)).toBeLessThanOrEqual(shape.across + 1);
    expect(shape.lines, JSON.stringify(shape)).toBeLessThanOrEqual(2);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/map-aim-line.png` });
  } finally {
    await gm.context.close();
    await player.context.close();
  }
});
