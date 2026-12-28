// A design's maps drawn on in the workshop, with no test world (see Drawing a
// design's maps in docs/page/gm-screen.md): the map tools Walls, Land, Areas
// and Light on a picture of the map in the Places and maps tab, each stroke
// written into the design's `map` block at once, with Undo, on a design with
// a party and on one with none.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("drawing a design's maps in the workshop", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** A new design on Duel, from `from` if given, on its Places and maps tab. */
  const design = async (from) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Drawn ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    if (from) {
      await workshop.getByLabel("Start from").selectOption({ label: from });
    }
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    return name;
  };

  const found = async (name) => (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
  const text = async (name) => Object.values((await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.files).join("\n");
  const removed = async (name) => {
    expect((await api(gm, "DELETE", `/designs/${(await found(name)).id}?worlds=remove`)).status).toBe(200);
  };

  /** Waits until what was drawn is written and the map read again. */
  const settled = async (panel) => {
    await expect(panel.locator(".said")).not.toContainText("Writing it into the design");
  };

  /** Presses on the drawing at a fraction of its width and height, and lets go. */
  const click = async (page, across, down) => {
    const box = await page.locator(".dd-surface").boundingBox();
    await page.mouse.click(box.x + box.width * across, box.y + box.height * down);
  };

  /** Drags across the drawing from one fraction to another. */
  const drag = async (page, from, to) => {
    const box = await page.locator(".dd-surface").boundingBox();
    await page.mouse.move(box.x + box.width * from[0], box.y + box.height * from[1]);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * to[0], box.y + box.height * to[1], { steps: 6 });
    await page.mouse.up();
  };

  test("a design with no party has walls, land, areas and light drawn on its map in the tab, each written at once, with Undo and no test world", async () => {
    const name = await design(null);
    const page = gm.page;
    // The whole drawing in view, as a click outside the window reaches nothing
    await page.setViewportSize({ width: 1440, height: 1500 });
    const view = page.locator(".pl-view");
    // No party yet, so a world could not be made of it: its one error
    await expect(page.getByLabel("Check")).toContainText("player");
    await view.getByLabel("Name").fill("The Cellar");
    await view.getByRole("button", { name: "Add a place" }).click();
    const item = view.getByRole("listitem").filter({ hasText: "The Cellar" });
    await item.getByRole("button", { name: "Open in the map tools" }).click();
    const panel = view.getByRole("region", { name: "Draw on The Cellar" });
    await expect(panel).toBeVisible();
    await expect(panel).toContainText("Click corners to draw");
    await expect(panel.locator(".dd-surface")).toBeVisible();
    const walls = async () => ((await text(name)).match(/\n\s+wall \{/g) ?? []).length;
    expect(await walls()).toBe(0);

    // Two corners, one wall, written into the design as it is drawn
    await click(page, 0.25, 0.4);
    await click(page, 0.55, 0.4);
    await expect.poll(walls).toBe(1);
    // Where it is: the first corner and the second, on the same row
    expect(await text(name)).toMatch(/points\s+= \[point\(5, 6\), point\(11, 6\)\]/);
    // No test world was made, and the page was not left
    expect((await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.worlds).toEqual([]);
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    // The run goes on from the second corner; Esc ends it
    await page.keyboard.press("Escape");
    await click(page, 0.55, 0.6);
    await click(page, 0.55, 0.9);
    await expect.poll(walls).toBe(2);

    // Undo takes the last wall back, in the design's text, and Redo puts it again
    await panel.getByRole("button", { name: "Undo" }).click();
    await expect.poll(walls).toBe(1);
    await expect(panel.locator(".said")).toContainText("Undone");
    await panel.getByRole("button", { name: "Redo" }).click();
    await expect.poll(walls).toBe(2);
    await expect(panel.locator(".said")).toContainText("Done again");
    // The wall is clicked twice in one place to take it away, as in a world
    await page.keyboard.press("Escape");
    await click(page, 0.55, 0.75);
    await click(page, 0.55, 0.75);
    await expect.poll(walls).toBe(1);

    // Land, by name and colour, dragged over cells
    await panel.getByRole("button", { name: "Land", exact: true }).click();
    await expect(panel).toContainText("Name the land, then drag over cells to paint it.");
    await panel.getByLabel("Land", { exact: true }).fill("Mud");
    await drag(page, [0.1, 0.1], [0.3, 0.1]);
    await expect.poll(async () => await text(name)).toMatch(/terrain "mud"/i);

    // An area, by its name, dragged as a box
    await panel.getByRole("button", { name: "Areas", exact: true }).click();
    await panel.getByLabel("Area", { exact: true }).fill("The stair");
    await panel.getByLabel("How").selectOption("box");
    await drag(page, [0.7, 0.2], [0.9, 0.4]);
    await expect.poll(async () => await text(name)).toMatch(/region "the_stair"/);
    await expect(panel.locator(".said")).not.toHaveClass(/error/);

    // The key says what the lines and colours of the picture mean: the land by
    // its name beside a swatch, and a GM-only area, as drawn
    await expect(panel.locator(".dd-key")).toContainText("Land: Mud");
    await expect(panel.locator(".dd-key .key-swatch")).toHaveCount(1);
    await panel.getByLabel("Area", { exact: true }).fill("The vault");
    await panel.getByLabel("GM only").check();
    await drag(page, [0.1, 0.5], [0.3, 0.7]);
    await expect.poll(async () => await text(name)).toMatch(/region "the_vault"/);
    await expect(panel.locator(".dd-key")).toContainText("Areas with a dashed edge are the GM's alone");
    // A wall which stops movement only is said apart from one which stops both
    await panel.getByRole("button", { name: "Walls", exact: true }).click();
    await panel.getByLabel("A wall stops").selectOption({ label: "Movement only" });
    await click(page, 0.1, 0.9);
    await click(page, 0.3, 0.9);
    await expect(panel.locator(".dd-key")).toContainText("Walls: solid stops movement and sight, dashed stops movement only");

    // Light, where nothing else gives any
    await panel.getByRole("button", { name: "Light", exact: true }).click();
    await panel.getByLabel("Ambient light").fill("4");
    await panel.getByRole("button", { name: "Set" }).click();
    await expect.poll(async () => await text(name)).toMatch(/ambient\s+= 4/);

    // What was drawn is in the files and the blocks, as any change of them
    await page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check")).toContainText("player");
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-draw.png` });
    await removed(name);
  });

  test("a trigger is added on a design's map in the tab with no test world, written into its map block, with Undo", async () => {
    const name = await design(null);
    const page = gm.page;
    const view = page.locator(".pl-view");
    await page.setViewportSize({ width: 1440, height: 1500 });
    await view.getByLabel("Name").fill("The Cellar");
    await view.getByRole("button", { name: "Add a place" }).click();
    const item = view.getByRole("listitem").filter({ hasText: "The Cellar" });
    await item.getByRole("button", { name: "Open in the map tools" }).click();
    const panel = view.getByRole("region", { name: "Draw on The Cellar" });
    await expect(panel.locator(".dd-surface")).toBeVisible();
    const triggers = async () => ((await text(name)).match(/\n\s+trigger "/g) ?? []).length;
    expect(await triggers()).toBe(0);
    await panel.getByRole("button", { name: "Triggers", exact: true }).click();
    await expect(panel).toContainText("add a trigger on them");
    await panel.getByLabel("How").selectOption("box");
    await drag(page, [0.2, 0.2], [0.35, 0.3]);
    const dialog = page.locator("dialog[open]");
    await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
    await expect(dialog.getByLabel("Where")).toHaveCount(0);
    // The form's own questions, its offers worked out from the design alone
    await expect(dialog.getByLabel("When")).toBeVisible();
    await expect(dialog.getByLabel("Who")).toBeVisible();
    await expect(dialog).toContainText("Only remind me");
    await dialog.getByLabel("Note").fill("Mind the gap");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toHaveCount(0);
    await expect.poll(triggers).toBe(1);
    expect(await text(name)).toContain("Mind the gap");
    await expect(panel.locator(".said")).not.toHaveClass(/error/);
    // No test world was made
    expect((await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.worlds).toEqual([]);
    // Undo takes it back, and Redo puts it again
    await panel.getByRole("button", { name: "Undo" }).click();
    await expect.poll(triggers).toBe(0);
    await panel.getByRole("button", { name: "Redo" }).click();
    await expect.poll(triggers).toBe(1);
    await removed(name);
  });

  test("a design with a party has its map drawn on in the tab, and Draw the maps still makes a test world", async () => {
    const name = await design("A copy of Duel Traps");
    const page = gm.page;
    const view = page.locator(".pl-view");
    await page.setViewportSize({ width: 1440, height: 1500 });
    const item = view.getByRole("listitem").filter({ hasText: "Trap Pit" });
    await item.getByRole("button", { name: "Open in the map tools" }).click();
    const panel = view.getByRole("region", { name: "Draw on Trap Pit" });
    await expect(panel.locator(".dd-surface")).toBeVisible();
    const before = ((await text(name)).match(/\n\s+wall \{/g) ?? []).length;
    await click(page, 0.3, 0.3);
    await click(page, 0.5, 0.3);
    await expect.poll(async () => ((await text(name)).match(/\n\s+wall \{/g) ?? []).length).toBe(before + 1);
    expect((await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.worlds).toEqual([]);
    // A door along a cell's side, written as an entity at the line it runs along, and taken up by a click on it
    const doors = async () => ((await text(name)).match(/at\s+= \[point\(/g) ?? []).length;
    const had = await doors();
    await panel.getByRole("button", { name: "Doors", exact: true }).click();
    await expect(panel).toContainText("Choose a door, then click beside a cell's side");
    await expect(panel.getByLabel("Door")).not.toHaveValue("");
    await click(page, 0.6, 0.6);
    await expect.poll(doors).toBe(had + 1);
    await settled(panel);
    // on the door itself
    const door = await page.locator(".dd-wall-hit[data-door]").first().boundingBox();
    await page.mouse.click(door.x + door.width / 2, door.y + door.height / 2);
    await expect.poll(doors).toBe(had);
    // Done drawing puts the panel away; the other way, in a test world, is still there
    await panel.getByRole("button", { name: "Done drawing" }).click();
    await expect(panel).toHaveCount(0);
    await expect(view.getByRole("button", { name: "Draw the maps" })).toBeVisible();
    await removed(name);
  });

  /** A new design copied from a scenario, `edit`ed in its one file, on its
   * Places and maps tab at a laptop's size, with the map of `place` open. */
  const marked = async (from, edit, place) => {
    const name = await design(from);
    const page = gm.page;
    await page.setViewportSize({ width: 1366, height: 768 });
    const { id } = await found(name);
    const read = (await api(gm, "GET", `/designs/${id}`)).body;
    const [path, was] = Object.entries(read.files).find(([, t]) => t.includes('map "pit"'));
    expect((await api(gm, "PUT", `/designs/${id}/files/${path}`, { text: edit(was), revision: read.revision })).status).toBe(200);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    const view = page.locator(".pl-view");
    await view.getByRole("listitem").filter({ hasText: place }).getByRole("button", { name: "Open in the map tools" }).click();
    const panel = view.getByRole("region", { name: `Draw on ${place}` });
    await expect(panel.locator(".dd-surface")).toBeVisible();
    return { name, page, panel };
  };

  /** What is said when each creature drawn is pointed at. */
  const titles = (panel) => panel.locator(".dd-creature title").allTextContents();

  test("the map in the tab shows the creatures of the encounters there and the triggers' cells, to read, as the design says them", async () => {
    const { name, page, panel } = await marked(
      "A copy of Duel Traps",
      (was) => `${was.replace("definition = definition.goblin", "definition = definition.goblin\n    at         = point(6, 4)")}
encounter "reserves" {
  label = "The reserves"
  place = entity.pit

  creature "more" {
    definition = definition.goblin
    at         = [point(6, 4), point(8, 2)]
  }

  creature "nowhere_yet" {
    definition = definition.goblin
  }
}

encounter "below" {
  label = "Below"
  place = entity.cellar

  creature "lurker" {
    definition = definition.goblin
    at         = point(3, 3)
  }
}
`,
      "Trap Pit",
    );
    // Those of the two encounters at this place with a point: not the one
    // with none yet, nor the cellar's
    await expect(panel.locator(".dd-creature")).toHaveCount(3);
    await expect.poll(async () => (await titles(panel)).join("; ")).toContain("Goblin 1 at 6, 4, in The ambush\nGoblin 1.1 at 6, 4, in The reserves");
    expect((await titles(panel)).join()).not.toContain("Below");
    await expect(panel.locator(".dd-creature").last()).toHaveAttribute("aria-label", "Goblin 1.2 at 8, 2, in The reserves");
    // The trap's cell, and its pin, each named
    await expect(panel.locator(".map-overlay-trigger")).toHaveCount(1);
    await expect(panel.locator(".map-overlay-trigger title")).toHaveText("Trigger: The tripwire");
    await expect(panel.locator(".map-trigger-pin title")).toHaveText("Trigger: The tripwire");
    await expect(panel.locator(".dd-marked")).toContainText("Point at one for its name");
    await page.locator(".dd-surface").scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-draw-marks-square.png` });

    // What they are called is not read again after a stroke
    // (counted as the page asks, as its requests may be a worker's)
    await page.evaluate(() => {
      const { link } = window.charming;
      const ask = link.ask;
      window.asked = [];
      link.ask = function (path, ...rest) {
        window.asked.push(path);
        return ask.call(this, path, ...rest);
      };
    });
    const asked = (end) => page.evaluate((e) => window.asked.filter((p) => p.endsWith(e)).length, end);

    // A click on a creature draws, paints and takes up as on the bare map
    const goblin = panel.locator(".dd-creature").last();
    await panel.getByRole("button", { name: "Land", exact: true }).click();
    await panel.getByLabel("Land", { exact: true }).fill("Mud");
    await goblin.click();
    await expect.poll(async () => await text(name)).toMatch(/terrain "mud"[^}]*point\(8, 2\)/i);
    await settled(panel);
    await panel.getByLabel("Rub out").check();
    await goblin.click();
    await expect.poll(async () => await text(name)).not.toMatch(/terrain "mud"[^}]*point\(8, 2\)/i);
    await settled(panel);
    const walls = async () => ((await text(name)).match(/\n\s+wall \{/g) ?? []).length;
    const had = await walls();
    await panel.getByRole("button", { name: "Walls", exact: true }).click();
    await goblin.click();
    await panel.locator(".dd-creature").nth(1).click();
    await expect.poll(walls).toBe(had + 1);
    await settled(panel);
    await page.keyboard.press("Escape");
    await panel.getByRole("button", { name: "Doors", exact: true }).click();
    await expect(panel.getByLabel("Door")).not.toHaveValue("");
    const doors = async () => ((await text(name)).match(/at\s+= \[point\(/g) ?? []).length;
    const before = await doors();
    const box = await goblin.boundingBox();
    await page.mouse.click(box.x + box.width * 0.9, box.y + box.height / 2);
    await expect.poll(doors).toBe(before + 1);
    await settled(panel);

    // A trigger added with the tab's tool shows at once, and Undo takes it off
    await panel.getByRole("button", { name: "Triggers", exact: true }).click();
    await goblin.click();
    const dialog = page.locator("dialog[open]");
    await dialog.getByLabel("Note").fill("Mind the gap");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(panel.locator(".map-trigger-pin")).toHaveCount(2);
    // What one mark covers is said too
    await expect.poll(async () => (await titles(panel)).join("; ")).toMatch(/Trigger: [^\n]*Mind the gap\nGoblin 1\.2 at 8, 2/);
    await panel.getByRole("button", { name: "Undo" }).click();
    await expect(panel.locator(".map-trigger-pin")).toHaveCount(1);
    await settled(panel);
    expect(await asked("/triggers"), "the triggers are, after each").toBeGreaterThan(4);
    expect(await asked("/encounters")).toBe(0);

    // An encounter changed in its tab shows as it is now
    await page.locator(".ws-tabs").getByRole("button", { name: "Encounters", exact: true }).click();
    const view = page.locator(".en-view");
    await view.getByRole("button", { name: "Build The ambush", exact: true }).click();
    const builder = view.getByRole("button", { name: "Builder", exact: true });
    if (await builder.isVisible()) {
      await builder.click();
    }
    await view.locator(".en-map .en-point").first().focus();
    await page.keyboard.press("ArrowRight");
    await expect.poll(async () => await text(name)).toContain("at         = point(7, 4)");
    const away = await asked("/encounters");
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    await expect.poll(async () => (await titles(panel)).join("; ")).toContain("Goblin 1 at 7, 4, in The ambush");
    await expect.poll(() => asked("/encounters"), "the names are read again as the tab is come back to").toBeGreaterThan(away);
    await removed(name);
  });

  test("a hex map in the tab shows the creatures and trigger cells there too", async () => {
    const { name, page, panel } = await marked(
      "A copy of Duel Hex",
      (was) => `${was.replace(
        "  wall {",
        `  region "sand" {
    label = "The soft sand"
    cells = [point(5, 3), point(6, 3)]
  }

  trigger "sinking" {
    label = "Sinking sand"
    where = region.sand
    on    = "enter"
    stop  = true
  }

  wall {`,
      )}
encounter "ambush" {
  label = "The ambush"
  place = entity.pit

  creature "goblin" {
    definition = definition.goblin
    at         = [point(5, 3), point(2, 4)]
  }
}
`,
      "Hex Pit",
    );
    await expect(panel.locator(".dd-creature")).toHaveCount(2);
    await expect(panel.locator(".map-overlay-trigger")).toHaveCount(2);
    await expect.poll(async () => (await titles(panel))[0]).toBe("Trigger: Sinking sand\nGoblin 1.1 at 5, 3, in The ambush");
    await page.locator(".dd-surface").scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-draw-marks-hex.png` });
    await removed(name);
  });
});
