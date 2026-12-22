// A token found at a glance (see Reading a map in docs/page/maps.md): a
// player's own token has a ring of its own colour, at least 30 pixels across
// whatever the zoom; the GM's seated characters have a ring at the token's own
// size, free seats none, and a name only while pointed at, chosen or found; Fit
// and a character's row ping the token.
const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

test.describe("a token found at a glance", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true });
    id = await table(gm, "duel_square", [player]);
    await play(player, id, "Red");
    // Blue's seat is free, and Blue stands on the map
    const blue = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Blue");
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: blue.id, at: { x: "8", y: "1" } });
    await enter(gm, id);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const tokenOn = ({ page }, name) => page.locator(`.token[data-name="${name}"]`);

  /** Zooms out with the map's own button until it is at `percent` or under. */
  async function zoomOutTo({ page }, percent) {
    const out = page.locator(".map-zoom-out");
    for (let i = 0; i < 20; i++) {
      const now = Number((await page.locator("output.map-zoom").textContent()).replace("%", ""));
      if (now <= percent) {
        return;
      }
      await out.click();
    }
  }

  /** A ring's size on the screen, its colour, and its stroke's width. */
  const ringOf = (locator) =>
    locator.locator(".token-find-ring").evaluate((el) => {
      const box = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      return { width: box.width, stroke: style.stroke, strokeWidth: style.strokeWidth };
    });

  test("a player's own token has a ring of its own, at least 30 pixels across, at any zoom", async () => {
    const red = tokenOn(player, "Red");
    await expect(red).toBeVisible();
    for (const percent of [100, 42, 25]) {
      await zoomOutTo(player, percent);
      const ring = await ringOf(red);
      expect(ring.width, `at ${percent}%`).toBeGreaterThanOrEqual(30);
      expect(ring.stroke).toBe("rgb(255, 213, 74)");
      expect(Number.parseFloat(ring.strokeWidth)).toBeGreaterThanOrEqual(3);
    }
    await player.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/find-phone-25.png` });
    // Only its own: another's has none
    await expect(tokenOn(player, "Blue").locator(".token-find")).toHaveCount(0);
  });

  test("Fit pings a player's own token", async () => {
    await player.page.getByRole("button", { name: "Fit", exact: true }).click();
    await expect(player.page.locator(".map-find-ping")).toHaveCount(1);
    await expect(player.page.locator(".find-name")).toHaveCount(0);
  });

  /** The widths on the screen of a token's body and its find ring. */
  const widths = (locator) =>
    locator.evaluate((node) => ({
      body: node.querySelector(".token-body").getBoundingClientRect().width,
      ring: node.querySelector(".token-find-ring").getBoundingClientRect().width,
    }));

  test("the GM's seated ring is at the token's own size, with no name at rest, and a free seat has no ring", async () => {
    const red = tokenOn(gm, "Red");
    await expect(red).toBeVisible();
    for (const [width, height] of [[1366, 768], [1920, 1080]]) {
      await gm.page.setViewportSize({ width, height });
      await gm.page.getByRole("button", { name: "Fit", exact: true }).click();
      // Fit finds the seated characters, which ends by itself
      await expect(gm.page.locator(".map-find-ping")).toHaveCount(0, { timeout: 5000 });
      const { body, ring } = await widths(red);
      expect(ring, `the ring at ${width}`).toBeGreaterThanOrEqual(body);
      expect(ring, `the ring at ${width}, not inflated past the token`).toBeLessThanOrEqual(body + 8);
      await expect(gm.page.locator(".find-name"), `no name at rest at ${width}`).toHaveCount(0);
      await gm.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/find-gm-${width}.png` });
    }
    // Blue's seat is free, so its token has no ring
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    await expect(tokenOn(gm, "Blue").locator(".token-find")).toHaveCount(0);
    expect((await api(gm, "GET", `/worlds/${id}/seats`)).body.find((s) => s.name === "Blue")?.taken).toBeFalsy();
  });

  test("the GM's map names a seated character on hover, over every token, and not a free seat", async () => {
    const { page } = gm;
    await expect(page.locator(".find-name")).toHaveCount(0, { timeout: 5000 });
    await tokenOn(gm, "Red").hover();
    const name = page.locator(".find-name");
    await expect(name).toHaveText("Red");
    expect((await name.boundingBox()).height).toBeGreaterThanOrEqual(11);
    // The names' layer is after every token, so no token covers a name
    const over = await page.evaluate(() => {
      const layer = document.querySelector(".map-find-names");
      const tokens = [...document.querySelectorAll(".token")];
      return tokens.every((t) => Boolean(t.compareDocumentPosition(layer) & Node.DOCUMENT_POSITION_FOLLOWING));
    });
    expect(over).toBe(true);
    await page.mouse.move(2, 2);
    await tokenOn(gm, "Blue").hover();
    await expect(page.locator(".find-name")).toHaveCount(0);
    await page.mouse.move(2, 2);
  });

  test("Fit and a row of a character find its token with a ping and its name", async () => {
    const { page } = gm;
    await expect(page.locator(".map-find-ping")).toHaveCount(0, { timeout: 5000 });
    await page.getByRole("button", { name: "Fit", exact: true }).click();
    await expect(page.locator(".map-find-ping")).toHaveCount(1);
    await expect(page.locator(".find-name")).toHaveText("Red");
    await expect(page.locator(".map-find-ping")).toHaveCount(0, { timeout: 5000 });
    await expect(page.locator(".find-name")).toHaveCount(0);
    // To hand names the chosen character, and pointing at it finds the token
    await tokenOn(gm, "Red").click();
    await page.mouse.move(2, 2);
    await expect(page.locator(".map-find-ping")).toHaveCount(0, { timeout: 5000 });
    await page.locator(".to-hand [data-find]").first().hover();
    await expect(page.locator(".map-find-ping")).toHaveCount(1);
    await expect(page.locator(".find-name").first()).toHaveText("Red");
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/find-gm-ping.png` });
  });

  test("with reduced motion a find has no ping, and holds the ring and the name instead", async () => {
    const { page } = gm;
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.mouse.move(2, 2);
    await expect(page.locator(".map-find-ping")).toHaveCount(0, { timeout: 5000 });
    await page.getByRole("button", { name: "Fit", exact: true }).click();
    await expect(tokenOn(gm, "Red")).toHaveClass(/token-found/);
    await expect(page.locator(".find-name")).toHaveText("Red");
    await expect(page.locator(".map-find-ping")).toHaveCount(0);
    // Held for about two seconds, then let go (Red is chosen by now, so its name stays)
    await expect(tokenOn(gm, "Red")).not.toHaveClass(/token-found/, { timeout: 5000 });
    await page.emulateMedia({ reducedMotion: "no-preference" });
  });
});
