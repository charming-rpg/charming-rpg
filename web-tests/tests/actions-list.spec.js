const { expect, test } = require("@playwright/test");
const { api, passOn, play, signedIn, table } = require("./helpers");

// A player's actions grouped by what they cost in a turn, one entry for each
// action with its options chosen after, and what cannot be done now folded
// (see Playing in docs/page/playing.md). `duel_melee` has Red lunge at each of three foes
// for a Feint, one of the turn's budgets.
test.describe("a player's list of actions", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    // The window's own model, so a test's routes see its requests
    player = await signedIn(browser, "player", { model: "window" });
    id = await table(gm, "duel_melee", [player]);
    await play(player, id, "Red");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("an action with many targets is one entry, headed by what its options share, under what it costs", async () => {
    const { page } = player;
    const actions = page.locator("section.actions");
    // Under the budget it costs, by the game's label
    const feints = actions.getByRole("region", { name: "Feints" });
    await expect(feints.getByRole("heading", { name: "Feints" })).toBeVisible();
    const lunge = feints.locator("details.choose-group");
    await expect(lunge).toHaveCount(1);
    await expect(lunge.locator("summary")).toHaveText("Lunge at …, 3 options");
    // The targets are chosen after, not three buttons in the list
    await expect(actions.getByRole("button", { name: /^Lunge at Troll$/ })).toBeHidden();
    // What costs no part of the turn is folded away, with how many
    const other = actions.locator("details.cost-group.other");
    await expect(other.locator(":scope > summary")).toHaveText(/^Other, costing no part of the turn \(\d+\)$/);
    await expect(actions.getByRole("button", { name: /^Brag$/ })).toBeHidden();
    // The three Taunts are one entry too
    await other.locator(":scope > summary").click();
    await expect(other.locator("details.choose-group summary", { hasText: /^Taunt …, 3 options$/ })).toBeVisible();
    await expect(actions.getByRole("button", { name: /^Brag$/ })).toBeVisible();
    // No number on any, which would change as things are done
    await expect(actions.getByRole("button", { name: /^\d+\. / })).toHaveCount(0);
  });

  test("a group's width kept from a wider moment never makes its column scroll sideways", async () => {
    const { page } = player;
    await page.setViewportSize({ width: 1440, height: 900 });
    const measured = () => page.evaluate(async () => {
      const group = document.querySelector("section.actions details.choose-group");
      const column = document.querySelector(".map-side") ?? document.querySelector("section.actions").parentElement;
      return {
        over: group.querySelector("summary").getBoundingClientRect().right - column.getBoundingClientRect().right,
        sideways: column.scrollWidth - column.clientWidth,
      };
    });
    // The width the first draw kept, as the column was wider than it came to be
    await page.evaluate(async () => {
      const { session } = await import("./app.js");
      const { render } = await import("./play.js");
      for (const g of document.querySelectorAll("section.actions details.choose-group")) {
        session.groupWidths.set(g.dataset.group, 3000);
      }
      render();
    });
    const { over, sideways } = await measured();
    expect(over).toBeLessThanOrEqual(1);
    expect(sideways).toBeLessThanOrEqual(1);
  });

  test("focus stays on the button just used, and the page where it was", async () => {
    const { page } = player;
    const actions = page.locator("section.actions");
    const other = actions.locator("details.cost-group.other");
    if (!(await other.evaluate((n) => n.open))) {
      await other.locator(":scope > summary").click();
    }
    const brag = actions.getByRole("button", { name: /^Brag$/ });
    await brag.focus();
    await page.keyboard.press("Enter");
    await expect(page.locator(".said")).toContainText("Red brag");
    // The button was disabled while the action was sent: it has focus again
    await expect(brag).toBeFocused();
    await expect(other).toHaveJSProperty("open", true);
  });

  test("focus stays on the button used, where it was on the screen, as actions come above it", async () => {
    const { page } = player;
    await page.setViewportSize({ width: 1366, height: 600 });
    const actions = page.locator("section.actions");
    const other = actions.locator("details.cost-group.other");
    if (!(await other.evaluate((n) => n.open))) {
      await other.locator(":scope > summary").click();
    }
    const brag = actions.getByRole("button", { name: /^Brag$/ });
    // Low in the side panel, where actions added above push it out of sight
    // (the side panel, or the page where the map is not beside it)
    const room = () => {
      const panel = document.querySelector(".map-side");
      const scrolls = panel && panel.scrollHeight > panel.clientHeight;
      return scrolls ? { box: panel, scroll: panel, ...panel.getBoundingClientRect().toJSON() } : { box: null, scroll: document.scrollingElement, top: 0, bottom: innerHeight, height: innerHeight };
    };
    const lowIn = () =>
      page.evaluate((room) => {
        const where = new Function(`return (${room})()`)();
        const button = [...document.querySelectorAll("[data-action]")].find((b) => /^Brag/.test(b.textContent));
        where.scroll.scrollTop += button.getBoundingClientRect().bottom - where.bottom + 8;
        return { top: button.getBoundingClientRect().top - where.top, height: where.height };
      }, room.toString());
    await brag.focus();
    const before = await lowIn();
    // The answer to the action comes with six more above it
    const read = (url) => url.pathname.endsWith("/views/play");
    const grown = async (route) => {
      const response = await passOn(route);
      const body = await response.json();
      const panel = body.panels.find((c) => c.kind === "actions");
      const own = panel.actions.find((a) => a.label === "Brag");
      const more = [1, 2, 3, 4, 5, 6].map((n) => ({ ...own, action: `brag${n}`, label: `Brag more ${n}`, same_as: undefined }));
      // Each `same_as` is a place in the list
      for (const a of panel.actions) {
        if (a.same_as != null) {
          a.same_as += more.length;
        }
      }
      panel.actions.unshift(...more);
      await route.fulfill({ response, json: body });
    };
    await page.route(read, grown);
    await page.keyboard.press("Enter");
    await expect(actions.getByRole("button", { name: /^Brag more 1$/ })).toBeVisible();
    await page.unroute(read, grown);
    await expect(brag).toBeFocused();
    // Where it was in the panel, in sight, not pushed down below its edge
    const after = await brag.evaluate((n, room) => {
      const where = new Function(`return (${room})()`)();
      return { top: n.getBoundingClientRect().top - where.top, bottom: n.getBoundingClientRect().bottom - where.top, height: where.height };
    }, room.toString());
    expect(Math.abs(after.top - before.top)).toBeLessThan(4);
    expect(after.bottom).toBeLessThanOrEqual(after.height);
  });

  test("taking one of the options spends the cost, and what cannot be done now is shown greyed", async () => {
    const { page } = player;
    const actions = page.locator("section.actions");
    await actions.locator("details.choose-group", { hasText: "Lunge at" }).locator("summary").click();
    await actions.getByRole("button", { name: /^Lunge at Troll$/ }).click();
    await expect(page.locator(".said")).toContainText("Red lunges at Troll");
    // No Feint is left, so the lunge is one greyed entry, not three, saying why
    const grey = actions.getByRole("button", { name: /^Lunge at …, 3 options/ });
    await expect(grey).toBeDisabled();
    await expect(grey).toContainText("needs 1, has 0");
    await expect(actions.getByRole("button", { name: /^Lunge at Troll/ })).toHaveCount(0);
    // The button used is gone, so focus is on the list, not lost
    await expect(actions).toBeFocused();
  });
});

// What was under the pointer when an action was taken is not another action
// after it (see What moves under the pointer in What the play-test before
// going live found): in a fight, an action spent keeps its place under its
// budget, greyed, and what is below it does not come up to the pointer.
test.describe("a player's list in a fight holds still as an action is taken", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_melee", [player]);
    await play(player, id, "Red");
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    // Until it is Red's turn, the GM approving each new round
    for (let i = 0; i < 12; i++) {
      const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
      if (waiting) {
        await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      } else if (turns.order[turns.current] === "Red") {
        break;
      } else {
        await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      }
    }
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("after Lunge, the button under the pointer is the one which was", async () => {
    const { page } = player;
    const turns = (await api(gm, "GET", `/worlds/${id}`)).body.turns;
    expect(turns.order[turns.current], `whose turn it is, of ${JSON.stringify(turns.order)}`).toBe("Red");
    const actions = page.locator("section.actions");
    const feints = actions.getByRole("region", { name: "Feints" });
    await expect(feints.locator("details.choose-group summary")).toHaveText("Lunge at …, 3 options");
    const other = actions.locator("details.cost-group.other > summary");
    const top = async (locator) => Math.round((await locator.boundingBox()).y);
    // The group put away, as it is as the list is first seen
    await other.scrollIntoViewIfNeeded();
    const below = await top(other);
    const [x, y] = await other.evaluate((n) => {
      const b = n.getBoundingClientRect();
      return [b.x + b.width / 2, b.y + b.height / 2];
    });
    const under = () => page.evaluate(([px, py]) => document.elementFromPoint(px, py)?.closest("summary, button")?.textContent ?? null, [x, y]);
    const was = await under();
    expect(was).toMatch(/^Other, costing no part of the turn/);
    await feints.locator("details.choose-group summary").click();
    await feints.getByRole("button", { name: /^Lunge at Troll$/ }).click();
    await expect(page.locator(".said")).toContainText("Red lunges at Troll");
    // Spent, it is where it was, greyed, saying why
    const grey = feints.getByRole("button", { name: /^Lunge at …, 3 options/ });
    await expect(grey).toBeDisabled();
    await expect(grey).toContainText("needs 1, has 0");
    await expect(feints.getByRole("heading", { name: "Feints" })).toBeVisible();
    await page.waitForTimeout(300);
    expect(Math.abs((await top(other)) - below), "what was below the spent action moved").toBeLessThanOrEqual(2);
    expect(await under(), "what is under the pointer").toBe(was);
  });
});

// The same out of a fight (Search for traps in a fifth edition scenario, 2026-12-13,
// A 13): the section of the budget spent stays where it was, greyed, until
// time moves on, so the list below does not come up to the pointer.
test.describe("a player's list out of a fight holds still as an action is taken", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_melee", [player]);
    await play(player, id, "Red");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("after Lunge, what was below it has not moved", async () => {
    const { page } = player;
    const actions = page.locator("section.actions");
    const feints = actions.getByRole("region", { name: "Feints" });
    await expect(feints.locator("details.choose-group summary")).toHaveText("Lunge at …, 3 options");
    const other = actions.locator("details.cost-group.other > summary");
    const top = async (locator) => Math.round((await locator.boundingBox()).y);
    await other.scrollIntoViewIfNeeded();
    const below = await top(other);
    await feints.locator("details.choose-group summary").click();
    await feints.getByRole("button", { name: /^Lunge at Troll$/ }).click();
    await expect(page.locator(".said")).toContainText("Red lunges at Troll");
    const grey = feints.getByRole("button", { name: /^Lunge at …, 3 options/ });
    await expect(grey).toBeDisabled();
    await expect(feints.getByRole("heading", { name: "Feints" })).toBeVisible();
    await page.waitForTimeout(300);
    // It grows by the line saying why it is greyed, not by the section it
    // was, which going took about 90px from under the pointer
    const after = await top(other);
    expect(after, "what was below the spent action came up").toBeGreaterThanOrEqual(below - 2);
    expect(after, "what was below the spent action went down").toBeLessThanOrEqual(below + 20);
  });
});
