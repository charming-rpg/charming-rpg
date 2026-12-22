const { expect, test } = require("@playwright/test");
const { api, enter, play, settled, signedIn, table } = require("./helpers");

// Fit on a dark map frames what the viewer knows of it and the creatures
// they see, not the whole of the black (see Drawing the map in
// docs/page/maps.md). Duel's dark cellars are 40 by 30 and black, with Red
// and Blue in one corner and an Ogre far off, so the whole map fitted to a
// frame 600 pixels high would draw a token at 10 to 20 pixels.

test.describe("Fit on a dark map", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id, map;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_dark_cellars", [player]);
    map = (await api(gm, "GET", `/worlds/${id}/maps`)).body.maps[0].id;
    await play(player, id, "Red");
    await expect(player.page.locator('.token[data-name="Red"]')).toBeVisible();
    await enter(gm, id);
    await expect(gm.page.locator('.token[data-name="Red"]')).toBeVisible();
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** The map's frame, and the tokens named, as the window shows them: each
   * token as drawn, but for the ring that finds a seated or one's own token,
   * which keeps a least size on screen whatever the zoom */
  const look = (page, names) =>
    page.evaluate((who) => {
      const r = (b) => ({ left: b.left, top: b.top, right: b.right, bottom: b.bottom, width: b.width, height: b.height });
      return {
        stage: r(document.querySelector(".map-stage").getBoundingClientRect()),
        percent: document.querySelector(".map-percent, [class*=percent]")?.textContent ?? null,
        tokens: Object.fromEntries(who.map((name) => {
          const t = document.querySelector(`.token[data-name="${name}"]`);
          if (!t) {
            return [name, null];
          }
          const parts = [...t.children]
            .filter((c) => !c.classList.contains("token-find"))
            .map((c) => c.getBoundingClientRect())
            .filter((b) => b.width > 0 || b.height > 0);
          const left = Math.min(...parts.map((b) => b.left));
          const top = Math.min(...parts.map((b) => b.top));
          const right = Math.max(...parts.map((b) => b.right));
          const bottom = Math.max(...parts.map((b) => b.bottom));
          return [name, { left, top, right, bottom, width: right - left, height: bottom - top }];
        })),
      };
    }, names);

  const inside = (box, stage) =>
    box && box.left >= stage.left && box.right <= stage.right && box.top >= stage.top && box.bottom <= stage.bottom;

  for (const who of ["player", "gm"]) {
    test(`${who}: the map is framed on what the party knows, at a size to read`, async () => {
      const { page } = who === "gm" ? gm : player;
      // Fitted: the tokens are drawn at a size to read, not at the whole black map's
      const wide = async () => (await look(page, ["Red", "Blue"])).tokens.Red?.width ?? 0;
      await expect.poll(wide).toBeGreaterThan(who === "gm" ? 25 : 40);
      await settled(page);
      const seen = await look(page, ["Red", "Blue"]);
      for (const name of ["Red", "Blue"]) {
        // The whole map in this frame would draw a token under 20 pixels (the
        // GM's frame is shorter, so 12 for them)
        expect(seen.tokens[name].width, `${who}: ${name}`).toBeGreaterThan(who === "gm" ? 25 : 40);
        expect(inside(seen.tokens[name], seen.stage), `${who}: ${name} is in the frame`).toBe(true);
      }
    });
  }

  test("the GM's Fit goes to the whole map, and again back to the party", async () => {
    const { page } = gm;
    const fit = page.getByRole("button", { name: "Fit", exact: true });
    const before = await look(page, ["Red"]);
    await fit.click();
    const whole = await look(page, ["Red"]);
    expect(whole.tokens.Red.width).toBeLessThan(before.tokens.Red.width / 2);
    await fit.click();
    const again = await look(page, ["Red"]);
    expect(Math.abs(again.tokens.Red.width - before.tokens.Red.width)).toBeLessThan(2);
  });

  test("Fit after a move frames what is known now, not the whole map first", async () => {
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    const { page } = player;
    const fit = page.getByRole("button", { name: "Fit", exact: true });
    // Fitted as it opened, and left so: a press of Fit now would show the whole
    // map (the test above). Red walks off, so what is known has grown since,
    // and the first press frames that
    const was = await page.locator('.token[data-name="Red"]').getAttribute("data-x");
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", map, entity: red, at: { x: "14", y: "10" } })).status).toBeLessThan(300);
    // The page has heard of the move, and Red is drawn in her new place
    const at = () => page.locator('.token[data-name="Red"]').getAttribute("data-x");
    await expect.poll(at).not.toBe(was);
    await settled(page);
    await fit.click();
    const first = await look(page, ["Red", "Blue"]);
    expect(inside(first.tokens.Red, first.stage), "Red is in the frame after one press").toBe(true);
    expect(first.tokens.Red.width, "after one press, the frame is not the whole black map").toBeGreaterThan(30);
    // The whole map is the second press, and is much smaller
    await fit.click();
    const second = await look(page, ["Red"]);
    expect(second.tokens.Red.width, "the second press is the whole map").toBeLessThan(first.tokens.Red.width * 0.7);
    // And the third is the frame again
    await fit.click();
    const third = await look(page, ["Red"]);
    expect(Math.abs(third.tokens.Red.width - first.tokens.Red.width)).toBeLessThan(2);
  });

  test("on a phone, Fit frames every known cell, filling the frame and not leaving it blank below", async ({ browser }) => {
    // Red by the map's lower edge, on a phone, where the dock is held at the
    // foot and kept the room for a sheet of actions which is not open, which
    // a fit left blank
    const phone = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true });
    const own = await table(gm, "duel_dark_cellars", [phone]);
    const cellar = (await api(gm, "GET", `/worlds/${own}/maps`)).body.maps[0].id;
    const red = (await api(gm, "GET", `/worlds/${own}/entities`)).body.entities.find((e) => e.name === "Red").id;
    expect((await api(gm, "POST", `/worlds/${own}/edits`, { kind: "place", map: cellar, entity: red, at: { x: "6", y: "28" } })).status).toBeLessThan(300);
    await play(phone, own, "Red");
    const { page } = phone;
    await expect(page.locator(".turn-dock")).toBeVisible();
    await settled(page);
    expect(await page.locator(".actions-sheet.open").count(), "no sheet is open over the map").toBe(0);
    const fit = page.getByRole("button", { name: "Fit", exact: true });
    const frame = () =>
      page.evaluate(() => {
        const r = (b) => ({ left: b.left, top: b.top, right: b.right, bottom: b.bottom, width: b.width });
        const token = document.querySelector('.token[data-name="Red"]');
        return {
          stage: r(document.querySelector(".map-stage").getBoundingClientRect()),
          world: r(document.querySelector(".map-world").getBoundingClientRect()),
          red: token ? r(token.getBoundingClientRect()) : null,
        };
      });
    // Each frame Fit gives, the known part and the whole map, has the map
    // fill the stage or lie in the middle of it, not at its top with the
    // room the sheet would take left blank below (it was 150px)
    // What is known here is nearly the map's whole width, so too big for
    // cells of 32 pixels: one press frames their own token at 32 pixels (the
    // map 40 cells, 1280 wide, with Red in sight), the other the whole map
    const widths = [];
    for (let i = 0; i < 2; i++) {
      await fit.click();
      const { stage, world, red } = await frame();
      widths.push(world.width);
      expect(inside(red, stage), `press ${i + 1}: Red is in the frame`).toBe(true);
      const above = world.top - stage.top;
      const below = stage.bottom - world.bottom;
      // (The frame on their token keeps the room the sheet will cover, so as
      // the turn comes nothing moves: a strip below the map's edge is there)
      if (world.width < 1000 && (above > 1 || below > 1)) {
        expect(Math.abs(above - below), `press ${i + 1}: a map smaller than the frame is in the middle of it`).toBeLessThanOrEqual(2);
      }
    }
    expect(Math.max(...widths) / 40, "the cells are 32 pixels, as a finger taps them").toBeGreaterThanOrEqual(31.5);
    expect(Math.min(...widths) / 40, "the other press is the whole map").toBeLessThan(31.5);
    await phone.context.close();
  });

  test("a token which reaches the frame's edge is brought in by as little as keeps it in sight, not to the middle", async ({ browser }) => {
    // A world of its own, with the map fitted as it opened and left, as a
    // player walking sees it
    const walker = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    const own = await table(gm, "duel_dark_cellars", [walker]);
    const cellar = (await api(gm, "GET", `/worlds/${own}/maps`)).body.maps[0].id;
    await play(walker, own, "Red");
    await expect(walker.page.locator('.token[data-name="Red"]')).toBeVisible();
    await settled(walker.page);
    const { page } = walker;
    const red = (await api(gm, "GET", `/worlds/${own}/entities`)).body.entities.find((e) => e.name === "Red").id;
    const read = () =>
      page.evaluate(() => {
        const t = document.querySelector('.token[data-name="Red"]').getBoundingClientRect();
        const s = document.querySelector(".map-stage").getBoundingClientRect();
        const w = document.querySelector(".map-world").getBoundingClientRect();
        return { x: t.left + t.width / 2 - s.left, y: t.top + t.height / 2 - s.top, wide: s.width, high: s.height, worldX: w.left, worldY: w.top, k: w.width };
      });
    // Red walks east along her row, a cell at a time, and the map stands
    // still until she is at its edge
    let before = await read();
    let moved = null;
    for (let x = 3; x < 38 && !moved; x++) {
      expect((await api(gm, "POST", `/worlds/${own}/edits`, { kind: "place", map: cellar, entity: red, at: { x: String(x), y: "3" } })).status).toBeLessThan(300);
      await page.waitForTimeout(500);
      const now = await read();
      if (Math.abs(now.worldX - before.worldX) > 1 || Math.abs(now.worldY - before.worldY) > 1) {
        moved = { before, now };
      }
      before = now;
    }
    expect(moved, "the map moved as Red reached its edge").not.toBeNull();
    const { before: was, now } = moved;
    expect(Math.abs(now.worldY - was.worldY), "it moved the way she went and no other").toBeLessThan(1);
    // She is in sight, in from the edge, and not in the middle of the frame
    expect(now.x).toBeGreaterThan(now.wide * 0.6);
    expect(now.x).toBeLessThan(now.wide - 20);
    expect(now.y).toBeCloseTo(was.y, 0);
    await walker.context.close();
  });

  test("the screen holds still as the party moves", async () => {
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const blue = list.find((e) => e.name === "Blue").id;
    const { page } = player;
    const before = await look(page, ["Red", "Blue"]);
    const moved = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", map, entity: blue, at: { x: "5", y: "6" } });
    expect(moved.status).toBeLessThan(300);
    await page.waitForTimeout(1200);
    const after = await look(page, ["Red", "Blue"]);
    expect(after.tokens.Red.left).toBeCloseTo(before.tokens.Red.left, 0);
    expect(after.tokens.Red.top).toBeCloseTo(before.tokens.Red.top, 0);
    expect(after.tokens.Red.width).toBeCloseTo(before.tokens.Red.width, 0);
  });
});
