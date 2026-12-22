const { expect, test } = require("@playwright/test");
const { api, play, settled, signedIn, table } = require("./helpers");

// A player's own character is on their screen, in a fight and out of one
// (see Their own line in Turns for players in docs/page/playing.md): the
// line their sheet draws, their hit points and what hurts them, at the top of
// the side panel, held there as the panel is read down, and on a phone in the
// dock, so no dialog is opened for it and the map keeps its room. Found in
// The Dinner Bell, where HP was only in the Sheet and the turn card went
// as the fight ended. The Bell's hamlet has a long list of actions, so the
// side panel scrolls.

/** The three mice go down the drain, and the rats are in the light: a fight there has them. */
async function downTheDrain(gm, id) {
  const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
  const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
  const entity = (name) => list.find((e) => e.name === name).id;
  const cellar = maps.find((m) => m.name === "The toolshed cellar").id;
  const edits = [];
  for (const [name, [x, y]] of Object.entries({ "Nettle Whitlow": [2, 21], "Bramble Hale": [3, 21], "Tuck Pennywhistle": [2, 22] })) {
    edits.push({ kind: "place", entity: entity(name), map: cellar, at: { x: String(x), y: String(y) } });
  }
  const made = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "batch", reason: "Down the drain", edits });
  expect(made.status).toBe(200);
}

const box = async (locator) => {
  const b = await locator.boundingBox();
  return { x: b.x, y: b.y, width: b.width, height: b.height, bottom: b.y + b.height };
};

for (const viewport of [{ width: 1440, height: 900 }, { width: 1366, height: 768 }]) {
  test.describe(`a player's own mouse at ${viewport.width} by ${viewport.height}`, () => {
    test.describe.configure({ mode: "serial" });
    let gm, player, id;

    test.beforeAll(async ({ browser }) => {
      test.setTimeout(120000);
      gm = await signedIn(browser, "gm");
      player = await signedIn(browser, "player", { model: "window", viewport });
      id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
      await play(player, id, "Nettle Whitlow");
    });

    test.afterEach(() => {
      expect(gm.problems).toEqual([]);
      expect(player.problems).toEqual([]);
    });

    test.afterAll(async () => {
      await gm.context.close();
      await player.context.close();
    });

    const shot = (name) => player.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/own-strip-${viewport.width}-${name}.png` });
    const side = () => player.page.locator(".map-side");

    test("outside a fight their hit points are on screen without a dialog, however far the panel is read down", async () => {
      const { page } = player;
      const strip = page.locator(".map-side .own-strip");
      await expect(strip).toBeVisible();
      await expect(strip.locator(".own-lines")).toContainText("Nettle Whitlow");
      await expect(strip.locator(".own-lines")).toContainText(/HP\s*2 of 2/);
      await expect(page.getByRole("dialog")).toHaveCount(0);
      // The list of actions is longer than the panel, which is read to its foot
      const scrolled = await side().evaluate((n) => {
        n.scrollTop = n.scrollHeight;
        return n.scrollTop;
      });
      expect(scrolled).toBeGreaterThan(0);
      const column = await side().evaluate((n) => n.getBoundingClientRect().top);
      const held = await box(strip);
      expect(held.y).toBeGreaterThanOrEqual(column - 1);
      expect(held.bottom).toBeLessThanOrEqual(viewport.height);
      await shot("1-outside");
    });

    test("as a fight begins the turn order is in sight, with their line once, and it stays as the fight ends", async () => {
      const { page } = player;
      await side().evaluate((n) => {
        n.scrollTop = n.scrollHeight;
      });
      await downTheDrain(gm, id);
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
      const order = page.locator(".turn-order");
      await expect(order).toBeVisible();
      await expect(order).toContainText("Up:");
      const column = await side().evaluate((n) => n.getBoundingClientRect().top);
      const card = await box(order);
      expect(card.y).toBeGreaterThanOrEqual(column - 1);
      expect(card.bottom).toBeLessThanOrEqual(viewport.height);
      // Their line in the turn order's card, and not said again above it
      await expect(order.locator(".own-lines")).toContainText(/HP\s*2 of 2/);
      await expect(page.locator(".own-strip")).toHaveCount(0);
      await expect(page.locator(".own-lines")).toHaveCount(1);
      await shot("2-fight");
      // The fight ends: the line is still there, by itself
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: false })).status).toBe(200);
      await expect(order).toHaveCount(0);
      const strip = page.locator(".map-side .own-strip");
      await expect(strip.locator(".own-lines")).toContainText(/HP\s*2 of 2/);
      await expect(page.locator(".own-lines")).toHaveCount(1);
      await shot("3-after");
    });
  });
}

test.describe("a player's own mouse on a phone", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 } });
    id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
    await play(player, id, "Nettle Whitlow");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("is a line in the dock, which takes no room from the map, and heads the actions when they are open", async () => {
    const { page } = player;
    const dock = page.locator(".turn-dock");
    await expect(dock.locator(".dock-own")).toContainText("Nettle Whitlow");
    await expect(dock.locator(".dock-own")).toContainText(/HP\s*2 of 2/);
    // Within the dock, which is as tall as it was, and the map as large
    const held = await box(dock);
    const own = await box(dock.locator(".dock-own"));
    expect(own.y).toBeGreaterThanOrEqual(held.y);
    expect(own.bottom).toBeLessThanOrEqual(held.bottom + 1);
    expect(held.height).toBeLessThan(70);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/own-strip-phone-1-dock.png` });
    await dock.getByRole("button", { name: "Actions" }).click();
    const sheet = page.locator(".actions-sheet.open");
    await expect(sheet.locator(":scope > .own-lines")).toContainText(/HP\s*2 of 2/);
    // Said once: the dock does not say it again over the sheet
    await expect(dock.locator(".dock-own")).toHaveCount(0);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/own-strip-phone-2-sheet.png` });
  });
});

// In a fight on a phone the dock said the budgets, "Actions 1 of 1 · Mo...",
// and Nettle's hit points went with the sheet when it was shut (the live
// check of batch 51): with the sheet shut the dock says the player's own line
// in their turn too, and keeps its height.
test.describe("a player's own mouse in a fight on a phone", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 } });
    id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
    await play(player, id, "Nettle Whitlow");
    await downTheDrain(gm, id);
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("on their turn, with the sheet shut, the dock has their hit points, and is as tall as with it open", async () => {
    const { page } = player;
    const dock = page.locator(".turn-dock");
    for (let i = 0; i < 20 && !(await dock.evaluate((n) => n.classList.contains("mine"))); i++) {
      const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
      if (waiting) {
        await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      } else if (turns.order[turns.current] !== "Nettle Whitlow") {
        await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      }
      await page.waitForTimeout(300);
    }
    await expect(dock).toHaveClass(/mine/);
    await settled(page);
    const open = await page.locator(".actions-sheet.open").count();
    if (open > 0) {
      await dock.getByRole("button", { name: "Hide actions" }).click();
    }
    await expect(dock.locator(".dock-own")).toContainText(/HP\s*2 of 2/);
    const shut = await box(dock);
    await dock.getByRole("button", { name: "Actions", exact: true }).click();
    await expect(page.locator(".actions-sheet.open")).toBeVisible();
    // Open, the sheet has the line and the dock the budgets
    await expect(dock.locator(".dock-own")).toHaveCount(0);
    await expect(dock.locator(".dock-left")).toContainText("Actions");
    expect((await box(dock)).height, "the dock's height").toBe(shut.height);
  });

  test("the zoom bar covers neither the hint under the map nor a token the player needs, with the sheet shut or open", async () => {
    const { page } = player;
    const dock = page.locator(".turn-dock");
    // Nettle off the way out, so the map says how to come out, under the map
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const cellar = maps.find((m) => m.name === "The toolshed cellar").id;
    const moved = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: list.find((e) => e.name === "Nettle Whitlow").id, map: cellar, at: { x: "5", y: "21" } });
    expect(moved.status).toBe(200);
    await expect(page.locator(".map-come-out-hint")).toBeVisible();
    const over = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
    for (const open of [false, true]) {
      const shut = (await page.locator(".actions-sheet.open").count()) === 0;
      if (open === shut) {
        await dock.getByRole("button", { name: open ? "Actions" : "Hide actions", exact: true }).click();
      }
      await settled(page);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/zoom-bar-${open ? "open" : "shut"}.png` });
      const bar = await box(page.locator(".map-view-buttons"));
      const hint = page.locator(".map-come-out-hint");
      {
        const at = await box(hint);
        expect(over(bar, at), `the zoom bar ${JSON.stringify(bar)} covers the hint ${JSON.stringify(at)}, sheet open: ${open}`).toBe(false);
      }
      const stage = await box(page.locator(".map-stage"));
      const tokens = await page.locator(".map-tokens > .token-yours, .map-tokens > .token-character").evaluateAll((ts) => ts.map((t) => {
        const b = t.getBoundingClientRect();
        return { x: b.x, y: b.y, width: b.width, height: b.height };
      }));
      for (const t of tokens.filter((t) => t.width > 0 && t.y + t.height > stage.y && t.y < stage.bottom)) {
        expect(over(bar, t), `the zoom bar ${JSON.stringify(bar)} covers a token ${JSON.stringify(t)}, sheet open: ${open}`).toBe(false);
      }
    }
  });
});

// What waits and what was said is a band over the foot of the screen, above
// the dock, and it covered the last actions of the sheet, which could not be
// scrolled clear of it (found on a phone in The Dinner Bell, whose list is
// long): the sheet is raised above the band, whatever its height.
test.describe("the end of the actions on a phone", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 } });
    id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
    await play(player, id, "Nettle Whitlow");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("the last action can be scrolled into sight above the band at the foot", async () => {
    const { page } = player;
    await page.locator(".turn-dock").getByRole("button", { name: "Actions" }).click();
    const sheet = page.locator(".actions-sheet.open");
    await expect(sheet).toBeVisible();
    // Something is said, which is a band over the foot until it is put away
    await sheet.evaluate((n) => n.querySelectorAll("details").forEach((d) => (d.open = true)));
    await sheet.getByRole("button", { name: "Put 1p in the bank" }).click();
    const band = page.locator(".notices");
    await expect(band).toBeVisible();
    await expect.poll(async () => (await band.boundingBox())?.height ?? 0).toBeGreaterThan(20);
    for (const height of [0, 120]) {
      // Taller bands too: the room kept is the band's, whatever it is
      if (height) {
        await band.evaluate((n, px) => {
          const filler = document.createElement("div");
          filler.className = "test-filler";
          filler.style.height = `${px}px`;
          n.append(filler);
        }, height);
      }
      await sheet.evaluate((n) => {
        n.scrollTop = n.scrollHeight;
      });
      await settled(page);
      await sheet.evaluate((n) => {
        n.scrollTop = n.scrollHeight;
      });
      const last = await sheet.locator("section.actions > *").last().boundingBox();
      const top = (await band.boundingBox()).y;
      expect(last.y + last.height, `the last of the list, band ${height ? "taller" : "as it is"}`).toBeLessThanOrEqual(top + 1);
    }
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/own-strip-phone-3-band.png` });
  });
});
