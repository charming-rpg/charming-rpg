const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, play, signedIn, table } = require("./helpers");

// The workshop's own map, the world made to draw a design's maps in, holds
// still too: a Save in Add a trigger, a tool chosen or a ground chosen leaves
// the map's zoom and place as they were, and what the map says of itself, as
// Free move being on, comes over its top edge and moves nothing (see Drawing
// the map in docs/page/maps.md). A play-test of 2026-12-02 found the zoom jumping after
// each Save and the map moved down by each notice.

const SLACK = 2;

/** Where the map is: the view within its frame, the zoom, the frame's box
 * (the stage, which the map is drawn in) and how far the page has scrolled. */
async function look(page) {
  return page.evaluate(() => {
    const box = (n) => {
      const b = n.getBoundingClientRect();
      return [b.x, b.y, b.width, b.height].map(Math.round);
    };
    const pane = document.querySelector(".map-pane");
    return {
      view: pane.querySelector(".map-world").style.transform,
      zoom: pane.querySelector(".map-zoom").textContent,
      stage: box(pane.querySelector(".map-stage")),
      scrolled: Math.round(scrollY),
    };
  });
}

/** The map's zoom buttons which are in the window and have something else
 * over their middle, by their label. */
const covered = (page) =>
  page.evaluate(() =>
    [...document.querySelectorAll(".map-view-buttons button")]
      .filter((b) => {
        const r = b.getBoundingClientRect();
        return r.bottom <= innerHeight && r.right <= innerWidth && document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest("button") !== b;
      })
      .map((b) => b.getAttribute("aria-label") ?? b.textContent));

/** That the map has not moved, been panned, zoomed or scrolled to. */
function holdsStill(before, after, what) {
  const moved = after.stage.map((v, i) => v - before.stage[i]);
  expect(moved.every((d) => Math.abs(d) <= SLACK), `${what}: the map's frame moved by ${moved} (x, y, width, height)`).toBe(true);
  expect(after.view, `${what}: the map was panned or zoomed (${before.zoom}, then ${after.zoom})`).toBe(before.view);
  expect(after.scrolled, `${what}: the page scrolled`).toBe(before.scrolled);
}

test.describe("the workshop's own map holds still", () => {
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

  /** A copy of a scenario made as a design, opened to draw its maps. */
  async function drawing(scenario) {
    await firstScreen(gm);
    const { page } = gm;
    const name = `Held still ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: scenario });
    expect(made.status).toBe(201);
    await page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
    await page.reload();
    await page.getByRole("button", { name: "Draw the maps" }).click();
    await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
    await expect(page.locator(".map-ground")).toBeVisible();
    await page.waitForTimeout(800);
    return made.body.id;
  }

  const toolButton = (name) => gm.page.locator(".map-toolbar").getByRole("button", { name, exact: true });

  for (const view of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
    test(`each tool, a Save in Add a trigger and each ground leave the zoom and place, at ${view.width} by ${view.height}`, async () => {
      await gm.page.setViewportSize(view);
      const design = await drawing("duel_fen");
      const { page } = gm;
      try {
        const fitted = await look(page);
        // What the design's maps were opened with says, over the map's lower right
        // where the zoom buttons are, which it is kept off
        expect(await covered(page), "the zoom buttons under the card of what was said").toEqual([]);
        for (const tool of ["Walls", "Doors", "Land", "Areas", "Triggers", "Select"]) {
          await toolButton(tool).click();
          await page.waitForTimeout(400);
          holdsStill(fitted, await look(page), `${tool} chosen`);
          // Add a trigger, saved with the tool's options open
          const ground = await page.locator(".map-ground").boundingBox();
          await page.mouse.click(ground.x + ground.width * 0.5, ground.y + ground.height * 0.5, { button: "right" });
          const dialog = page.getByRole("dialog");
          await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
          await dialog.getByRole("textbox", { name: "Note" }).fill(`Held still: ${tool}`);
          await dialog.getByRole("button", { name: "Save" }).click();
          await expect(dialog).toBeHidden();
          await page.waitForTimeout(500);
          holdsStill(fitted, await look(page), `Save in Add a trigger with ${tool}`);
          if (tool === "Land") {
            // Each choice of the Land tool's options, the ground among them
            for (const select of await page.locator(".map-options select").all()) {
              for (const value of await select.locator("option").evaluateAll((os) => os.map((o) => o.value))) {
                await select.selectOption(value);
                await page.waitForTimeout(250);
                holdsStill(fitted, await look(page), `Land set to ${value}`);
              }
            }
          }
        }
      } finally {
        await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
      }
    });
  }

  // Saving the Maps dialog fitted the map again, as for another map, so the
  // zoom the GM had chosen went by itself as the dialog closed
  test("a Save in the Maps dialog leaves the zoom the GM chose, as the window changes size too, and a map made another size is fitted", async () => {
    const design = await drawing("duel_fen");
    const { page } = gm;
    try {
      await page.getByRole("button", { name: "Zoom in" }).click();
      await page.getByRole("button", { name: "Zoom in" }).click();
      await page.waitForTimeout(400);
      const chosen = await look(page);
      await toolButton("Maps").click();
      const dialog = page.getByRole("dialog");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();
      await page.waitForTimeout(600);
      holdsStill(chosen, await look(page), "Save in the Maps dialog");
      // And it stays chosen: the window changing size later does not fit the map again
      await page.setViewportSize({ width: 1250, height: 768 });
      await page.waitForTimeout(600);
      expect((await look(page)).view, "the zoom and place the GM chose, after the window changed size").toBe(chosen.view);
      await page.setViewportSize({ width: 1366, height: 768 });
      await page.waitForTimeout(400);
      // A map made wider is fitted, as its frame no longer holds it
      await toolButton("Maps").click();
      const columns = dialog.getByLabel("Columns");
      await columns.fill(String(Number(await columns.inputValue()) + 20));
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();
      await expect.poll(async () => (await look(page)).view).not.toBe(chosen.view);
    } finally {
      await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
    }
  });

  // Whether a design has a map is read by the workshop's module, which a
  // design just opened may not have yet: Draw the maps then said a design with
  // maps had none, and offered Add a place first
  test("Draw the maps, asked before the workshop's module has come, waits for it and does not say the design has no map", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const name = `Held module ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_fen" });
    expect(made.status).toBe(201);
    let release;
    const held = new Promise((resolve) => {
      release = resolve;
    });
    await page.route("**/workshop.wasm*", async (route) => {
      await held;
      await route.continue();
    });
    try {
      await page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
      await page.reload();
      await page.getByRole("button", { name: "Draw the maps" }).click();
      // Let the answer to a design without the module be given, if it is
      await page.waitForTimeout(1000);
      release();
      await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible({ timeout: 20000 });
      await expect(page.getByText("has no place with a map yet")).toHaveCount(0);
    } finally {
      release();
      await page.unroute("**/workshop.wasm*");
      await api(gm, "DELETE", `/designs/${made.body.id}?worlds=remove`);
    }
  });

  // The header's buttons were there before the design was read: Draw the maps
  // pressed then had no files to read, and said an error in place of making a
  // world
  test("Draw the maps cannot be pressed before the design is read, and then makes its world", async ({ browser }) => {
    // Its own model in the window, as a shared worker's requests are not seen
    const own = await signedIn(browser, "gm", { model: "window", viewport: { width: 1366, height: 768 } });
    const { page } = own;
    await firstScreen(own);
    const name = `Held design ${Date.now().toString(36)}`;
    const made = await api(own, "POST", "/designs", { name, system: "duel", from: "duel_fen" });
    expect(made.status).toBe(201);
    let release;
    const held = new Promise((resolve) => {
      release = resolve;
    });
    const isDesign = (url) => url.pathname.endsWith(`/designs/${made.body.id}`);
    await page.route(isDesign, async (route) => {
      if (route.request().method() === "GET") {
        await held;
      }
      await route.continue();
    });
    try {
      await page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
      await page.reload();
      const draw = page.getByRole("button", { name: "Draw the maps" });
      await expect(draw).toBeVisible();
      await expect(draw).toBeDisabled();
      await expect(page.getByRole("button", { name: "Play", exact: true })).toBeDisabled();
      release();
      await expect(draw).toBeEnabled();
      await draw.click();
      await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
      await expect(page.locator(".said.error")).toHaveCount(0);
    } finally {
      release();
      await page.unroute(isDesign);
      await api(own, "DELETE", `/designs/${made.body.id}?worlds=remove`);
      await own.context.close();
    }
  });

  // A tab chosen before the workshop's module had come was drawn without it:
  // the Places and maps form was made with no scenario block to write to
  test("Add a place, in a tab chosen before the workshop's module has come, writes its place", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const name = `Held places ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_fen" });
    expect(made.status).toBe(201);
    let release;
    const held = new Promise((resolve) => {
      release = resolve;
    });
    await page.route("**/workshop.wasm*", async (route) => {
      await held;
      await route.continue();
    });
    try {
      await page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
      await page.reload();
      await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
      await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
      await page.waitForTimeout(500);
      release();
      const view = page.locator(".pl-view");
      await view.getByLabel("Name").fill("Old well");
      await view.getByRole("button", { name: "Add a place" }).click();
      await expect(view.getByRole("button", { name: "Open Old well in the blocks" })).toBeVisible();
      await expect(page.getByText("no scenario block yet")).toHaveCount(0);
    } finally {
      release();
      await page.unroute("**/workshop.wasm*");
      await api(gm, "DELETE", `/designs/${made.body.id}?worlds=remove`);
    }
  });

  // The notice sat in the map's head, a row of its own, and so moved the
  // map down by its height as Free move was turned on, and up as it went
  test("Free move turned on says so over the map's top edge, and moves the map not at all", async () => {
    const design = await drawing("duel_fen");
    const { page } = gm;
    try {
      await expect(page.locator(".map-notice")).toBeHidden();
      const before = await look(page);
      await page.getByLabel("Free move").selectOption("true");
      const notice = page.locator(".map-notice");
      await expect(notice).toBeVisible();
      await page.waitForTimeout(400);
      holdsStill(before, await look(page), "Free move turned on");
      // Over the map, which is where it is read, and clicks go through it
      const [over, stage] = await Promise.all([notice.boundingBox(), page.locator(".map-stage").boundingBox()]);
      expect(over.y).toBeGreaterThanOrEqual(stage.y - SLACK);
      expect(over.y + over.height).toBeLessThanOrEqual(stage.y + stage.height);
      const hit = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest(".map-notice") !== null, [over.x + over.width / 2, over.y + over.height / 2]);
      expect(hit, "a click on the notice goes to the map").toBe(false);
      await page.getByLabel("Free move").selectOption("null");
      await expect(notice).toBeHidden();
      await page.waitForTimeout(400);
      holdsStill(before, await look(page), "Free move turned off");
    } finally {
      await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
    }
  });
});

// A GM's window of its own, the map's, says what was said over the map too,
// as the first window does (see What waits and what was said in PAGE.md)
test.describe("the map in a window of its own holds still", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("what a player did, said as Meanwhile, does not move the map", async () => {
    const id = await table(gm, "duel_square", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    const [popup] = await Promise.all([
      gm.context.waitForEvent("page"),
      gm.page.getByRole("button", { name: "Open Map in a window" }).click(),
    ]);
    await popup.setViewportSize({ width: 1366, height: 768 });
    await expect(popup.locator(".map-ground")).toBeVisible();
    await popup.waitForTimeout(800);
    const before = await look(popup);
    expect((await api(player, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} })).body.kind).toBe("accepted");
    await expect(popup.locator(".said")).toContainText(/Meanwhile: Red/);
    await popup.waitForTimeout(500);
    holdsStill(before, await look(popup), "the window, as Red jabbed");
    await popup.close();
  });
});
