// The page draws what it heard: a press whose release goes elsewhere does not
// hold the GM's screen for ever, and a screen which cannot be drawn says so
// (see Drawing the page in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, enter, signedIn, table } = require("./helpers");

test.describe("the page keeps drawing", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  async function atTheMap() {
    const id = await table(gm, "duel_square", []);
    await enter(gm, id);
    // A chip in the tray, whose press only the window's release ends
    const chip = gm.page.locator(".map-chip", { hasText: "Barrel" });
    await expect(chip).toBeVisible();
    await expect(gm.page.locator('.token[data-name="Red"]')).toBeVisible();
    return { id, red: chip };
  }

  /** A drag of a tray chip which lets go where the page hears nothing. */
  async function dragLost({ red }) {
    const { page } = gm;
    await page.evaluate(() => {
      window.addEventListener("pointerup", (e) => e.stopImmediatePropagation(), true);
    });
    const box = await red.boundingBox();
    const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + 40, from.y, { steps: 5 });
    await page.mouse.up();
  }

  /** What the GM's screen says of a change heard and drawn. */
  const drawn = () => gm.page.locator(".notices .said");
  const tick = () => gm.page.locator(".bar .where");

  test("a drag whose release is never heard does not hold the next notice", async () => {
    const at = await atTheMap();
    await dragLost(at);
    // The world changes meanwhile
    const done = await api(gm, "POST", `/worlds/${at.id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
    expect(done.body).toMatchObject({ kind: "accepted" });
    // It says it is not caught up while held, never "live" with a stale screen
    await expect(tick()).toContainText("catching up");
    await expect(drawn()).toContainText(/Meanwhile: Blue /, { timeout: 12000 });
    await expect(tick()).not.toContainText("catching up");
  });

  test("a pointer which moves with no button down lets go of the press at once", async () => {
    const at = await atTheMap();
    await dragLost(at);
    await gm.page.mouse.move(300, 300, { steps: 3 });
    const done = await api(gm, "POST", `/worlds/${at.id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
    expect(done.body).toMatchObject({ kind: "accepted" });
    await expect(drawn()).toContainText(/Meanwhile: Blue /, { timeout: 2500 });
  });

  test("an error while drawing is said, with Reload, and goes when drawing works", async () => {
    await atTheMap();
    const { page } = gm;
    // None until the test gives it back: the page may still be reading the
    // world, and would set what it reads, and draw, before the bar is seen
    await page.evaluate(() => {
      const { session, render } = window.charming;
      window.__summary = session.summary;
      Object.defineProperty(session, "summary", {
        configurable: true,
        get: () => null,
        set: (read) => { window.__summary = read; },
      });
      render();
    });
    const bar = page.locator("#draw-error");
    await expect(bar).toContainText("could not be drawn");
    await expect(bar.getByRole("button", { name: "Reload" })).toBeVisible();
    await page.evaluate(() => {
      const { session, render } = window.charming;
      Object.defineProperty(session, "summary", { configurable: true, enumerable: true, writable: true, value: window.__summary });
      render();
    });
    await expect(bar).toHaveCount(0);
  });
});
