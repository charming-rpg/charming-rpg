const { expect, test } = require("@playwright/test");
const { answerWith, api, asked, passOn, play, signedIn, table } = require("./helpers");

// A player's turn holds still and is seen at a glance (see Turns for players,
// A phone, and the map's View and Sites in PAGE.md): as the turn comes, no
// button comes under a thumb, the map neither moves nor shrinks, whose turn
// it is and the player's own line are with the actions, and a turn of which
// nothing is used is asked about before it ends. `duel_phone` has Red, a
// player's, among three foes.

/** Ends turns, the GM approving each new round, until `ready` says so. */
async function passUntil(gm, id, ready) {
  for (let i = 0; i < 12; i++) {
    const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
    if (waiting) {
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      continue;
    }
    if (ready(turns)) {
      return;
    }
    await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
  }
  throw new Error("the turn never came round");
}

/** Whether `name` is up next, the turn before theirs being someone else's. */
const nextUp = (name) => (turns) => turns.current < turns.order.length && turns.order[turns.current] !== name && turns.order[(turns.current + 1) % turns.order.length] === name;

/** Whether it is `name`'s turn. */
const up = (name) => (turns) => turns.order[turns.current] === name;

/** Ends the turn before Red's, so Red's comes, approving a new round. */
async function endTheOneBefore(gm, id) {
  await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
  if ((await api(gm, "GET", `/worlds/${id}`)).body.time_request) {
    await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
  }
}

const box = async (locator) => {
  const b = await locator.boundingBox();
  return [b.x, b.y, b.width, b.height].map(Math.round);
};

test.describe("a player's turn on a phone holds still", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    // Its own model, as a test of the answers the page reads changes them
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 } });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const world = (page) => page.locator(".map-world").evaluate((n) => n.style.transform);

  /** The map, and where Red stands on it, as the GM reads them. */
  const whereRed = async () => {
    const red = (await api(player, "GET", `/worlds/${id}`)).body.player;
    const pit = (await api(gm, "GET", `/worlds/${id}/maps`)).body.maps.find((m) => m.name === "Square Pit").id;
    const map = (await api(gm, "GET", `/worlds/${id}/maps/${pit}`)).body;
    return { red, map: pit, at: map.tokens.find((t) => t.id === red).at };
  };

  test("as the turn comes, no button comes under a thumb, and the map neither moves nor shrinks", async () => {
    const { page } = player;
    await passUntil(gm, id, nextUp("Red"));
    const dock = page.locator(".turn-dock");
    await expect(dock).toContainText("Up:");
    await expect(dock).not.toHaveClass(/mine/);
    // The map has settled, fitted on Red as a phone fits a big map
    await page.waitForTimeout(500);
    const actions = dock.locator(".dock-actions");
    const aimed = await box(actions);
    const room = await box(dock.locator(".dock-end-room"));
    const stage = await box(page.locator(".map-stage"));
    const view = await world(page);
    // Where a thumb is, on Actions
    const thumb = [aimed[0] + aimed[2] / 2, aimed[1] + aimed[3] / 2];
    const under = () => page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest("button")?.textContent ?? null, thumb);
    expect(await under()).toBe("Actions");
    await endTheOneBefore(gm, id);
    await expect(page.locator(".turn-dock.mine")).toBeVisible();
    await expect(page.locator(".actions-sheet.open")).toBeVisible();
    await page.waitForTimeout(500);
    // The thumb is still on Actions, now Hide actions, not on End turn
    expect(await under()).toBe("Hide actions");
    expect(await box(actions)).toEqual(aimed);
    // End turn comes in the room kept for it
    expect(await box(dock.getByRole("button", { name: "End turn" }))).toEqual(room);
    // The map is where it was, as big, and the sheet over its lower part
    expect(await box(page.locator(".map-stage"))).toEqual(stage);
    expect(await world(page)).toBe(view);
    const sheet = await box(page.locator(".actions-sheet.open"));
    expect(sheet[1]).toBeLessThan(stage[1] + stage[3]);
    // Whose turn, their Life and what they can do, together, and "Your
    // turn." not said again over the actions
    await expect(dock).toContainText("Your turn");
    const own = page.locator(".actions-sheet > .own-lines");
    await expect(own).toContainText("Red");
    await expect(own).toContainText("Life");
    await expect(own).toContainText("5 of 5");
    expect((await box(own))[1]).toBeLessThan(844);
    await expect(page.locator(".notices .your-turn")).toHaveCount(0);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/turn-still-phone.png` });
  });

  test("a tap on the sheet the moment it comes is not taken for an action", async () => {
    const { page } = player;
    const sheet = page.locator(".actions-sheet.open");
    await page.evaluate(() => {
      window.charming.session.sheetCame = null;
    });
    await sheet.locator("details.cost-group.other > summary").click();
    const brag = sheet.getByRole("button", { name: /^Brag$/ });
    await expect(brag).toBeVisible();
    // As if the sheet had come this moment, under a finger aimed at the map
    await page.evaluate(() => {
      window.charming.session.sheetCame = performance.now();
    });
    const said = await page.locator(".said").textContent();
    // Tapped whatever it says of itself: a sheet drawn again in this moment
    // says it takes no tap, which `click` would else wait out
    await brag.click({ force: true });
    await page.waitForTimeout(400);
    expect(await page.locator(".said").textContent()).toBe(said);
    // A moment later, the sheet is the player's to use
    await page.evaluate(() => {
      window.charming.session.sheetCame = null;
    });
    await brag.click();
    await expect(page.locator(".said")).toContainText("Red brag");
    await expect(page.locator(".turn-dock.mine")).toContainText("Feints 1 of 1");
  });

  test("End turn with nothing of the turn used asks first, and Keep the turn keeps it", async () => {
    const { page } = player;
    const end = page.locator(".turn-dock").getByRole("button", { name: "End turn" });
    await answerWith(page, "no");
    await end.click();
    await expect.poll(async () => (await asked(page)).at(-1)?.title).toBe("End Red's turn?");
    const question = (await asked(page)).at(-1);
    expect(question.text).toContain("Feints 1 of 1");
    expect([question.yes, question.no]).toEqual(["End turn", "Keep the turn"]);
    await expect(page.locator("#ask-dialog")).toBeHidden();
    await expect(page.locator(".turn-dock.mine")).toBeVisible();
    await answerWith(page, "yes");
    await end.click();
    await expect(page.locator(".turn-dock.mine")).toHaveCount(0);
    // The button went with the turn: focus is on the actions, not lost
    await expect(page.locator(".turn-dock .dock-actions")).toBeFocused();
  });

  test("a token is chosen before a site's mark drawn over it", async () => {
    const { page } = player;
    const { map, at } = await whereRed();
    // A cellar for the site to lead to, and the site on Red's cell
    const edit = async (body) => {
      const done = await api(gm, "POST", `/worlds/${id}/edits`, body);
      expect(done.status).toBe(200);
      expect(done.body.kind).not.toBe("rejected");
    };
    await edit({ kind: "create", name: "Cellar", key: "cellar", entity_type: "place" });
    const cellar = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Cellar").id;
    await edit({ kind: "map", map: cellar, set: { grid: "square", columns: 4, rows: 4, scale: "5" } });
    await edit({ kind: "site", map, site: "well", add: { at, to: cellar, icon: "pin", label: "The well", found: true } });
    const mark = page.locator('.map-site[data-site="well"] .map-site-mark');
    await expect(mark).toBeVisible();
    const [x, y, w, h] = await box(mark);
    // The mark is what is under the pointer, and Red under it
    expect(await page.evaluate(([px, py]) => document.elementFromPoint(px, py)?.closest(".map-site") !== null, [x + w / 2, y + h / 2])).toBe(true);
    await page.mouse.click(x + w / 2, y + h / 2);
    // Red is chosen: a tap on a player's own token asks where to go
    await expect(page.locator(".map-status")).toContainText("click where to go");
    await page.keyboard.press("Escape");
  });

  test("the map holds still as the player's own token moves within it", async () => {
    const { page } = player;
    const { red, at } = await whereRed();
    const view = await world(page);
    const moved = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: red, at: { x: String(Number(at.x) + 1), y: at.y } });
    expect(moved.status).toBe(200);
    await expect.poll(async () => (await whereRed()).at.x).toBe(String(Number(at.x) + 1));
    await page.waitForTimeout(1000);
    expect(await world(page)).toBe(view);
  });

  // After Tamsin's action, 20 greyed rows ("Actions: needs 1, has 0") stood
  // at the top of the phone's sheet, over what could be done (B 29, 36 of
  // 2026-12-13): a finger has no place under it to keep, so what is spent
  // goes to the fold at the foot
  test("what a spent budget leaves is not greyed at the top of the sheet", async () => {
    const { page } = player;
    await passUntil(gm, id, up("Red"));
    const sheet = page.locator(".actions-sheet.open");
    await expect(sheet.getByRole("heading", { name: "Feints" })).toBeVisible();
    // The sheet takes no tap as it comes
    await page.evaluate(() => {
      window.charming.session.sheetCame = null;
    });
    const lunge = sheet.locator("section.actions details.choose-group", { hasText: "Lunge at" });
    if (!(await lunge.evaluate((n) => n.open))) {
      await lunge.locator("summary").click();
    }
    await lunge.getByRole("button", { name: /^Lunge at / }).first().click();
    await expect(page.locator(".said")).toContainText("Red lunges");
    // Sprint, which costs Feints too, is there; Lunge, spent, is not, greyed
    // in its place
    await expect(sheet.getByRole("button", { name: /^Lunge at/ })).toHaveCount(0);
    await expect(sheet.locator("section.actions section.cost-group button:disabled")).toHaveCount(0);
  });

  test("where the button used goes with what was above it, the sheet shows what can be done now from its top", async () => {
    const { page } = player;
    await passUntil(gm, id, up("Red"));
    const sheet = page.locator(".actions-sheet.open");
    await expect(sheet).toBeVisible();
    await page.evaluate(() => {
      window.charming.session.sheetCame = null;
    });
    const other = sheet.locator("details.cost-group.other");
    if (!(await other.evaluate((n) => n.open))) {
      await other.locator(":scope > summary").click();
    }
    // Brag low in the sheet, the Feints' heading above it out of sight
    const brag = sheet.getByRole("button", { name: /^Brag$/ });
    const scrolled = await brag.evaluate((b) => {
      const n = b.closest(".actions-sheet");
      n.scrollTop += b.getBoundingClientRect().bottom - n.getBoundingClientRect().bottom + 4;
      return n.scrollTop;
    });
    expect(scrolled).toBeGreaterThan(0);
    // The answer has every Feint spent and Brag used, as a game whose
    // action spends its budget would: the Feints' heading goes, and Brag
    const read = (url) => url.pathname.endsWith("/views/play") || url.pathname.endsWith("/actions");
    const spent = async (route) => {
      const response = await passOn(route);
      const body = await response.json();
      const list = body.panels?.find((c) => c.kind === "actions")?.actions ?? body.actions ?? [];
      for (const a of list) {
        if (a.label === "Brag") {
          a.unavailable = "Red has bragged enough.";
        } else if ((a.costs ?? []).some((c) => c.label === "Feints")) {
          a.unavailable = "Feints: needs 1, has 0";
        }
      }
      await route.fulfill({ response, json: body });
    };
    await page.route(read, spent);
    await brag.click();
    await expect(page.locator(".said")).toContainText("Red brag");
    await expect(sheet.getByRole("heading", { name: "Feints" })).toHaveCount(0);
    await page.unroute(read, spent);
    // The list from its top, under the player's own line, not whatever came
    // to where Brag was
    await expect(sheet.locator("section.actions")).toBeFocused();
    const top = await sheet.evaluate((n) => {
      const own = n.querySelector(":scope > .own-lines").getBoundingClientRect().bottom;
      return n.querySelector("section.actions").getBoundingClientRect().top - own;
    });
    expect(top).toBeGreaterThanOrEqual(-2);
  });
});

test.describe("a player's turn at a desk is seen at a glance", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("the turn order says it is theirs, with their own line, and the actions stay where they were", async () => {
    const { page } = player;
    await passUntil(gm, id, nextUp("Red"));
    const order = page.locator(".turn-order");
    await expect(order).toContainText("Up:");
    const own = order.locator(".own-lines");
    // Their Life, off their turn as on it
    await expect(own).toContainText("Red");
    await expect(own).toContainText("5 of 5");
    const first = page.locator("section.actions button").first();
    const tall = (await box(order))[3];
    const below = (await box(first))[1] - (await box(order))[1];
    await endTheOneBefore(gm, id);
    await expect(order.locator(".your-turn")).toHaveText("Your turn.");
    await expect(order).toContainText(/Up: Red \(you\)/);
    // As tall as it was, the first action as far below it
    expect((await box(order))[3]).toBe(tall);
    expect((await box(first))[1] - (await box(order))[1]).toBe(below);
    // End turn, Delay and Ready are in the card, beside whose turn it is,
    // and not in the header
    const buttons = order.locator(".turn-buttons");
    for (const name of ["End turn", "Delay...", "Ready..."]) {
      await expect(buttons.getByRole("button", { name, exact: true })).toBeVisible();
      await expect(page.locator("header.bar").getByRole("button", { name, exact: true })).toHaveCount(0);
    }
    // Not said again at the foot, over the actions
    await expect(page.locator(".notices .your-turn")).toHaveCount(0);
    // Whose turn, their Life and the first action, all on the first screen
    for (const seen of [order.locator(".your-turn"), own, first]) {
      const [, y, , h] = await box(seen);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y + h).toBeLessThanOrEqual(768);
    }
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/turn-still-desk.png` });
  });

  for (const [width, height] of [[1440, 900], [1366, 768]]) {
    test(`at ${width} by ${height} the header does not grow, and the map stays where it was, as the turn comes`, async () => {
      const { page } = player;
      await page.setViewportSize({ width, height });
      await passUntil(gm, id, nextUp("Red"));
      const order = page.locator(".turn-order");
      await expect(order.locator(".your-turn")).toHaveCount(0);
      const header = page.locator("header.bar");
      const stage = page.locator(".map-stage");
      const before = [await box(header), await box(stage), await box(order)];
      await endTheOneBefore(gm, id);
      await expect(order.locator(".your-turn")).toHaveText("Your turn.");
      await expect(order.getByRole("button", { name: "End turn" })).toBeVisible();
      expect([await box(header), await box(stage), await box(order)]).toEqual(before);
    });
  }
});

// On their turn the card which says so, with their hit points and End turn,
// is in sight in the column without scrolling, and stays so after each
// action, though the column was scrolled down when the turn came (the
// play-test of 2026-12-13 found it 421px above the top of the column, and
// the column back at 421 after every action).
test.describe("a player's column keeps their turn in sight", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1440, height: 900 } });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  for (const [width, height] of [[1440, 900], [1366, 768]]) {
    test(`at ${width} by ${height} the turn card is in sight as the turn comes and after an action`, async () => {
      const { page } = player;
      await page.setViewportSize({ width, height });
      await passUntil(gm, id, nextUp("Red"));
      const side = page.locator(".map-side");
      const order = page.locator(".turn-order");
      // The column read down, as a player does who looks at the sheet under the actions
      const scrolled = await side.evaluate((n) => {
        n.scrollTop = n.scrollHeight;
        return n.scrollTop;
      });
      expect(scrolled).toBeGreaterThan(0);
      await endTheOneBefore(gm, id);
      await expect(order.locator(".your-turn")).toHaveText("Your turn.");
      const inSight = async () => {
        const column = await side.evaluate((n) => n.getBoundingClientRect().top);
        for (const seen of [order.locator(".your-turn"), order.locator(".own-lines"), order.getByRole("button", { name: "End turn" })]) {
          const [, y, , h] = await box(seen);
          expect(y).toBeGreaterThanOrEqual(column - 1);
          expect(y + h).toBeLessThanOrEqual(height);
        }
      };
      await inSight();
      // After an action, and another, with the column read down again between
      for (const name of [/^Brag$/, /^Jab$/]) {
        const action = page.locator("section.actions").getByRole("button", { name });
        if ((await action.count()) === 0 || !(await action.first().isEnabled())) {
          continue;
        }
        await action.first().click();
        await expect(page.locator(".said")).toBeVisible();
        await inSight();
      }
      await passUntil(gm, id, nextUp("Red"));
    });
  }
});

// The sheet takes no tap as it comes, and once did not say so: a tap as the
// turn showed was dropped by a button which looked ready
test.describe("the sheet which comes as a player's turn does", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    id = await table(gm, "duel_fight", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("says it takes no tap yet, and then takes one", async () => {
    const { page } = player;
    await passUntil(gm, id, nextUp("Red"));
    await expect(page.locator(".turn-dock")).not.toHaveClass(/mine/);
    // What Jab says of itself as the sheet first shows it, seen in the page,
    // as the moment is shorter than a busy machine takes to ask
    await page.evaluate(() => {
      window.cameAs = null;
      new MutationObserver((_, watching) => {
        const jab = [...document.querySelectorAll(".actions-sheet.open button")].find((b) => b.textContent === "Jab" && b.checkVisibility());
        if (jab) {
          window.cameAs = { saidNotYet: jab.closest('[aria-disabled="true"]') !== null, border: getComputedStyle(jab).borderTopStyle };
          watching.disconnect();
        }
      }).observe(document.getElementById("app"), { subtree: true, childList: true, attributes: true });
    });
    await endTheOneBefore(gm, id);
    await expect.poll(() => page.evaluate(() => window.cameAs)).toEqual({ saidNotYet: true, border: "dashed" });
    // Playwright, as a person, waits for a button which says it cannot be
    // pressed, and taps it once it can
    await page.locator(".actions-sheet.open").getByRole("button", { name: "Jab", exact: true }).tap();
    await expect(page.locator(".said")).toContainText("Red jab");
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });
});

// The bar under a player's map is one height whatever it says, and its zoom
// buttons stay in the lower right (see Tools for everyone in PAGE.md): a long hint,
// and a legend of marks, are cut to a line, as the play-test of 2026-12-13
// found them wrapping it to three lines and taking the buttons to a second
// row.
test.describe("the bar under a player's map keeps one height", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  for (const [width, height] of [[1366, 768], [1920, 1080]]) {
    test(`at ${width} by ${height} a long hint and a legend leave the bar as it was`, async () => {
      const { page } = player;
      await page.setViewportSize({ width, height });
      const bar = page.locator(".map-bar");
      const zoom = page.locator(".map-zoom-in");
      const stage = page.locator(".map-stage");
      await expect(bar).toBeVisible();
      const before = [await box(bar), await box(zoom), await box(stage)];
      await page.evaluate(() => {
        const bar = document.querySelector(".map-bar");
        bar.querySelector(".map-status").textContent =
          "Move: click where to go, or drag your token. To come out to The Greywater Fens, stand on the way out and press Go in, which takes the whole party along with you";
        const legend = bar.querySelector(".map-legend");
        legend.hidden = false;
        legend.textContent = "Marks: B Bloodied (Skeleton 3), P Prone (Skeleton 2, Ilse), D Dodging (Wren)";
      });
      const after = [await box(bar), await box(zoom), await box(stage)];
      expect(after).toEqual(before);
      // The whole of what it says is in its title
      await expect(page.locator(".map-status")).toHaveAttribute("title", /press Go in/);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/map-bar-${width}.png` });
    });
  }
});
