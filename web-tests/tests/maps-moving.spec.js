// Moving on a map: dragging, routes, free move, and aiming at a point or an area
// (see docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { answerWith, api, choose, enter, gmTab } = require("./helpers");
const { KINDS, mapTable } = require("./map-table");

test.describe("moving on a map", () => {
  const { gm, player, world, read, position, tokenOn, middle, settled, spot, drag, atTheTable, nextTo, turnOf, toolButton } = mapTable();

  const chip = ({ page }, name) => page.locator(".map-chip", { hasText: name });

  /** Drags something from the tray onto the map. */
  async function placeFromTray(who, name, to) {
    await drag(who, await middle(chip(who, name)), to);
    await expect(tokenOn(who, name)).toBeVisible();
    await expect(chip(who, name)).toHaveCount(0);
  }

  for (const kind of KINDS) {
    test.describe(kind, () => {
      test("the GM places a character, a mob and scenery from the tray", async () => {
        const w = await world(kind);
        await enter(gm, w.id);
        await expect(chip(gm, "Barrel")).toBeVisible();
        await placeFromTray(gm, "Blue", await spot(gm, 0.2, 0.75));
        await placeFromTray(gm, "Ogre", await spot(gm, 0.4, 0.75));
        await placeFromTray(gm, "Barrel", await spot(gm, 0.8, 0.75));
        await expect(tokenOn(gm, "Blue")).toHaveClass(/token-character/);
        await expect(tokenOn(gm, "Ogre")).toHaveClass(/token-mob/);
        await expect(tokenOn(gm, "Barrel")).toHaveClass(/token-scenery/);
        const seen = await read(w);
        expect(seen.tokens.map((t) => t.name)).toEqual(
          expect.arrayContaining(["Blue", "Ogre", "Barrel"]),
        );
        // What is hidden from players is faded for the GM.
        await expect(tokenOn(gm, "Hidden Pit")).toHaveClass(/token-faded/);
      });

      test("the GM drags anything anywhere, and back to the tray", async () => {
        const w = await atTheTable(kind);
        const before = await position(w, "Red");
        await drag(gm, await middle(tokenOn(gm, "Red")), await spot(gm, 0.85, 0.45));
        await expect.poll(() => position(w, "Red")).not.toEqual(before);
        await drag(gm, await middle(tokenOn(gm, "Red")), await middle(gm.page.locator('.map-zone[data-zone="map"]')));
        await expect(chip(gm, "Red")).toBeVisible();
        await expect(tokenOn(gm, "Red")).toHaveCount(0);
        await expect.poll(() => position(w, "Red")).toBeUndefined();
      });

      test("a player drags in turn and moves, and two browsers agree", async () => {
        const w = await atTheTable(kind);
        await api(gm, "POST", `/worlds/${w.id}/encounters/current`, { start: true });
        await turnOf(w, "Red");
        await expect(player.page.locator(".where")).toContainText("turn:");
        const before = await position(w, "Red");
        const seenBefore = await tokenOn(gm, "Red").getAttribute("transform");
        player.kind = kind;
        const { from, to } = await nextTo(player, "Red");
        await drag(player, from, to);
        await expect(player.page.locator(".said.error")).toHaveCount(0);
        await expect.poll(() => position(w, "Red")).not.toEqual(before);
        await expect.poll(() => tokenOn(gm, "Red").getAttribute("transform")).not.toEqual(seenBefore);
        await gmTab(gm, "Log");
        await expect(gm.page.locator(".log")).toContainText("Red walk.");
        await gmTab(gm, "Map");
        // And the other way: the GM moves it, and the player sees.
        const now = await tokenOn(player, "Red").getAttribute("transform");
        await drag(gm, await middle(tokenOn(gm, "Blue")), await spot(gm, 0.15, 0.8));
        await expect(gm.page.locator(".said.error")).toHaveCount(0);
        await expect.poll(() => tokenOn(player, "Blue").getAttribute("transform"), { timeout: 4000 })
          .not.toEqual(now);
      });

      test("a player out of turn is told why, and the token goes back", async () => {
        const w = await atTheTable(kind);
        await api(gm, "POST", `/worlds/${w.id}/encounters/current`, { start: true });
        await turnOf(w, "Red", false);
        await expect(player.page.locator(".where")).toContainText("turn:");
        const before = await position(w, "Red");
        const drawn = await tokenOn(player, "Red").getAttribute("transform");
        player.kind = kind;
        const { from, to } = await nextTo(player, "Red");
        await drag(player, from, to);
        await expect(player.page.locator(".said.error")).toContainText("It is not your turn");
        await expect.poll(() => tokenOn(player, "Red").getAttribute("transform")).toEqual(drawn);
        expect(await position(w, "Red")).toEqual(before);
      });

      test("a player cannot move what is not theirs, and sees nothing hidden", async () => {
        const w = await atTheTable(kind);
        await expect(tokenOn(player, "Hidden Pit")).toHaveCount(0);
        const before = await position(w, "Blue");
        const from = await middle(tokenOn(player, "Blue"));
        await drag(player, from, { x: from.x - 60, y: from.y });
        expect(await position(w, "Blue")).toEqual(before);
        await expect(player.page.locator(".map-tray")).toBeHidden();
      });
    });
  }

  /** Calls that the module saves, seen from now on. */
  function callsTo(who) {
    const seen = [];
    who.page.on("request", (r) => {
      if (/\/maps\/\d+\/(reach|measure|area|choices)/.test(r.url())) {
        seen.push(r.url());
      }
    });
    return seen;
  }

  const lastLabel = ({ page }) => page.locator(".map-ruler text");

  for (const withModule of [true, false]) {
    for (const kind of KINDS) {
      test(`${kind}, ${withModule ? "with" : "without"} the module: dragging, the ruler and an area`, async () => {
        const blocked = (route) => route.abort();
        if (!withModule) {
          await player.page.route("**/maps.wasm*", blocked);
        }
        const w = await atTheTable(kind);
        const { page } = player;
        const calls = callsTo(player);
        player.kind = kind;
        // The module loads as a map is first shown.
        await page.waitForTimeout(300);

        // Dragging lights what can be reached, with no call with the module.
        const { from, to } = await nextTo(player, "Red");
        await page.mouse.move(from.x, from.y);
        await page.mouse.down();
        await page.mouse.move(to.x, to.y, { steps: 6 });
        if (kind !== "measured") {
          await expect(page.locator(".map-route text")).toContainText("feet");
        }
        await expect(page.locator("polygon.map-reach, circle.map-reach").first()).toBeVisible();
        await page.mouse.up();
        await expect.poll(() => position(w, "Red")).not.toEqual(kind === "measured" ? ["7.5", "7.5"] : ["1", "1"]);

        // The ruler: a drag, then a corner by a click.
        await toolButton(player, "Ruler").click();
        const a = await spot(player, 0.3, 0.6);
        const b = await spot(player, 0.5, 0.6);
        const c = await spot(player, 0.5, 0.85);
        await page.mouse.move(a.x, a.y);
        await page.mouse.down();
        await page.mouse.move(b.x, b.y, { steps: 5 });
        await page.mouse.up();
        await expect(lastLabel(player)).toContainText("feet");
        const first = Number.parseFloat(await lastLabel(player).textContent());
        expect(first).toBeGreaterThan(0);
        await page.mouse.move(c.x, c.y, { steps: 4 });
        await page.mouse.click(c.x, c.y);
        await expect.poll(async () => Number.parseFloat(await lastLabel(player).textContent())).toBeGreaterThan(first);
        await expect(page.locator(".map-status")).toContainText("Measured");
        await page.keyboard.press("Escape");
        await expect(page.locator(".map-ruler")).toHaveCount(0);
        await toolButton(player, "Select").click();

        // An area shows what it covers, and takes the action on a click.
        await page.getByRole("button", { name: /Blast/ }).click();
        await expect(page.locator(".map-choice").first()).toBeVisible();
        const red = await middle(tokenOn(player, "Red"));
        await page.mouse.move(red.x + 3, red.y + 3);
        await page.mouse.move(red.x, red.y);
        await expect(page.locator(".map-covered").first()).toBeVisible();
        await expect(page.locator(".map-status")).toContainText("covers Red");
        await page.mouse.click(red.x, red.y);
        await expect(page.locator(".view-panel.log")).toContainText("Red blast.");
        await expect(page.locator(".map-choice")).toHaveCount(0);

        if (withModule) {
          expect(calls).toEqual([]);
        } else {
          for (const call of ["/reach", "/measure", "/area", "/choices"]) {
            expect(calls.some((u) => u.includes(call))).toBe(true);
          }
        }
        await player.page.unroute("**/maps.wasm*", blocked);
      });
    }
  }

  // A hover which cannot be reached says so, rather than drawing nothing (A 38
  // of 2026-12-13): the far corner of a map is more than Red can walk
  test("dragging a token to where it cannot go says it is out of reach", async () => {
    await atTheTable("square");
    const { page } = player;
    await page.waitForTimeout(300);
    const { from, to: near } = await nextTo(player, "Red");
    const far = await spot(player, 0.95, 0.95);
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(far.x, far.y, { steps: 8 });
    await expect(page.locator(".map-route text")).toHaveText("Out of reach");
    // Back by where it can go, the cost is said instead
    await page.mouse.move(near.x, near.y, { steps: 8 });
    await expect(page.locator(".map-route text")).toContainText("feet");
    await page.keyboard.press("Escape");
    await page.mouse.up();
  });

  test("a module which failed to load is fetched again as the map is shown again", async () => {
    let refused = 0;
    const once = (route) => {
      if (refused > 0) {
        return route.continue();
      }
      refused += 1;
      return route.abort();
    };
    await player.page.route("**/maps.wasm*", once);
    const w = await atTheTable("square");
    const { page } = player;
    player.kind = "square";
    await page.waitForTimeout(300);
    expect(refused).toBe(1);

    // A move, worked out by the server, and the map shown again after it.
    const { from, to } = await nextTo(player, "Red");
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(to.x, to.y, { steps: 6 });
    await page.mouse.up();
    await expect.poll(() => position(w, "Red")).not.toEqual(["1", "1"]);
    await page.waitForTimeout(300);

    // The ruler is now the module's, with no call.
    const calls = callsTo(player);
    await toolButton(player, "Ruler").click();
    const a = await spot(player, 0.3, 0.6);
    const b = await spot(player, 0.5, 0.6);
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(b.x, b.y, { steps: 5 });
    await page.mouse.up();
    await expect(lastLabel(player)).toContainText("feet");
    await page.keyboard.press("Escape");
    await toolButton(player, "Select").click();
    expect(calls).toEqual([]);
    await player.page.unroute("**/maps.wasm*", once);
  });

  for (const kind of KINDS) {
    test(`${kind}: a point is chosen from what is lit, and Cancel leaves the map`, async () => {
      const w = await atTheTable(kind);
      const { page } = player;
      player.kind = kind;
      await page.getByRole("button", { name: /Blink/ }).click();
      await expect(page.locator(".map-choice").first()).toBeVisible();
      await page.getByRole("button", { name: "Cancel" }).click();
      await expect(page.locator(".map-choice")).toHaveCount(0);
      await page.getByRole("button", { name: /Blink/ }).click();
      await expect(page.locator(".map-choice").first()).toBeVisible();
      const before = await position(w, "Red");
      const { to } = await nextTo(player, "Red");
      await page.mouse.click(to.x, to.y);
      await expect.poll(() => position(w, "Red")).not.toEqual(before);
    });

    test(`${kind}: a ping flashes for everyone, and the GM can move views`, async () => {
      const w = await atTheTable(kind);
      await toolButton(player, "Ping").click();
      const there = await spot(player, 0.5, 0.5);
      await player.page.mouse.click(there.x, there.y);
      await expect(gm.page.locator(".map-ping")).toHaveCount(1);
      await expect(player.page.locator(".map-ping")).toHaveCount(1);
      await toolButton(player, "Select").click();
      // The Timeline did not move.
      const before = (await api(gm, "GET", `/worlds/${w.id}`)).body.last_entry;
      await toolButton(gm, "Ping").click();
      const spotOnGm = await spot(gm, 0.9, 0.9);
      const seen = await player.page.locator(".map-world").evaluate((e) => e.style.transform);
      await gm.page.keyboard.down("Shift");
      await gm.page.mouse.click(spotOnGm.x, spotOnGm.y);
      await gm.page.keyboard.up("Shift");
      await expect.poll(() => player.page.locator(".map-world").evaluate((e) => e.style.transform)).not.toEqual(seen);
      await toolButton(gm, "Select").click();
      expect((await api(gm, "GET", `/worlds/${w.id}`)).body.last_entry).toBe(before);
    });
  }

  for (const kind of KINDS) {
    test(`${kind}: the GM turns on free move, a player is warned and goes on, and the GM is told`, async () => {
      const w = await atTheTable(kind);
      const { page } = player;
      await expect(page.locator(".map-notice")).toBeHidden();
      // Off is said to everyone, and the GM has the switch in sight
      await expect(page.locator(".map-about")).toContainText("free move is off");
      await expect(gm.page.getByRole("button", { name: "Turn free move on" })).toBeVisible();
      await gm.page.getByRole("button", { name: "Turn free move on" }).click();
      await expect(page.locator(".map-notice")).toBeVisible();
      await expect(page.locator(".map-about")).not.toContainText("free move is off");
      await gm.page.getByRole("button", { name: "Turn free move off" }).click();
      await expect(page.locator(".map-notice")).toBeHidden();
      await gm.page.getByRole("combobox", { name: "Free move" }).selectOption("true");
      await expect(page.locator(".map-notice")).toHaveText("Free move is on. Moving does not use the rules: doors and traps do not go off.");
      await expect(gm.page.locator(".map-notice")).toBeVisible();

      // Far past what a walk could do, so the rules are not offered.
      await api(gm, "POST", `/worlds/${w.id}/edits`, {
        kind: "set",
        entity: w.entity("Red"),
        attribute: "STRIDE",
        value: { kind: "number", value: "20" },
      });
      await expect(page.locator(".view-panel")).toContainText(["Sand"]);
      const before = await position(w, "Red");
      await page.waitForTimeout(200);
      const far = await spot(player, kind === "hex" ? 0.93 : 0.97, 0.92);
      await drag(player, await middle(tokenOn(player, "Red")), far);
      const warned = page.getByRole("dialog");
      await expect(warned).toContainText("The rules would not allow that");
      await expect(warned).toContainText(/That is [\d.]+ feet, and Red has 20 left\.|through a wall/);
      // Cancel, and it goes back.
      await warned.getByRole("button", { name: "Cancel" }).click();
      await expect(page.getByRole("dialog")).toBeHidden();
      expect(await position(w, "Red")).toEqual(before);
      // The token back where it was on the page too, once it has stopped
      // sliding there, before it is dragged again
      await drag(player, await settled(tokenOn(player, "Red")), far);
      await expect(page.getByRole("dialog")).toContainText("The rules would not allow that");
      await page.getByRole("dialog").getByRole("button", { name: "Go on" }).click();
      await expect.poll(() => position(w, "Red")).not.toEqual(before);
      await expect(page.locator(".said.error")).toHaveCount(0);

      // The GM is told, and the player is not.
      const note = gm.page.locator(".map-reminders");
      await expect(note).toContainText("Red made a free move");
      await expect(page.locator(".map-reminders")).toHaveCount(0);
      // Its place flashes as it comes, and again when asked.
      await expect(gm.page.locator(".map-ping")).toHaveCount(0);
      await note.getByRole("button", { name: "Show on map" }).click();
      await expect(gm.page.locator(".map-ping")).toHaveCount(1);
      await note.getByRole("button", { name: "Done" }).click();
      await expect(gm.page.locator(".map-reminders")).toHaveCount(0);

      // Near enough to walk, the page asks which.
      const { from, to } = await nextTo(player, "Red", -1);
      await drag(player, from, to);
      const how = page.getByRole("dialog");
      await expect(how.getByRole("button", { name: "Free move" })).toBeVisible();
      // Asked in words: not "How?", and the cost in the map's own unit
      await expect(how).toContainText("Move how?");
      await expect(how.getByRole("button", { name: /Walk \(\d+\)/ })).toHaveCount(0);
      await how.getByRole("button", { name: /Walk/ }).click();
      await expect(page.locator(".view-panel.log")).toContainText("Red walk.");
    });
  }

  test("choosing a free move over an action warns, and the token waits where it was dropped", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "free_move", on: true });
    await expect(page.locator(".map-notice")).toBeVisible();
    // Too short a stride to walk there, and hurt, so able to limp there.
    for (const [attribute, value] of [["STRIDE", "5"], ["LIF", "4"]]) {
      const value_ = { kind: "number", value: value };
      await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "set", entity: w.entity("Red"), attribute, value: value_ });
    }
    await expect(page.getByRole("button", { name: /Limp/ })).toBeVisible();
    const before = await position(w, "Red");
    const { from, to } = await nextTo(player, "Red", 3);
    await drag(player, from, to);
    await page.getByRole("dialog").getByRole("button", { name: "Free move" }).click();
    await expect(page.getByRole("dialog")).toContainText("The rules would not allow that");
    await page.waitForTimeout(300);
    // The close of the first question does not put it back as the second asks.
    const waiting = await middle(tokenOn(player, "Red"));
    expect(Math.abs(waiting.x - to.x)).toBeLessThan(Math.abs(waiting.x - from.x));
    await page.getByRole("dialog").getByRole("button", { name: "Go on" }).click();
    await expect.poll(() => position(w, "Red")).not.toEqual(before);
  });

  test("a drag with no way to move says why, in the game's terms, and what free move is", async () => {
    await atTheTable("square");
    const said = (page, who) => page.evaluate(async (name) => {
      const { noWayWords } = await import("./mapmoving.js");
      return noWayWords({ name });
    }, who);
    const forPlayer = await said(player.page, "Red");
    expect(forPlayer).toContain("Red cannot be dragged: this game has no action which moves along a path");
    expect(forPlayer).toContain("free move, which lets a token be dragged with no action, is off");
    expect(forPlayer).toContain("Ask the GM to turn free move on.");
    expect(await said(gm.page, "Red")).toContain("Turn free move on beside the map's name");
  });

  test("a drag on a map which turned free move off names what moves the token, as a hint, and does not ask the GM", async () => {
    await atTheTable("square");
    const said = (page, extra) => page.evaluate(async (extra) => {
      const { session } = await import("./app.js");
      const { state } = await import("./mapstate.js");
      const { noWay } = await import("./mapmoving.js");
      const free = session.summary.free_move;
      const found = session.play.panels.find((c) => c.kind === "actions");
      const panel = found ?? { kind: "actions", actions: [] };
      if (!found) {
        session.play.panels.push(panel);
      }
      const kept = [free, panel.actions];
      try {
        session.summary.free_move = { on: false, set_by: "system", maps: extra.own ? { [state.map.id]: false } : {} };
        panel.actions = extra.actions.map((label) => ({ action: label.split(" ")[0], label, in_sight: true, unavailable: null, actor: 7 }));
        return noWay({ id: 7, name: "Red" });
      } finally {
        [session.summary.free_move, panel.actions] = kept;
        if (!found) {
          session.play.panels.splice(session.play.panels.indexOf(panel), 1);
        }
      }
    }, extra);
    const hex = await said(player.page, { own: true, actions: ["Travel a hex over open ground", "Travel a hex over difficult ground"] });
    expect(hex.plain).toBe(true);
    expect(hex.text).toContain("Red is moved by Travel a hex over …");
    expect(hex.text).toContain("not by a drag");
    expect(hex.text).not.toContain("Ask the GM");
    const twoWays = await said(player.page, { own: true, actions: ["Move", "Travel"] });
    expect(twoWays.text).toContain("Red is moved by Move or Travel, not by a drag.");
    // The map's designer turned it off and nothing moves the token: still no asking the GM, and still a hint
    const none = await said(player.page, { own: true, actions: [] });
    expect(none.plain).toBe(true);
    expect(none.text).not.toContain("Ask the GM");
    // The GM may turn it on, whoever turned it off
    expect((await said(gm.page, { own: true, actions: ["Travel"] })).text).toContain("Turn free move on beside the map's name");
    // Where the game alone has none and nothing moves it, it is as it was: an error which says to ask the GM
    const bare = await said(player.page, { own: false, actions: [] });
    expect(bare.plain).toBe(false);
    expect(bare.text).toContain("Ask the GM to turn free move on.");
  });

  test("free move is off once the GM goes back to the rules, and refused without it", async () => {
    const w = await atTheTable("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "free_move", on: true });
    await expect(player.page.locator(".map-notice")).toBeVisible();
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "free_move", on: null });
    await expect(player.page.locator(".map-notice")).toBeHidden();
    const refused = await api(player, "POST", `/worlds/${w.id}/maps/${w.map}/free-move`, {
      entity: w.entity("Red"),
      at: { x: "2", y: "1" },
    });
    expect(refused.status).toBe(409);
  });

  test("a measured route is the corners clicked, then Go", async () => {
    const w = await atTheTable("measured");
    const { page } = player;
    await page.getByRole("button", { name: /Walk/ }).click();
    await expect(page.locator(".map-status")).toContainText("click each corner");
    const start = await middle(tokenOn(player, "Red"));
    await page.mouse.click(start.x + 30, start.y);
    await page.mouse.click(start.x + 30, start.y + 30);
    await expect(page.locator(".map-route text")).toContainText("feet");
    await page.getByRole("button", { name: "Go" }).click();
    await expect.poll(() => position(w, "Red")).not.toEqual(["7.5", "7.5"]);
    const log = page.locator(".view-panel.log");
    await expect(log).toContainText("Red walk.");
  });

  test("with two ways to go, the page asks which, and can be told neither", async () => {
    const w = await atTheTable("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "set",
      entity: w.entity("Red"),
      attribute: "LIF",
      value: { kind: "number", value: "4" },
    });
    await expect(player.page.getByRole("button", { name: /Limp/ })).toBeVisible();
    const before = await position(w, "Red");
    const { from, to } = await nextTo(player, "Red");
    await drag(player, from, to);
    await player.page.getByRole("button", { name: "Close" }).click();
    await expect.poll(() => middle(tokenOn(player, "Red"))).toEqual(from);
    expect(await position(w, "Red")).toEqual(before);

    await drag(player, from, to);
    await player.page.getByRole("dialog").getByRole("button", { name: /Limp/ }).click();
    await expect.poll(() => position(w, "Red")).toEqual({ x: "3", y: "1" });
    await expect(player.page.locator(".view-panel.log")).toContainText("Red limp.");
  });

  test("somewhere out of reach is refused", async () => {
    const w = await atTheTable("square");
    // The wall has a gap, so past it the way is long, but open ground is not.
    const before = await position(w, "Red");
    await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "place",
      entity: w.entity("Red"),
      at: { x: "0", y: "0" },
    });
    await expect.poll(() => position(w, "Red")).not.toEqual(before);
    await expect.poll(() => tokenOn(player, "Red").getAttribute("transform")).toContain("24 24");
    await drag(player, await middle(tokenOn(player, "Red")), await spot(player, 0.96, 0.94));
    // It says why
    await expect(player.page.locator(".said.error")).toContainText(/cannot get there: (it is \d+ feet away|a wall)/);
    await expect.poll(() => tokenOn(player, "Red").getAttribute("transform")).toContain("24 24");
    // and the map stays put as the message goes, as its space is kept
    const stage = await player.page.locator(".map-stage").boundingBox();
    await player.page.getByRole("button", { name: /Brag/ }).click();
    await expect(player.page.locator(".said.error")).toHaveCount(0);
    expect((await player.page.locator(".map-stage").boundingBox()).y).toBe(stage.y);
  });

  test("a player taps their token to move it, then taps where", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    const box = await tokenOn(player, "Red").boundingBox();
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page.locator(".map-status")).toContainText("click where to go");
    await expect(page.locator(".map-reach").first()).toBeVisible();
    // Tapping it again leaves off
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page.locator(".map-reach")).toHaveCount(0);
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page.locator(".map-reach").first()).toBeVisible();
    const before = await position(w, "Red");
    await page.mouse.click(box.x + box.width * 2.5, box.y + box.height / 2);
    await expect.poll(() => position(w, "Red")).not.toEqual(before);
  });

  test("the map pans, zooms, fits, and turns its grid off", async () => {
    await atTheTable("square");
    const { page } = player;
    const world_ = page.locator(".map-world");
    const zoom = page.locator(".map-zoom");
    const fitted = await zoom.textContent();
    await page.getByRole("button", { name: "Zoom in" }).click();
    await expect(zoom).not.toHaveText(fitted);
    const ground = await spot(player, 0.5, 0.9);
    const shown = await world_.evaluate((e) => e.style.transform);
    await drag(player, ground, { x: ground.x + 40, y: ground.y + 10 });
    await expect.poll(() => world_.evaluate((e) => e.style.transform)).not.toEqual(shown);
    await page.mouse.move(ground.x, ground.y);
    await page.mouse.wheel(0, 200);
    await page.getByRole("button", { name: "Fit" }).click();
    await expect(zoom).toHaveText(fitted);

    const canvas = page.locator(".map-ground");
    const grid = () => canvas.evaluate((c) => c.toDataURL());
    const on = await grid();
    await page.keyboard.press("g");
    await expect.poll(grid).not.toEqual(on);
    await page.keyboard.press("g");
    await expect.poll(grid).toEqual(on);
  });

  test("the keyboard can aim a point", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    const before = await position(w, "Red");
    await page.getByRole("button", { name: "Blink" }).first().click();
    await expect(page.locator(".map-choice").first()).toBeVisible();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowDown");
    await expect(page.locator(".map-cursor")).toHaveCount(1);
    await page.keyboard.press("Enter");
    await expect.poll(() => position(w, "Red")).toEqual({ x: String(Number(before.x) + 1), y: String(Number(before.y) + 1) });
  });

  test("an area which asks who it catches is asked before it is taken, and Cancel takes nothing", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    player.kind = "square";
    await page.waitForTimeout(300);
    // Blue stands beside Red, so a blast on Red catches Blue
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "2", y: "1" } });
    await expect.poll(() => position(w, "Blue")).toEqual({ x: "2", y: "1" });
    const scorch = page.getByRole("button", { name: "Scorch" }).first();
    const scorches = page.locator(".view-panel.log").getByText("Red scorches.");
    await scorch.click();
    const red = await middle(tokenOn(player, "Red"));
    await page.mouse.move(red.x + 3, red.y + 3);
    await page.mouse.move(red.x, red.y);
    await expect(page.locator(".map-status")).toContainText("covers Red, Blue");
    // The question is left for this test to answer
    await answerWith(page, "hold");
    await page.mouse.click(red.x, red.y);
    const asked = page.locator("#ask-dialog");
    await expect(asked).toContainText("Blue is in the blast. Scorch anyway?");
    // Cancel takes nothing, and the map goes on asking
    await asked.getByRole("button", { name: "Cancel" }).click();
    await expect(asked).not.toBeVisible();
    await expect(scorches).toHaveCount(0);
    await expect(page.locator(".map-choice").first()).toBeVisible();
    // Yes takes it
    await page.mouse.click(red.x, red.y);
    await asked.getByRole("button", { name: "Yes" }).click();
    await expect(scorches).toHaveCount(1);
    await expect(page.locator(".map-choice")).toHaveCount(0);
    // Where it catches no one but the one who casts it, nothing is asked
    await scorch.click();
    const far = await spot(player, 0.7, 0.85);
    await page.mouse.move(far.x - 3, far.y);
    await page.mouse.move(far.x, far.y);
    await expect(page.locator(".map-status")).toContainText("covers nothing");
    await page.mouse.click(far.x, far.y);
    await expect(scorches).toHaveCount(2);
    await expect(asked).not.toBeVisible();
  });

  test("an area which reads the input chosen before it is sent it, so the map covers and asks by it", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    player.kind = "square";
    await page.waitForTimeout(300);
    // Blue stands two cells from Red: a 5-foot radius misses it, 10 catches it
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "1" } });
    await expect.poll(() => position(w, "Blue")).toEqual({ x: "3", y: "1" });
    await answerWith(page, "hold");
    const calls = callsTo(player);
    // Each size is an option of its own, as each slot of a spell is
    const aim = async (size) => {
      await page.getByRole("button", { name: `Swell ${size}`, exact: true }).click();
      await expect(page.locator(".map-choice").first()).toBeVisible();
      const red = await middle(tokenOn(player, "Red"));
      await page.mouse.move(red.x + 3, red.y + 3);
      await page.mouse.move(red.x, red.y);
      return red;
    };
    let red = await aim(5);
    await expect(page.locator(".map-status")).toContainText("covers Red.");
    await page.mouse.click(red.x, red.y);
    // Nobody else is caught, so nothing is asked, and it is taken
    await expect(page.locator(".view-panel.log").getByText("Red swells.")).toHaveCount(1);
    red = await aim(10);
    await expect(page.locator(".map-status")).toContainText("covers Red, Blue");
    await page.mouse.click(red.x, red.y);
    const asked = page.locator("#ask-dialog");
    await expect(asked).toContainText("Blue would be caught in 10 feet. Swell anyway?");
    await asked.getByRole("button", { name: "Cancel" }).click();
    await expect(page.locator(".view-panel.log").getByText("Red swells.")).toHaveCount(1);
    // The slot chosen first went with each request of the map
    expect(calls.filter((u) => u.includes("/choices")).every((u) => u.includes("inputs="))).toBe(true);
  });

  test("two places are asked for in turn, the second lit from the first", async () => {
    const w = await atTheTable("square");
    const { page } = player;
    player.kind = "square";
    await page.waitForTimeout(300);
    const calls = callsTo(player);
    await page.getByRole("button", { name: "Span", exact: true }).click();
    await expect(page.locator(".map-choice").first()).toBeVisible();
    const starts = await page.locator(".map-choice").count();
    // The start beside Red, by the keyboard
    const red = await position(w, "Red");
    await page.keyboard.press("ArrowRight");
    await expect(page.locator(".map-cursor")).toHaveCount(1);
    await page.keyboard.press("Enter");
    // The end is lit within 5 feet of the start: at most the 9 cells around it
    await expect(page.locator(".map-status")).toContainText("Span: click a lit place.");
    await expect.poll(() => page.locator(".map-choice").count()).toBeLessThan(10);
    expect(starts).toBeGreaterThan(9);
    const start = `(${Number(red.x) + 1}, ${red.y})`;
    const lit = await middle(page.locator(".map-choice").first());
    await page.mouse.click(lit.x, lit.y);
    await expect(page.locator(".view-panel.log").getByText(`Red spans ${start} to`)).toHaveCount(1);
    // The start chosen went with the end's request
    expect(calls.filter((u) => u.includes("/choices")).some((u) => decodeURIComponent(u).includes('"start"'))).toBe(true);
  });

  test("an area which asks is asked of the GM acting for a player too", async () => {
    const w = await atTheTable("square");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "2", y: "1" } });
    await choose(gm, "Red");
    const { page } = gm;
    await answerWith(page, "hold");
    await page.locator(".detail").getByRole("button", { name: "Scorch" }).click();
    // The map is on its own tab on the GM's screen
    await gmTab(gm, "Map");
    await expect(page.locator(".map-choice").first()).toBeVisible();
    const red = await middle(tokenOn(gm, "Red"));
    await page.mouse.move(red.x + 3, red.y + 3);
    await page.mouse.move(red.x, red.y);
    await expect(page.locator(".map-covered").first()).toBeVisible();
    await page.mouse.click(red.x, red.y);
    const asked = page.locator("#ask-dialog");
    await expect(asked).toContainText("Blue is in the blast. Scorch anyway?");
    await asked.getByRole("button", { name: "Cancel" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).not.toContainText("Red scorches.");
  });
});
