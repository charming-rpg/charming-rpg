const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, play, settled, signedIn, table, worldId } = require("./helpers");

// What a recording of a newcomer making a character found (2026-12-15, in
// the Make a character and sheets parts of PAGE.md): a step's cards cut at
// its foot say there is more below, a character just made is wholly in
// sight, a sheet in a world has its character's name, a feature opens as
// what it says, the seat's Free says what it does, and pointing at a name
// under On the map marks its token.

const next = (page) => page.getByRole("button", { name: "Next", exact: true });

test.describe("making a character, a first evening", () => {
  let ann;
  test.beforeEach(async ({ browser }) => {
    ann = await signedIn(browser, "player", { model: "window" });
  });
  test.afterEach(async () => {
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test("a character just made is wholly in sight on the first screen, with unfinished ones above it", async () => {
    const { page } = ann;
    await page.setViewportSize({ width: 1366, height: 768 });
    for (let i = 0; i < 3; i++) {
      expect((await api(ann, "POST", "/drafts", { system: "dicey" })).status).toBe(201);
    }
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /^Make a Dicey/ }).click();
    await page.getByLabel("Name").fill("Fresh Reed");
    await next(page).click();
    for (const [label, times] of [["Brawn", 3], ["Finesse", 3], ["Grit", 2], ["Wits", 2], ["Nerve", 2], ["Charm", 2]]) {
      for (let i = 0; i < times; i++) {
        await page.getByRole("button", { name: `Raise ${label}` }).click();
        await expect(page.locator(".wz-status")).toHaveText("Saved");
      }
    }
    for (const step of ["Skills", "Coin", "Weapon", "Armour", "Trinket", "Review"]) {
      await next(page).click();
      await expect(page.locator(".wz-step h2")).toHaveText(step);
      if (step === "Skills") {
        await page.getByRole("button", { name: "Raise Fencing" }).click();
        await expect(page.locator(".wz-status")).toHaveText("Saved");
      }
      if (step === "Coin") {
        await page.getByRole("button", { name: /^Roll 5d6/ }).click();
        await expect(page.locator(".wz-die")).toHaveCount(5);
      }
      if (step === "Weapon") {
        await page.locator(".wz-pick").filter({ hasText: "Paring knife" }).click();
        await expect(page.locator(".wz-status")).toHaveText("Saved");
      }
    }
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Fresh Reed is in your library: View shows their sheet.")).toBeVisible();
    const fresh = page.locator("p.who.fresh");
    await expect(fresh).toHaveCount(1);
    // All of its card, not its top edge at the screen's foot
    await expect(fresh).toBeInViewport({ ratio: 0.99 });
    await expect.poll(() => fresh.evaluate((n) => Math.round(n.getBoundingClientRect().bottom))).toBeLessThanOrEqual(768);
  });

  // The look at the character maker, 2026-12-18: going back to a finished
  // step from the steps showed its first cards, not the one chosen
  test("a finished step opened again shows the card chosen, below the first cards", async () => {
    const { page } = ann;
    await page.setViewportSize({ width: 1400, height: 380 });
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Kinetic Campus/ }).click();
    await page.getByLabel("Name").fill("Backtrack");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
    const last = page.locator(".wz-pick").last();
    await last.scrollIntoViewIfNeeded();
    const name = await last.locator("strong").first().innerText();
    await last.click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Skill");
    await page.locator(".wz-wide .wz-steps").getByRole("button", { name: /^In-Group/ }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
    const chosen = page.locator(".wz-pick[aria-pressed='true']").filter({ hasText: name });
    await expect(chosen).toHaveCount(1);
    const seen = () => chosen.evaluate((n) => {
      const pane = n.closest("#wz-step");
      const at = pane.getBoundingClientRect();
      const box = n.getBoundingClientRect();
      return { in: box.top >= at.top - 1 && box.bottom <= at.bottom + 1, top: pane.scrollTop, cut: pane.scrollHeight - pane.clientHeight };
    });
    expect((await seen()).cut, "the step is longer than its pane, so the chosen card was out of sight").toBeGreaterThan(0);
    // The options come a moment after the step, so it is brought in as they do
    await expect.poll(async () => (await seen()).top, "the step was scrolled to it").toBeGreaterThan(0);
    expect((await seen()).in, "the card chosen is within the step's own pane").toBe(true);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/revisit-1400x380.png` });
  });

  test("a step reached and not yet done is marked as to do, not with the red ! of something no longer valid", async () => {
    const { page } = ann;
    await page.setViewportSize({ width: 1366, height: 768 });
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /^Make a Dicey/ }).click();
    await page.getByLabel("Name").fill("Halfway");
    await next(page).click();
    for (const [label, times] of [["Brawn", 3], ["Finesse", 3], ["Grit", 2], ["Wits", 2], ["Nerve", 2], ["Charm", 2]]) {
      for (let i = 0; i < times; i++) {
        await page.getByRole("button", { name: `Raise ${label}` }).click();
        await expect(page.locator(".wz-status")).toHaveText("Saved");
      }
    }
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Skills");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Coin");
    const rail = page.locator(".wz-wide .wz-steps");
    await rail.getByRole("button", { name: /Attributes/ }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    // Coin was reached and not rolled: to do, in no red
    const skills = rail.getByRole("button", { name: /Coin/ }).locator("xpath=..");
    await expect(skills).not.toHaveClass(/wz-needs-attention/);
    await expect(skills.locator(".wz-mark")).toHaveText("→");
    await expect(skills.locator(".wz-count")).toHaveCount(0);
    await expect(skills.locator(".wz-hidden")).toContainText("not done yet");
    await expect.poll(() => skills.locator(".wz-mark").evaluate((n) => getComputedStyle(n).color)).toBe(
      await rail.getByRole("button", { name: /Name/ }).locator(".wz-mark").evaluate((n) => getComputedStyle(n).color),
    );
  });

  // Kinetic Campus's In-Group step is a row of cards: whole where the
  // screen has room for them, cut at the foot of a step on one too short
  for (const [width, height, cut] of [[1366, 768, null], [1920, 1080, false], [1400, 380, true]]) {
    test(`at ${width} by ${height}, a step is faded into the bar when it is cut at its foot, and not when all is in sight`, async () => {
      const { page } = ann;
      await page.setViewportSize({ width, height });
      await page.getByRole("button", { name: "Make a character" }).click();
      await page.getByRole("button", { name: /Kinetic Campus/ }).click();
      await page.getByLabel("Name").fill("Fader");
      await next(page).click();
      await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
      await expect(page.locator(".wz.with-form")).toBeVisible();
      const step = page.locator("#wz-step");
      const state = () =>
        step.evaluate((pane) => {
          const fade = getComputedStyle(pane.querySelector(".wz-nav"), "::before");
          return {
            overflow: pane.scrollHeight - pane.clientHeight > 4,
            more: pane.hasAttribute("data-more"),
            fade: fade.content !== "none" && fade.content !== "normal" ? Math.round(parseFloat(fade.height)) : 0,
          };
        });
      const seen = await state();
      console.log(`FADE ${width}x${height}`, JSON.stringify(seen));
      if (cut !== null) {
        expect(seen.overflow, "the step is cut at its foot").toBe(cut);
      }
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/fade-${width}x${height}.png` });
      // The page is no taller than the window: each column scrolls alone, and
      // the rail's hidden ": not reached" labels do not stretch it
      const page_ = await page.evaluate(() => ({
        page: document.scrollingElement.scrollHeight - innerHeight,
        strays: [...document.querySelectorAll(".wz-hidden")].filter((n) => n.getBoundingClientRect().bottom > innerHeight + 1).length,
      }));
      expect(page_.page, "the page does not scroll").toBeLessThanOrEqual(0);
      // Nor with a list of steps as long as a fifth edition game's, whose hidden labels
      // would lie far below the window if they were placed by the page
      const longer = await page.evaluate(() => {
        const list = document.querySelector(".wz-rail .wz-steps");
        const row = list.querySelector("li");
        for (let i = 0; i < 30; i++) {
          list.append(row.cloneNode(true));
        }
        return document.scrollingElement.scrollHeight - innerHeight;
      });
      expect(longer, "a long list of steps does not stretch the page").toBeLessThanOrEqual(0);
      expect(page_.strays, "no hidden label lies below the window").toBe(0);
      expect(seen.more, "it says more is below, when it is").toBe(seen.overflow);
      expect(seen.fade > 0, "the fade over the bar").toBe(seen.overflow);
      // It hides little of a card (a line at most), and says so in words
      expect(seen.fade, "the fade is a hint, not a veil over the card's lines").toBeLessThanOrEqual(16);
      const said = await step.evaluate((pane) => getComputedStyle(pane.querySelector(".wz-nav"), "::after").content);
      expect(said.includes("More below"), "it says more is below in words").toBe(seen.overflow);
      if (seen.overflow) {
        // Scrolled to its foot, nothing is below, and it says so
        await step.evaluate((pane) => pane.scrollTo(0, pane.scrollHeight));
        await expect.poll(async () => (await state()).more).toBe(false);
        expect((await state()).fade).toBe(0);
        await step.evaluate((pane) => pane.scrollTo(0, 0));
        await expect.poll(async () => (await state()).more).toBe(true);
      }
    });
  }
});

test.describe("a character in a world, a first evening", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("the sheet is headed with its character's name, and a feature says what it opens when pointed at", async () => {
    const id = await table(gm, "vigil_night", [player], "vigil");
    await play(player, id, "Ash");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Ash's sheet" })).toBeVisible();
    await expect(dialog.getByRole("heading", { name: "Character sheet" })).toHaveCount(0);
    // A rite's name opens its words: pointed at, it says the start of them
    const flare = dialog.locator(".sheet-ability").filter({ hasText: "Flare" });
    await expect(flare.locator("summary")).toHaveAttribute("title", /^The lantern's light, thrown in a foe's eyes\. Press to open it\.$/);
  });

  test("Free says what it does, and pointing at a name under On the map marks its token", async () => {
    const id = await table(gm, "duel_fen", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "People", exact: true }).click();
    const mine = page.getByRole("dialog").locator(".seat-line").filter({ hasText: "you play it" });
    await expect(mine.getByRole("button", { name: "Give up the seat" })).toBeVisible();
    await expect(mine.getByRole("button", { name: "Free", exact: true })).toHaveCount(0);
    await page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
    // Pointing at the name marks the token, and leaving it does not
    const blue = page.locator(".map-list").getByRole("button", { name: "Blue", exact: true });
    const token = page.locator('.token[data-name="Blue"]');
    await expect(token).not.toHaveClass(/is-target/);
    await blue.hover();
    await expect(token).toHaveClass(/is-target/);
    await page.mouse.move(2, 2);
    await expect(token).not.toHaveClass(/is-target/);
  });

  test("the way out's name keeps off the tokens at it, as its mark does", async () => {
    const id = await table(gm, "duel_traps", [player]);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const site = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "site", map: maps[0].id, site: "cellar_stair", add: { at: { x: "1", y: "1" }, to: "cellar", icon: "cave", label: "Cellar stair" } });
    expect(site.body.kind).toBe("accepted");
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "Go in: Cellar stair" }).click();
    await expect(page.locator(".map-head h2")).toHaveText("The Cellar");
    await expect(page.locator(".map-way-out")).toHaveCount(1);
    // Blue stands in the cell under Red, who stands on the way out, where
    // the name would be written
    const entities = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const blue = entities.find((e) => e.name === "Blue");
    const cellar = (await api(gm, "GET", `/worlds/${id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    const out = (await api(gm, "GET", `/worlds/${id}/maps/${cellar.id}`)).body.way_out_at[0];
    const where = out.at ?? out;
    const moved = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: blue.id, map: cellar.id, at: { x: where.x, y: String(Number(where.y) + 1) } });
    expect(moved.body.kind).toBe("accepted");
    await expect(page.locator('.map-tokens > .token[data-name="Blue"]')).toBeVisible();
    await settled(page);
    const over = await page.evaluate(() => {
      const name = document.querySelector(".map-way-out-name").getBoundingClientRect();
      let most = -Infinity;
      for (const t of document.querySelectorAll(".map-tokens > .token")) {
        const b = t.getBoundingClientRect();
        const r = Math.min(b.width, b.height) / 2;
        const cx = Math.min(Math.max(b.x + b.width / 2, name.left), name.right);
        const cy = Math.min(Math.max(b.y + b.height / 2, name.top), name.bottom);
        most = Math.max(most, r - Math.hypot(b.x + b.width / 2 - cx, b.y + b.height / 2 - cy));
      }
      return most;
    });
    expect(over, "how far the way out's name is into a token, in pixels").toBeLessThanOrEqual(1);
  });
});

test.describe("making a world, a first evening", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1920, height: 1080 } });
  });
  test.afterAll(async () => {
    await gm.context.close();
  });

  test("after Create, the world created and its Open are in sight, not left a screen above", async () => {
    const { page } = gm;
    // Characters and pictures to fill the page below New world, so the form's
    // going leaves the page long
    for (let i = 0; i < 6; i++) {
      expect((await api(gm, "POST", "/drafts", { system: "dicey" })).status).toBe(201);
    }
    await firstScreen(gm);
    await opened(page, "New world");
    const form = page.locator("form").filter({ hasText: "New world" });
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    await form.getByLabel("World id").fill(worldId("seen"));
    // Scrolled down to Create, as a GM is who reads the form
    await form.getByRole("button", { name: "Create" }).scrollIntoViewIfNeeded();
    await form.getByRole("button", { name: "Create" }).click();
    const open = page.getByRole("button", { name: "Open", exact: true });
    await expect(page.getByRole("heading", { name: /^World .* created$/ })).toBeVisible();
    // Still so once the list of worlds has been read again
    await page.waitForTimeout(900);
    await expect(page.getByRole("heading", { name: /^World .* created$/ })).toBeInViewport({ ratio: 1 });
    await expect(open).toBeInViewport({ ratio: 1 });
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/world-created-1920.png` });
    const { body } = await api(gm, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(gm, "DELETE", `/drafts/${id}`);
    }
  });

  test("the id made from the scenario is numbered where the GM's world has it, and a clash typed is said before Create", async () => {
    const { page } = gm;
    // Taken already, as a second world from the same scenario finds it
    const made = await api(gm, "POST", "/worlds", { id: "duel-night", system: "duel", scenario: "duel_night" });
    expect([201, 409]).toContain(made.status);
    await firstScreen(gm);
    await opened(page, "New world");
    const form = page.locator("form").filter({ hasText: "New world" });
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    await expect(form.getByLabel("World id")).toHaveValue(/^duel-night-\d+$/);
    await expect(form.getByRole("button", { name: "Create" })).toBeEnabled();
    await form.getByLabel("World id").fill("duel-night");
    await expect(form.getByText("already in a world with the id duel-night")).toBeVisible();
    await expect(form.getByRole("button", { name: "Create" })).toBeDisabled();
    await form.getByLabel("World id").fill(worldId("free"));
    await expect(form.getByRole("button", { name: "Create" })).toBeEnabled();
  });
});
