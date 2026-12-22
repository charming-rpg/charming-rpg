const { expect, test } = require("@playwright/test");
const { play, signedIn, table } = require("./helpers");

// The map can be dragged, which a phone has nothing to show: the first time
// on a touch screen a line says so over the top of the map, which takes no
// room and moves nothing (see Tools for everyone in docs/page/maps.md). `duel_phone` has
// Red on a map.
test.describe("the map's hint, on a phone", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const look = (page) =>
    page.evaluate(() => {
      const r = (n) => {
        const b = n.getBoundingClientRect();
        return [b.left, b.top, b.width, b.height].map(Math.round);
      };
      return { stage: r(document.querySelector(".map-stage")), world: r(document.querySelector(".map-world")), header: r(document.querySelector("header.bar")) };
    });

  test("says once that it can be dragged, over the map, and is gone at a touch of it", async () => {
    const { page } = player;
    const hint = page.locator(".map-stage .map-pan-hint");
    await expect(hint).toBeVisible();
    await expect(hint).toContainText("Drag the map");
    // Over the map: inside its frame, taking no room and covering no tap
    const stage = await page.locator(".map-stage").boundingBox();
    const box = await hint.boundingBox();
    expect(box.x).toBeGreaterThanOrEqual(stage.x);
    expect(box.x + box.width).toBeLessThanOrEqual(stage.x + stage.width);
    expect(box.y).toBeGreaterThanOrEqual(stage.y);
    expect(await hint.evaluate((n) => getComputedStyle(n).pointerEvents)).toBe("none");
    const shown = await look(page);
    // Touching the map puts it away, and nothing moves as it goes
    await page.touchscreen.tap(stage.x + stage.width / 2, stage.y + stage.height / 2);
    await expect(hint).toHaveCount(0);
    expect(await look(page)).toEqual(shown);
  });

  test("is not said again in this browser", async () => {
    const { page } = player;
    await page.reload();
    await expect(page.locator(".map-stage")).toBeVisible();
    // Held for a while: the hint does not come late
    await page.waitForTimeout(500);
    await expect(page.locator(".map-pan-hint")).toHaveCount(0);
  });
});

test.describe("the map's hint, at a desk", () => {
  test("is not said to a pointer, which sees the ground grab", async ({ browser }) => {
    const gm = await signedIn(browser, "gm");
    const player = await signedIn(browser, "player");
    const id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
    await expect(player.page.locator(".map-stage")).toBeVisible();
    expect(await player.page.evaluate(() => matchMedia("(hover: none)").matches)).toBe(false);
    // Held for a while: the hint does not come late
    await player.page.waitForTimeout(500);
    await expect(player.page.locator(".map-pan-hint")).toHaveCount(0);
    await gm.context.close();
    await player.context.close();
  });
});
