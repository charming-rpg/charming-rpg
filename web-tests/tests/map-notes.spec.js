const { expect, test } = require("@playwright/test");
const { enter, settled, signedIn, table } = require("./helpers");

// A map's notes keep off each other where they can (see A mark's words in
// docs/page/maps.md): the Long Meadow of The Dinner Bell had "Thimble Green,
// home." over "The ford: difficult ground, two..." (b56-check, p-10).

test("the notes of the Long Meadow do not cover one another", async ({ browser }) => {
  test.setTimeout(120000);
  const gm = await signedIn(browser, "gm", { viewport: { width: 1440, height: 900 } });
  const id = await table(gm, "pipsqueak_bell", [], "pipsqueak");
  await enter(gm, id);
  await gm.page.locator("select").filter({ hasText: "The Long Meadow" }).first().selectOption({ label: "The Long Meadow" });
  await expect(gm.page.locator(".map-head")).toContainText("The Long Meadow");
  const papers = gm.page.locator(".map-note-paper");
  await expect(papers.first()).toBeVisible();
  // Their paper is fitted to the words a frame after they are drawn
  await settled(gm.page);
  const boxes = await papers.evaluateAll((all) => all.map((n) => {
    const b = n.getBoundingClientRect();
    return { text: n.parentNode.getAttribute("aria-label"), x0: b.x, y0: b.y, x1: b.right, y1: b.bottom };
  }));
  expect(boxes.length).toBeGreaterThan(2);
  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const [a, b] = [boxes[i], boxes[j]];
      const meet = a.x0 < b.x1 - 2 && b.x0 < a.x1 - 2 && a.y0 < b.y1 - 2 && b.y0 < a.y1 - 2;
      expect(meet, `"${a.text}" covers "${b.text}": ${JSON.stringify(boxes)}`).toBe(false);
    }
  }
  expect(gm.problems).toEqual([]);
  await gm.context.close();
});

// A map's picture in the workshop (Blocks and maps, Places and maps) names its areas and sites: the
// name of an area at the map's left edge was cut ("old workbench", "drain mouth" in the toolshed
// cellar), and names covered one another ("The sump passage" and "The mud").
test("a map picture's names stay on it, and off each other", async ({ browser }) => {
  const gm = await signedIn(browser, "gm", { viewport: { width: 1440, height: 900 } });
  const spots = await gm.page.evaluate(async () => {
    const { labelSpots } = await import("./mappictures.js");
    return labelSpots(
      [
        { x: 4, y: 100, wide: 80, high: 14 },
        { x: 396, y: 50, wide: 90, high: 14 },
        { x: 200, y: 60, wide: 100, high: 14 },
        { x: 210, y: 62, wide: 60, high: 14 },
        { x: 200, y: 200, wide: 500, high: 14 },
      ],
      400,
      300,
    );
  });
  // Whole on the picture, however near its edge the point is
  expect(spots[0].x).toBeGreaterThanOrEqual(40);
  expect(spots[1].x).toBeLessThanOrEqual(400 - 45);
  // The third and the fourth want the same place, so the fourth is moved a line
  expect(Math.abs(spots[3].y - spots[2].y)).toBeGreaterThanOrEqual(14);
  // One wider than the picture is centred on it
  expect(spots[4].x).toBe(200);
  expect(gm.problems).toEqual([]);
  await gm.context.close();
});
