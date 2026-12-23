// Maps on the page: what the GM and the players see of one, and find on it, on each
// kind of map (see Drawing the map in docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, choose, enter, gmTab, passOn, settled, signedIn, table, worldList } = require("./helpers");
const { mapTable } = require("./map-table");

test.describe("maps", () => {
  const { gm, player, world, read, position, tokenOn, middle, spot, drag, atTheTable, toolButton } = mapTable();

  test("a table display shows the map as a seat sees it, with no GM tools", async () => {
    const w = await atTheTable("square");
    await expect(tokenOn(gm, "Blue").locator(".token-bar")).toHaveCount(1);
    // A monster's badge: its Life as a bar to the GM, and nothing to a seat,
    // as its attributes are hidden
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Ogre"), at: { x: "5", y: "5" } });
    await expect(tokenOn(gm, "Ogre").locator(".token-bar")).toHaveCount(1);
    await gmTab(gm, "Time");
    const [shown] = await Promise.all([
      gm.context.waitForEvent("page"),
      gm.page.getByRole("button", { name: "Table display" }).click(),
    ]);
    const display = { page: shown, kind: "square" };
    await expect(shown.getByRole("heading", { name: /^Table display · / })).toBeVisible();
    // As Red's player sees it: Red's Life, and not Blue's, by their badges'
    // forms seen as Red.
    await expect(tokenOn(display, "Red").locator(".token-bar")).toHaveCount(1);
    await expect(tokenOn(display, "Blue").locator(".token-bar")).toHaveCount(0);
    await expect(tokenOn(display, "Ogre").locator(".token-bar")).toHaveCount(0);
    await expect(shown.locator(".map-toolbar")).toBeHidden();
    await expect(shown.locator(".map-bar")).toBeHidden();
    expect(new URL(shown.url()).hash).toMatch(/\/window\/map(\/map\/\d+)?\/as\/\d+$/);

    // Seen as another seat, chosen in the window.
    await shown.getByLabel("Seen as").selectOption({ label: "Seen as Blue" });
    await expect(tokenOn(display, "Blue").locator(".token-bar")).toHaveCount(1);
    await expect(tokenOn(display, "Red").locator(".token-bar")).toHaveCount(0);
    await shown.close();
  });

  /** Takes Red down to the cellar, as a stair would. */
  async function toTheCellar(w) {
    const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    const edits = [
      { kind: "move", entity: w.entity("Red"), to: "off_map" },
      { kind: "place", entity: w.entity("Red"), map: cellar.id, at: { x: "2", y: "2" } },
    ];
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "batch", reason: "Down the stair", edits })).status).toBe(200);
  }

  // The world lists the current map's place open, and folds the rest (see
  // The GM's table on the page in docs/page/gm-screen.md)
  test("the world folds places off the current map, until the GM or a search opens them", async () => {
    const w = await atTheTable("traps");
    await toTheCellar(w);
    const list = await worldList(gm);
    await expect(list.locator(".world-places > .list-label").first()).toContainText("Trap Pit");
    const cellar = list.locator("details.world-place").filter({ hasText: "The Cellar" });
    await expect(cellar.locator("summary")).toHaveText("The Cellar (1)");
    await expect(cellar.getByRole("button", { name: /^Red/ })).toBeHidden();

    // Opened by the GM, it stays open as the world changes
    await cellar.locator("summary").click();
    await expect(cellar.getByRole("button", { name: /^Red/ })).toBeVisible();
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "3" } });
    await expect(cellar).toHaveAttribute("open", "");
    await cellar.locator("summary").click();
    await expect(cellar.getByRole("button", { name: /^Red/ })).toBeHidden();

    // A search opens it while it finds something there
    const search = gm.page.getByRole("searchbox", { name: "Find in the world" });
    await search.fill("Red");
    await expect(cellar.getByRole("button", { name: /^Red/ })).toBeVisible();
    await search.fill("");
    await expect(cellar.getByRole("button", { name: /^Red/ })).toBeHidden();
  });

  // The places were columns, balanced again as one opened, so what was above
  // the fold, and beside it, moved as it opened (see What a play-tester found
  // as a UI/UX specialist in BACKLOG.md)
  test("opening a place in the world list moves nothing above it or beside it", async () => {
    const w = await atTheTable("traps");
    await toTheCellar(w);
    // Two more places, each with something in it, so there are several folded
    for (const [place, key] of [["The Attic", "attic"], ["The Loft", "loft"]]) {
      const made = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "create", name: place, key, entity_type: "place" });
      expect(made.status).toBe(200);
      const held = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "create", name: `Rat of ${place}`, entity_type: "monster", location: key });
      expect(held.status).toBe(200);
    }
    const list = await worldList(gm);
    const places = list.locator(".world-places");
    const folded = list.locator("details.world-place");
    await expect(folded).toHaveCount(3);
    const boxes = () =>
      places.evaluate((n) =>
        [...n.querySelectorAll(":scope > .list-label, :scope > ul > li, :scope > details")].map((c) => {
          const b = c.getBoundingClientRect();
          return { name: (c.querySelector("summary, button")?.textContent ?? c.textContent).trim().slice(0, 30), x: Math.round(b.x), y: Math.round(b.y), bottom: Math.round(b.bottom) };
        }),
      );
    const before = await boxes();
    const opened = folded.first();
    const name = await opened.locator("summary").textContent();
    await opened.locator("summary").click();
    await expect(opened).toHaveAttribute("open", "");
    await settled(gm.page);
    const after = await boxes();
    expect(after.length).toBe(before.length);
    const top = before.find((b) => b.name === name.trim().slice(0, 30)).y;
    before.forEach((was, i) => {
      const now = after[i];
      // What starts at the fold's top or above it, in a row with it or before it, stays
      if (was.y <= top) {
        expect([now.x, now.y], `${was.name}, ${JSON.stringify(before)}, then ${JSON.stringify(after)}`).toEqual([was.x, was.y]);
      } else {
        expect(now.x, `${was.name} moved aside`).toBe(was.x);
      }
    });
  });

  // Chosen says where a thing stands, by showing it (see The GM's screen in
  // tabs in docs/page/gm-screen.md)
  test("Show on the map opens the Map tab on what is chosen, and pings it", async () => {
    await atTheTable("traps");
    await choose(gm, "Ogre");
    await gm.page.locator(".detail").getByRole("button", { name: "Show on the map" }).click();
    await expect(gm.page.getByRole("tab", { name: "Map" })).toHaveAttribute("aria-selected", "true");
    await expect(gm.page.locator(".map-ping")).toHaveCount(1);
  });

  // Chosen says where it is in words, and with a small map of the cells
  // round it (see Where it is on the map in PAGE.md)
  test("Chosen says where it stands in words, by its area, with a small map, and when it is in the tray or off the map", async () => {
    const w = await atTheTable("traps");
    const ogre = w.entity("Ogre");
    const edit = async (body) => expect((await api(gm, "POST", `/worlds/${w.id}/edits`, body)).status).toBe(200);
    const where = gm.page.locator(".detail .where-words");
    await choose(gm, "Ogre");
    const at = (await read(w)).tokens.find((t) => t.name === "Ogre").at;
    await expect(where).toHaveText(`On Trap Pit, at (${at.x}, ${at.y})`);
    // Round it, the cells nearby, and it marked
    const small = gm.page.locator(".detail .where-map");
    await expect(small).toBeVisible();
    await expect(small.locator(".where-self")).toHaveCount(1);
    expect(await small.locator(".en-cell").count()).toBeLessThanOrEqual(49);
    // In an area, by its label
    await edit({ kind: "place", entity: ogre, at: { x: "4", y: "1" } });
    await choose(gm, "Red");
    await choose(gm, "Ogre");
    await expect(where).toHaveText("On Trap Pit, in The door, at (4, 1)");
    // In the tray, then off the map, with no small map to draw
    await edit({ kind: "unplace", entity: ogre });
    await choose(gm, "Red");
    await choose(gm, "Ogre");
    await expect(where).toHaveText("On Trap Pit, in the tray");
    await expect(gm.page.locator(".detail .where-map")).toHaveCount(0);
    await edit({ kind: "move", entity: ogre, to: "off_map" });
    // In Elsewhere, which is folded: found by a search
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("Ogre");
    await (await worldList(gm)).getByRole("button", { name: /^Ogre/ }).click();
    await expect(where).toHaveText("Off the map");
  });

  test("Chosen's small map is drawn on a hex map too", async () => {
    await atTheTable("hex");
    await choose(gm, "Red");
    await expect(gm.page.locator(".detail .where-words")).toContainText("On ");
    const small = gm.page.locator(".detail .where-map");
    await expect(small).toBeVisible();
    await expect(small.locator(".where-self")).toHaveCount(1);
    expect(await small.locator(".en-cell").count()).toBeGreaterThan(10);
  });

  test("seeing as a character who leaves the map, the GM keeps it, as the GM sees it", async () => {
    const w = await atTheTable("traps");
    const seeAs = gm.page.getByLabel("See as");
    await seeAs.selectOption({ label: "See as: Red" });
    await expect(seeAs).toHaveValue(String(w.entity("Red")));

    // Red goes down to the cellar: the GM's map stays, and is the GM's again
    await toTheCellar(w);
    await expect(tokenOn(gm, "Red")).toHaveCount(0);
    await expect(gm.page.locator(".map-pane")).toBeVisible();
    await expect(tokenOn(gm, "Ogre")).toBeVisible();
    await expect(gm.page.locator(".map-status")).toHaveText("Red is not on this map, so it is shown as the GM sees it.");
    await expect(seeAs).toHaveValue("");
  });

  test("a table display follows its character to the map they are on", async () => {
    const w = await atTheTable("traps");
    await gmTab(gm, "Time");
    const [shown] = await Promise.all([
      gm.context.waitForEvent("page"),
      gm.page.getByRole("button", { name: "Table display" }).click(),
    ]);
    const display = { page: shown, kind: "square" };
    await shown.getByLabel("Seen as").selectOption({ label: "Seen as Red" });
    await expect(tokenOn(display, "Red")).toBeVisible();
    await expect(tokenOn(display, "Ogre")).toBeVisible();

    // Down the stair, the display goes with Red, and the GM's map stays
    await toTheCellar(w);
    await expect(shown.locator(".map-head h2")).toHaveText("The Cellar");
    await expect(tokenOn(display, "Red")).toBeVisible();
    await expect(tokenOn(display, "Ogre")).toHaveCount(0);
    await gmTab(gm, "Map");
    await expect(tokenOn(gm, "Ogre")).toBeVisible();
    await shown.close();
  });

  test("the GM's map follows the chosen character to another map, and stays when they were not on the map shown", async () => {
    const w = await atTheTable("traps");
    const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    const head = gm.page.locator(".map-head h2");
    await expect(head).not.toHaveText("The Cellar");
    // Red is chosen, and goes down the stair: the GM's map goes with them
    await tokenOn(gm, "Red").click();
    await toTheCellar(w);
    await expect(head).toHaveText("The Cellar");
    await expect(tokenOn(gm, "Red")).toBeVisible();
    // Looking at the first map by choice, with Red chosen on the cellar's, the map stays as it is
    await gm.page.locator('.map-head select[aria-label="Map"]').selectOption({ index: 0 });
    await expect(head).not.toHaveText("The Cellar");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "3" } });
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    await expect(head).not.toHaveText("The Cellar");
    expect(cellar.id).not.toBe(w.map);
  });

  test("the GM's map follows though the read which saw the chosen character go is overtaken by another", async () => {
    const w = await atTheTable("traps");
    const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    const head = gm.page.locator(".map-head h2");
    await tokenOn(gm, "Red").click();
    await expect(tokenOn(gm, "Red")).toHaveClass(/is-chosen/);
    // The first read of the cellar's map waits until a later read has begun and ended
    let letGo;
    const held = new Promise((go) => (letGo = go));
    let reads = 0;
    const cellarMap = (url) => url.pathname.endsWith(`/worlds/${w.id}/maps/${cellar.id}`);
    await gm.page.route(cellarMap, async (route) => {
      reads += 1;
      if (reads === 1) {
        await held;
      }
      await route.continue();
    });
    await toTheCellar(w);
    await expect.poll(() => reads).toBeGreaterThan(0);
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "3" } });
    await expect(head).toHaveText("The Cellar");
    letGo();
    await expect(tokenOn(gm, "Red")).toBeVisible();
    await expect(head).toHaveText("The Cellar");
    await gm.page.unroute(cellarMap);
  });

  for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
    test(`another map opens fitted for the GM who follows a creature to it, though the old map was zoomed in, at ${size.width}x${size.height}`, async () => {
      const w = await atTheTable("traps");
      const was = gm.page.viewportSize();
      await gm.page.setViewportSize(size);
      const zoom = gm.page.locator(".map-zoom");
      await gm.page.getByRole("button", { name: "Fit" }).click();
      await tokenOn(gm, "Red").click();
      const zoomIn = gm.page.getByRole("button", { name: "Zoom in" });
      for (let i = 0; i < 4; i++) {
        await zoomIn.click();
      }
      await toTheCellar(w);
      await expect(gm.page.locator(".map-head h2")).toHaveText("The Cellar");
      await expect(tokenOn(gm, "Red")).toBeVisible();
      // What it shows is what Fit shows, and it was not left at the old map's zoom
      await settled(gm.page);
      const shown = await zoom.textContent();
      await gm.page.getByRole("button", { name: "Fit" }).click();
      expect(shown).toBe(await zoom.textContent());
      await gm.page.setViewportSize(was);
    });
  }

  test("the GM is told who left the map, with Show, and Bring the others brings those still here", async () => {
    const w = await atTheTable("traps");
    const head = gm.page.locator(".map-head h2");
    const cellarId = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar").id;
    const mapOf = async (name) =>
      (await api(gm, "GET", `/worlds/${w.id}/entities`)).body.entities.find((e) => e.name === name).parent;
    // Nobody is chosen, so the GM's map does not follow Red down the stair
    await toTheCellar(w);
    const note = gm.page.locator(".map-leaver");
    await expect(note).toContainText("Red went to The Cellar.");
    await expect(head).not.toHaveText("The Cellar");
    // A player is told of no such thing
    await expect(player.page.locator(".map-leaver")).toHaveCount(0);
    // Bring the others: Blue, who stands on this map, is ticked to begin with, and a box leaves one out
    await note.getByRole("button", { name: "Bring the others" }).click();
    const box = gm.page.getByRole("dialog").getByLabel("Blue");
    await expect(box).toBeChecked();
    await box.uncheck();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Bring them" }).click();
    expect(await mapOf("Blue")).not.toBe(cellarId);
    await note.getByRole("button", { name: "Bring the others" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Bring them" }).click();
    await expect.poll(() => mapOf("Blue")).toBe(cellarId);
    // Show switches the map, and the note goes with it
    await note.getByRole("button", { name: "Show" }).click();
    await expect(head).toHaveText("The Cellar");
    await expect(note).toHaveCount(0);
  });

  test("choosing a creature leaves the map's top where it is, as To hand grows below", async () => {
    await atTheTable("square");
    const size = gm.page.viewportSize();
    const top = async () => (await gm.page.locator(".map-pane").boundingBox()).y + (await gm.page.evaluate(() => scrollY));
    for (const view of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await gm.page.setViewportSize(view);
      await gm.page.evaluate(() => scrollTo(0, 0));
      const before = await top();
      await tokenOn(gm, "Red").click();
      await expect(gm.page.locator(".to-hand-chosen")).toContainText("Red");
      expect(await top()).toBe(before);
      await gm.page.keyboard.press("Escape");
      await gm.page.mouse.click(1, 1);
      expect(await top()).toBe(before);
    }
    await gm.page.setViewportSize(size);
  });

  test("a token shows its badge, and pointing at it its card", async () => {
    await atTheTable("square");
    // Red's Life, as a bar from its sheet's badge, for the GM and Red's
    // player, and not for Blue's
    await expect(tokenOn(gm, "Red").locator(".token-bar")).toHaveCount(1);
    await expect(tokenOn(player, "Red").locator(".token-bar")).toHaveCount(1);
    await expect(tokenOn(player, "Blue").locator(".token-bar")).toHaveCount(0);
    // Pointing at Blue, Red's player sees who points, and not Blue's Life
    await player.page.mouse.move(...Object.values(await middle(tokenOn(player, "Blue"))));
    const card = player.page.locator(".map-card");
    await expect(card).toBeVisible();
    await expect(card).toContainText("Blue");
    await expect(card.locator(".sheet-row")).toContainText(/Seen by\s*Red/);
    await expect(card).not.toContainText("Life");
    await player.page.mouse.move(1, 1);
    await expect(card).toBeHidden();
  });

  test("a token which is down is crossed, and drawn beneath the rest", async () => {
    const w = await atTheTable("square");
    await expect(tokenOn(player, "Blue")).not.toHaveClass(/token-down/);
    const set = { kind: "set", entity: w.entity("Blue"), attribute: "LIF", value: { kind: "number", value: "0" } };
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, set)).status).toBe(200);
    // duel's `down` is Life at 0, which every player sees on the map
    const blue = tokenOn(player, "Blue");
    await expect(blue).toHaveClass(/token-down/);
    await expect(blue.locator(".token-down-mark")).toHaveCount(1);
    await expect(blue).toHaveAttribute("aria-label", /down/);
    const first = player.page.locator(".map-tokens > .token").first();
    await expect(first).toHaveAttribute("data-name", "Blue");
  });

  test("the GM gives a map with no positions a grid, and is asked before changing a kind", async () => {
    const id = await table(gm, "duel_dawn", [player]);
    await enter(gm, id);
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "Maps..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Kind of map").selectOption("square");
    await dialog.getByLabel("Columns").fill("9");
    await dialog.getByLabel("Rows").fill("6");
    await dialog.getByRole("button", { name: "Save" }).click();
    // With a grid it is a map, with a tab of its own
    await expect(gm.page.getByRole("tab", { name: "Map" })).toBeVisible();
    await gmTab(gm, "Map");
    await expect(gm.page.locator(".map-ground")).toBeVisible();
    await expect(gm.page.locator(".map-about")).toContainText("Square");

    await toolButton(gm, "Maps").click();
    await dialog.getByLabel("Kind of map").selectOption("hex");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toContainText("goes in the tray");
    await dialog.getByRole("button", { name: "Keep it" }).click();
    await dialog.getByLabel("Kind of map").selectOption("measured");
    await dialog.getByRole("button", { name: "Save" }).click();
    await dialog.getByRole("button", { name: "Change it" }).click();
    await expect(gm.page.locator(".map-about")).toContainText("Measured");
  });

  test("a map's heading says a cell's size in the game's larger units of distance", async () => {
    const id = await table(gm, "duel_dawn", [player]);
    await enter(gm, id);
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "Maps..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Kind of map").selectOption("square");
    await dialog.getByLabel("Columns").fill("9");
    await dialog.getByLabel("Rows").fill("6");
    const about = gm.page.locator(".map-about");
    // The game's feet, with a mile of 5280 of them (web-tests/content/systems/duel)
    const cases = [["5", "Square, 5 feet"], ["1", "Square, 1 foot"], ["5280", "Square, 1 mile"], ["15840", "Square, 3 miles"], ["5290", "Square, 1 mile and 10 feet"]];
    for (const [i, [scale, said]] of cases.entries()) {
      await dialog.getByLabel(/^Scale/).fill(scale);
      await dialog.getByRole("button", { name: "Save" }).click();
      if (i === 0) {
        await expect(gm.page.getByRole("tab", { name: "Map" })).toBeVisible();
        await gmTab(gm, "Map");
      }
      await expect(about).toContainText(said);
      if (i < cases.length - 1) {
        await toolButton(gm, "Maps").click();
      }
    }
    await expect(about).not.toContainText("15840 feet");
  });

  test("the keyboard goes through tokens, and steps your own", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    await tokenOn(player, "Red").focus();
    await page.keyboard.press("Tab");
    const blue = tokenOn(player, "Blue");
    await expect(blue).toBeFocused();
    await expect(blue).toHaveAttribute("aria-label", /Blue, \d+ feet from Red/);
    await expect(page.locator(".map-status")).toContainText("feet from Red");

    await tokenOn(player, "Red").focus();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Escape");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("Enter");
    await expect.poll(() => position(w, "Red")).toEqual({ x: "3", y: "1" });
  });

  test("clicking a token chooses it, and the side panel lists the map", async () => {
    await atTheTable("square");
    const { page } = player;
    await tokenOn(player, "Blue").click();
    await expect(page.locator(".map-chosen h3")).toHaveText("Blue");
    await expect(tokenOn(player, "Blue")).toHaveClass(/is-chosen/);
    await page.locator(".map-list").getByRole("button", { name: "Red" }).click();
    await expect(page.locator(".map-chosen h3")).toHaveText("Red");
    const ground = await spot(player, 0.5, 0.9);
    await page.mouse.click(ground.x, ground.y);
    await expect(page.locator(".map-chosen")).toHaveCount(0);
  });

  test("pointing at an action marks on the map what it would act on", async () => {
    const w = await atTheTable("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Ogre"), at: { x: "5", y: "5" } });
    await expect(tokenOn(player, "Ogre")).toBeVisible();
    const { page } = player;
    const taunt = page.locator(".actions").getByRole("button", { name: /Taunt Ogre/ });
    await expect(tokenOn(player, "Ogre")).not.toHaveClass(/is-target/);
    await taunt.hover();
    await expect(tokenOn(player, "Ogre")).toHaveClass(/is-target/);
    await expect(tokenOn(player, "Red")).not.toHaveClass(/is-target/);
    // Away from it, the mark goes
    await page.mouse.move(0, 0);
    await expect(tokenOn(player, "Ogre")).not.toHaveClass(/is-target/);
    // The keyboard's focus marks it too, until it moves on
    await taunt.focus();
    await expect(tokenOn(player, "Ogre")).toHaveClass(/is-target/);
    await taunt.blur();
    await expect(tokenOn(player, "Ogre")).not.toHaveClass(/is-target/);
  });

  test("an action wanting a route asks on the map, and the list keeps working", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    await page.getByRole("button", { name: /Walk/ }).click();
    await expect(page.locator(".map-status")).toContainText("click where to go");
    await expect(page.locator(".map-reach").first()).toBeVisible();
    await page.getByRole("button", { name: "Cancel" }).click();
    await expect(page.locator(".map-reach")).toHaveCount(0);
    await page.getByRole("button", { name: /Brag/ }).click();
    await expect(page.locator(".view-panel.log")).toContainText("Red brag.");
    await page.getByRole("button", { name: /Walk/ }).click();
    await expect(page.locator(".map-reach").first()).toBeVisible();
    const box = await tokenOn(player, "Red").boundingBox();
    await page.mouse.click(box.x + box.width * 2.5, box.y + box.height / 2);
    await expect.poll(() => position(w, "Red")).not.toEqual(["1", "1"]);
    await expect(page.getByRole("button", { name: "Cancel" })).toHaveCount(0);
  });

  test("on a phone the map takes the screen, the actions are a sheet from the dock, and the panel folds away", async () => {
    await atTheTable("hex");
    const { page } = player;
    await page.setViewportSize({ width: 390, height: 800 });
    await expect(page.locator(".actions")).toBeHidden();
    const stage = await page.locator(".map-stage").boundingBox();
    expect(stage.width).toBeGreaterThan(340);
    expect(stage.height).toBeGreaterThan(300);
    // The actions are a sheet over the map, opened from the dock at the foot
    await page.locator(".turn-dock").getByRole("button", { name: "Actions", exact: true }).click();
    await expect(page.locator(".actions")).toBeVisible();
    await page.getByRole("button", { name: /Brag/ }).click();
    await page.locator(".turn-dock").getByRole("button", { name: "Hide actions" }).click();
    await expect(page.locator(".actions")).toBeHidden();
    // Panel opens the other panels under the map
    await expect(page.locator(".view-panel.log")).toBeHidden();
    await page.getByRole("button", { name: "Panel" }).click();
    await expect(page.locator(".view-panel.log")).toContainText("Red brag.");
    await page.getByRole("button", { name: "Panel" }).click();
    await expect(page.locator(".view-panel.log")).toBeHidden();
    await page.setViewportSize({ width: 1280, height: 860 });
  });

  test("a player's map is fitted again as its frame grows, so it fills the frame, not its top half", async () => {
    await atTheTable("square");
    const { page } = player;
    await page.setViewportSize({ width: 1366, height: 768 });
    const high = async (selector) => (await page.locator(selector).boundingBox()).height;
    await expect.poll(async () => (await high(".map-ground")) / (await high(".map-stage"))).toBeGreaterThan(0.85);
    // The frame is squeezed while the window stays as it is, then let go
    await page.evaluate(() => {
      window.dispatchEvent(new Event("resize"));
      const pane = document.querySelector(".map-pane");
      pane.style.setProperty("height", "420px", "important");
      pane.style.setProperty("min-height", "0", "important");
      pane.style.alignSelf = "start";
    });
    await expect.poll(() => high(".map-stage")).toBeLessThan(440);
    const filling = async () => (await high(".map-ground")) / (await high(".map-stage"));
    await expect.poll(async () => {
      const f = await filling();
      return f > 0.85 && f <= 1;
    }).toBe(true);
    const squeezed = await high(".map-ground");
    await page.evaluate(() => document.querySelector(".map-pane").removeAttribute("style"));
    await expect.poll(() => high(".map-stage")).toBeGreaterThan(500);
    // The picture grew with its frame
    await expect.poll(async () => {
      const f = await filling();
      return f > 0.85 && f <= 1;
    }).toBe(true);
    expect(await high(".map-ground")).toBeGreaterThan(squeezed + 50);
    await page.setViewportSize({ width: 1280, height: 860 });
  });

  test("a scenario with no map keeps its old page", async () => {
    const id = await table(gm, "duel_dawn", [player]);
    await enter(player, id);
    await expect(player.page.locator(".actions")).toBeVisible();
    await expect(player.page.locator(".map-pane")).toHaveCount(0);
  });

  test("the Move dialog's To lists places and holders, not every entity", async () => {
    const w = await atTheTable("square");
    await choose(gm, "Red");
    await gm.page.locator(".detail").getByRole("button", { name: "Move", exact: true }).click();
    const choices = gm.page.getByRole("dialog").getByRole("combobox", { name: "To" }).locator("option");
    await expect(choices).not.toHaveCount(0);
    const options = await choices.allTextContents();
    const everyone = (await api(gm, "GET", `/worlds/${w.id}/entities`)).body.entities.length;
    expect(options.length).toBeGreaterThan(0);
    expect(options.length).toBeLessThan(everyone - 1);
    expect(options).not.toContain("Barrel");
    expect(options).not.toContain("Blue");
    // In the order a GM looks: the places, then the party, then the rest, each
    // in a group, so the party is not found among a world's monsters
    const groups = await gm.page.getByRole("dialog").getByRole("combobox", { name: "To" }).locator("optgroup").evaluateAll((els) => els.map((e) => e.label));
    const order = ["Places", "The party", "Everything else"];
    expect(groups).toEqual(order.filter((g) => groups.includes(g)));
    if (groups.length > 0) {
      expect(groups[0]).toBe("Places");
    }
  });

  test("a player and the GM are told what free move is for", async () => {
    await atTheTable("square");
    await gm.page.getByRole("combobox", { name: "Free move" }).selectOption("true");
    await expect(gm.page.locator(".map-notice")).toContainText("for everyone, players too");
    await expect(player.page.locator(".map-notice")).toHaveText("Free move is on. Moving does not use the rules: doors and traps do not go off.");
    await expect(gm.page.getByRole("combobox", { name: "Free move" }).locator("option", { hasText: "on, for everyone" })).toHaveCount(1);
  });

  test("the GM's tools are apart from everyone's, and a token says you play it", async () => {
    await atTheTable("square");
    const everyone = ["Select", "Ruler", "Ping", "Draw"];
    const design = gm.page.getByRole("group", { name: "Design tools" });
    await expect(design.locator(".map-tool-heading")).toHaveText("Design tools");
    await expect(design.getByRole("button")).toHaveText(["Select many", "Walls", "Doors", "Land", "Areas", "Sites", "Triggers", "Fog", "Light", "Overlay", "Maps", "Undo"]);
    for (const tool of everyone) {
      await expect(toolButton(gm, tool)).toBeVisible();
      await expect(design.getByRole("button", { name: tool, exact: true })).toHaveCount(0);
    }
    // A player sees none of the group
    await expect(player.page.getByRole("group", { name: "Design tools" })).toHaveCount(0);
    for (const tool of everyone) {
      await expect(toolButton(player, tool)).toBeVisible();
    }
    // As the seat chooser says it
    await tokenOn(player, "Red").focus();
    await expect(tokenOn(player, "Red")).toHaveAttribute("aria-label", /you play it/);
    await expect(tokenOn(player, "Red")).not.toHaveAttribute("aria-label", /your character/);
    // The GM, with the creature chosen, does not play it
    await tokenOn(gm, "Red").click();
    await expect(tokenOn(gm, "Red")).not.toHaveAttribute("aria-label", /you play it/);
    // The player's own token is marked by a shape, not by colour alone
    await expect(tokenOn(player, "Red").locator(".token-yours-mark")).toHaveCount(1);
    await expect(tokenOn(player, "Blue").locator(".token-yours-mark")).toHaveCount(0);
    await expect(tokenOn(gm, "Red").locator(".token-yours-mark")).toHaveCount(0);
  });

  test("a mark on a token, Bloodied's B, has a legend, and its words in the token's name", async () => {
    const w = await atTheTable("square");
    await expect(gm.page.locator(".map-legend")).not.toContainText("Marks:");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Ogre"), at: { x: "5", y: "5" } });
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "set", entity: w.entity("Ogre"), attribute: "LIF", value: { kind: "number", value: "2" } });
    await expect(gm.page.locator(".map-legend")).toContainText("Marks: B Bloodied (Ogre)");
    await expect(tokenOn(gm, "Ogre")).toHaveAttribute("aria-label", /Bloodied/);
  });

  test("opening the Layers tool does not take the map's view away", async () => {
    const w = await atTheTable("square");
    const stage = gm.page.locator(".map-stage");
    for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await gm.page.setViewportSize(size);
      await expect(toolButton(gm, "Select")).toBeVisible();
      const visible = async () => {
        // The part of the map's stage in the window, which the tool's rows must not take
        const box = await stage.boundingBox();
        const top = Math.max(box.y, 0);
        const bottom = Math.min(box.y + box.height, size.height);
        return { box, height: bottom - top };
      };
      const closed = await visible();

      await toolButton(gm, "Layers").click();
      await expect(gm.page.locator(".map-options")).toBeVisible();

      const open = await visible();
      expect(open.box.y).toBeGreaterThanOrEqual(closed.box.y - 1);
      expect(open.box.height).toBeGreaterThanOrEqual(closed.box.height - 1);
      expect(open.height).toBeGreaterThanOrEqual(closed.height - 1);
      await toolButton(gm, "Select").click();
    }
    expect(w.id).toBeTruthy();
  });

  test("two marks of one first letter are told apart on the tokens and in the legend", async () => {
    const w = await atTheTable("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Ogre"), at: { x: "5", y: "5" } });
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "set", entity: w.entity("Ogre"), attribute: "LIF", value: { kind: "number", value: "1" } });
    await expect(gm.page.locator(".map-legend")).toContainText("Marks: Bli Blinded (Ogre), Blo Bloodied (Ogre)");
    await expect(tokenOn(gm, "Ogre").locator(".token-badge text")).toHaveText(["Blo", "Bli"]);
  });

  test("a trigger's pin with no note is titled by its label alone", async () => {
    const w = await world("square");
    const made = await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "trigger",
      map: w.map,
      add: { on: "enter", cells: [{ x: "4", y: "1" }], who: { kind: "seats" }, label: "bare", does: { kind: "move", to: w.map } },
    });
    expect(made.status).toBe(200);
    await enter(gm, w.id);
    await toolButton(gm, "Triggers").click();
    await expect(gm.page.locator(".map-trigger-pin")).toHaveCount(1);
    await expect(gm.page.locator(".map-trigger-pin title")).toHaveText("bare");
  });

  test("a read of the map which a later one overtakes changes nothing", async () => {
    const w = await world("square");
    const add = (x, label) => api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "trigger",
      map: w.map,
      add: { on: "enter", cells: [{ x: String(x), y: "1" }], who: { kind: "seats" }, remind: label, label },
    });
    await add(1, "first");
    await enter(gm, w.id);
    const { page } = gm;
    await expect(page.locator(".map-trigger-pin")).toHaveCount(1);

    // The next read of the triggers is answered as it was asked, but late.
    let release;
    const late = new Promise((r) => { release = r; });
    let held = false;
    await page.route(/\/maps\/\d+\/triggers$/, async (route) => {
      if (held) {
        return route.continue();
      }
      held = true;
      const response = await passOn(route);
      await late;
      await route.fulfill({ response });
    });
    await add(2, "second");
    await expect.poll(() => held).toBe(true);
    await add(3, "third");
    await expect(page.locator(".map-trigger-pin")).toHaveCount(3);

    // The late answer, of two, comes, and is not kept.
    release();
    await page.waitForTimeout(200);
    await page.evaluate(() => charming.render());
    await expect(page.locator(".map-trigger-pin")).toHaveCount(3);
    await page.unroute(/\/maps\/\d+\/triggers$/);
  });

  test("a box chooses what is in it", async () => {
    await atTheTable("square");
    await toolButton(gm, "Select many").click();
    await drag(gm, await spot(gm, 0.01, 0.01), await spot(gm, 0.3, 0.3));
    await expect(gm.page.locator(".token.is-picked")).toHaveCount(1);
    await expect(gm.page.locator(".map-options")).toContainText("Chosen: Red");
  });

  test("a box on the map and the world list's tick boxes choose the same", async () => {
    await atTheTable("square");
    const tick = (name) => gm.page.getByRole("checkbox", { name: `Select ${name}`, exact: true }).first();
    await toolButton(gm, "Select many").click();
    await drag(gm, await spot(gm, 0.01, 0.01), await spot(gm, 0.3, 0.3));
    await expect(gm.page.locator(".token.is-picked")).toHaveCount(1);
    await gmTab(gm, "The world");
    // What the box chose is ticked in the list, to act on with Commands or Ask
    await expect(tick("Red")).toBeChecked();
    await expect(gm.page.locator(".selection")).toContainText("1 selected");
    // And a tick in the list is chosen on the map
    await tick("Blue").check();
    await gmTab(gm, "Map");
    await expect(gm.page.locator(".token.is-picked")).toHaveCount(2);
    await expect(gm.page.locator(".map-options")).toContainText("Chosen: Red, Blue");
    // Clearing the list clears the map
    await gmTab(gm, "The world");
    await gm.page.locator(".selection").getByRole("button", { name: "Clear" }).click();
    await gmTab(gm, "Map");
    await expect(gm.page.locator(".token.is-picked")).toHaveCount(0);
  });

  test("Move to map takes what is chosen to another map, and the GM can bring everyone", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "create", name: "Yard", entity_type: "place" });
    const list = (await api(gm, "GET", `/worlds/${w.id}/entities`)).body.entities;
    const yard = list.find((e) => e.name === "Yard").id;
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "map", map: yard, set: { grid: "square" } });
    await page.reload();
    await expect(tokenOn(gm, "Barrel").or(tokenOn(gm, "Red")).first()).toBeVisible();
    await page.keyboard.down("Shift");
    await tokenOn(gm, "Red").click();
    await page.keyboard.up("Shift");
    await page.getByRole("button", { name: "Move to map..." }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("combobox", { name: "To which map" }).selectOption({ label: "Yard" });
    await dialog.getByRole("button", { name: "Move them" }).click();
    await expect(tokenOn(gm, "Red")).toHaveCount(0);
    const yardMap = async () => (await api(gm, "GET", `/worlds/${w.id}/maps/${yard}`)).body;
    await expect.poll(async () => (await yardMap()).tray.map((i) => i.name)).toContain("Red");

    // Bring everyone back.
    await toolButton(gm, "Maps").click();
    await dialog.getByRole("button", { name: "Bring everyone here" }).click();
    // The pit has no entry, so Red stands near what is there, not in the tray
    await expect.poll(async () => (await read(w)).tokens.map((i) => i.name)).toContain("Red");
    expect((await read(w)).tray.map((i) => i.name)).not.toContain("Red");
  });

  test("Start a fight… is on the map's bar, with those chosen ticked, and gone as the fight runs", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await page.setViewportSize({ width: 1366, height: 768 });
    const start = page.locator(".map-bar").getByRole("button", { name: "Start a fight…" });
    await expect(start).toBeVisible();
    const bar = async () => (await page.locator(".map-bar").boundingBox()).height;
    const wide = await bar();
    // Those chosen on the map are ticked, and no others
    await page.keyboard.down("Shift");
    await tokenOn(gm, "Red").click();
    await page.keyboard.up("Shift");
    await start.click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Start an Encounter");
    await expect(dialog.getByLabel("Red")).toBeChecked();
    await expect(dialog.getByLabel("Ogre")).not.toBeChecked();
    await dialog.getByRole("button", { name: "Start" }).click();
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(start).toHaveCount(0);
    expect((await api(gm, "GET", `/worlds/${w.id}`)).body.turns.participants).toHaveLength(1);
    // The bar keeps its height, with the button and without it
    expect(await bar()).toBe(wide);
    await page.setViewportSize({ width: 1280, height: 860 });
  });

  test("an item lying on the map is drawn as an item, not a creature or a barrel", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const made = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "create", name: "Lucky charm", entity_type: "charm", location: w.map });
    expect(made.body.kind).toBe("accepted");
    const charm = (await api(gm, "GET", `/worlds/${w.id}/entities`)).body.entities.find((e) => e.name === "Lucky charm").id;
    const placed = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: charm, at: { x: "3", y: "3" } });
    expect(placed.body.kind).toBe("accepted");
    await expect(page.locator('.token[data-name="Lucky charm"] .token-item')).toHaveCount(1);
    await expect(page.locator('.token[data-name="Red"] .token-item')).toHaveCount(0);
    await expect(page.locator('.token[data-name="Red"] circle.token-body')).toHaveCount(1);
  });

  test("a token stepped by the keyboard does not hold the map back: what the world did meanwhile is drawn once the step is given up", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    const blue = await middle(tokenOn(gm, "Blue"));
    await tokenOn(gm, "Red").focus();
    await page.keyboard.press("ArrowRight");
    await expect(page.locator(".map-status")).toContainText("Enter to go");
    // The world moves Blue meanwhile, and the page hears it
    const placed = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "4", y: "5" } });
    expect(placed.body.kind).toBe("accepted");
    await expect.poll(() => page.evaluate(() => {
      const at = charming.session.map?.tokens?.find((t) => t.name === "Blue")?.at;
      return Array.isArray(at) ? at[1] : at?.y;
    })).toBe("5");
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await middle(tokenOn(gm, "Blue"))).y).not.toBeCloseTo(blue.y, 0);
  });

  test("a pinch zooms the map", async ({ browser }) => {
    const w = await world("square");
    const touching = await signedIn(browser, "gm", { hasTouch: true });
    await enter(touching, w.id);
    const { page, context } = touching;
    const touch = { page };
    await expect(tokenOn(touch, "Red")).toBeVisible();
    const box = await page.locator(".map-stage").boundingBox();
    const [cx, cy] = [box.x + box.width / 2, box.y + box.height / 2];
    const percent = async () => parseInt(await page.locator(".map-zoom").textContent(), 10);
    const before = await percent();
    const client = await context.newCDPSession(page);
    const touches = (gap) => [{ x: cx - gap, y: cy, id: 1 }, { x: cx + gap, y: cy, id: 2 }];
    const send = (type, points) => client.send("Input.dispatchTouchEvent", { type, touchPoints: points });
    await send("touchStart", touches(30));
    await send("touchMove", touches(60));
    await send("touchMove", touches(120));
    await send("touchEnd", []);
    await expect.poll(percent).toBeGreaterThan(before);
    await context.close();
  });
});
