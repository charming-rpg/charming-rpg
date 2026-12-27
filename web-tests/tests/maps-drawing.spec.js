// The GM's tools which draw a map: areas, sites, grounds, walls, fog and pictures
// (see docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, enter, passOn, play, signedIn, table } = require("./helpers");
const { KINDS, mapTable } = require("./map-table");

test.describe("drawing a map", () => {
  const { gm, player, read, position, tokenOn, middle, spot, drag, seated, atTheTable, toolButton } = mapTable();

  for (const kind of KINDS) {
    test(`${kind}: a door shuts the way, and an action opens it for everyone`, async () => {
      const w = await atTheTable(kind);
      const gate = player.page.locator('.barrier-knob[data-name="Gate"]');
      await expect(gate).toBeVisible();
      await expect(gate).not.toHaveClass(/barrier-open/);
      await gate.click();
      await expect(player.page.locator(".map-chosen h3")).toHaveText("Gate");
      await player.page.locator(".map-chosen").getByRole("button", { name: "Open Gate" }).click();
      await expect(gate).toHaveClass(/barrier-open/);
      await expect(gm.page.locator('.barrier-knob[data-name="Gate"]')).toHaveClass(/barrier-open/);
      await expect(player.page.locator(".view-panel.log")).toContainText("Red opens Gate.");
      const read_ = await read(w);
      expect(read_.barriers[0].stops).toEqual([]);
    });

    test(`${kind}: a barred gate is drawn locked, for the GM and a player, and not once open`, async () => {
      const w = await atTheTable(kind);
      const gate = (page) => page.locator('.barrier-knob[data-name="Gate"]');
      await expect(gate(player.page)).not.toHaveClass(/barrier-locked/);
      await expect(gate(player.page).locator(".barrier-lock")).toHaveCount(0);
      const barred = (value) =>
        api(gm, "POST", `/worlds/${w.id}/edits`, {
          kind: "set",
          entity: w.entity("Gate"),
          attribute: "BARRED",
          value: { kind: "bool", value },
        });
      await barred(true);
      for (const who of [gm, player]) {
        await expect(gate(who.page)).toHaveClass(/barrier-locked/);
        await expect(gate(who.page)).toHaveAttribute("aria-label", "Gate, locked");
        await expect(gate(who.page).locator(".barrier-lock")).toHaveCount(2);
      }
      await expect(player.page.locator(".barrier.barrier-locked").first()).toBeAttached();
      await barred(false);
      await expect(gate(player.page)).not.toHaveClass(/barrier-locked/);
      await expect(gate(player.page)).toHaveAttribute("aria-label", "Gate, shut");
    });

    test(`${kind}: the GM draws a wall, and takes it away`, async () => {
      const w = await atTheTable(kind);
      const count = (await read(w)).walls.length;
      await toolButton(gm, "Walls").click();
      const hits = gm.page.locator(".wall-hit");
      const drawn = await hits.count();
      const a = await spot(gm, 0.2, 0.7);
      const b = await spot(gm, 0.4, 0.7);
      await gm.page.mouse.click(a.x, a.y);
      await gm.page.mouse.click(b.x, b.y);
      await expect.poll(async () => (await read(w)).walls.length).toBe(count + (kind === "hex" ? 2 : 1));
      await gm.page.keyboard.press("Escape");
      await expect.poll(() => player.page.locator(".wall").count()).toBeGreaterThan(count);
      // The API answers before the GM's own page has drawn what it said.
      await expect(hits).toHaveCount(drawn + (kind === "hex" ? 2 : 1));
      // A wall can start on another, so it is clicked twice in one place
      // to remove it, but for a hex map's side, where there is no run
      const wall = hits.last();
      const box = await wall.boundingBox();
      const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
      await gm.page.mouse.click(at.x, at.y);
      if (kind !== "hex") {
        await expect(gm.page.locator(".map-status")).toContainText("here again to remove the wall");
        expect((await read(w)).walls.length).toBe(count + 1);
        await gm.page.mouse.click(at.x, at.y);
      }
      await expect.poll(async () => (await read(w)).walls.length).toBe(count + (kind === "hex" ? 1 : 0));
      await toolButton(gm, "Select").click();
    });

    if (kind !== "hex") {
      test(`${kind}: a wall started on another, at a T, is a new wall, and takes nothing away`, async () => {
        const w = await atTheTable(kind);
        const count = (await read(w)).walls.length;
        await toolButton(gm, "Walls").click();
        const hits = gm.page.locator(".wall-hit");
        const drawn = await hits.count();
        const a = await spot(gm, 0.1, 0.7);
        const b = await spot(gm, 0.6, 0.7);
        await gm.page.mouse.click(a.x, a.y);
        await gm.page.mouse.click(b.x, b.y);
        await gm.page.keyboard.press("Escape");
        await expect(hits).toHaveCount(drawn + 1);
        const first = (await read(w)).walls.at(-1);
        // A corner of the grid along it, not at its ends, as the crypt's
        // inner wall starts on its outer one
        const corner = await hits.last().evaluate((line) => {
          const [x1, y1, x2, y2] = ["x1", "y1", "x2", "y2"].map((n) => Number(line.getAttribute(n)));
          const x = Math.ceil((Math.min(x1, x2) + 1) / 48) * 48;
          const y = y1 + ((y2 - y1) * (x - x1)) / (x2 - x1);
          const m = line.getScreenCTM();
          return { x: m.a * x + m.c * y + m.e, y: m.b * x + m.d * y + m.f };
        });
        await gm.page.mouse.click(corner.x, corner.y);
        const c = await spot(gm, 0.3, 0.2);
        await gm.page.mouse.click(corner.x, c.y);
        await gm.page.keyboard.press("Escape");
        await expect.poll(async () => (await read(w)).walls.length).toBe(count + 2);
        expect((await read(w)).walls).toContainEqual(first);
        await toolButton(gm, "Select").click();
      });
    }

    test(`${kind}: an edit which leaves walls and doors alone does not draw them again`, async () => {
      await atTheTable(kind);
      // A door keeps the keyboard's focus only if it stays the same element.
      const gate = await gm.page.locator('.barrier-knob[data-name="Gate"]').elementHandle();
      const before = await gm.page.locator(".map-ground").evaluate((c) => c.toDataURL());
      await toolButton(gm, "Land").click();
      await gm.page.getByLabel("Land").fill("mud");
      await drag(gm, await spot(gm, 0.2, 0.7), await spot(gm, 0.4, 0.75));
      await expect.poll(() => gm.page.locator(".map-ground").evaluate((c) => c.toDataURL())).not.toEqual(before);
      expect(await gate.evaluate((node) => node.isConnected)).toBe(true);
      await toolButton(gm, "Select").click();
    });

    test(`${kind}: the GM paints land and marks an area`, async () => {
      const w = await atTheTable(kind);
      const before = await gm.page.locator(".map-ground").evaluate((c) => c.toDataURL());
      await toolButton(gm, "Land").click();
      await gm.page.getByLabel("Land").fill("mud");
      const a = await spot(gm, 0.2, 0.7);
      const b = await spot(gm, 0.4, 0.75);
      await drag(gm, a, b);
      await expect.poll(async () => (await read(w)).terrain[0]?.cells?.length ?? 0).toBeGreaterThan(1);
      await expect.poll(() => gm.page.locator(".map-ground").evaluate((c) => c.toDataURL())).not.toEqual(before);

      await toolButton(gm, "Areas").click();
      await gm.page.getByLabel("Area", { exact: true }).fill("Crypt");
      await gm.page.getByLabel("GM only").check();
      await drag(gm, b, a);
      await expect.poll(async () => (await read(w)).regions.length).toBe(1);
      await expect(gm.page.locator(".map-region-name")).toHaveText("Crypt");
      const seen = await api(player, "GET", `/worlds/${w.id}/maps/${w.map}`);
      expect(JSON.stringify(seen.body)).not.toContain("Crypt");
      await gm.page.getByRole("button", { name: "Remove area" }).click();
      await expect.poll(async () => (await read(w)).regions.length).toBe(0);
      await toolButton(gm, "Select").click();
    });
  }

  test("an area's name is at its middle, sized to it, and kept off an area inside it", async () => {
    const w = await atTheTable("square");
    const { columns, rows } = (await read(w)).grid;
    const [wide, high] = [Number(columns), Number(rows)];
    // A square of the whole map but its edge, and a well in its middle
    const cells = (xs, ys) => xs.flatMap((x) => ys.map((y) => ({ x: String(x), y: String(y) })));
    const span = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => from + i);
    const middle = Math.floor(high / 2);
    const left = Math.floor(wide / 2) - 1;
    const region = (name, label, at) =>
      api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "region", map: w.map, name, label, visible: true, cells: at });
    expect((await region("square", "The market square", cells(span(1, wide - 2), span(1, high - 2)))).status).toBe(200);
    expect((await region("well", "The well", cells([left, left + 1], [middle]))).status).toBe(200);
    await toolButton(gm, "Overlay").click();
    await gm.page.getByLabel("Regions").check();
    const square = gm.page.locator(".map-overlay-name", { hasText: "The market square" });
    const well = gm.page.locator(".map-overlay-name", { hasText: "The well" });
    await expect(square).toBeVisible();
    await expect(well).toBeVisible();
    const a = await square.boundingBox();
    const b = await well.boundingBox();
    const apart = a.y + a.height <= b.y || b.y + b.height <= a.y || a.x + a.width <= b.x || b.x + b.width <= a.x;
    expect(apart, "the square's name off the well's").toBe(true);
    // The well's at its middle, a cell from the middle of the map
    const map = await gm.page.locator(".map-ground").boundingBox();
    const cell = map.width / wide;
    expect(Math.abs(b.x + b.width / 2 - (map.x + (left + 1) * cell))).toBeLessThan(cell * 0.2);
    expect(Math.abs(b.y + b.height / 2 - (map.y + (middle + 0.5) * cell))).toBeLessThan(cell * 0.3);
    // The square's on the square, a third of a cell high or more
    expect(a.y).toBeGreaterThan(map.y + cell);
    expect(a.height).toBeGreaterThan(cell * 0.3);

    // A door with its mark and note on it: its name is kept off both
    expect(wide).toBeGreaterThanOrEqual(8);
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "region", map: w.map, name: "square", remove: true })).status).toBe(200);
    expect((await region("door", "The temple door", cells([1, 2], [middle]))).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "layer", map: w.map, name: "plan", add: { label: "Plan" } })).status).toBe(200);
    const marked = await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "mark", map: w.map, layer: "plan", add: { at: { x: "1", y: String(middle) }, text: "Up the steps", icon: "door" },
    });
    expect(marked.status).toBe(200);
    const door = gm.page.locator(".map-overlay-name", { hasText: "The temple door" });
    const note = gm.page.locator(".map-note").filter({ hasText: "Up the steps" }).locator(".map-note-paper");
    await expect(door).toBeVisible();
    await expect(note).toBeVisible();
    const mark = gm.page.locator(".map-mark-door circle").last();
    const named = await door.boundingBox();
    for (const [what, box] of [["the mark", await mark.boundingBox()], ["its note", await note.boundingBox()]]) {
      const off = named.y + named.height <= box.y || box.y + box.height <= named.y || named.x + named.width <= box.x || box.x + box.width <= named.x;
      expect(off, `the door's name off ${what}`).toBe(true);
    }

    // A region written as a circle, not as cells, is shaded and named by
    // the cells whose middle is in it
    const scale = (await read(w)).grid.scale;
    const shades = await gm.page.locator(".map-overlay-region").count();
    await gm.page.evaluate(([x, y, radius]) => {
      const { session, render } = window.charming;
      // As the page has it from the server, its points as pairs
      const area = { kind: "circle", centre: [String(x), String(y)], radius: String(radius) };
      session.overlay.regions.push({ name: "fire", label: "Round the fire", visible: true, area });
      render();
    }, [wide - 2, middle, scale]);
    await expect(gm.page.locator(".map-overlay-name", { hasText: "Round the fire" })).toBeVisible();
    // The cell and the four beside it
    await expect(gm.page.locator(".map-overlay-region")).toHaveCount(shades + 5);
    await gm.page.getByLabel("Regions").uncheck();
    await toolButton(gm, "Select").click();
  });

  test("an area has a label players read, shown whole on the map at its edge", async () => {
    const w = await atTheTable("square");
    await toolButton(gm, "Areas").click();
    // Only the label is asked for; the key is made from it
    await expect(gm.page.getByLabel("Label", { exact: true })).toHaveCount(0);
    await gm.page.getByLabel("Area", { exact: true }).fill("The far wall");
    // One cell wide, on the map's last column
    await drag(gm, await spot(gm, 0.97, 0.3), await spot(gm, 0.97, 0.6));
    await expect.poll(async () => (await read(w)).regions[0]?.label).toBe("The far wall");
    expect((await read(w)).regions[0].name).toBe("the_far_wall");
    const name = gm.page.locator(".map-region-name");
    await expect(name).toHaveText("The far wall");
    // Within the map, so none of it is cut off
    const map = await gm.page.locator(".map-ground").boundingBox();
    const box = await name.boundingBox();
    expect(box.x + box.width).toBeLessThanOrEqual(map.x + map.width + 1);
    expect(box.x).toBeGreaterThanOrEqual(map.x - 1);
    // Painted again under the same label, it is the same area
    await drag(gm, await spot(gm, 0.97, 0.7), await spot(gm, 0.97, 0.8));
    await expect.poll(async () => (await read(w)).regions[0]?.cells.length).toBeGreaterThan(2);
    expect((await read(w)).regions).toHaveLength(1);
    expect((await read(w)).regions[0].label).toBe("The far wall");
    // Another label which makes the same key is keyed apart on the map
    await gm.page.getByLabel("Area", { exact: true }).fill("The far wall!");
    await drag(gm, await spot(gm, 0.97, 0.1), await spot(gm, 0.97, 0.2));
    await expect.poll(async () => (await read(w)).regions.map((r) => r.name).sort()).toEqual(["the_far_wall", "the_far_wall_2"]);
    await gm.page.getByRole("button", { name: "Remove area" }).click();
    await expect.poll(async () => (await read(w)).regions.length).toBe(1);
    await gm.page.getByLabel("Area", { exact: true }).fill("The far wall");
    await gm.page.getByRole("button", { name: "Remove area" }).click();
    await expect.poll(async () => (await read(w)).regions.length).toBe(0);
    await toolButton(gm, "Select").click();
  });

  test("an area is painted, taken away and undone as fast as the GM is, before the page has read the map again", async () => {
    const w = await atTheTable("square");
    await toolButton(gm, "Areas").click();
    await gm.page.getByLabel("Area", { exact: true }).fill("The far wall");
    // The page hears late of what it changed, as over a slow connection
    const maps = new RegExp(`/worlds/${w.id}/maps/${w.map}(\\?|$)`);
    await gm.page.route(maps, async (route) => {
      await new Promise((done) => setTimeout(done, 600));
      await route.continue();
    });
    // Which strokes the area holds: the upper, the lower
    const strokes = async () => {
      const rows = ((await read(w)).regions.find((r) => r.name === "the_far_wall")?.cells ?? []).map((c) => Number(c.y));
      return [rows.some((y) => y < 4), rows.some((y) => y > 4)];
    };
    const lower = async () => drag(gm, await spot(gm, 0.97, 0.7), await spot(gm, 0.97, 0.8));
    // The second stroke adds to the first, which the page has not heard of
    await drag(gm, await spot(gm, 0.97, 0.3), await spot(gm, 0.97, 0.4));
    await lower();
    await expect.poll(strokes).toEqual([true, true]);
    // Undo takes back the second alone
    await toolButton(gm, "Undo").click();
    await expect.poll(strokes).toEqual([true, false]);
    await lower();
    await expect.poll(strokes).toEqual([true, true]);
    await gm.page.getByRole("button", { name: "Remove area" }).click();
    await expect.poll(strokes).toEqual([false, false]);
    // A new area is there to take away as soon as it is painted
    await gm.page.getByLabel("Area", { exact: true }).fill("The near wall");
    await lower();
    await gm.page.getByRole("button", { name: "Remove area" }).click();
    await expect(gm.page.locator(".map-status")).not.toContainText("Give the name of an area");
    await expect.poll(async () => (await read(w)).regions.length).toBe(0);
    // What is still late is waited for, or it would answer in the next test
    await gm.page.unrouteAll({ behavior: "wait" });
    await toolButton(gm, "Select").click();
  });

  test("the GM puts a site on the map, and a player goes in by it and comes out on the same cell", async () => {
    const w = await atTheTable("traps");
    await toolButton(gm, "Sites").click();
    // Red stands on 1, 1 of a 12 by 8 pit: a site under Red
    await gm.page.mouse.click(...Object.values(await spot(gm, 1.5 / 12, 1.5 / 8)));
    const form = gm.page.getByRole("dialog");
    await expect(form.getByRole("heading", { name: "Add a site" })).toBeVisible();
    await form.getByLabel("Leads to").selectOption({ label: "The Cellar" });
    await form.getByLabel("Icon").selectOption("cave");
    await form.getByLabel("Label").fill("Cellar stair");
    await form.getByRole("button", { name: "Save" }).click();
    await expect(form).toBeHidden();
    await expect.poll(async () => (await read(w)).sites?.[0]?.name).toBe("cellar_stair");
    expect((await read(w)).sites[0].icon).toBe("cave");
    // Drawn for both, with its label, as the pit has no fog
    await expect(gm.page.locator('.map-site[data-site="cellar_stair"] .map-site-name')).toHaveText("Cellar stair");
    await expect(player.page.locator('.map-site[data-site="cellar_stair"] .map-site-name')).toHaveText("Cellar stair");

    // Red's player goes in, and the map follows Red down
    await player.page.getByRole("button", { name: "Go in: Cellar stair" }).click();
    await expect(player.page.locator(".map-head h2")).toHaveText("The Cellar");
    const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    const down = (await api(gm, "GET", `/worlds/${w.id}/maps/${cellar.id}`)).body;
    expect(down.tokens.find((t) => t.name === "Red").at).toEqual({ x: "2", y: "2" });
    // The way out is marked, and Come out is offered only on it: elsewhere
    // the bar says where to stand
    await expect(player.page.locator(".map-way-out")).toHaveCount(1);
    // It says where it leads
    await expect(player.page.locator(".map-way-out-name")).toHaveText("To Trap Pit");
    const place = (x, y) => api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Red"), map: cellar.id, at: { x: String(x), y: String(y) } });
    await place(4, 4);
    await expect(player.page.locator(".map-come-out-hint")).toHaveText("To come out to Trap Pit, stand on the way out, marked ⇱.");
    await expect(player.page.getByRole("button", { name: "Come out to Trap Pit" })).toHaveCount(0);
    await place(2, 2);
    // And comes out where the stair is
    await player.page.getByRole("button", { name: "Come out to Trap Pit" }).click();
    await expect(player.page.locator(".map-head h2")).toHaveText("Trap Pit");
    expect(await position(w, "Red")).toEqual({ x: "1", y: "1" });

    // Blue joins Red on the stair: the player's own Red is drawn on top,
    // so it is what the count shows and what a press takes
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "1", y: "1" } });
    await expect(player.page.locator(".map-parties text")).toHaveText("2");
    const drawn = () => player.page.locator(".map-tokens > .token").evaluateAll((nodes) => nodes.map((n) => n.dataset.name).filter((n) => n === "Red" || n === "Blue"));
    await expect.poll(drawn).toEqual(["Blue", "Red"]);

    // A route whose action counts time says it in the game's words
    const words = await player.page.evaluate(async () => {
      const { session } = await import("./app.js");
      const { timeWords } = await import("./mapmoving.js");
      const had = session.summary.time;
      session.summary.time = { unit: "round", larger: [{ unit: "minute", of: 10 }, { unit: "hour", of: 600 }] };
      const said = [timeWords(2100), timeWords(600), timeWords(7)];
      session.summary.time = had;
      return said;
    });
    expect(words).toEqual(["3 hours and 30 minutes", "1 hour", "7 rounds"]);

    // One Undo takes the GM's site away
    await toolButton(gm, "Undo").click();
    await expect.poll(async () => (await read(w)).sites ?? []).toEqual([]);
    await toolButton(gm, "Select").click();
  });

  test("the GM's Come out takes everyone ticked in The world, though they stand apart, as Go in takes the stack", async () => {
    const w = await atTheTable("traps");
    await toolButton(gm, "Sites").click();
    await gm.page.mouse.click(...Object.values(await spot(gm, 1.5 / 12, 1.5 / 8)));
    const form = gm.page.getByRole("dialog");
    await form.getByLabel("Leads to").selectOption({ label: "The Cellar" });
    await form.getByLabel("Label").fill("Cellar stair");
    await form.getByRole("button", { name: "Save" }).click();
    await expect.poll(async () => (await read(w)).sites?.[0]?.name).toBe("cellar_stair");
    await toolButton(gm, "Select").click();
    // Red goes down; Blue is put in the cellar too, on a cell of its own
    await player.page.getByRole("button", { name: "Go in: Cellar stair" }).click();
    await expect(player.page.locator(".map-head h2")).toHaveText("The Cellar");
    const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), map: cellar.id, at: { x: "5", y: "5" } });
    expect((await read(w)).tokens.map((t) => t.name)).not.toContain("Blue");
    await gm.page.locator(".map-head select").first().selectOption({ label: "The Cellar" });
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    // Red chosen, Blue ticked, as in The world's list
    await tokenOn(gm, "Red").click();
    await gm.page.evaluate(async (blue) => {
      const { session } = await import("./app.js");
      session.selected.add(blue);
    }, w.entity("Blue"));
    await gm.page.getByRole("button", { name: "Come out to Trap Pit" }).click();
    // Both are out, not only the one chosen
    await expect.poll(async () => (await read(w)).tokens.map((t) => t.name)).toEqual(expect.arrayContaining(["Blue", "Red"]));
  });

  test("the GM chooses tile sets, paints grounds and draws walls with a look, which a player sees", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const ground = () => page.locator(".map-ground").evaluate((c) => c.toDataURL());
    // The ground is drawn again as each picture comes, so wait for it to stop
    const settled = async () => {
      await expect.poll(async () => {
        const was = await ground();
        await page.waitForTimeout(400);
        return was === (await ground());
      }).toBe(true);
    };
    await toolButton(gm, "Maps").click();
    const dialog = page.getByRole("dialog");
    // A set ticked stays where it is, under the pointer, not moved to the top
    const sets = () => dialog.locator(".map-tileset label").allTextContents();
    await expect(dialog.getByRole("checkbox", { name: "Plains" })).toBeVisible();
    await expect(dialog.getByRole("checkbox", { name: "Buildings" })).toBeVisible();
    const listed = await sets();
    await dialog.getByRole("checkbox", { name: "Plains" }).check();
    expect(await sets()).toEqual(listed);
    await dialog.getByRole("checkbox", { name: "Buildings" }).check();
    expect(await sets()).toEqual(listed);
    expect((await dialog.locator(".map-tileset .hint").allTextContents()).sort()).toEqual(["drawn 2nd", "drawn first, lowest"]);
    await dialog.getByRole("combobox", { name: "Base ground" }).selectOption({ label: "Grass" });
    await dialog.getByRole("combobox", { name: "Walls' look" }).selectOption("stone");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect.poll(async () => (await read(w)).tilesets).toEqual(["plains", "buildings"]);
    expect((await read(w)).base).toBe("grass");
    expect((await read(w)).wall_look).toBe("stone");
    await settled();
    // The walls the map has are drawn with the look. A straight line's box
    // has no width, so Playwright would call it hidden: it is counted
    await expect(page.locator(".map-edges .wall-look")).not.toHaveCount(0);

    const before = await ground();
    await toolButton(gm, "Land").click();
    await expect(page.locator(".map-status")).toContainText("Name the land");
    await page.getByLabel("Paint", { exact: true }).selectOption("ground");
    // A ground is chosen, not named
    await expect(page.locator(".map-status")).toContainText("Choose a ground");
    // And how to, a guide of its own
    await expect(page.getByRole("link", { name: "How to paint maps" })).toHaveAttribute("href", "help/maps");
    await page.getByLabel("Ground", { exact: true }).selectOption({ label: "Cobbles" });
    // Its picture says what it is, by a label
    await expect(page.getByRole("img", { name: "Picture of Cobbles" })).toBeVisible();
    await drag(gm, await spot(gm, 0.2, 0.7), await spot(gm, 0.5, 0.7));
    await expect.poll(async () => (await read(w)).grounds?.[0]?.cells?.length ?? 0).toBeGreaterThan(1);
    expect((await read(w)).grounds[0].name).toBe("cobbles");
    await expect.poll(ground).not.toEqual(before);
    await settled();
    const cobbles = (await read(w)).grounds[0].cells;

    // Each ground's mask is kept: the grid shown and hidden draws the
    // ground again, the same, but works out no mask again, reading no
    // picture back, which took a second each time on the temple's fen
    const shown = await ground();
    await page.evaluate(() => {
      window.readBack = 0;
      const read = CanvasRenderingContext2D.prototype.getImageData;
      CanvasRenderingContext2D.prototype.getImageData = function (...args) {
        window.readBack += 1;
        return read.apply(this, args);
      };
    });
    await page.getByRole("button", { name: "Grid", exact: true }).click();
    await page.getByRole("button", { name: "Grid", exact: true }).click();
    expect(await page.evaluate(() => window.readBack)).toBe(0);
    expect(await ground()).toEqual(shown);

    // Painting another takes cobbles off what it covers, and Undo puts them back
    await page.getByLabel("Ground", { exact: true }).selectOption({ label: "Floorboards" });
    await drag(gm, await spot(gm, 0.3, 0.7), await spot(gm, 0.3, 0.9));
    await expect.poll(async () => (await read(w)).grounds.length).toBe(2);
    await settled();
    await toolButton(gm, "Undo").click();
    await expect.poll(async () => (await read(w)).grounds.length).toBe(1);
    const sorted = (cells) => cells.map(String).sort();
    expect(sorted((await read(w)).grounds[0].cells)).toEqual(sorted(cobbles));
    await settled();
    // The tool keeps its choice, so it is left as the other tests find it
    await page.getByLabel("Paint", { exact: true }).selectOption("terrain");

    await toolButton(gm, "Walls").click();
    await page.getByLabel("Look", { exact: true }).selectOption("timber");
    await page.mouse.click(...Object.values(await spot(gm, 0.25, 0.25)));
    await page.mouse.click(...Object.values(await spot(gm, 0.25, 0.5)));
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await read(w)).walls.some((wall) => wall.look === "timber")).toBe(true);
    await toolButton(gm, "Select").click();

    // The player is sent the grounds, and draws them and the walls' looks
    const seen = (await api(player, "GET", `/worlds/${w.id}/maps/${w.map}`)).body;
    expect(seen.grounds.map((g) => g.name)).toEqual(["cobbles"]);
    await expect(player.page.locator(".map-edges .wall-look")).not.toHaveCount(0);
  });

  /** A dark cellar: Red with a torch, Blue with darkvision, and an Ogre behind
   * a gate. */
  async function cellar(kind) {
    const id = await table(gm, `duel_dark_${kind}`, [player]);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const entity = (name) => list.find((e) => e.name === name).id;
    const w = { id, map: maps[0].id, entity };
    await seated(w);
    await play(player, id, "Red");
    await expect(tokenOn(player, "Red")).toBeVisible();
    await enter(gm, id);
    await expect(tokenOn(gm, "Red")).toBeVisible();
    return w;
  }

  /** How much of a canvas has been drawn on, from 0 to 1. */
  const coverage = (locator) => locator.evaluate((canvas) => {
    const { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
    let solid = 0;
    for (let i = 3; i < data.length; i += 4) {
      solid += data[i] === 255 ? 1 : 0;
    }
    return solid / (data.length / 4);
  });

  const fogOn = ({ page }) => page.locator(".map-fog");

  for (const kind of KINDS) {
    test(`${kind}: fog in one browser, and all of it in the other`, async () => {
      await cellar(kind);
      await expect(fogOn(player)).toBeVisible();
      await expect(fogOn(gm)).toBeHidden();
      // The player has most of the map black, and the Ogre is not on the page.
      expect(await coverage(fogOn(player))).toBeGreaterThan(0.4);
      await expect(tokenOn(player, "Ogre")).toHaveCount(0);
      await expect(tokenOn(gm, "Ogre")).toBeVisible();
      await expect(tokenOn(gm, "Hidden Pit")).toBeVisible();
      const seen = await player.page.evaluate(() => document.body.textContent);
      expect(seen).not.toContain("Ogre");
      expect(seen).not.toContain("Hidden Pit");
    });

    test(`${kind}: seeing as a character draws the fog the character's own map draws`, async () => {
      await cellar(kind);
      const fogPixels = ({ page }) =>
        page.locator(".map-fog").evaluate((canvas) => {
          const data = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
          let unknown = 0;
          let kept = 0;
          let clear = 0;
          let hash = 0;
          for (let i = 3; i < data.length; i += 4) {
            if (data[i] === 255) unknown += 1;
            else if (data[i] === 0) clear += 1;
            else kept += 1;
            hash = (hash * 31 + data[i]) % 1000000007;
          }
          return { unknown, kept, clear, hash, wide: canvas.width, high: canvas.height };
        });
      await gm.page.getByLabel("See as").selectOption({ label: "See as: Red" });
      await expect(fogOn(gm)).toBeVisible();
      await expect(tokenOn(gm, "Ogre")).toHaveCount(0);
      // The same cells are in view, kept and unknown, as the player's own map has them
      const own = await fogPixels(player);
      await expect.poll(() => fogPixels(gm)).toEqual(own);
      // The walls and the ground drawn are the same too, the GM's as the character's
      const drawn = ({ page }) =>
        page.evaluate(() => ({
          walls: document.querySelectorAll(".map-edges *").length,
          ground: document.querySelector(".map-ground")?.toDataURL() ?? null,
        }));
      expect(await drawn(gm)).toEqual(await drawn(player));
      // And they are told apart: black where nothing is known, clear in view
      expect(own.unknown).toBeGreaterThan(0);
      expect(own.clear).toBeGreaterThan(0);
      await gm.page.getByLabel("See as").selectOption({ label: "See as: the GM" });
    });

    test(`${kind}: the GM sees as a character, and paints fog by hand`, async () => {
      const w = await cellar(kind);
      const seeAs = gm.page.getByLabel("See as");
      await seeAs.selectOption({ label: "See as: Red" });
      await expect(tokenOn(gm, "Ogre")).toHaveCount(0);
      await expect(fogOn(gm)).toBeVisible();
      await seeAs.selectOption({ label: "See as: the GM" });
      await expect(tokenOn(gm, "Ogre")).toBeVisible();
      await expect(fogOn(gm)).toBeHidden();

      await toolButton(gm, "Fog").click();
      await gm.page.getByLabel("Mode").selectOption("manual");
      await expect.poll(async () => (await read(w)).fog).toBe("manual");
      await expect(tokenOn(player, "Blue")).toHaveCount(0);
      await gm.page.getByRole("button", { name: "Reveal all" }).click();
      await expect(tokenOn(player, "Ogre")).toBeVisible();
      await gm.page.getByRole("button", { name: "Hide all" }).click();
      await expect(tokenOn(player, "Ogre")).toHaveCount(0);
      const before = await coverage(fogOn(player));
      await drag(gm, await spot(gm, 0.1, 0.1), await spot(gm, 0.4, 0.4));
      await expect.poll(() => coverage(fogOn(player))).toBeLessThan(before);

      await toolButton(gm, "Light").click();
      // What the number means, in words
      await expect(gm.page.getByText(/How bright the map is where no light of its own shines: 0 is dark/)).toBeVisible();
      await gm.page.getByLabel("Ambient light").fill("1");
      await gm.page.getByRole("button", { name: "Set" }).click();
      await expect.poll(async () => (await read(w)).ambient).toBe("1");
      await toolButton(gm, "Select").click();
    });

    test(`${kind}: a door opened changes what can be seen, for that player alone`, async () => {
      const w = await cellar(kind);
      const ogre = tokenOn(player, "Ogre");
      await expect(ogre).toHaveCount(0);
      // Red stands by the gate, with the torch held up, and the room is lit.
      await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "map", map: w.map, set: { ambient: "1" } });
      await expect(ogre).toHaveCount(0);
      // Blue is on the near side too, out of line with the gap.
      const corner = { square: { x: "1", y: "0" }, hex: { x: "-1", y: "6" }, measured: { x: "7.5", y: "2.5" } }[kind];
      await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: corner });
      const asBlue = async () => {
        const seen = await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}?as=${w.entity("Blue")}`);
        return seen.body.tokens.map((t) => t.name);
      };
      expect(await asBlue()).not.toContain("Ogre");
      const gate = player.page.locator('.barrier-knob[data-name="Gate"]');
      await expect(gate).toBeVisible();
      await gate.click();
      await player.page.locator(".map-chosen").getByRole("button", { name: "Open Gate" }).click();
      await expect(ogre).toBeVisible();
      expect(await asBlue()).not.toContain("Ogre");
    });
  }

  for (const kind of KINDS) {
    test(`${kind}: two players in a dark room see different pictures, and the GM shows them a mark`, async ({ browser }) => {
      const second = await signedIn(browser, "admin");
      const id = await table(gm, `duel_dark_${kind}`, [player, second]);
      const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
      const w = { id, map: maps[0].id };
      await play(player, id, "Red");
      await play(second, id, "Blue");
      await enter(gm, id);
      const layer = ({ page }, name) => page.locator(`.map-layer[data-layer="${name}"]`);
      await expect(tokenOn(player, "Red")).toBeVisible();
      await expect(tokenOn(second, "Blue")).toBeVisible();

      // The torch and the darkvision give each their own picture.
      await expect(layer(player, "lit")).toHaveCount(1);
      await expect(layer(player, "dark")).toHaveCount(0);
      await expect(layer(second, "dark")).toHaveCount(1);
      const red = await api(player, "GET", `/worlds/${id}/maps/${w.map}`);
      const blue = await api(second, "GET", `/worlds/${id}/maps/${w.map}`);
      expect(JSON.stringify(red.body)).not.toContain("Darkvision");
      expect(JSON.stringify(blue.body.layers.map((l) => l.name))).toContain("dark");

      // The GM sees every layer, and the GM's own is theirs alone.
      await expect(layer(gm, "notes")).toHaveCount(1);
      await expect(gm.page.locator(".map-mark-text").first()).toContainText("Pit trap");
      await expect(layer(player, "notes")).toHaveCount(0);
      expect(JSON.stringify(red.body)).not.toContain("Pit trap");

      // A player's switch is their own, kept in the browser.
      await toolButton(player, "Layers").click();
      await player.page.getByLabel("Visible light").uncheck();
      await expect(layer(player, "lit")).toHaveCount(0);
      await expect(layer(second, "dark")).toHaveCount(1);
      await player.page.reload();
      await expect(tokenOn(player, "Red")).toBeVisible();
      await expect(layer(player, "lit")).toHaveCount(0);
      await toolButton(player, "Layers").click();
      await player.page.getByLabel("Visible light").check();
      await expect(layer(player, "lit")).toHaveCount(1);

      // The GM adds a mark where Red's player can see, and shows the layer.
      await toolButton(gm, "Layers").click();
      await gm.page.getByLabel("Mark text").fill("Look up");
      const at = await middle(tokenOn(gm, "Red"));
      await gm.page.mouse.click(at.x + 40, at.y);
      await expect(gm.page.locator(".map-mark-text").getByText("Look up")).toBeVisible();
      await expect(player.page.locator(".map-mark-text")).toHaveCount(0);
      // The opacity slider is labelled where it can be seen, and a mark's
      // Remove says Remove, with its sentence beside it
      await expect(gm.page.locator(".map-layer-row label", { hasText: "Opacity" }).first()).toBeVisible();
      const removal = gm.page.locator(".map-mark-removal").filter({ hasText: "Look up" });
      await expect(removal.getByRole("button", { name: "Remove the mark Look up" })).toHaveText("Remove");
      await expect(removal).toContainText("Remove Look up");
      await gm.page.getByRole("button", { name: "Show GM notes to players" }).click();
      await expect(layer(player, "notes")).toHaveCount(1);
      await expect(player.page.locator(".map-mark-text").getByText("Look up")).toBeVisible();
      // On a sticky note's paper of its own, the whole on pointing
      const note = gm.page.locator(".map-note").filter({ hasText: "Look up" });
      await expect(note.locator(".map-note-paper")).toBeVisible();
      await expect(note.locator("title")).toHaveText("Look up");
      // The words are over the walls and doors, in a box of their layer
      const over = await gm.page.evaluate(() => {
        const notes = document.querySelector(".map-notes");
        const edges = document.querySelector(".map-edges");
        return Boolean(edges.compareDocumentPosition(notes) & Node.DOCUMENT_POSITION_FOLLOWING);
      });
      expect(over).toBe(true);
      await expect(gm.page.locator('.map-notes [data-notes-of="notes"] .map-note').filter({ hasText: "Look up" })).toHaveCount(1);
      // and kept clear of a token: beside Red it would cover it, so it goes to the other side
      if (kind === "square") {
        await api(gm, "POST", `/worlds/${id}/edits`, {
          kind: "mark", map: w.map, layer: "notes", add: { at: { x: "0", y: "2" }, text: "Keep clear" },
        });
        const clear = gm.page.locator(".map-note").filter({ hasText: "Keep clear" }).locator(".map-note-paper");
        await expect(clear).toBeVisible();
        const [paper, red_] = [await clear.boundingBox(), await tokenOn(gm, "Red").boundingBox()];
        expect(paper.x + paper.width <= red_.x || red_.x + red_.width <= paper.x
          || paper.y + paper.height <= red_.y || red_.y + red_.height <= paper.y).toBe(true);
      }
      // A mark past what they know stays off their page, shown or not.
      const ogre = (await read(w)).tokens.find((t) => t.name === "Ogre");
      await api(gm, "POST", `/worlds/${id}/edits`, {
        kind: "mark", map: w.map, layer: "notes", add: { at: ogre.at, text: "Past the gate" },
      });
      await expect(gm.page.locator(".map-mark-text").getByText("Past the gate")).toBeVisible();
      await expect(player.page.getByText("Past the gate")).toHaveCount(0);
      // A note cut short with "…" opens whole on a click, and shuts on another
      const long = "The altar: a basin of black water, and the bell hung over it on a chain of bone";
      await api(gm, "POST", `/worlds/${id}/edits`, {
        kind: "mark", map: w.map, layer: "notes", add: { at: ogre.at, text: long },
      });
      const slip = gm.page.locator(".map-note").filter({ has: gm.page.locator("title", { hasText: long }) });
      await expect(slip.locator(".map-mark-text")).toContainText("…");
      await slip.locator(".map-note-paper").click({ force: true });
      await expect(slip.locator("tspan")).not.toHaveCount(0);
      await expect(slip.locator(".map-mark-text")).toHaveText(/black water.*bell hung over it.*chain of bone/);
      await expect(slip.locator(".map-mark-text")).not.toContainText("…");
      await slip.locator(".map-note-paper").click({ force: true });
      await expect(slip.locator(".map-mark-text")).toContainText("…");
      const told = await api(player, "GET", `/worlds/${id}/maps/${w.map}`);
      expect(JSON.stringify(told.body)).not.toContain("Past the gate");
      await toolButton(gm, "Select").click();
      await second.context.close();
    });

    test(`${kind}: the overlay shows the GM what players cannot see, switch by switch`, async () => {
      await cellar(kind);
      await toolButton(gm, "Overlay").click();
      // Regions is off in a world played, on only while drawing a design's maps
      await expect(gm.page.getByLabel("Regions")).not.toBeChecked();
      const faded = gm.page.locator(".token-faded");
      await expect(faded.first()).toBeVisible();
      await gm.page.getByLabel("Hidden things").uncheck();
      await expect(tokenOn(gm, "Hidden Pit")).toBeHidden();
      await gm.page.getByLabel("Hidden things").check();
      await expect(tokenOn(gm, "Hidden Pit")).toBeVisible();
      await gm.page.getByLabel("Light").check();
      await expect(gm.page.locator(".map-overlay-dark").first()).toBeAttached();
      await gm.page.getByLabel("Light").uncheck();
      await gm.page.getByLabel("Walls and barriers").check();
      await expect(gm.page.locator(".map-overlay-wall").first()).toBeAttached();
      await gm.page.getByLabel("Walls and barriers").uncheck();
      await gm.page.getByLabel("A character's senses").check();
      await expect(gm.page.locator(".map-overlay-sense").first()).toBeAttached();
      await gm.page.getByLabel("A character's senses").uncheck();
      await expect(player.page.locator(".map-overlay-marks")).toHaveCount(0);
      await expect(player.page.locator(".map-overlay-name")).toHaveCount(0);
      await toolButton(gm, "Select").click();
    });
  }

  test("the Land tool's Ground follows the map's tile sets as they are chosen, without choosing the tool again", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await toolButton(gm, "Land").click();
    await page.getByLabel("Paint", { exact: true }).selectOption("ground");
    await expect(page.getByText("Choose this map's tile sets in the Maps dialog first.")).toBeVisible();
    await toolButton(gm, "Maps").click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("checkbox", { name: "Plains" }).check();
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect.poll(async () => (await read(w)).tilesets).toEqual(["plains"]);
    // At once: the tool is not chosen again
    await expect(page.getByLabel("Ground", { exact: true })).toBeVisible();
    await expect(page.getByText("Choose this map's tile sets in the Maps dialog first.")).toHaveCount(0);
  });

  // Fill and Box paint many cells in one edit (see Tools for the GM in docs/page/maps.md)

  const cellsOf = async (w, name) => (await read(w)).terrain.find((t) => t.name === name)?.cells?.length ?? 0;

  async function paintingMud() {
    await toolButton(gm, "Land").click();
    await gm.page.getByLabel("Land", { exact: true }).fill("mud");
  }

  test("square: Box paints the cells in a dragged rectangle, and one Undo takes them back", async () => {
    const w = await atTheTable("square");
    await paintingMud();
    await gm.page.getByLabel("Paint with").selectOption("box");
    // Cells (1,1) to (3,2) of 12 by 8
    const at = (c, r) => spot(gm, (c + 0.5) / 12, (r + 0.5) / 8);
    await drag(gm, await at(1, 1), await at(3, 2));
    await expect.poll(() => cellsOf(w, "mud")).toBe(6);
    await toolButton(gm, "Undo").click();
    await expect.poll(() => cellsOf(w, "mud")).toBe(0);
    await toolButton(gm, "Select").click();
  });

  test("square: what a wall stops, a GM-only area and the land's names are drawn and keyed for the GM, and a player's map is not told", async () => {
    const w = await atTheTable("square");
    const post = (body) => api(gm, "POST", `/worlds/${w.id}/edits`, { map: w.map, ...body });
    await post({ kind: "wall", add: { points: [{ x: "1", y: "1" }, { x: "1", y: "3" }], stops: ["move"] } });
    await post({ kind: "wall", add: { points: [{ x: "2", y: "1" }, { x: "2", y: "3" }], stops: ["senses"] } });
    await post({ kind: "region", name: "vault", label: "The vault", visible: false, cells: [{ x: "3", y: "3" }] });
    await post({ kind: "paint", terrain: "mud", label: "Mud", color: "#6b5a3a", cells: [{ x: "4", y: "4" }], on: true });
    await expect(gm.page.locator(".wall.move-only")).toHaveCount(1);
    await expect(gm.page.locator(".wall.see-through")).toHaveCount(1);
    const key = gm.page.locator(".map-legend");
    await expect(key).toContainText("Walls: solid stops movement and sight, dashed stops movement only, dotted stops sight only");
    await expect(key).toContainText("Land: Mud");
    await expect(key.locator(".key-swatch")).toHaveCount(1);
    // An area is said once it is drawn: the Areas tool shows it dashed
    await expect(key).not.toContainText("GM's alone");
    await toolButton(gm, "Areas").click();
    await expect(gm.page.locator(".map-region-secret").first()).toBeVisible();
    await expect(key).toContainText("Areas with a dashed edge are the GM's alone");
    await toolButton(gm, "Select").click();
    // The player sees the walls as they are drawn, with no key of the GM's
    await expect(player.page.locator(".wall.move-only")).toHaveCount(1);
    await expect(player.page.locator(".map-legend")).not.toContainText("Walls:");
    await expect(player.page.locator(".map-legend")).not.toContainText("Land:");
  });

  test("square: Fill paints what is joined, stopping at walls, and a bound asks first", async () => {
    const w = await atTheTable("square");
    // A wall across the gap in the pit's, so the left side is a room of its own
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "wall", map: w.map, add: { points: [{ x: "6", y: "3" }, { x: "6", y: "5" }] } });
    await expect.poll(async () => (await read(w)).walls.length).toBe(3);
    await paintingMud();
    await gm.page.getByLabel("Paint with").selectOption("fill");
    const at = (c, r) => spot(gm, (c + 0.5) / 12, (r + 0.5) / 8);
    const click = async (c, r) => {
      const p = await at(c, r);
      await gm.page.mouse.click(p.x, p.y);
    };
    await click(2, 2);
    await expect.poll(() => cellsOf(w, "mud")).toBe(48);
    // The far side is a room of its own
    await click(9, 2);
    await expect.poll(() => cellsOf(w, "mud")).toBe(96);
    await toolButton(gm, "Undo").click();
    await expect.poll(() => cellsOf(w, "mud")).toBe(48);
    await toolButton(gm, "Undo").click();
    await expect.poll(() => cellsOf(w, "mud")).toBe(0);

    // On a map of 240 cells, a fill says how many first
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "map", map: w.map, set: { columns: 20, rows: 12 } });
    await expect.poll(async () => String((await read(w)).grid.columns)).toBe("20");
    for (const wall of (await read(w)).walls) {
      await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "wall", map: w.map, remove: wall.id });
    }
    await expect.poll(async () => (await read(w)).walls.length).toBe(0);
    // Once the page shows the bigger map, 20 by 12
    await expect.poll(async () => {
      const box = await gm.page.locator(".map-ground").boundingBox();
      return Math.round((box.width / box.height) * 10);
    }).toBe(17);
    const here = await spot(gm, 0.2, 0.2);
    await gm.page.mouse.click(here.x, here.y);
    await expect(gm.page.locator("dialog[open]")).toContainText(/paint \d+ cells/);
    await gm.page.getByRole("button", { name: "Cancel" }).click();
    expect(await cellsOf(w, "mud")).toBe(0);
    await gm.page.mouse.click(here.x, here.y);
    await gm.page.getByRole("button", { name: "Paint them" }).click();
    await expect.poll(() => cellsOf(w, "mud")).toBeGreaterThan(200);
    await toolButton(gm, "Select").click();
  });

  test("square: Fill stops at a door standing in a gap in a wall, open or shut", async () => {
    const w = await atTheTable("square");
    // The pit's wall has a gap between rows 3 and 5, which the Gate fills
    await paintingMud();
    await gm.page.getByLabel("Paint with").selectOption("fill");
    const at = (c, r) => spot(gm, (c + 0.5) / 12, (r + 0.5) / 8);
    const p = await at(2, 2);
    await gm.page.mouse.click(p.x, p.y);
    await expect.poll(() => cellsOf(w, "mud")).toBe(48);
    await toolButton(gm, "Undo").click();
    await expect.poll(() => cellsOf(w, "mud")).toBe(0);
    // Open, it stops it still
    await toolButton(gm, "Select").click();
    const gate = player.page.locator('.barrier-knob[data-name="Gate"]');
    await gate.click();
    await player.page.locator(".map-chosen").getByRole("button", { name: "Open Gate" }).click();
    await expect.poll(async () => (await read(w)).barriers[0].stops).toEqual([]);
    await paintingMud();
    await gm.page.getByLabel("Paint with").selectOption("fill");
    await gm.page.mouse.click(p.x, p.y);
    await expect.poll(() => cellsOf(w, "mud")).toBe(48);
    await toolButton(gm, "Select").click();
  });

  test("hex: Fill and Box paint many cells in one edit, and Areas has a box", async () => {
    const w = await atTheTable("hex");
    await paintingMud();
    await gm.page.getByLabel("Paint with").selectOption("box");
    await drag(gm, await spot(gm, 0.2, 0.3), await spot(gm, 0.5, 0.6));
    await expect.poll(() => cellsOf(w, "mud")).toBeGreaterThan(4);
    const boxed = await cellsOf(w, "mud");
    await toolButton(gm, "Undo").click();
    await expect.poll(() => cellsOf(w, "mud")).toBe(0);
    await gm.page.getByLabel("Paint with").selectOption("fill");
    const p = await spot(gm, 0.2, 0.5);
    await gm.page.mouse.click(p.x, p.y);
    await expect.poll(() => cellsOf(w, "mud")).toBeGreaterThan(boxed);
    await toolButton(gm, "Areas").click();
    await expect(gm.page.getByLabel("Paint with").locator("option")).toHaveText(["Brush", "Box"]);
    await gm.page.getByLabel("Area", { exact: true }).fill("Court");
    await gm.page.getByLabel("Paint with").selectOption("box");
    await drag(gm, await spot(gm, 0.2, 0.3), await spot(gm, 0.5, 0.6));
    await expect.poll(async () => (await read(w)).regions.find((r) => r.name === "court")?.cells?.length ?? 0).toBeGreaterThan(4);
    await toolButton(gm, "Select").click();
  });

  test("a tool's panel and hint line opening leave the map's scale and place", async () => {
    await atTheTable("square");
    // Wide and short, so the map's height is what it is fitted to
    const size = gm.page.viewportSize();
    await gm.page.setViewportSize({ width: 1700, height: 640 });
    await gm.page.getByRole("button", { name: "Fit" }).click();
    const world_ = gm.page.locator(".map-world");
    const zoom = gm.page.locator(".map-zoom");
    const before = [await world_.evaluate((e) => e.style.transform), await zoom.textContent()];
    for (const tool of ["Land", "Areas", "Walls", "Fog", "Select"]) {
      await toolButton(gm, tool).click();
      await expect(gm.page.locator(".map-status")).toBeVisible();
      expect([await world_.evaluate((e) => e.style.transform), await zoom.textContent()]).toEqual(before);
    }
    await gm.page.setViewportSize(size);
  });

  test("a dialog's Save and a tool chosen leave the map's zoom and place once it is fitted", async () => {
    const w = await atTheTable("square");
    const world_ = gm.page.locator(".map-world");
    const zoom = gm.page.locator(".map-zoom");
    const now = async () => [await world_.evaluate((e) => e.style.transform), await zoom.textContent()];
    const size = gm.page.viewportSize();
    const made = async () => (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}/triggers`)).body.triggers.length;
    let count = await made();
    // Wide and short, as a laptop is, so what a tool's panel takes shows in the map's fit
    for (const view of [{ width: 1366, height: 768 }, { width: 1700, height: 640 }, { width: 1920, height: 1080 }]) {
      await gm.page.setViewportSize(view);
      await gm.page.getByRole("button", { name: "Fit" }).click();
      const before = await now();
      for (const tool of ["Land", "Areas", "Walls", "Select"]) {
        await toolButton(gm, tool).click();
        await expect(gm.page.locator(".map-status")).toBeVisible();
        // Add a trigger, saved, with the tool's panel open: the world is read again
        const box = await gm.page.locator(".map-ground").boundingBox();
        await gm.page.mouse.click(box.x + box.width * 0.8, box.y + box.height * 0.8, { button: "right" });
        const dialog = gm.page.getByRole("dialog");
        await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
        await dialog.getByRole("textbox", { name: "Note" }).fill(`Zoom ${view.width} ${tool}`);
        await dialog.getByRole("button", { name: "Save" }).click();
        await expect(dialog).toBeHidden();
        count += 1;
        await expect.poll(made).toBe(count);
        await gm.page.waitForTimeout(500);
        expect(await now()).toEqual(before);
      }
    }
    await gm.page.setViewportSize(size);
  });

  test("Undo puts right a wall, and says when there is nothing left", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const before = (await read(w)).walls.length;
    // The page hears the server accept the wall only once let, so Undo is
    // clicked while the edit is still in flight, and must wait for it.
    let pass;
    const held = new Promise((resolve) => { pass = resolve; });
    await page.route("**/edits", async (route) => {
      const answer = await passOn(route);
      await held;
      await route.fulfill({ response: answer });
    }, { times: 1 });
    await toolButton(gm, "Walls").click();
    await page.mouse.click(...Object.values(await spot(gm, 0.25, 0.25)));
    await page.mouse.click(...Object.values(await spot(gm, 0.25, 0.5)));
    await expect.poll(async () => (await read(w)).walls.length).toBe(before + 1);
    await page.keyboard.press("Escape");
    await toolButton(gm, "Undo").click();
    pass();
    await expect.poll(async () => (await read(w)).walls.length).toBe(before);
    await toolButton(gm, "Undo").click();
    await expect(page.locator(".map-status")).toHaveText("Nothing to undo.");
  });

  test("the GM takes a map as HCL, with a wall drawn in play", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const before = (await read(w)).walls.length;
    await toolButton(gm, "Walls").click();
    await page.mouse.click(...Object.values(await spot(gm, 0.25, 0.25)));
    await page.mouse.click(...Object.values(await spot(gm, 0.25, 0.5)));
    await expect.poll(async () => (await read(w)).walls.length).toBe(before + 1);
    await page.keyboard.press("Escape");
    await toolButton(gm, "Maps").click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("button", { name: "As text for a scenario" }).click();
    const text = dialog.getByRole("textbox", { name: "The map as text for a scenario" });
    await expect(text).toHaveValue(/^map "/);
    const walls = (await text.inputValue()).match(/\n  wall \{/g) ?? [];
    expect(walls.length).toBe(before + 1);
    await expect(dialog.getByRole("button", { name: "Download" })).toBeVisible();
  });

  // Red on the left and blue on the right, 4 by 2 pixels.
  const TWO_HALVES = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAIAAADwyuo0AAAAE0lEQVR4nGM4wcAARGDiBAMyBwBRWgZB3ufriQAAAABJRU5ErkJggg==",
    "base64",
  );

  // All green, 4 by 2 pixels.
  const GREEN = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAIAAADwyuo0AAAAD0lEQVR4nGNgOMGAQMgcAFFaBkEnhbDxAAAAAElFTkSuQmCC",
    "base64",
  );

  /** Whether a canvas shows any green. */
  const green = (canvas) => canvas.evaluate((c) => {
    const { data } = c.getContext("2d").getImageData(0, 0, c.width, c.height);
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] > 0 && data[i + 1] > 100 && data[i] < 60 && data[i + 2] < 60) {
        return true;
      }
    }
    return false;
  });

  /** How much of a canvas holds anything, as a part of it. */
  const painted = (canvas) => canvas.evaluate((c) => {
    const { data } = c.getContext("2d").getImageData(0, 0, c.width, c.height);
    let filled = 0;
    for (let i = 3; i < data.length; i += 4) {
      filled += data[i] > 0 ? 1 : 0;
    }
    return filled / (data.length / 4);
  });

  /** Gives a layer a picture of a file, in the chooser its button opens. */
  async function layerPicture(page, layer, file) {
    await page.getByRole("button", { name: `Picture for ${layer}` }).click();
    await page.getByRole("dialog").getByLabel("A picture file").setInputFiles(file);
  }

  for (const kind of KINDS) {
    test(`${kind}: a picture on a layer reaches a player only as far as they know`, async () => {
      const id = await table(gm, `duel_dark_${kind}`, [player]);
      const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
      const map = maps[0].id;
      await api(gm, "POST", `/worlds/${id}/edits`, { kind: "layer", map, name: "plan", add: { label: "Plan" } });
      await play(player, id, "Red");
      await expect(tokenOn(player, "Red")).toBeVisible();
      const asked = [];
      player.page.on("response", (r) => asked.push([new URL(r.url()).pathname, r.status()]));
      await enter(gm, id);
      const { page } = gm;
      await toolButton(gm, "Layers").click();
      await layerPicture(page, "Plan", { name: "plan.png", mimeType: "image/png", buffer: TWO_HALVES });
      const mine = page.locator('.map-layer[data-layer="plan"] canvas');
      await expect.poll(() => painted(mine)).toBeGreaterThan(0.9);

      const theirs = player.page.locator('.map-layer[data-layer="plan"] canvas');
      await expect.poll(() => painted(theirs)).toBeGreaterThan(0);
      expect(await painted(theirs)).toBeLessThan(0.9);
      expect(asked.some(([path]) => path.includes("/tiles/"))).toBe(true);
      expect(asked.filter(([path]) => path.includes("/assets/"))).toEqual([]);
      expect(asked.filter(([path, status]) => path.includes("/tiles/") && status !== 200)).toEqual([]);
      expect(await green(theirs)).toBe(false);

      // A new picture for the layer reaches the player, though its tiles
      // are asked for at the same paths.
      await layerPicture(page, "Plan", { name: "green.png", mimeType: "image/png", buffer: GREEN });
      await expect.poll(() => green(mine)).toBe(true);
      await expect.poll(() => green(theirs)).toBe(true);

      await page.locator(".map-options").getByRole("button", { name: "Take the picture off Plan" }).click();
      await expect(theirs).toHaveCount(0);
    });
  }

  test("a picture which is no good is refused, and says why", async () => {
    await atTheTable("square");
    const { page } = gm;
    await toolButton(gm, "Layers").click();
    await page.getByLabel("New layer", { exact: true }).fill("Plan");
    await page.getByRole("button", { name: "Add layer" }).click();
    await layerPicture(page, "Plan", { name: "plan.png", mimeType: "image/png", buffer: Buffer.from("<svg/>") });
    await expect(page.getByRole("dialog")).toContainText("not a WebP, PNG or JPEG");
  });

  test("a picture can be sent from a page on plain HTTP, where randomUUID is missing", async () => {
    await atTheTable("square");
    const { page } = gm;
    // As in a context which is not secure
    await page.evaluate(() => {
      Object.defineProperty(crypto, "randomUUID", { value: undefined, configurable: true });
    });
    try {
      await toolButton(gm, "Layers").click();
      await page.getByLabel("New layer", { exact: true }).fill("Plan");
      await page.getByRole("button", { name: "Add layer" }).click();
      await layerPicture(page, "Plan", { name: "plan.png", mimeType: "image/png", buffer: TWO_HALVES });
      await expect(page.locator('.map-layer[data-layer="plan"] canvas')).toBeVisible();
    } finally {
      // The page is the next test's too, and the helpers use randomUUID
      await page.evaluate(() => delete crypto.randomUUID);
    }
  });
});
