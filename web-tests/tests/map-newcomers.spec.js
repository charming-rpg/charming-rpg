// A creature which comes into the party's sight off the part of the map the
// GM is shown is said at the frame's edge, with a button which brings it into
// view; the map does not move by itself (see Newcomers in docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, enter, play, settled, signedIn, table } = require("./helpers");

test("a creature newly in sight off the frame has a mark at the edge, which brings it into view", async ({ browser }) => {
  const gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
  const player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  const id = await table(gm, "duel_dark_cellars", [player]);
  const map = (await api(gm, "GET", `/worlds/${id}/maps`)).body.maps[0].id;
  const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
  const ogre = list.find((e) => e.name === "Ogre").id;
  await play(player, id, "Red");
  await enter(gm, id);
  await expect(gm.page.locator('.token[data-name="Red"]')).toBeVisible();
  await settled(gm.page);
  const at = (await api(gm, "GET", `/worlds/${id}/maps/${map}`)).body.tokens.find((t) => t.name === "Red").at;
  // The GM zooms in and looks elsewhere, so the party is off the frame
  const view = () => gm.page.evaluate(async () => {
    const { view } = await import("/mapstate.js");
    return { x: view.x, y: view.y, k: view.k };
  });
  await gm.page.evaluate(async () => {
    const { view } = await import("/mapstate.js");
    const { showView } = await import("/mapview.js");
    view.x -= 3000;
    view.adjusted = true;
    showView();
  });
  await expect(gm.page.locator(".map-newcomer")).toHaveCount(0);
  const before = await view();
  const placed = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", map, entity: ogre, at: { x: String(Number(at.x) + 1), y: String(at.y) } });
  expect(placed.status, JSON.stringify([at, placed.body])).toBeLessThan(300);
  const mark = gm.page.locator(".map-newcomer", { hasText: "Ogre" });
  await expect(mark).toBeVisible();
  await expect(mark).toHaveAttribute("title", /come into the party's sight/);
  // It is at the frame's edge, and the map has not moved by itself
  const [stage, box] = await Promise.all([gm.page.locator(".map-stage").boundingBox(), mark.boundingBox()]);
  expect(box.x >= stage.x && box.x + box.width <= stage.x + stage.width, "the mark is in the frame").toBe(true);
  expect(await view()).toEqual(before);
  await mark.click();
  await expect(mark).toHaveCount(0);
  const ring = await gm.page.locator('.token[data-name="Ogre"]').boundingBox();
  expect(ring.x >= stage.x && ring.x <= stage.x + stage.width, "the Ogre is in view").toBe(true);
  expect(gm.problems).toEqual([]);
  await gm.context.close();
  await player.context.close();
});

test("several newcomers at one corner do not lie over one another or over the card of what waits", async ({ browser }) => {
  const gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
  const player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  const id = await table(gm, "duel_dark_cellars", [player]);
  const map = (await api(gm, "GET", `/worlds/${id}/maps`)).body.maps[0].id;
  const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
  const [blue, ogre] = ["Blue", "Ogre"].map((n) => list.find((e) => e.name === n).id);
  // Blue, who stands with Red, is off the map, to come in with the Ogre
  expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "move", entity: blue, to: "off_map" })).status).toBeLessThan(300);
  await play(player, id, "Red");
  await enter(gm, id);
  await expect(gm.page.locator('.token[data-name="Red"]')).toBeVisible();
  await settled(gm.page);
  const at = (await api(gm, "GET", `/worlds/${id}/maps/${map}`)).body.tokens.find((t) => t.name === "Red").at;
  // The party is off the frame at its upper left, so the marks are at its lower right
  await gm.page.evaluate(async () => {
    const { view } = await import("/mapstate.js");
    const { showView } = await import("/mapview.js");
    view.x += 3000;
    view.y += 3000;
    view.adjusted = true;
    showView();
  });
  await gm.page.evaluate(() => {
    const { session, render } = window.charming;
    session.reminders = [{ id: 1, map: 1, at: { x: "1", y: "1" }, title: "Red reached the door.", note: "The wire is taut.", trigger: "door" }];
    render();
  });
  for (const [who, dx] of [[blue, 1], [ogre, 2]]) {
    const placed = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", map, entity: who, at: { x: String(Number(at.x) + dx), y: String(at.y) } });
    expect(placed.status, JSON.stringify(placed.body)).toBeLessThan(300);
  }
  await expect(gm.page.locator(".map-newcomer")).toHaveCount(2);
  const boxes = await gm.page.evaluate(() => {
    const r = (n) => { const b = n.getBoundingClientRect(); return { left: b.left, top: b.top, right: b.right, bottom: b.bottom }; };
    return { marks: [...document.querySelectorAll(".map-newcomer")].map(r), cards: [...document.querySelectorAll(".notices > *")].map(r), stage: r(document.querySelector(".map-stage")) };
  });
  const meets = (a, b) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  expect(meets(boxes.marks[0], boxes.marks[1]), `the marks lie over one another ${JSON.stringify(boxes)}`).toBe(false);
  for (const mark of boxes.marks) {
    expect(boxes.cards.some((c) => meets(mark, c)), "a mark lies over the card of what waits").toBe(false);
    expect(mark.top >= boxes.stage.top && mark.bottom <= boxes.stage.bottom, "a mark is in the frame").toBe(true);
  }
  await gm.context.close();
  await player.context.close();
});
