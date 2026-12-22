const { expect, test } = require("@playwright/test");
const { api, enter, settled, signedIn, table } = require("./helpers");

// The GM's map on a laptop of 1366 by 768 was a letterbox, 390px tall out of a
// fight with a creature chosen, as the header, the tabs, the map's own rows
// and To hand's 150px took the height (the play-test of The Dinner Bell,
// 2026-12-16). On a short window the rows round it are tighter, and the
// map's frame ends flush above To hand. A larger window is as it was (see
// The map's frame in docs/page/gm-screen.md).

test.describe("The GM's map on a short window", () => {
  const sizes = [
    { width: 1366, height: 768, least: 435 },
    { width: 1920, height: 1080, least: 655 },
  ];

  for (const { width, height, least } of sizes) {
    test(`${width} by ${height}: the map is ${least}px or more, in a fight and out, with a creature chosen`, async ({ browser }) => {
      const gm = await signedIn(browser, "gm", { viewport: { width, height } });
      const id = await table(gm, "duel_traps", []);
      await enter(gm, id);
      await expect(gm.page.getByRole("tab", { name: "Map" })).toHaveAttribute("aria-selected", "true");
      await expect(gm.page.locator(".map-stage")).toBeVisible();
      await expect(gm.page.locator(".map-toolbar")).toBeVisible();
      await settled(gm.page);
      const measure = () =>
        gm.page.evaluate(() => {
          const box = (s) => document.querySelector(s)?.getBoundingClientRect();
          const tools = document.querySelector(".map-toolbar");
          const undo = [...document.querySelectorAll(".map-tool")].find((b) => b.textContent === "Undo");
          return {
            stage: box(".map-stage").height,
            bar: box(".map-bar").bottom,
            hand: box(".to-hand")?.top ?? null,
            // How far the page and the column of tools scroll, and whether
            // Undo, the last tool, is inside the column
            page: document.documentElement.scrollHeight - innerHeight,
            tools: tools.scrollHeight - tools.clientHeight,
            undo: undo.getBoundingClientRect().bottom <= tools.getBoundingClientRect().bottom + 1,
          };
        });
      // To hand is not there, as nothing is chosen and nothing waits: the
      // frame is as tall as it is with it, and the page does not scroll
      const none = await measure();
      expect(none.hand, "no To hand yet").toBeNull();
      expect(none.stage, "no strip: the map's height").toBeGreaterThanOrEqual(least);
      expect(none.page, "no strip: the page does not scroll").toBeLessThanOrEqual(0);
      expect(none.tools, "no strip: the tools do not scroll").toBeLessThanOrEqual(0);
      expect(none.undo, "no strip: Undo is in sight").toBe(true);
      await gm.page.locator('.token[data-name="Red"]').click();
      await expect(gm.page.locator(".to-hand")).toBeVisible();
      for (const what of ["out of a fight", "in a fight"]) {
        const m = await measure();
        expect(m.stage, `${what}: the map's height`).toBeGreaterThanOrEqual(least);
        expect(m.stage, `${what}: as tall as with no strip`).toBeCloseTo(none.stage, 0);
        // Its bar is above To hand, which covers neither (a pixel or two of room)
        expect(m.bar, `${what}: the map's bar is above To hand`).toBeLessThanOrEqual(m.hand);
        expect(m.page, `${what}: the page does not scroll`).toBeLessThanOrEqual(0);
        expect(m.tools, `${what}: the tools do not scroll`).toBeLessThanOrEqual(0);
        expect(m.undo, `${what}: Undo is in sight`).toBe(true);
        if (what === "out of a fight") {
          expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
          // The fight is on the page, and To hand says whose turn it is
          await expect(gm.page.locator(".to-hand-up")).toBeVisible();
          await settled(gm.page);
        }
      }
      expect(gm.problems).toEqual([]);
      await gm.context.close();
    });
  }
});
