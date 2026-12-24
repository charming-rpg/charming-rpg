// The GM's Turns and To hand on a laptop of 1366 by 768 and a screen of 1920
// by 1080 (see To hand in docs/page/gm-screen.md): the hit points bars of the
// turn order start in one column, whichever buttons a row has, and To hand is
// one short row on a tab where the chosen one's actions are not shown, with
// End turn where it is on the Map.
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

for (const [width, height] of [[1366, 768], [1920, 1080]]) {
  test(`Turns lines its bars up and To hand has no empty room, at ${width} by ${height}`, async ({ browser }) => {
    const gm = await signedIn(browser, "gm", { viewport: { width, height } });
    const id = await table(gm, "duel_traps", []);
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    await enter(gm, id);
    const hand = async () => gm.page.evaluate(() => {
      const h = document.querySelector(".to-hand").getBoundingClientRect();
      return { height: h.height, bottom: h.bottom };
    });
    await gmTab(gm, "Map");
    const onMap = await hand();
    await gmTab(gm, "Turns");
    const bars = await gm.page.locator(".turns-panel .order li .sheet-meter").evaluateAll((ns) => ns.map((n) => Math.round(n.getBoundingClientRect().left)));
    expect(bars.length, "a bar to each row").toBeGreaterThan(2);
    expect(new Set(bars).size, `the bars start at ${bars.join(", ")}`).toBe(1);
    const onTurns = await hand();
    expect(onTurns.height, "To hand is one short row on Turns").toBeLessThan(60);
    await gmTab(gm, "Chosen");
    const onChosen = await hand();
    expect(onChosen.height, "and on Chosen").toBeLessThan(60);
    // It stays at the window's foot, so End turn, bottom-anchored in it on
    // the Map, is where it was
    expect(onChosen.bottom).toBe(onMap.bottom);
    expect(onTurns.bottom).toBe(onMap.bottom);
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });
}

for (const [width, height] of [[1366, 768], [1920, 1080]]) {
  test(`End turn's own button stays in one place on every tab, chosen or not, through a round, at ${width} by ${height}`, async ({ browser }) => {
    // Three turns through every tab: some eighty steps, which a loaded
    // machine does not do in 30 seconds
    test.setTimeout(90000);
    const gm = await signedIn(browser, "gm", { viewport: { width, height } });
    const id = await table(gm, "duel_traps", []);
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    await enter(gm, id);
    const end = () => gm.page.locator(".to-hand").getByRole("button", { name: "End turn" });
    const box = async () => {
      const b = await end().boundingBox();
      return b && { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) };
    };
    const seen = [];
    const take = async (what) => {
      const b = await box();
      if (b) {
        seen.push({ what, ...b });
      }
    };
    for (let turn = 0; turn < 3; turn++) {
      for (const tab of ["Map", "Party", "Log", "Chosen"]) {
        await gmTab(gm, tab);
        await take(`${tab}, nothing chosen, turn ${turn}`);
      }
      // A creature chosen, from Turns
      await gmTab(gm, "Turns");
      await gm.page.locator(".turns-panel ol.order button.slot-name").nth(turn % 2).click();
      for (const tab of ["Map", "Party", "Log", "Chosen"]) {
        await gmTab(gm, tab);
        await take(`${tab}, chosen, turn ${turn}`);
      }
      await gmTab(gm, "Map");
      await end().click();
      if ((await api(gm, "GET", `/worlds/${id}`)).body.time_request) {
        await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      }
      await gm.page.keyboard.press("Escape");
    }
    expect(seen.length, "End turn was found").toBeGreaterThan(8);
    const first = seen[0];
    for (const b of seen) {
      expect(Math.abs(b.y - first.y), `${b.what}: ${JSON.stringify(b)} against ${JSON.stringify(first)}`).toBeLessThanOrEqual(1);
      expect(Math.abs(b.x - first.x), b.what).toBeLessThanOrEqual(1);
    }
    await gm.context.close();
  });
}
