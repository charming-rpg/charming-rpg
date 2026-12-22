const { expect, test } = require("@playwright/test");
const { api, play, settled, signedIn, table } = require("./helpers");

// A player's map, bigger than a frame at a size a finger can tap, as a fen on
// a phone (see Drawing the map in docs/page/maps.md): it goes to the character as their
// turn comes, and fills its frame, with no beige edge where the character is
// by the map's own, on a phone and at a desk. `duel_fen` is 44 by 36, with
// Red by its top left corner.

test.describe("a player's turn on a phone, on a large map", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true });
    id = await table(gm, "duel_fen", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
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
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** The map's frame, the map in it, and where Red's token is, all as the
   * window shows them. */
  const look = (page) =>
    page.evaluate(() => {
      const r = (b) => ({ left: b.left, top: b.top, right: b.right, bottom: b.bottom });
      const token = [...document.querySelectorAll(".token")].find((t) => t.textContent.includes("Re"));
      return {
        stage: r(document.querySelector(".map-stage").getBoundingClientRect()),
        world: r(document.querySelector(".map-world").getBoundingClientRect()),
        token: token ? r(token.getBoundingClientRect()) : null,
        sheet: document.querySelector(".actions-sheet.open")?.getBoundingClientRect().top ?? null,
      };
    });

  /** That the map fills its frame, as it is bigger than it, and Red is in it. */
  const goesToRed = async (page, what) => {
    // Their turn has come, and the map has gone to them
    await expect(page.locator(".turn-order.theirs, .your-turn, .turn-dock.mine").filter({ visible: true }).first()).toBeVisible();
    await settled(page);
    const { stage, world, token, sheet } = await look(page);
    // No beige edge: the map covers the frame on every side
    expect(world.left, `${what}: the map's left edge is inside its frame`).toBeLessThanOrEqual(stage.left + 1);
    expect(world.top, `${what}: the map's top edge is inside its frame`).toBeLessThanOrEqual(stage.top + 1);
    expect(world.right, `${what}: the map's right edge is inside its frame`).toBeGreaterThanOrEqual(stage.right - 1);
    expect(world.bottom, `${what}: the map's bottom edge is inside its frame`).toBeGreaterThanOrEqual(stage.bottom - 1);
    // and Red is in sight, above the sheet where there is one
    expect(token.left).toBeGreaterThanOrEqual(stage.left);
    expect(token.right).toBeLessThanOrEqual(stage.right);
    expect(token.top).toBeGreaterThanOrEqual(stage.top);
    expect(token.bottom).toBeLessThanOrEqual(sheet ?? stage.bottom);
  };

  test("on a phone, the map goes to the character as their turn comes, and fills its frame", async () => {
    await goesToRed(player.page, "phone");
  });

  test("at a desk, the map fills its frame, with the character in it", async () => {
    const { page } = player;
    for (const [width, height] of [[1366, 768], [1440, 900]]) {
      await page.setViewportSize({ width, height });
      await goesToRed(page, `${width}x${height}`);
    }
  });

  test("on a phone, Fit goes to the character, then the whole map, then back", async () => {
    const { page } = player;
    await page.setViewportSize({ width: 390, height: 844 });
    await settled(page);
    const fit = page.getByRole("button", { name: "Fit", exact: true });
    const scale = () => page.locator(".map-world").evaluate((n) => Number(/scale\(([\d.]+)\)/.exec(n.style.transform)[1]));
    const own = await scale();
    // Cells are 48 pixels at 1, and a finger needs 32
    expect(own * 48).toBeGreaterThanOrEqual(31);
    await fit.click();
    const whole = await scale();
    expect(whole * 48, "the whole map's cells are under a finger's size").toBeLessThan(32);
    const { stage, world } = await look(page);
    expect(world.right - world.left).toBeLessThanOrEqual(stage.right - stage.left + 1);
    expect(world.bottom - world.top).toBeLessThanOrEqual(stage.bottom - stage.top + 1);
    await fit.click();
    expect(await scale()).toBeCloseTo(own, 2);
  });

  test("on a phone, zoom and Fit float above the open sheet, and the map does not move", async () => {
    const { page } = player;
    await page.setViewportSize({ width: 390, height: 844 });
    const dock = page.locator(".turn-dock");
    if (await page.locator(".actions-sheet.open").count()) {
      await dock.getByRole("button", { name: "Hide actions" }).click();
    }
    const stageBox = () => page.locator(".map-stage").boundingBox();
    const shut = await stageBox();
    await dock.getByRole("button", { name: "Actions", exact: true }).click();
    await expect(page.locator(".actions-sheet.open")).toBeVisible();
    await page.waitForTimeout(300);
    expect(await stageBox()).toEqual(shut);
    const fit = page.getByRole("button", { name: "Fit", exact: true });
    const at = await fit.boundingBox();
    const sheet = await page.locator(".actions-sheet.open").boundingBox();
    expect(at.y + at.height, "Fit is above the sheet").toBeLessThanOrEqual(sheet.y);
    // and is the one under a finger on it
    const under = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.textContent, [at.x + at.width / 2, at.y + at.height / 2]);
    expect(under).toBe("Fit");
    await dock.getByRole("button", { name: "Hide actions" }).click();
    expect(await stageBox()).toEqual(shut);
  });
});
