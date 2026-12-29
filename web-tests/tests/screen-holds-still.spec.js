const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, headerButton, play, settled, signedIn, table } = require("./helpers");

// What the session of a fifth edition scenario of 2026-12-13 found of the screen
// (batch 39): the GM's To hand takes one height whoever is chosen, and the
// map's frame, its bar and its tray end above it; the card of what waits is
// in one place over the map; a player's map opens with the creatures they see
// in sight, as far as a mouse can point at them; a token's card is wholly in
// the map's view; and the padlock and the way out stand clear of tokens (see
// To hand in docs/page/gm-screen.md, and Drawing the map and Badges and cards on the map in docs/page/maps.md).

const SIZES = [[1366, 768], [1920, 1080]];

const rect = (locator) =>
  locator.evaluate((n) => {
    const b = n.getBoundingClientRect();
    return { x: b.x, y: b.y, width: b.width, height: b.height, right: b.right, bottom: b.bottom };
  });

const meets = (a, b) => a.x < b.right && b.x < a.right && a.y < b.bottom && b.y < a.bottom;

test.describe("the GM's To hand holds one height, and the map ends above it", () => {
  let gm, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_traps", []);
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: "red", at: { x: "1", y: "7" } })).body.kind).toBe("accepted");
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    await enter(gm, id);
    await expect(gm.page.locator(".to-hand-turn")).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  const choose = async (name) => {
    await gmTab(gm, "Turns");
    await gm.page.locator(".turns-panel ol.order button.slot-name", { hasText: name }).first().click();
    await gmTab(gm, "Map");
    await expect(gm.page.locator(".to-hand-chosen")).toContainText(name);
  };

  const none = async () => {
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.chosen = null;
      render();
    });
    await expect(gm.page.locator(".to-hand-chosen")).toHaveCount(0);
  };

  const numbers = () =>
    gm.page.evaluate(() => ({
      hand: document.querySelector(".to-hand").getBoundingClientRect().height,
      handTop: document.querySelector(".to-hand").getBoundingClientRect().top,
      paneBottom: document.querySelector(".map-bar").getBoundingClientRect().bottom,
      pane: document.querySelector(".map-pane").getBoundingClientRect().height,
      stageTop: document.querySelector(".map-stage").getBoundingClientRect().top,
      page: document.documentElement.scrollHeight,
    }));

  for (const [width, height] of SIZES) {
    test(`at ${width} by ${height}, whoever is chosen, To hand and the page are as they were, and the map's bar is above it`, async () => {
      await gm.page.setViewportSize({ width, height });
      await gmTab(gm, "Map");
      await none();
      await gm.page.waitForTimeout(400);
      const alone = await numbers();
      const seen = [];
      for (const name of ["Red", "Blue"]) {
        await choose(name);
        await gm.page.waitForTimeout(400);
        seen.push([name, await numbers()]);
      }
      // The map's frame and bar end above To hand, with a creature chosen or not
      for (const [name, n] of [["nobody", alone], ...seen]) {
        expect(n.paneBottom, `${name}: the map's bar ends at ${n.paneBottom}, To hand begins at ${n.handTop}`).toBeLessThanOrEqual(n.handTop + 1);
      }
      // Its height does not change with who is chosen, nor does the page's
      // length, nor where the map is, so scrolled to the foot it does not move
      const [[, red], [, blue]] = seen;
      expect(blue.hand, "To hand's height, Red then Blue").toBe(red.hand);
      for (const [name, n] of seen) {
        expect(n.page, `the page's length with ${name} chosen, and with nobody`).toBe(alone.page);
        expect(n.pane, `the map pane's height with ${name} chosen, and with nobody`).toBe(alone.pane);
        expect(n.stageTop, `where the map is with ${name} chosen, and with nobody`).toBe(alone.stageTop);
      }
    });
  }

  test("scrolled to the page's foot, choosing another creature moves nothing", async () => {
    await gm.page.setViewportSize({ width: 1366, height: 600 });
    await choose("Red");
    await gm.page.evaluate(() => scrollTo(0, 100000));
    await gm.page.waitForTimeout(600);
    const before = await gm.page.evaluate(() => ({ y: scrollY, top: document.querySelector(".map-stage").getBoundingClientRect().top }));
    // Chosen where it is, with the page scrolled, as a token is by a click
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.chosen = session.table.entities.find((e) => e.name === "Blue").id;
      render();
    });
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Blue");
    await gm.page.waitForTimeout(400);
    const after = await gm.page.evaluate(() => ({ y: scrollY, top: document.querySelector(".map-stage").getBoundingClientRect().top }));
    expect(after).toEqual(before);
  });
});

test.describe("a player's screen on a wide window", () => {
  let gm, player, id;

  /** The GM acts as one of the fighters or foes. */
  const gmActs = (who, action, inputs = {}) => api(gm, "POST", `/worlds/${id}/actions`, { action, inputs }, { "Charming-Character": who });
  const walk = async (name, ...points) => {
    const done = await gmActs(name, "walk", { route: { kind: "path", points: points.map(([x, y]) => ({ x: String(x), y: String(y) })) } });
    expect(done.body.kind, JSON.stringify(done.body)).toBe("accepted");
  };

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 1440, height: 900 } });
    id = await table(gm, "duel_fen", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(player.page.locator('.token[data-name="Red"]')).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const settled = (person) => person.page.waitForTimeout(600);
  // Blue steps to and fro, a cell each time
  const steps = [[5, 6], [4, 6]];
  let walked = 0;

  /** The map's scale, and each token's box, as the window shows them. */
  const sight = ({ page }) =>
    page.evaluate(() => {
      const stage = document.querySelector(".map-stage").getBoundingClientRect();
      const k = Number(/scale\(([\d.]+)\)/.exec(document.querySelector(".map-world").style.transform)?.[1] ?? 1);
      const tokens = {};
      for (const t of document.querySelectorAll(".map-tokens > .token")) {
        const b = t.getBoundingClientRect();
        tokens[t.dataset.name] = { x: b.x, y: b.y, right: b.right, bottom: b.bottom, within: b.x >= stage.x && b.y >= stage.y && b.right <= stage.right && b.bottom <= stage.bottom };
      }
      return { cell: 48 * k, tokens, stage: { x: stage.x, y: stage.y, right: stage.right, bottom: stage.bottom } };
    });

  for (const [width, height] of [[1440, 900], [1920, 1080]]) {
    test(`at ${width} by ${height}, the map opens with the creatures the player sees in sight, in cells of 20 pixels or more`, async () => {
      await player.page.setViewportSize({ width, height });
      await settled(player);
      const { cell, tokens } = await sight(player);
      expect(cell, "the cells' size").toBeGreaterThanOrEqual(19.9);
      expect(cell, "the cells' size: below a finger's, a mouse points").toBeLessThan(32);
      for (const name of ["Red", "Blue", "Ogre", "Troll"]) {
        expect(tokens[name]?.within, `${name} is in sight: ${JSON.stringify(tokens[name])}`).toBe(true);
      }
    });
  }

  test("what was said, Meanwhile, is held in one place over the map, wholly in the window, off the zoom buttons", async () => {
    for (const [width, height] of [[1440, 900], [1366, 768], [1920, 1080]]) {
      await player.page.setViewportSize({ width, height });
      await settled(player);
      const places = [];
      const said = player.page.locator("#app .said");
      // Three arrivals, as the temple's: the foes and Blue move about the map, so a place chosen by what is under it would wander
      for (let i = 0; i < 3; i++) {
        await walk("blue", steps[walked++ % 2]);
        await expect(said).toContainText(/Meanwhile/);
        await settled(player);
        const card = player.page.locator(".notices");
        const r = await rect(card);
        const buttons = await rect(player.page.locator(".map-view-buttons"));
        const stage = await rect(player.page.locator(".map-stage"));
        expect(r.x >= 0 && r.y >= 0 && r.right <= width && r.bottom <= height, `${width}x${height}: the card is in the window, ${JSON.stringify(r)}`).toBe(true);
        expect(r.x >= stage.x - 1 && r.right <= stage.right + 1 && r.y >= stage.y - 1 && r.bottom <= stage.bottom + 1, `${width}x${height}: the card is over the map, ${JSON.stringify(r)} in ${JSON.stringify(stage)}`).toBe(true);
        expect(meets(r, buttons), `${width}x${height}: the card is over the zoom buttons`).toBe(false);
        await expect(card.getByRole("button", { name: "Dismiss" })).toBeVisible();
        expect((await rect(card.getByRole("button", { name: "Dismiss" }))).bottom, "Dismiss is in the window").toBeLessThanOrEqual(height);
        places.push([Math.round(r.x), Math.round(r.bottom)]);
      }
      expect(places[1], `${width}x${height}: the second place is the first's, ${JSON.stringify(places)}`).toEqual(places[0]);
      expect(places[2], `${width}x${height}: the third place is the first's, ${JSON.stringify(places)}`).toEqual(places[0]);
    }
  });

  test("a token's card is wholly in the map's view, off the zoom buttons, as the token is at each of the map's corners", async () => {
    await player.page.setViewportSize({ width: 1440, height: 900 });
    await settled(player);
    // What was said put away, as its buttons take the pointer from a token under them
    const dismiss = player.page.locator(".notices").getByRole("button", { name: "Dismiss" });
    if (await dismiss.isVisible()) {
      await dismiss.click();
    }
    const whole = await rect(player.page.locator(".map-stage"));
    // The part of the map the window shows
    const top = Math.max(whole.y, 0);
    const bottom = Math.min(whole.bottom, 900);
    const stage = { x: whole.x, y: top, width: whole.width, height: bottom - top, right: whole.right, bottom };
    const buttons = await rect(player.page.locator(".map-view-buttons"));
    const blue = player.page.locator('.map-tokens > .token[data-name="Blue"]');
    for (const [fx, fy] of [[0.97, 0.96], [0.03, 0.96], [0.97, 0.04], [0.5, 0.97]]) {
      // Pans the map by dragging empty ground, so Blue is at a corner of the view
      const b = await rect(blue);
      const to = { x: stage.x + stage.width * fx, y: stage.y + stage.height * fy };
      const dx = to.x - (b.x + b.width / 2);
      const dy = to.y - (b.y + b.height / 2);
      // Empty ground to start the drag from, the pointer staying in the window
      const from = await player.page.evaluate(([dx, dy, box]) => {
        for (let y = box.y + 10; y < box.y + box.height - 10; y += 20) {
          for (let x = box.x + 10; x < box.x + box.width - 10; x += 20) {
            const n = document.elementFromPoint(x, y);
            if (n && n.closest(".map-stage") && !n.closest(".token, .barrier-knob, button") && x + dx > 2 && x + dx < innerWidth - 2 && y + dy > 2 && y + dy < innerHeight - 2) {
              return { x, y };
            }
          }
        }
        return null;
      }, [dx, dy, stage]);
      expect(from, "empty ground to drag from").not.toBeNull();
      await player.page.mouse.move(from.x, from.y);
      await player.page.mouse.down();
      await player.page.mouse.move(from.x + dx / 2, from.y + dy / 2, { steps: 3 });
      await player.page.mouse.move(from.x + dx, from.y + dy, { steps: 3 });
      await player.page.mouse.up();
      const at = await rect(blue);
      await player.page.mouse.move(1, 1);
      await player.page.mouse.move(at.x + at.width / 2, at.y + at.height / 2, { steps: 3 });
      const card = player.page.locator(".map-card");
      const under = await player.page.evaluate(([x, y]) => { const n = document.elementFromPoint(x, y); return n ? `${n.tagName}.${n.getAttribute("class")}` : null; }, [at.x + at.width / 2, at.y + at.height / 2]);
      await expect(card, `pointing at Blue at ${JSON.stringify(at)}, with ${under} there, the token at ${fx}, ${fy} of the view ${JSON.stringify(stage)}`).toBeVisible();
      const r = await rect(card);
      expect(r.x >= stage.x - 1 && r.y >= stage.y - 1 && r.right <= stage.right + 1 && r.bottom <= stage.bottom + 1, `the card ${JSON.stringify(r)} is in the map's view ${JSON.stringify(stage)}, with the token at ${fx}, ${fy}`).toBe(true);
      expect(meets(r, buttons), `the card ${JSON.stringify(r)} is over the zoom buttons ${JSON.stringify(buttons)}`).toBe(false);
    }
  });
});

test.describe("a padlock and a way out stand clear of the tokens by them", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1440, height: 900 } });
    player = await signedIn(browser, "player", { viewport: { width: 1440, height: 900 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** How far a mark's circle is into a token's, the most of any, in screen pixels. */
  const overlap = (page, mark) =>
    page.evaluate((selector) => {
      const m = document.querySelector(selector).getBoundingClientRect();
      const [mx, my, mr] = [m.x + m.width / 2, m.y + m.height / 2, Math.min(m.width, m.height) / 2];
      let most = -Infinity;
      for (const t of document.querySelectorAll(".map-tokens > .token")) {
        const b = t.getBoundingClientRect();
        const r = Math.min(b.width, b.height) / 2;
        most = Math.max(most, mr + r - Math.hypot(mx - (b.x + b.width / 2), my - (b.y + b.height / 2)));
      }
      return most;
    }, mark);

  test("a locked door's padlock does not cover Red and Blue standing either side of it", async () => {
    const id = await table(gm, "duel_square", [player]);
    const entities = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const of = (name) => entities.find((e) => e.name === name).id;
    const place = (name, x, y) => api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: of(name), at: { x: String(x), y: String(y) } });
    await place("Red", 5, 4);
    await place("Blue", 6, 4);
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: of("Gate"), attribute: "BARRED", value: { kind: "bool", value: true } });
    await play(player, id, "Red");
    await enter(gm, id);
    const knob = gm.page.locator('.barrier-knob[data-name="Gate"]');
    await expect(knob).toHaveClass(/barrier-locked/);
    await expect(gm.page.locator('.map-tokens > .token[data-name="Blue"]')).toBeVisible();
    await gm.page.waitForTimeout(600);
    for (const who of [gm, player]) {
      await expect(who.page.locator('.barrier-knob[data-name="Gate"]')).toHaveClass(/barrier-locked/);
      const over = await overlap(who.page, '.barrier-knob[data-name="Gate"] circle');
      expect(over, `how far the padlock is over a token, in pixels: ${JSON.stringify(await who.page.evaluate(() => [...document.querySelectorAll('.barrier-knob[data-name="Gate"] circle, .map-tokens > .token')].map((n) => { const b = n.getBoundingClientRect(); return [n.dataset.name ?? "knob", Math.round(b.x), Math.round(b.y), Math.round(b.width), Math.round(b.height)]; })))}`).toBeLessThanOrEqual(1);
    }
  });

  test("the way out is not over Red, who stands on it", async () => {
    const id = await table(gm, "duel_traps", [player]);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const pit = maps[0].id;
    const site = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "site", map: pit, site: "cellar_stair", add: { at: { x: "1", y: "1" }, to: "cellar", icon: "cave", label: "Cellar stair" } });
    expect(site.body.kind).toBe("accepted");
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: "Go in: Cellar stair" }).click();
    await expect(player.page.locator(".map-head h2")).toHaveText("The Cellar");
    await expect(player.page.locator(".map-way-out")).toHaveCount(1);
    await player.page.waitForTimeout(600);
    expect(await overlap(player.page, ".map-way-out circle"), "how far the way out's mark is over a token, in pixels").toBeLessThanOrEqual(1);
  });
});

test.describe("the ending's card and dialog", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 600 } });
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("reading the ending aloud leaves the page where it was, on every tab, and the card is off what is read", async () => {
    const id = await table(gm, "duel_long_tale", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "A long tale" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    // The ending's long words are the scenario's own (see duel_long_tale):
    // written into the page, the page's refresh of the summary could replace
    // them. The card is there before the page is measured
    await expect(gm.page.locator(".notices")).toContainText("The scenario has ended: A long tale.");
    await settled(gm.page);
    for (const tab of ["Map", "Party", "Log"]) {
      await gmTab(gm, tab);
      for (const to of [0, 40, 100000]) {
        await gm.page.evaluate((y) => scrollTo(0, y), to);
        await gm.page.waitForTimeout(300);
        const where = () => gm.page.evaluate(() => ({ y: Math.round(scrollY), header: Math.round(document.querySelector("header.bar").getBoundingClientRect().top), page: document.documentElement.scrollHeight }));
        const before = await where();
        await gm.page.locator(".notices").getByRole("button", { name: "Read the ending aloud" }).click();
        await expect(gm.page.getByRole("dialog")).toContainText("Paragraph 12:");
        expect(await where(), `${tab} scrolled to ${to}, with the dialog open`).toEqual(before);
        await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
        await expect(gm.page.getByRole("dialog")).toBeHidden();
        expect(await where(), `${tab} scrolled to ${to}, with the dialog closed`).toEqual(before);
      }
    }
  });

  test("on the Party tab the card is not over the figures and words the GM reads", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "Red wins" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    await gmTab(gm, "Party");
    await expect(gm.page.locator(".notices")).toContainText("The scenario has ended");
    for (const to of [0, 100000]) {
      await gm.page.evaluate((y) => scrollTo(0, y), to);
      await gm.page.waitForTimeout(400);
      const covered = await gm.page.evaluate(() => {
        const card = document.querySelector(".notices").getBoundingClientRect();
        return [...document.querySelectorAll(".gm-tab-body .sheet-value, .gm-tab-body .sheet-row, .gm-tab-body td")]
          .filter((n) => {
            const b = n.getBoundingClientRect();
            return b.width > 0 && b.height > 0 && b.x < card.right && card.x < b.right && b.y < card.bottom && card.y < b.bottom;
          })
          .map((n) => n.textContent.trim().slice(0, 30));
      });
      expect(covered, `what the card covers with the page at ${to}`).toEqual([]);
    }
  });
});

test.describe("a player's map on a touch screen", () => {
  let gm, touch;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    touch = await signedIn(browser, "player", { viewport: { width: 900, height: 700 }, hasTouch: true, isMobile: true });
  });

  test.afterAll(async () => {
    await gm.context.close();
    await touch.context.close();
  });

  test("opens with cells of 32 pixels, as a finger taps them, though more of the creatures would be in sight at 20", async () => {
    const id = await table(gm, "duel_fen", [touch]);
    await play(touch, id, "Red");
    await expect(touch.page.locator('.token[data-name="Red"]')).toBeVisible();
    await touch.page.waitForTimeout(800);
    const cell = await touch.page.evaluate(() => 48 * Number(/scale\(([\d.]+)\)/.exec(document.querySelector(".map-world").style.transform)?.[1] ?? 1));
    expect(cell).toBeGreaterThanOrEqual(31.9);
    expect(touch.problems).toEqual([]);
  });
});

// A request for time (batch 40, from the session of a fifth edition scenario): the
// box "Waiting for the GM: 1 round requested by Red" is the notices' card, so
// it has the place the card has, on the Map tab and on the others, as a
// round is asked for again and again.
test.describe("a request for time is in one place for the GM", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_traps", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const asks = async () => {
    await player.page.locator(".actions").getByRole("button", { name: /Jab/ }).first().click();
    await expect(gm.page.locator(".notices")).toContainText("Waiting for the GM:");
    await gm.page.waitForTimeout(600);
  };
  const approve = async () => {
    await gm.page.locator(".notices").getByRole("button", { name: "Approve", exact: true }).click();
    await expect(gm.page.locator(".notices")).not.toContainText("Waiting for the GM:");
  };

  for (const [width, height] of SIZES) {
    test(`at ${width} by ${height}, the card of a request is in the same place on the Map tab and clear of what is read on the Turns tab, each time`, async () => {
      await gm.page.setViewportSize({ width, height });
      const at = {};
      for (let round = 0; round < 3; round++) {
        await asks();
        for (const tab of ["Map", "Turns", "Map"]) {
          await gmTab(gm, tab);
          await gm.page.waitForTimeout(600);
          const card = await rect(gm.page.locator(".notices"));
          const label = `${width}x${height}, ${tab}, round ${round}`;
          expect(card.x >= 0 && card.y >= 0 && card.right <= width && card.bottom <= height, `${label}: in the window ${JSON.stringify(card)}`).toBe(true);
          if (tab === "Map") {
            const stage = await rect(gm.page.locator(".map-stage"));
            expect(card.x >= stage.x - 1 && card.right <= stage.right + 1 && card.y >= stage.y - 1 && card.bottom <= stage.bottom + 1, `${label}: over the map ${JSON.stringify(card)} in ${JSON.stringify(stage)}`).toBe(true);
            for (const name of ["Add...", "Undo"]) {
              const button = gm.page.locator(".map-pane").getByRole("button", { name, exact: false }).first();
              if (await button.count()) {
                expect(meets(card, await rect(button)), `${label}: over ${name}`).toBe(false);
              }
            }
            const buttons = await rect(gm.page.locator(".map-view-buttons"));
            expect(meets(card, buttons), `${label}: over the zoom buttons`).toBe(false);
          } else {
            const over = await gm.page.evaluate(() => {
              const c = document.querySelector(".notices").getBoundingClientRect();
              return [...document.querySelectorAll(".gm-tab-body button, .gm-tab-body a[href], .gm-tab-body input, .gm-tab-body select, .gm-tab-body td, .gm-tab-body li > span, .gm-tab-body p")]
                .filter((n) => {
                  const b = n.getBoundingClientRect();
                  return b.width > 0 && b.height > 0 && b.x < c.right && c.x < b.right && b.y < c.bottom && c.y < b.bottom;
                })
                .map((n) => n.textContent.trim().slice(0, 30));
            });
            expect(over, `${label}: what the card covers`).toEqual([]);
          }
          // The map's card has one place; a tab with no map keeps it in its column of the window's right edge, and below what the tab reads, which differs as the round does
          const key = `${tab}`;
          at[key] ??= [Math.round(card.x), Math.round(card.y)];
          const same = tab === "Map" ? [Math.round(card.x), Math.round(card.y)] : [Math.round(card.x), at[key][1]];
          expect(same, `${label}: the place of the first ${tab}`).toEqual(at[key]);
        }
        await approve();
      }
    });
  }
});
