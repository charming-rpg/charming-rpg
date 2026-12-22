// The Doors tool (see docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api } = require("./helpers");
const { mapTable } = require("./map-table");

test.describe("the Doors tool", () => {
  const { gm, read, middle, spot, drag, atTheTable, toolButton } = mapTable();

  test("the Doors tool places a door, and dragging its circle moves it", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const gate = w.entity("Gate");
    await toolButton(gm, "Select").click();
    const knob = page.locator(`.barrier-knob[data-id="${gate}"]`);
    const was = (await read(w)).barriers[0].points;
    const from = await middle(knob);
    const cell = (await page.locator(".map-ground").boundingBox()).width / 12;
    await drag(gm, from, { x: from.x + cell * 2, y: from.y });
    await expect.poll(async () => (await read(w)).barriers[0].points[0]).not.toEqual(was[0]);
    const now = (await read(w)).barriers[0].points;
    expect(Number(now[0][0])).toBe(Number(was[0][0]) + 2);
    expect(now.length).toBe(was.length);

    await toolButton(gm, "Doors").click();
    await page.locator(".map-options").getByRole("button", { name: "Take up Gate" }).click();
    await expect(knob).toHaveCount(0);
    await expect(page.locator(".map-options select")).toHaveValue(`tray:${gate}`);
    await page.mouse.click(...Object.values(await spot(gm, 0.5, 0.5)));
    await expect(knob).toHaveCount(1);
  });

  test("the Doors tool makes a door of the game's along a cell's side, cuts the wall under it, and its end lengthens it", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    // At 1366 by 768 the GM's tools are in two columns: the Doors tool's
    // options float clear of them, so Undo is not under them
    await page.setViewportSize({ width: 1366, height: 768 });
    const pairs = (points) => points.map((p) => [Number(p.x), Number(p.y)]);
    const walls = async () => (await read(w)).walls.map((x) => pairs(x.points));
    const door = async () => (await read(w)).barriers.find((b) => b.name === "Side door");
    expect(await walls()).toContainEqual([[6, 0], [6, 3]]);
    await toolButton(gm, "Doors").click();
    // The game's kinds of thing with a barrier, by their labels, with no tray
    const which = page.locator(".map-options").getByRole("combobox", { name: "Door to put" });
    await expect(which.locator("option", { hasText: "Gate" })).toHaveCount(1);
    await expect(which).toHaveValue("new:type:gate");
    await page.locator(".map-options").getByRole("textbox", { name: "Its name" }).fill("Side door");
    // Beside the west side of cell (6, 1), in the wall from (6, 0) to (6, 3)
    await page.mouse.click(...Object.values(await spot(gm, 6.1 / 12, 1.5 / 8)));
    await expect.poll(async () => pairs((await door())?.points ?? [])).toEqual([[6, 1], [6, 2]]);
    await expect.poll(walls).not.toContainEqual([[6, 0], [6, 3]]);
    expect(await walls()).toContainEqual([[6, 0], [6, 1]]);
    expect(await walls()).toContainEqual([[6, 2], [6, 3]]);

    // Its last end dragged a cell down lengthens it, and cuts the wall there too
    const id = (await door()).id;
    const end = page.locator(`.barrier-end[data-id="${id}"][data-end="1"]`);
    await expect(end).toHaveCount(1);
    const cell = (await page.locator(".map-ground").boundingBox()).height / 8;
    const from = await middle(end);
    await drag(gm, from, { x: from.x, y: from.y + cell });
    await expect.poll(async () => pairs((await door()).points)).toEqual([[6, 1], [6, 3]]);
    await expect.poll(walls).not.toContainEqual([[6, 2], [6, 3]]);

    // Undo puts the door and the wall back as they were, its button clear of the options
    const undo = await toolButton(gm, "Undo").boundingBox();
    const asks = await page.locator(".map-options").boundingBox();
    expect(undo.x + undo.width).toBeLessThanOrEqual(asks.x);
    await toolButton(gm, "Undo").click();
    await expect.poll(async () => pairs((await door()).points)).toEqual([[6, 1], [6, 2]]);
    await expect.poll(walls).toContainEqual([[6, 2], [6, 3]]);
    await page.setViewportSize({ width: 1280, height: 860 });
  });

  test("the Doors tool asks what the game sets on a door, and makes it so", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const options = page.locator(".map-options");
    await toolButton(gm, "Doors").click();
    await options.getByRole("textbox", { name: "Its name" }).fill("Barred gate");
    // The game's labelled values of a gate, starting as it would be made
    const barred = options.getByRole("checkbox", { name: "Barred" });
    await expect(barred).not.toBeChecked();
    await barred.check();
    await page.mouse.click(...Object.values(await spot(gm, 6.1 / 12, 1.5 / 8)));
    const made = async () => (await read(w)).barriers.find((b) => b.name === "Barred gate");
    await expect.poll(async () => Boolean(await made())).toBe(true);
    const state = (await api(gm, "GET", `/worlds/${w.id}/entities/${(await made()).id}`)).body;
    expect(state.attributes.BARRED.value).toBe(true);
    // Kept for the next of its kind
    await toolButton(gm, "Select").click();
    await toolButton(gm, "Doors").click();
    await expect(options.getByRole("checkbox", { name: "Barred" })).toBeChecked();
  });

  test("on a hex map a door of one edge turns about one corner, an end dragged round to the next edge", async () => {
    const w = await atTheTable("hex");
    const { page } = gm;
    const gate = w.entity("Gate");
    const edgesOf = async () => (await read(w)).barriers.find((b) => b.id === gate).edges;
    // Shorten it to its first edge, as the API does
    const first = (await edgesOf())[0];
    const one = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "barrier", entity: gate, edges: [first] });
    expect(one.body.kind).toBe("accepted");
    await expect.poll(async () => (await edgesOf()).length).toBe(1);
    // And the page has read it, and drawn it so: its ends measured before
    // would be the long door's, or gone as it is drawn again
    const drawn = () => page.evaluate((gate) => charming.session.map?.barriers?.find((b) => b.id === gate)?.edges?.length, gate);
    await expect.poll(drawn).toBe(1);
    const was = JSON.stringify((await edgesOf())[0]);
    await toolButton(gm, "Doors").click();
    const ends = page.locator(`.barrier-end[data-id="${gate}"]`);
    await expect(ends).toHaveCount(2);
    // Drawn as the one edge, not as the long door it was, whose ends are
    // two as well
    await expect(page.locator(`line.barrier[data-of="${gate}"]`)).toHaveCount(1);
    // Its two ends are the edge's two corners
    const [pivot, loose] = [await middle(ends.nth(0)), await middle(ends.nth(1))];
    expect(Math.hypot(pivot.x - loose.x, pivot.y - loose.y)).toBeGreaterThan(8);
    // The other edges at the pivot lie 120 degrees either way from this one
    const turned = (angle) => {
      const [dx, dy] = [loose.x - pivot.x, loose.y - pivot.y];
      const [c, s] = [Math.cos(angle), Math.sin(angle)];
      return { x: pivot.x + (dx * c - dy * s) / 2, y: pivot.y + (dx * s + dy * c) / 2 };
    };
    await drag(gm, loose, turned((2 * Math.PI) / 3));
    await expect.poll(async () => JSON.stringify((await edgesOf())[0])).not.toBe(was);
    expect(await edgesOf()).toHaveLength(1);
    // It still ends at the pivot, once the page has drawn it so: its ends
    // are gone from the page a moment as the door is drawn again
    const near = (a, b) => Math.hypot(a.x - b.x, a.y - b.y) < 3;
    await expect.poll(async () => {
      const boxes = await Promise.all([0, 1].map((i) => ends.nth(i).boundingBox()));
      return boxes.every(Boolean) && boxes.some((b) => near({ x: b.x + b.width / 2, y: b.y + b.height / 2 }, pivot));
    }).toBe(true);
  });

  test("the Doors tool asks a door's keys by a picker of the world's things, and makes it so", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    // A prop is what the gate's keys are, made before the tool is shown
    const made = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "create", name: "Iron key", entity_type: "prop", location: w.map });
    expect(made.body.kind).toBe("accepted");
    await toolButton(gm, "Doors").click();
    const options = page.locator(".map-options");
    await options.getByRole("textbox", { name: "Its name" }).fill("Keyed gate");
    const keys = options.getByRole("group", { name: "Its keys" });
    await expect(keys).toBeVisible();
    await keys.getByRole("checkbox", { name: /Iron key/ }).check();
    // At 1366x768 ticking the key scrolls the page down to it, taking the
    // map's top above the screen, so a click there would meet nothing
    await page.locator(".map-ground").scrollIntoViewIfNeeded();
    await page.mouse.click(...Object.values(await spot(gm, 6.1 / 12, 1.5 / 8)));
    const door = async () => (await read(w)).barriers.find((b) => b.name === "Keyed gate");
    await expect.poll(async () => Boolean(await door())).toBe(true);
    const key = (await api(gm, "GET", `/worlds/${w.id}/entities`)).body.entities.find((e) => e.name === "Iron key").id;
    const state = (await api(gm, "GET", `/worlds/${w.id}/entities/${(await door()).id}`)).body;
    expect(state.attributes.KEYS).toEqual({ kind: "list", value: [{ kind: "entity", value: key }] });
    // Named as the game labels it
    expect(state.labels.KEYS).toBe("Its keys");
  });

  test("a door dragged from the tray goes along the side of the cell it is dropped by", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const gate = w.entity("Gate");
    const pairs = (points) => points.map((p) => [Number(p.x), Number(p.y)]);
    await toolButton(gm, "Doors").click();
    await page.locator(".map-options").getByRole("button", { name: "Take up Gate" }).click();
    await expect(page.locator(`.barrier-knob[data-id="${gate}"]`)).toHaveCount(0);
    // Dropped by the west side of cell (6, 1), it runs down that side, as a
    // click puts one, not along the cell's top
    await toolButton(gm, "Select").click();
    const chip = page.locator(`.map-tray .map-chip[data-id="${gate}"]`);
    await expect(chip).toHaveCount(1);
    await drag(gm, await middle(chip), await spot(gm, 6.1 / 12, 1.5 / 8));
    await expect.poll(async () => pairs((await read(w)).barriers.find((b) => b.id === gate)?.points ?? [])).toEqual([[6, 1], [6, 2]]);
  });
});
