// The card of what waits, on the Turns tab, where a request for time comes
// as the creatures last in the order give in and end the round (see What
// waits and what was said in PAGE.md). A play-test of the temple saw it at
// the bottom right, then at the top right over the Turns tab's rows (GM 34):
// the paragraphs of the prepared encounters at the tab's foot are as wide as
// the tab, so their boxes reached the bottom corner where no word of theirs
// was, and the encounters on other maps, folded away, were given boxes
// below their fold though not drawn. The card is kept off what is drawn,
// words and buttons, not off the empty end of a paragraph's line, nor off
// what is folded away.
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, settled, signedIn, table } = require("./helpers");

test.describe("the request for time on the Turns tab", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("two creatures giving in end the round, and the request is at the bottom right, over no words", async () => {
    // Duel Ambush's order: Blue, Goblin 2, Goblin, Troll, Red, Goblin 3
    const id = await table(gm, "duel_ambush", []);
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true, prepared: "ambush" })).status).toBe(200);
    const state = async () => (await api(gm, "GET", `/worlds/${id}`)).body;
    const upIs = async (who) => {
      for (let i = 0; i < 12; i++) {
        const { turns } = await state();
        if (turns.order[turns.current] === who) {
          return;
        }
        await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      }
      throw new Error(`${who}'s turn never came`);
    };
    await upIs("Troll");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    const page = gm.page;
    const givesIn = async (who) => {
      await page.getByRole("button", { name: `Surrender, ${who}`, exact: true }).click();
      await page.getByRole("dialog").getByRole("button", { name: "Surrender", exact: true }).click();
      await expect(page.getByRole("dialog")).toBeHidden();
    };
    await givesIn("Troll");
    await upIs("Goblin 3");
    await givesIn("Goblin 3");
    const card = page.locator(".notices");
    await expect(card).toContainText("Waiting for the GM: 1 round requested");

    // The window as high as puts the foot of the prepared encounters'
    // treasure, a line of words much narrower than the tab, under where the
    // card's bottom right corner is
    const line = page.locator(".turns-panel .prepared p").filter({ hasText: "the troll's lucky charm" }).first();
    const { bottom } = await line.evaluate((p) => p.getBoundingClientRect().toJSON());
    await page.setViewportSize({ width: 1366, height: Math.round(bottom + 60) });
    await settled(page);

    const measured = await page.evaluate(() => {
      const box = document.querySelector(".notices").getBoundingClientRect();
      const tab = document.querySelector(".gm-tab-body");
      // What is drawn: each button's box, and each line of words
      const drawn = [];
      for (const n of tab.querySelectorAll("button, input, select, textarea")) {
        drawn.push({ what: n.textContent.trim() || n.getAttribute("aria-label"), r: n.getBoundingClientRect() });
      }
      const walker = document.createTreeWalker(tab, NodeFilter.SHOW_TEXT);
      for (let t = walker.nextNode(); t; t = walker.nextNode()) {
        if (!t.textContent.trim()) {
          continue;
        }
        const range = document.createRange();
        range.selectNodeContents(t);
        for (const r of range.getClientRects()) {
          drawn.push({ what: t.textContent.trim().slice(0, 40), r });
        }
      }
      const under = drawn
        .filter(({ r }) => r.width > 0 && r.height > 0 && r.left < box.right && r.right > box.left && r.top < box.bottom && r.bottom > box.top)
        .map(({ what }) => what);
      // The paragraph's box itself reaches under the bottom right corner, as the play-test's did
      const corner = { left: innerWidth - box.width - 24, right: innerWidth - 8, top: innerHeight - box.height - 8, bottom: innerHeight - 8 };
      const boxes = [...tab.querySelectorAll(".prepared p")].map((p) => p.getBoundingClientRect()).filter((r) => r.left < corner.right && r.right > corner.left && r.top < corner.bottom && r.bottom > corner.top);
      return { right: innerWidth - box.right, bottom: innerHeight - box.bottom, top: box.top, under, boxes: boxes.length };
    });
    expect(measured.boxes, "the treasure's paragraph reaches into the bottom right corner, as the test means it to").toBeGreaterThan(0);
    expect(measured.under, "words or buttons under the card").toEqual([]);
    // At the bottom right, where it was before the round ended, not the top right
    expect(measured.bottom, `the card's foot is ${measured.bottom}px above the window's, its top at ${measured.top}`).toBeLessThan(40);
    expect(measured.right).toBeLessThan(40);

  });

  test("on a map with the encounters of others folded under it, the card is at the bottom right", async () => {
    // Duel Traps' ambush is in the pit: on the cellar, it is folded away
    // under On other maps, its notes two lines long, as the temple's were
    const id = await table(gm, "duel_traps", []);
    const page = gm.page;
    await page.setViewportSize({ width: 1366, height: 768 });
    await enter(gm, id);
    await expect(page.locator(".token").first()).toBeVisible();
    await gmTab(gm, "Map");
    await page.getByRole("combobox", { name: "Map", exact: true }).selectOption({ label: "The Cellar" });
    await expect(page.locator(".map-head h2")).toHaveText("The Cellar");
    await gmTab(gm, "Turns");
    const fold = page.locator(".turns-panel details.prepared-elsewhere");
    await expect(fold.locator("summary")).toHaveText("On other maps (1)");
    // Red and Blue jab, each asking for a round: the card of what waits
    const gmActs = (who, action) => api(gm, "POST", `/worlds/${id}/actions`, { action, inputs: {} }, { "Charming-Character": who });
    expect((await gmActs("red", "jab")).body.kind).toBe("accepted");
    expect((await gmActs("blue", "jab")).body.kind).toBe("accepted");
    const card = page.locator(".notices");
    await expect(card.locator(".waits")).toContainText("requested");

    // The window as high as puts what is folded under the fold's summary
    // where the card is, and nothing drawn
    const { bottom } = await fold.locator("summary").evaluate((n) => n.getBoundingClientRect().toJSON());
    const high = await card.evaluate((n) => n.getBoundingClientRect().height);
    await page.setViewportSize({ width: 1366, height: Math.round(bottom + high + 40) });
    await settled(page);

    const measured = await page.evaluate(() => {
      const box = document.querySelector(".notices").getBoundingClientRect();
      const meets = (r) => r.width > 0 && r.left < box.right && r.right > box.left && r.top < box.bottom && r.bottom > box.top;
      const tab = document.querySelector(".gm-tab-body");
      const inFold = (n) => n.closest("details.prepared-elsewhere > ul") != null;
      // The words of the folded notes, as the browser gives them when asked
      const words = [...tab.querySelectorAll("details.prepared-elsewhere > ul p")].flatMap((p) => {
        const range = document.createRange();
        range.selectNodeContents(p);
        return [...range.getClientRects()];
      });
      const drawn = [...tab.querySelectorAll("button, input, select, textarea")].filter((n) => !inFold(n));
      // Where the card would be at the bottom right
      const corner = { left: innerWidth - box.width - 24, right: innerWidth - 24, top: innerHeight - box.height - 8, bottom: innerHeight - 8 };
      const inCorner = (r) => r.width > 0 && r.left < corner.right && r.right > corner.left && r.top < corner.bottom && r.bottom > corner.top;
      return {
        folded: words.filter(inCorner).length,
        foldedAt: words.map((r) => [r.left, r.top, r.width, r.height].map(Math.round)),
        corner: Object.values(corner).map(Math.round),
        under: drawn.filter((n) => meets(n.getBoundingClientRect())).map((n) => n.textContent.trim()),
        bottom: Math.round(innerHeight - box.bottom),
        right: Math.round(innerWidth - box.right),
        top: Math.round(box.top),
      };
    });
    expect(measured.folded, `the folded notes' words, ${JSON.stringify(measured.foldedAt)}, are given boxes in the corner ${measured.corner}, as the test means them to`).toBeGreaterThan(0);
    expect(measured.under, "buttons under the card").toEqual([]);
    expect(measured.bottom, `the card's foot is ${measured.bottom}px above the window's, its top at ${measured.top}`).toBeLessThan(40);
    expect(measured.right).toBeLessThan(40);
  });
});
