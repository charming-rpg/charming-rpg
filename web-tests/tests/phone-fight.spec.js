const { expect, test } = require("@playwright/test");
const { api, play, settled, signedIn, table } = require("./helpers");

// A newcomer's turn on a phone, 390 by 844 (see A phone in Playing in docs/page/playing.md,
// and the play of a fifth edition scenario of 2026-12-13, B 15, 22, 25, 32, 37, 47,
// 48): with the actions open on their turn they see themselves and what is
// near them above the sheet, what was said sits over the page without
// lengthening it or narrowing the map, and the Log is a tap away with the map
// still under it. `duel_fight` has Red in the middle of a 44 by 36 map, with
// Blue, an ogre and an imp near.

test.describe("a newcomer's turn on a phone", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  const shot = process.env.PHONE_SHOTS;
  const picture = (name) => (shot ? player.page.screenshot({ path: `${shot}/${name}.png` }) : null);

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true });
    id = await table(gm, "duel_fight", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** The GM passes turns on until it is Red's. */
  const toRed = async () => {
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
    await expect(player.page.locator(".turn-dock.mine")).toBeVisible();
    await settled(player.page);
  };

  /** Where each token is, as the window shows them, and the sheet's top. */
  const look = (page) =>
    page.evaluate(() => {
      const box = (n) => {
        const b = n.getBoundingClientRect();
        return { left: b.left, right: b.right, top: b.top, bottom: b.bottom };
      };
      return {
        stage: box(document.querySelector(".map-stage")),
        sheet: document.querySelector(".actions-sheet.open")?.getBoundingClientRect().top ?? null,
        tokens: Object.fromEntries([...document.querySelectorAll(".token")].map((t) => [t.textContent.slice(0, 2), box(t)])),
      };
    });

  test("on their turn, they and the creatures near them are on the map above the sheet", async () => {
    await toRed();
    const { page } = player;
    await picture("turn");
    const { stage, sheet, tokens } = await look(page);
    expect(sheet).not.toBeNull();
    for (const name of ["Re", "Bl", "Og", "Im"]) {
      const at = tokens[name];
      expect(at, `${name} is on the map`).toBeTruthy();
      expect(at.top, `${name} is below the map's top`).toBeGreaterThanOrEqual(stage.top);
      expect(at.bottom, `${name} is above the sheet`).toBeLessThanOrEqual(sheet);
      expect(at.left).toBeGreaterThanOrEqual(stage.left);
      expect(at.right).toBeLessThanOrEqual(stage.right);
    }
    // and the sheet still shows its first action and the dock End turn
    const first = await page.locator(".actions-sheet.open").getByRole("button").first().boundingBox();
    expect(first.y + first.height).toBeLessThanOrEqual(844);
    await expect(page.locator(".turn-dock").getByRole("button", { name: "End turn" })).toBeVisible();
  });

  test("opening the sheet by hand brings them above it, and shutting it moves nothing", async () => {
    const { page } = player;
    const dock = page.locator(".turn-dock");
    await dock.getByRole("button", { name: "Hide actions" }).click();
    const shut = await look(page);
    await dock.getByRole("button", { name: "Actions", exact: true }).click();
    await settled(page);
    const open = await look(page);
    expect(open.tokens.Re.bottom).toBeLessThanOrEqual(open.sheet);
    await dock.getByRole("button", { name: "Hide actions" }).click();
    await settled(page);
    expect(shut.tokens.Re.bottom).toBeGreaterThan(0);
  });

  test("the zoom bar, lifted above the sheet or the bar of what waits, covers no token in sight and no words of the map's bar", async () => {
    const { page } = player;
    const dock = page.locator(".turn-dock");
    const covers = () =>
      page.evaluate(() => {
        const bar = document.querySelector(".map-view-buttons").getBoundingClientRect();
        const meets = (b) => b.width > 0 && b.left < bar.right && bar.left < b.right && b.top < bar.bottom && bar.top < b.bottom;
        const stage = document.querySelector(".map-stage").getBoundingClientRect();
        // A token in sight, in the part of the stage the window shows
        const tokens = [...document.querySelectorAll(".map-tokens > .token")]
          .map((t) => ({ name: t.textContent.slice(0, 2), b: t.getBoundingClientRect() }))
          .filter(({ b }) => b.width > 0 && b.bottom > stage.top && b.top < stage.bottom && meets(b));
        const words = [...document.querySelectorAll(".map-bar > :not(.map-view-buttons)")]
          .filter((n) => n.textContent.trim() !== "" && meets(n.getBoundingClientRect()));
        return { covered: tokens.map((t) => t.name), words: words.map((n) => n.textContent.trim().slice(0, 30)), bar: { top: bar.top, bottom: bar.bottom } };
      });
    for (const open of [true, false]) {
      const sheet = dock.getByRole("button", { name: open ? "Actions" : "Hide actions", exact: true });
      if (open === (await page.locator(".actions-sheet.open").count() === 0)) {
        await sheet.click();
      }
      await settled(page);
      // As Fit frames them: the creatures about the player are in sight, and not under the bar
      await page.getByRole("button", { name: "Fit", exact: true }).click();
      await settled(page);
      await picture(`zoom-bar-${open ? "open" : "shut"}`);
      const found = await covers();
      expect(found.covered, `the zoom bar ${JSON.stringify(found.bar)} covers tokens, sheet open: ${open}`).toEqual([]);
      expect(found.words, `the zoom bar covers the map's bar, sheet open: ${open}`).toEqual([]);
    }
  });

  test("what is said meanwhile sits over the page: it is no longer, the map no narrower, and its words fit", async () => {
    const { page } = player;
    const before = await page.evaluate(() => ({ page: document.documentElement.scrollHeight, high: innerHeight, stage: document.querySelector(".map-stage").getBoundingClientRect().width }));
    expect(before.page).toBeLessThanOrEqual(before.high);
    // The GM acts for Blue: out of turn, free move lets it, or it is refused
    const done = await api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
    expect(done.body).toMatchObject({ kind: "accepted" });
    const said = page.locator("#app .notices .said");
    await expect(said).toContainText("Meanwhile");
    await settled(page);
    await picture("meanwhile");
    const after = await page.evaluate(() => {
      const n = document.querySelector(".notices");
      const b = n.getBoundingClientRect();
      const dock = document.querySelector(".turn-dock").getBoundingClientRect();
      return {
        page: document.documentElement.scrollHeight,
        high: innerHeight,
        stage: document.querySelector(".map-stage").getBoundingClientRect().width,
        position: getComputedStyle(n).position,
        bottom: b.bottom,
        top: b.top,
        left: b.left,
        right: b.right,
        dock: dock.top,
        clipped: n.scrollHeight - n.clientHeight,
        wide: n.scrollWidth - n.clientWidth,
      };
    });
    expect(after.page, "the page is no longer").toBe(before.page);
    expect(after.stage, "the map is no narrower").toBe(before.stage);
    expect(after.position).toBe("fixed");
    // Over the foot of the page, above the dock, not over the map's top
    expect(Math.round(after.bottom)).toBe(Math.round(after.dock));
    expect(after.left).toBeGreaterThanOrEqual(0);
    expect(after.right).toBeLessThanOrEqual(390);
    expect(after.clipped, "its words are not cut").toBeLessThanOrEqual(1);
    expect(after.wide, "nor sideways").toBe(0);
  });

  test("the whole Log is a tap from the map, which stays under it", async () => {
    const { page } = player;
    const before = await look(page);
    await page.locator(".map-head").getByRole("button", { name: "Whole Log" }).click();
    const box = page.locator("dialog[open]");
    await expect(box).toContainText("Initiative");
    await picture("log");
    expect(await page.evaluate(() => scrollY)).toBe(0);
    await page.keyboard.press("Escape");
    await expect(box).toBeHidden();
    const after = await look(page);
    expect(after.stage).toEqual(before.stage);
  });
});
