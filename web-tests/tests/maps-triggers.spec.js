// Triggers on a map, set by the GM and set off by those who walk or are put there
// (see Triggers for the GM in docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn } = require("./helpers");
const { KINDS, mapTable } = require("./map-table");

test.describe("triggers on a map", () => {
  const { gm, player, world, read, position, tokenOn, middle, settled, spot, drag, atTheTable, nextTo, turnOf, toolButton } = mapTable();

  for (const kind of KINDS) {
    test(`a GM sets a reminder by right-click, and only they hear of it, on ${kind}`, async () => {
      await atTheTable(kind);
      const { page } = gm;

      // Next to Red, where Red can walk.
      const { from, to } = await nextTo(player, "Red", 1);
      const box = await page.locator(".map-ground").boundingBox();
      const shown = await player.page.locator(".map-ground").boundingBox();
      const spot = {
        x: box.x + ((to.x - shown.x) / shown.width) * box.width,
        y: box.y + ((to.y - shown.y) / shown.height) * box.height,
      };
      await page.mouse.click(spot.x, spot.y, { button: "right" });
      const dialog = page.getByRole("dialog");
      await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
      await dialog.getByRole("textbox", { name: "Note" }).fill("The ghost asks for Boris.");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();

      // On the map for the GM, and nowhere for the player.
      await expect(page.locator(".map-trigger-pin")).toHaveCount(1);
      await expect(player.page.locator(".map-trigger-pin")).toHaveCount(0);
      const seen = await player.page.content();
      expect(seen).not.toContain("Boris");

      await drag(player, from, to);
      if (await player.page.getByRole("dialog").isVisible()) {
        await player.page.getByRole("dialog").getByRole("button", { name: /Walk/ }).click();
      }
      const note = page.locator(".map-reminders");
      await expect(note).toContainText("The ghost asks for Boris.");
      await expect(page.locator(".map-ping")).not.toHaveCount(0);
      await expect(player.page.locator(".map-reminders")).toHaveCount(0);
      expect(await player.page.content()).not.toContain("Boris");

      // It stays across a reload, until cleared.
      await page.reload();
      await expect(note).toContainText("The ghost asks for Boris.");
      await expect(page.locator(".map-trigger-pin.is-spent")).toHaveCount(1);
      await note.getByRole("button", { name: "Remind me again" }).click();
      await expect(note).toHaveCount(0);
      await expect(page.locator(".map-trigger-pin.is-spent")).toHaveCount(0);
    });
  }

  test("the player whose character is asked answers, and stops a walk", async () => {
    const w = await atTheTable("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "set",
      entity: w.entity("Red"),
      attribute: "TRIPS",
      value: { kind: "bool", value: true },
    });
    await api(
      gm,
      "POST",
      `/worlds/${w.id}/actions`,
      { action: "walk", inputs: { route: { kind: "path", points: [{ x: "9", y: "1" }, { x: "10", y: "1" }, { x: "11", y: "1" }] } } },
      { "Charming-Character": "blue" },
    );
    // The GM is told whose player answers, not "Waiting for Red" as if it were theirs
    await expect(gm.page.locator(".waits")).toContainText(/Waiting for Red's player, [^:]+: Trip Blue/);
    await player.page.getByRole("button", { name: "Yes", exact: true }).click();
    await expect.poll(() => position(w, "Blue")).toEqual({ x: "10", y: "1" });
    await expect(player.page.locator(".said.error")).toHaveCount(0);
  });

  for (const kind of KINDS) {
    for (const yes of [true, false]) {
      test(`${kind}: a reaction part way through a walk, answered ${yes ? "yes" : "no"}`, async () => {
        const w = await atTheTable(kind);
        await api(gm, "POST", `/worlds/${w.id}/edits`, {
          kind: "set",
          entity: w.entity("Blue"),
          attribute: "TRIPS",
          value: { kind: "bool", value: true },
        });
        const before = await position(w, "Red");
        const drawn = await tokenOn(player, "Red").getAttribute("transform");
        player.kind = kind;
        const { from, to } = await nextTo(player, "Red", 3);
        await drag(player, from, to);

        // Blue has no player, so the GM answers, and everyone sees how far Red got.
        const asked = gm.page.getByRole("button", { name: "Yes", exact: true });
        await expect(asked).toBeVisible();
        await expect(player.page.getByRole("button", { name: "Yes", exact: true })).toHaveCount(0);
        // Who answers is said to each: the GM reads it is theirs
        await expect(gm.page.locator(".waits")).toContainText("Your answer for Blue: ");
        await expect(player.page.locator(".waits")).toContainText("Waiting for the GM, for Blue: ");
        await expect.poll(() => tokenOn(player, "Red").getAttribute("transform")).not.toEqual(drawn);
        const partWay = await tokenOn(player, "Red").getAttribute("transform");
        await expect.poll(() => tokenOn(gm, "Red").getAttribute("transform")).not.toEqual(drawn);
        const reached = await position(w, "Red");
        expect(reached).not.toEqual(before);

        await gm.page.getByRole("button", { name: yes ? "Yes" : "No", exact: true }).click();
        await expect(asked).toHaveCount(0);
        if (yes) {
          // It stops where it was, on the world as well as on both screens.
          await expect.poll(() => position(w, "Red")).toEqual(reached);
          await gmTab(gm, "Log");
          await expect(gm.page.locator(".log")).toContainText("Red walk.");
          await gmTab(gm, "Map");
          await expect(tokenOn(player, "Red")).toHaveAttribute("transform", partWay);
        } else {
          await expect.poll(() => position(w, "Red")).not.toEqual(reached);
          await expect.poll(() => tokenOn(player, "Red").getAttribute("transform")).not.toEqual(partWay);
        }
        await expect(player.page.locator(".said.error")).toHaveCount(0);
      });
    }

    test(`${kind}: a GM's trigger stops a walk, and the player is not told why`, async () => {
      const w = await atTheTable(kind);
      const { page } = gm;
      player.kind = kind;

      // One cell along a walk of three.
      const { from, to } = await nextTo(player, "Red", 1);
      const far = (await nextTo(player, "Red", 3)).to;
      const box = await page.locator(".map-ground").boundingBox();
      const shown = await player.page.locator(".map-ground").boundingBox();
      await page.mouse.click(
        box.x + ((to.x - shown.x) / shown.width) * box.width,
        box.y + ((to.y - shown.y) / shown.height) * box.height,
        { button: "right" },
      );
      const dialog = page.getByRole("dialog");
      await dialog.getByRole("textbox", { name: "Note" }).fill("The floor gives way.");
      await dialog.getByRole("checkbox", { name: "Stop them there" }).check();
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();

      const before = await position(w, "Red");
      await drag(player, from, far);
      await expect(page.locator(".map-reminders")).toContainText("The floor gives way.");
      await expect.poll(() => position(w, "Red")).not.toEqual(before);
      await gmTab(gm, "Log");
      await expect(gm.page.locator(".log")).toContainText("Red walk.");
      await gmTab(gm, "Map");

      // It got past where it started, and not as far as it was dragged.
      const stopped = await middle(tokenOn(player, "Red"));
      expect(stopped.x).toBeGreaterThan(from.x);
      expect(stopped.x).toBeLessThan((to.x + far.x) / 2);
      expect(await player.page.content()).not.toContain("floor gives way");
    });
  }

  test("the GM drops a creature on a trigger and chooses to walk it by the rules or to place it", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    // Three spots along from Red, each with a trigger which stops, and the
    // cell beside Red with none
    const spots = [];
    for (const cells of [2, 3, 4]) {
      spots.push((await nextTo(gm, "Red", cells)).to);
    }
    for (const [i, at] of spots.entries()) {
      await page.mouse.click(at.x, at.y, { button: "right" });
      const note = page.getByRole("dialog");
      await note.getByRole("textbox", { name: "Note" }).fill(`Floor ${i}.`);
      await note.getByRole("checkbox", { name: "Stop them there" }).check();
      await note.getByRole("button", { name: "Save" }).click();
      await expect(note).toBeHidden();
    }
    const [first] = spots;

    // Walked by the rules: Red's own walk, so what is in the way applies
    const start = await position(w, "Red");
    await drag(gm, await middle(tokenOn(gm, "Red")), first);
    const asked = page.getByRole("dialog");
    await expect(asked).toContainText("Move Red");
    // The trigger where it was dropped, by name in words, not another's
    await expect(asked).toContainText("Walking there sets off the spot at 3, 1");
    await expect(asked).toContainText("Placing them sets nothing off");
    await asked.getByRole("button", { name: /Walk by the rules: Walk/ }).click();
    await expect.poll(() => position(w, "Red")).not.toEqual(start);
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red walk.");
    await gmTab(gm, "Map");

    // Dropped where nothing would be set off, though Red could walk there:
    // placed, with no question
    const walked = await position(w, "Red");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", -1)).to);
    await expect.poll(() => position(w, "Red")).not.toEqual(walked);
    await expect(page.getByRole("dialog")).toBeHidden();
    // and the map's status line says it was placed, not walked
    await expect(page.locator(".map-status")).toContainText("Red was placed, not walked: a drag spends no movement");

    // Placed on a trigger: the edit, and the GM is told it set nothing off
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Red"), at: start });
    await expect.poll(() => position(w, "Red")).toEqual(start);
    const away = await position(w, "Red");
    // Each drop is worked out as it is made, from where Red is then, as the
    // map is fitted again as the page around it changes (Reminders under it,
    // a bar on two lines)
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 3)).to);
    await expect(page.getByRole("dialog")).toContainText("Walking there sets off the spot at 4, 1");
    await page.getByRole("dialog").getByRole("button", { name: "Place them there" }).click();
    await expect(page.locator(".said")).toContainText("Red was placed, not walked");
    await expect.poll(() => position(w, "Red")).not.toEqual(away);

    // Closing the question puts it back
    const placed = await position(w, "Red");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 1)).to);
    await expect(page.getByRole("dialog")).toContainText("Move Red");
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toBeHidden();
    expect(await position(w, "Red")).toEqual(placed);
  });

  // A trap is a zone with a trigger, not a map's trigger, as a fifth edition game's is (see
  // Actions on the map in docs/page/maps.md): a drop onto its cells asks as well
  test("the GM drops a creature onto a trap which is a zone, and is asked as for a trigger", async () => {
    const w = await atTheTable("flagstone");
    const { page } = gm;
    // The server lists it for the GM: its cells, and what it does
    const { zone_triggers: listed } = (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}/triggers`)).body;
    expect(listed.map((t) => [t.name, t.label])).toEqual([["flagstone.tilt", "The tilting flagstone"]]);

    // Four cells along from Red: onto the flagstone
    const start = await position(w, "Red");
    await drag(gm, await middle(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 4)).to);
    const asked = page.getByRole("dialog");
    await expect(asked).toContainText("Move Red");
    await expect(asked).toContainText("Walking there sets off The tilting flagstone");
    await expect(asked).toContainText("Placing them sets nothing off");
    await expect(asked.getByRole("button", { name: /Walk by the rules/ })).toBeVisible();
    await asked.getByRole("button", { name: "Place them there" }).click();
    await expect(page.locator(".said")).toContainText("Red was placed, not walked: a drag sets off nothing, so The tilting flagstone has not happened");
    await expect.poll(() => position(w, "Red")).not.toEqual(start);

    // A cell beside it is placed with no question
    const placed = await position(w, "Red");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", -2)).to);
    await expect.poll(() => position(w, "Red")).not.toEqual(placed);
    await expect(page.getByRole("dialog")).toBeHidden();
  });

  test("in a fight, the GM's drop offers the rules' walk, or says a placing spends no movement", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await gmTab(gm, "Turns");
    await page.getByRole("button", { name: "Start encounter" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(page.getByRole("button", { name: "End encounter" })).toBeVisible();
    await turnOf(w, "Red");
    await gmTab(gm, "Map");
    // Red's turn: asked
    const { from, to } = await nextTo(gm, "Red", 1);
    await drag(gm, from, to);
    const asked = page.getByRole("dialog");
    await expect(asked).toContainText("A fight is on");
    await expect(asked).toContainText("Placing them spends none");
    await expect(asked.getByRole("button", { name: /Walk by the rules/ })).toBeVisible();
    await asked.getByRole("button", { name: "Place them there" }).click();
    await expect(page.locator(".said")).toContainText("a drag spends no movement");
    // A pit has no way to walk: placed at once, and said
    const pit = await position(w, "Hidden Pit");
    await drag(gm, await middle(tokenOn(gm, "Hidden Pit")), await spot(gm, 0.5, 0.2));
    await expect.poll(() => position(w, "Hidden Pit")).not.toEqual(pit);
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(page.locator(".said")).toContainText("Hidden Pit was placed, not walked: a drag spends no movement");
  });

  test("a group dragged together is placed with a word, and in a fight walked by the rules or placed", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "3" } });
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    await gmTab(gm, "The world");
    for (const name of ["Red", "Blue"]) {
      await page.getByRole("checkbox", { name: `Select ${name}`, exact: true }).first().check();
    }
    await gmTab(gm, "Map");
    await expect(page.locator(".token.is-picked")).toHaveCount(2);

    // Nothing in the way: placed together with no question, and said so
    const red = await position(w, "Red");
    const blue = await position(w, "Blue");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 1)).to);
    await expect.poll(() => position(w, "Red")).not.toEqual(red);
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(page.locator(".map-status")).toContainText("2 were placed together, not walked: a drag spends no movement and sets nothing off");
    const shifted = (a, b) => ({ x: Number(b.x) - Number(a.x), y: Number(b.y) - Number(a.y) });
    const by = shifted(red, await position(w, "Red"));
    expect(shifted(blue, await position(w, "Blue"))).toEqual(by);

    // In a fight it asks, as one token does; closing it puts them back
    await gmTab(gm, "Turns");
    await page.getByRole("button", { name: "Start encounter" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(page.getByRole("button", { name: "End encounter" })).toBeVisible();
    await turnOf(w, "Red");
    await gmTab(gm, "Map");
    const held = await position(w, "Red");
    const heldBlue = await position(w, "Blue");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 1)).to);
    const asked = page.getByRole("dialog");
    await expect(asked).toContainText("Move Red and 1 more");
    await expect(asked).toContainText("A fight is on");
    await page.keyboard.press("Escape");
    await expect(asked).toBeHidden();
    expect(await position(w, "Red")).toEqual(held);
    expect(await position(w, "Blue")).toEqual(heldBlue);

    // Walked by the rules: each its own walk, on the Timeline
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 1)).to);
    await asked.getByRole("button", { name: /Walk each by the rules/ }).click();
    await expect.poll(() => position(w, "Red")).not.toEqual(held);
    await expect(page.locator(".said")).toContainText("Red, Blue walked by the rules");
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red walk.");
    await gmTab(gm, "Map");

    // Or placed together, and said so
    const placedRed = await position(w, "Red");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", -1)).to);
    await asked.getByRole("button", { name: "Place them there" }).click();
    await expect.poll(() => position(w, "Red")).not.toEqual(placedRed);
    await expect(page.locator(".said")).toContainText("2 were placed together, not walked: a drag spends no movement");
  });

  test("the GM's choice to walk is kept for the world, and the Maps dialog changes it", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await gmTab(gm, "Turns");
    await page.getByRole("button", { name: "Start encounter" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(page.getByRole("button", { name: "End encounter" })).toBeVisible();
    await turnOf(w, "Red");
    await gmTab(gm, "Map");
    // Asked once, with the choice to keep
    const start = await position(w, "Red");
    const { from, to } = await nextTo(gm, "Red", 1);
    await drag(gm, from, to);
    const asked = page.getByRole("dialog");
    await asked.getByRole("checkbox", { name: /every time in this world/ }).check();
    await asked.getByRole("button", { name: /Walk by the rules/ }).click();
    await expect.poll(() => position(w, "Red")).not.toEqual(start);
    // Dropped again: walked, with no question, and said so
    const walked = await position(w, "Red");
    const again = await nextTo(gm, "Red", 1);
    await drag(gm, await settled(tokenOn(gm, "Red")), again.to);
    await expect.poll(() => position(w, "Red")).not.toEqual(walked);
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(page.locator(".said")).toContainText("walked by the rules. You chose this for the world's drops");
    // The Maps dialog says it, and changes it back to asking
    await toolButton(gm, "Maps").click();
    const choice = page.getByRole("dialog").getByRole("combobox", { name: "When I drop a token in a fight or on a trigger" });
    await expect(choice).toHaveValue("walk");
    await choice.selectOption("ask");
    await page.keyboard.press("Escape");
    const last = await position(w, "Red");
    await drag(gm, await settled(tokenOn(gm, "Red")), (await nextTo(gm, "Red", 1)).to);
    await expect(page.getByRole("dialog")).toContainText("A fight is on");
    await page.keyboard.press("Escape");
    expect(await position(w, "Red")).toEqual(last);
  });

  test("the Triggers tool lists, changes, sets again and removes", async () => {
    const w = await world("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "trigger",
      map: w.map,
      add: { on: "enter", cells: [{ x: "2", y: "1" }], who: { kind: "seats" }, remind: "First note", label: "the spot" },
    });
    await enter(gm, w.id);
    const { page } = gm;
    await page.locator(".map-toolbar").getByRole("button", { name: "Triggers", exact: true }).click();
    const row = page.locator(".map-trigger");
    await expect(row).toContainText("First note");
    await expect(row).toContainText("on");
    await row.getByRole("button", { name: "Edit the spot" }).click();
    await page.getByRole("dialog").getByRole("textbox", { name: "Note" }).fill("Second note");
    await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
    await expect(row).toContainText("Second note");
    await row.getByRole("button", { name: "Switch off the spot" }).click();
    await expect(row.locator(".map-trigger-state")).toHaveText("off");
    await expect(page.locator(".map-trigger-pin.is-spent")).toHaveCount(1);
    await row.getByRole("button", { name: "Switch on the spot" }).click();
    await expect(row.locator(".map-trigger-state")).toHaveText("on");
    await row.getByRole("button", { name: "Remove the spot" }).click();
    await expect(row).toHaveCount(0);
    await expect(page.locator(".map-trigger-pin")).toHaveCount(0);
  });

  test("two GMs share one list, and the first to clear a note clears it for both", async ({ browser }) => {
    const w = await world("square");
    const second = await signedIn(browser, "gm");
    await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "trigger",
      map: w.map,
      add: { on: "enter", cells: [{ x: "3", y: "3" }], who: { kind: "seats" }, remind: "Shared note" },
    });
    await enter(gm, w.id);
    await enter(second, w.id);
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Red"), at: { x: "3", y: "3" } });
    await expect(gm.page.locator(".map-reminders")).toContainText("Shared note");
    await expect(second.page.locator(".map-reminders")).toContainText("Shared note");
    await second.page.locator(".map-reminders").getByRole("button", { name: "Done" }).click();
    await expect(second.page.locator(".map-reminders")).toHaveCount(0);
    await expect(gm.page.locator(".map-reminders")).toHaveCount(0);
    await second.context.close();
  });

  for (const kind of KINDS) {
    test(`${kind}: everyone can draw, and the author or the GM rubs it out`, async () => {
      const w = await atTheTable(kind);
      await toolButton(player, "Draw").click();
      await player.page.locator(".map-options select").first().selectOption("arrow");
      await drag(player, await spot(player, 0.2, 0.2), await spot(player, 0.5, 0.6));
      await expect(gm.page.locator(".map-drawings .map-drawing")).toHaveCount(2);
      await expect(player.page.locator(".map-drawings .map-drawing")).toHaveCount(2);

      // The GM's own, for the GM alone.
      await toolButton(gm, "Draw").click();
      await gm.page.getByLabel("GM only").check();
      await gm.page.locator(".map-options select").first().selectOption("box");
      await drag(gm, await spot(gm, 0.6, 0.2), await spot(gm, 0.8, 0.6));
      await expect(gm.page.locator(".map-drawings rect.map-drawing")).toHaveCount(1);
      await expect(player.page.locator(".map-drawings rect.map-drawing")).toHaveCount(0);

      await player.page.locator(".map-options").getByRole("button", { name: "Remove arrow" }).click();
      await expect(gm.page.locator(".map-drawings polyline.map-drawing")).toHaveCount(0);
      expect((await read(w)).drawings).toHaveLength(1);
    });

    test(`${kind}: the GM moves several in one edit, and Undo puts them back`, async () => {
      const w = await atTheTable(kind);
      const { page } = gm;
      const first = await position(w, "Red");
      const second = await position(w, "Blue");
      await page.keyboard.down("Shift");
      await tokenOn(gm, "Red").click();
      await tokenOn(gm, "Blue").click();
      await page.keyboard.up("Shift");
      await expect(page.locator(".token.is-picked")).toHaveCount(2);
      const { from, to } = await nextTo(gm, "Red", 1);
      const entries = (await api(gm, "GET", `/worlds/${w.id}/timeline`)).body.entries.length;
      await drag(gm, from, to);
      await expect.poll(() => position(w, "Red")).not.toEqual(first);
      await expect.poll(() => position(w, "Blue")).not.toEqual(second);
      const after = (await api(gm, "GET", `/worlds/${w.id}/timeline`)).body.entries.slice(entries);
      expect(after.filter((e) => e.kind === "edited")).toHaveLength(1);

      await page.locator(".map-stage").click({ position: { x: 3, y: 3 } });
      await page.keyboard.press("Control+z");
      await expect.poll(() => position(w, "Red")).toEqual(first);
      await expect.poll(() => position(w, "Blue")).toEqual(second);
    });
  }

  test("a zone is drawn for those shown it, and a secret one for the GM alone", async () => {
    const w = await atTheTable("square");
    const red = w.entity("Red");
    for (const status of ["warded", "hexed"]) {
      await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "start_status", entity: red, status });
    }
    const zone = ({ page }, label) => page.locator(`.map-zone[data-zone="${label}"]`);
    // Five feet round Red: each cell the map says it covers.
    const ward = (await read(w)).zones.find((z) => z.label === "Ward");
    expect(ward.cells.length).toBeGreaterThan(1);
    await expect(zone(player, "Ward").locator(".map-zone-cell")).toHaveCount(ward.cells.length);
    await expect(zone(player, "Ward").locator(".map-zone-name")).toHaveText("Ward");
    await expect(zone(gm, "Ward")).toHaveCount(1);
    await expect(zone(gm, "Hex")).toHaveCount(1);
    await expect(zone(player, "Hex")).toHaveCount(0);
    // It goes with its status.
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "end_status", entity: red, status: "warded" });
    await expect(zone(player, "Ward")).toHaveCount(0);
  });

  // Add a trigger: what a trigger does, and who sets it off, chosen (see
  // Triggers for the GM in docs/page/maps.md)
  test.describe("Add a trigger", () => {
    /** Where on the GM's screen a cell of Red's row is, `cells` to the right of Red. */
    async function spotRight(cells) {
      player.kind = "square";
      const { from, to } = await nextTo(player, "Red", cells);
      const box = await gm.page.locator(".map-ground").boundingBox();
      const shown = await player.page.locator(".map-ground").boundingBox();
      const aim = (p) => ({
        x: box.x + ((p.x - shown.x) / shown.width) * box.width,
        y: box.y + ((p.y - shown.y) / shown.height) * box.height,
      });
      return { from, to, onGm: aim(to) };
    }

    /** Opens the dialog on a cell. */
    async function addAt(spot) {
      await gm.page.mouse.click(spot.x, spot.y, { button: "right" });
      const dialog = gm.page.getByRole("dialog");
      await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
      return dialog;
    }

    /** Walks Red to `to`, as the player does. */
    async function walk(from, to) {
      await drag(player, from, to);
      if (await player.page.getByRole("dialog").isVisible()) {
        await player.page.getByRole("dialog").getByRole("button", { name: /Walk/ }).click();
      }
    }

    const triggers = async (w) => (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}/triggers`)).body;

    test("Start an encounter is shown, and says so, when the design has none", async () => {
      await atTheTable("square");
      const { onGm } = await spotRight(1);
      const dialog = await addAt(onGm);
      await expect(dialog.getByRole("radio", { name: "A trap" })).toBeVisible();
      await expect(dialog.getByRole("radio", { name: "Start an encounter" })).toBeDisabled();
      await expect(dialog.getByText("None yet: make one in the workshop's Encounters.")).toBeVisible();
      // A game with recipes says a trigger is not what they make, and where to find them
      await expect(dialog.locator(".map-trigger-recipes")).toContainText("A trap, A way on, Someone to meet, A gate are made in the workshop, from Recipes");
    });

    test("a trap with its values fires on a walk, by the rules", async () => {
      const w = await atTheTable("traps");
      const { from, to, onGm } = await spotRight(1);
      const dialog = await addAt(onGm);

      // What the game offers, by its label, and nothing to type but a name
      await expect(dialog.getByRole("radio", { name: "Only remind me" })).toBeChecked();
      await expect(dialog.getByRole("radio", { name: "Move them to" })).toBeVisible();
      await expect(dialog.getByRole("radio", { name: "Start an encounter" })).toBeVisible();
      await dialog.getByRole("radio", { name: "A trap" }).check();
      // What a trap sent so can and cannot do, said beside its values
      await expect(dialog.getByText("It is not hidden, so it cannot be found or disarmed.")).toBeVisible();
      await expect(dialog.getByLabel("DC")).toHaveValue("15");
      await expect(dialog.getByLabel("Harm")).toHaveValue(`{"kind":"number","value":"1"}`);

      // A value the game needs is asked for, and a refusal said in the dialog
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog.locator(".said.error")).toContainText("What it is");
      await dialog.getByLabel("What it is").fill("The floor drops");
      await dialog.getByLabel("DC").fill("high");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog.locator(".said.error")).toContainText("DC");
      await dialog.getByLabel("DC").fill("15");
      await dialog.getByLabel("Harm").selectOption({ label: "3" });
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();

      const { triggers: list } = await triggers(w);
      expect(list).toHaveLength(2);
      const made = list.find((t) => t.name !== "tripwire");
      expect(made.written).toBe(false);
      // Who starts at anyone who steps there, whatever side
      expect(made.who).toBe("Any fighter");
      expect(made.does).toContain("A trap: The floor drops");
      expect(made.chosen.does.kind).toBe("event");
      expect(made.chosen.does.event).toBe("trap_sprung");
      expect(made.chosen.does.args.harm).toEqual({ kind: "number", value: "3" });

      // The Triggers tool says what it does, in words
      await toolButton(gm, "Triggers").click();
      await expect(gm.page.locator(".map-trigger", { hasText: "The floor drops" }).locator(".map-trigger-does")).toContainText("A trap: The floor drops");

      // And it fires when Red walks onto it
      await walk(from, to);
      await gmTab(gm, "Log");
      await expect(gm.page.locator(".log")).toContainText("The floor drops! Red takes 3.");
      await gmTab(gm, "Map");
      await expect.poll(async () => (await triggers(w)).triggers.find((t) => t.id === made.id).spent).toBe(true);
    });

    test("a door moves whoever stops on it, and an encounter starts when someone arrives", async () => {
      const w = await atTheTable("traps");
      const { from, to, onGm } = await spotRight(1);
      const dialog = await addAt(onGm);
      await dialog.getByLabel("When").selectOption({ label: "Someone stops here" });
      await dialog.getByRole("radio", { name: "Move them to" }).check();
      await dialog.getByLabel("Destination").selectOption({ label: "The Cellar" });
      await dialog.getByLabel("How often").selectOption({ label: "Every time" });
      await dialog.getByRole("textbox", { name: "Note" }).fill("");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();
      // Said in words: what was made, not the form's own label
      await expect(gm.page.getByText(/^Added a move to The Cellar at .+\.$/)).toBeVisible();
      const { triggers: list } = await triggers(w);
      const door = list.find((t) => t.name !== "tripwire");
      expect(door.on).toBe("stop");
      expect(door.repeat).toBe("each");
      expect(door.does).toContain("Moves them to The Cellar");

      await walk(from, to);
      const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
      await expect.poll(async () => (await api(gm, "GET", `/worlds/${w.id}/maps/${cellar.id}`)).body.tokens.map((t) => t.name)).toContain("Red");
      expect(await position(w, "Red")).toBeUndefined();
    });

    test("an encounter starts when someone arrives", async () => {
      const w = await atTheTable("traps");
      const { from, to, onGm } = await spotRight(1);
      const dialog = await addAt(onGm);
      await dialog.getByRole("radio", { name: "Start an encounter" }).check();
      await expect(dialog.getByLabel("Encounter to start")).toContainText("The ambush");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();
      const fight = (await triggers(w)).triggers.find((t) => t.does === "Starts an encounter: The ambush");
      expect(fight.chosen.does).toEqual({ kind: "encounter", encounter: "ambush" });

      await walk(from, to);
      await expect.poll(async () => (await api(gm, "GET", `/worlds/${w.id}/entities`)).body.entities.map((e) => e.name)).toContain("Goblin");
      // The GM was shown no Start dialog, so what is read aloud waits for them
      await expect(gm.page.locator(".map-reminders")).toContainText("The ambush starts.");
      await expect(gm.page.locator(".map-reminders")).toContainText("Read aloud: Goblins spring from behind the wall.");
    });

    test("who sets it off is chosen by kind, and Edit asks what it was made by", async () => {
      const w = await atTheTable("traps");
      const { onGm } = await spotRight(2);
      const dialog = await addAt(onGm);
      const who = dialog.getByLabel("Who");
      // It starts at anyone who steps there, and lists only what can stand on a cell
      await expect(who).toHaveValue("type:fighter");
      await expect(who.locator("option")).toContainText(["Any fighter", "Any character", "Any monster"]);
      for (const held of ["Any charm", "Any trick", "Any school", "Any purse", "Any place"]) {
        await expect(who.locator("option", { hasText: held })).toHaveCount(0);
      }
      await who.selectOption({ label: "Any monster" });
      await dialog.getByRole("radio", { name: "A trap" }).check();
      await dialog.getByLabel("What it is").fill("A snare");
      await dialog.getByLabel("Hidden").selectOption({ label: "Yes" });
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();
      const snare = (await triggers(w)).triggers.find((t) => t.does?.includes("A snare"));
      expect(snare.who).toBe("Any monster");
      expect(snare.chosen.who).toEqual({ kind: "entity_type", entity_type: "monster" });

      // Edit asks the same questions, as they were answered
      await toolButton(gm, "Triggers").click();
      await gm.page.locator(".map-trigger", { hasText: "A snare" }).getByRole("button", { name: /^Edit / }).click();
      const edit = gm.page.getByRole("dialog");
      await expect(edit.getByLabel("Who")).toHaveValue("type:monster");
      await expect(edit.getByRole("radio", { name: "A trap" })).toBeChecked();
      await expect(edit.getByLabel("What it is")).toHaveValue("A snare");
      await expect(edit.getByLabel("Hidden")).toHaveValue("true");
      await edit.getByLabel("Who").selectOption({ label: "Any fighter" });
      await edit.getByLabel("Harm").selectOption({ label: "2" });
      await edit.getByLabel("How often").selectOption({ label: "Once for each" });
      await edit.getByRole("button", { name: "Save" }).click();
      await expect(edit).toBeHidden();
      const after = (await triggers(w)).triggers.find((t) => t.id === snare.id);
      expect(after.chosen.who).toEqual({ kind: "entity_type", entity_type: "fighter" });
      expect(after.chosen.does.args.harm).toEqual({ kind: "number", value: "2" });
      expect(after.repeat).toBe("each_entity");

      // A trigger written in the scenario, which the page could have made, is edited so too
      const wire = (await triggers(w)).triggers.find((t) => t.name === "tripwire");
      expect(wire.written).toBe(false);
      await gm.page.locator(".map-trigger", { hasText: "tripwire" }).getByRole("button", { name: /^Edit / }).click();
      await expect(edit.getByLabel("What it is")).toHaveValue("A wire snaps");
      await expect(edit.getByLabel("Harm")).toHaveValue(`{"kind":"number","value":"2"}`);
      await edit.getByRole("button", { name: "Cancel" }).click();
    });

    test("Who offers a game's character kind beside those in seats, and each kind by its own label", async () => {
      // A game whose `character` type is not those in seats, and a type with
      // a label of its own, both on the map (see Triggers for the GM in docs/page/maps.md)
      const w = await atTheTable("kinds");
      const { onGm } = await spotRight(2);
      const dialog = await addAt(onGm);
      const who = dialog.getByLabel("Who");
      const options = await who.locator("option").allInnerTexts();
      expect(options.slice(0, 4)).toEqual(["Any fighter", "Any character", "Any character, seat or not", "Any watchman"]);
      await who.selectOption({ label: "Any character, seat or not" });
      await dialog.getByLabel("Note").fill("A character, in a seat or not");
      await dialog.getByRole("button", { name: "Save" }).click();
      await expect(dialog).toBeHidden();
      const made = (await triggers(w)).triggers.find((t) => t.note === "A character, in a seat or not");
      expect(made.who).toBe("Any character, seat or not");
      expect(made.chosen.who).toEqual({ kind: "entity_type", entity_type: "character" });
      // Edit asks it as it was chosen, and the seats' choice is still Any character
      await toolButton(gm, "Triggers").click();
      await gm.page.locator(".map-trigger", { hasText: "A character, in a seat or not" }).getByRole("button", { name: /^Edit / }).click();
      const edit = gm.page.getByRole("dialog");
      await expect(edit.getByLabel("Who")).toHaveValue("type:character");
      await edit.getByLabel("Who").selectOption({ label: "Any character" });
      await edit.getByRole("button", { name: "Save" }).click();
      await expect(edit).toBeHidden();
      const after = (await triggers(w)).triggers.find((t) => t.id === made.id);
      expect(after.who).toBe("Any character");
      expect(after.chosen.who).toEqual({ kind: "seats" });
    });
  });
});
