const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, play, settled, signedIn, table } = require("./helpers");

// What the play of The Dinner Bell of 2026-12-16 found of the card of what
// waits and what was said (batch 51, findings 23 and 26): a box 500 by 235
// pixels over the map's lower left, where the cellar's entrance, and so the
// party, is; on a phone, notices and bands over half the screen, covering the
// zoom bar; and a trap's reminder shown in one of the GM's two windows only.
// Now the card is small first, goes to the lower right where the party stands
// under the lower left and stays where it was chosen, and the reminders are
// in the card in every window of the GM's (see What waits and what was said
// in docs/page/maps.md).

const shots = process.env.OVERLAY_SHOTS;

const rect = (locator) =>
  locator.evaluate((n) => {
    const b = n.getBoundingClientRect();
    return { x: b.x, y: b.y, width: b.width, height: b.height, right: b.right, bottom: b.bottom };
  });

const meets = (a, b) => a.x < b.right && b.x < a.right && a.y < b.bottom && b.y < a.bottom;

test.describe("the GM's card, on a map with the party at its lower left", () => {
  let gm, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_traps", []);
    await enter(gm, id);
    await expect(gm.page.locator('.map-tokens > .token[data-name="Red"]')).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  const jab = (who) => api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": who });
  const picture = (name) => (shots ? gm.page.screenshot({ path: `${shots}/${name}.png` }) : null);

  /** Pans the map, by dragging empty ground, so Red's centre is at `fx`, `fy` of the part in sight. */
  async function redAt(fx, fy) {
    const { page } = gm;
    const stage = await rect(page.locator(".map-stage"));
    const [width, height, hand] = await page.evaluate(() => [innerWidth, innerHeight, document.querySelector(".to-hand")?.getBoundingClientRect().top ?? innerHeight]);
    const view = { x: Math.max(stage.x, 0), y: Math.max(stage.y, 0), right: Math.min(stage.right, width), bottom: Math.min(stage.bottom, height, hand) };
    const red = await rect(page.locator('.map-tokens > .token[data-name="Red"]'));
    const dx = view.x + (view.right - view.x) * fx - (red.x + red.width / 2);
    const dy = view.y + (view.bottom - view.y) * fy - (red.y + red.height / 2);
    const from = await page.evaluate(([dx, dy, box]) => {
      for (let y = box.y + 10; y < box.bottom - 10; y += 20) {
        for (let x = box.x + 10; x < box.right - 10; x += 20) {
          const n = document.elementFromPoint(x, y);
          if (n && n.closest(".map-stage") && !n.closest(".token, .barrier-knob, button, .notices") && x + dx > 2 && x + dx < innerWidth - 2 && y + dy > 2 && y + dy < innerHeight - 2) {
            return { x, y };
          }
        }
      }
      return null;
    }, [dx, dy, view]);
    expect(from, "empty ground to drag from").not.toBeNull();
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + dx / 2, from.y + dy / 2, { steps: 3 });
    await page.mouse.move(from.x + dx, from.y + dy, { steps: 3 });
    await page.mouse.up();
    await page.mouse.move(2, 2);
    await settled(page);
  }

  test("a request for time is a line or two, and goes to the lower right where Red stands under the lower left, and stays there", async () => {
    const { page } = gm;
    const card = page.locator(".notices");
    await expect(card).toBeHidden();
    await redAt(0.12, 0.85);
    // Red and Blue jab, each asking for a round: the request for time
    expect((await jab("red")).body.kind).toBe("accepted");
    expect((await jab("blue")).body.kind).toBe("accepted");
    await expect(card.locator(".waits")).toContainText("requested");
    await settled(page);
    await picture("request-red-left");
    const stage = await rect(page.locator(".map-stage"));
    const r = await rect(card);
    const red = await rect(page.locator('.map-tokens > .token[data-name="Red"]'));
    // The request is two lines, and with what was said under it the card is four, not the 235px of the play-test
    expect((await rect(card.locator(".waits"))).height, "the request's height").toBeLessThanOrEqual(72);
    expect(r.height, `the card's height, ${JSON.stringify(r)}`).toBeLessThanOrEqual(130);
    expect(meets(r, red), `the card ${JSON.stringify(r)} is over Red ${JSON.stringify(red)}`).toBe(false);
    expect(r.right, "in the lower right of the map").toBeGreaterThan(stage.right - 24);
    expect(r.bottom, "in the lower right of the map").toBeGreaterThan(stage.bottom - 130);
    expect(r.x, "well to the right of where Red is").toBeGreaterThan(red.right);
    await expect(card.getByRole("button", { name: "Approve" })).toBeVisible();
    await expect(card.getByRole("button", { name: "Hold" })).toBeVisible();

    // It never moves while it is shown: Red is taken under it, and it stays
    await redAt(0.88, 0.85);
    const again = await rect(card);
    expect(again.x).toBeCloseTo(r.x, 0);
    expect(again.bottom).toBeCloseTo(r.bottom, 0);
    await picture("request-red-right");

    // Answered, it goes, and the next comes to the lower left, where Red is not
    await card.getByRole("button", { name: "Approve" }).click();
    await expect(card).toBeHidden();
  });

  test("with the party in the middle of the foot, under both corners, the card is made narrower and covers it in neither", async () => {
    const { page } = gm;
    const card = page.locator(".notices");
    await redAt(0.5, 0.85);
    expect((await jab("red")).body.kind).toBe("accepted");
    expect((await jab("blue")).body.kind).toBe("accepted");
    await expect(card.locator(".waits")).toContainText("requested");
    await settled(page);
    await picture("request-red-middle");
    const r = await rect(card);
    const red = await rect(page.locator('.map-tokens > .token[data-name="Red"]'));
    expect(meets(r, red), `the card ${JSON.stringify(r)} is over Red ${JSON.stringify(red)}`).toBe(false);
    // It never moves while it is shown
    // Held for a while: the card stays where it was
    await page.waitForTimeout(900);
    const again = await rect(card);
    expect(again.x).toBeCloseTo(r.x, 0);
    expect(again.width).toBeCloseTo(r.width, 0);
    await card.getByRole("button", { name: "Approve" }).click();
    await expect(card).toBeHidden();
  });

  test("with the party elsewhere, the card is at the lower left, as it was", async () => {
    const { page } = gm;
    const card = page.locator(".notices");
    await redAt(0.5, 0.2);
    expect((await jab("red")).body.kind).toBe("accepted");
    expect((await jab("blue")).body.kind).toBe("accepted");
    await expect(card.locator(".waits")).toContainText("requested");
    await settled(page);
    const stage = await rect(page.locator(".map-stage"));
    const r = await rect(card);
    expect(r.x, "at the lower left").toBeLessThan(stage.x + 24);
    expect(r.bottom, "at the lower left").toBeGreaterThan(stage.bottom - 130);
    expect((await rect(card.locator(".waits"))).height).toBeLessThanOrEqual(72);
    expect(r.height).toBeLessThanOrEqual(130);
    await card.getByRole("button", { name: "Approve" }).click();
    await expect(card).toBeHidden();
  });

  test("what was said is its first lines, and opens on More", async () => {
    const { page } = gm;
    const card = page.locator(".notices");
    const long = "Tuck Pennywhistle rolls 1d20: 4. Tuck Pennywhistle makes a STR save: 4, needing 5 or less. It holds. The wire was taut. The door was barred. The cellar was dark and damp and smelled of old cheese and older rats.";
    await page.evaluate((text) => {
      const { session, render } = window.charming;
      session.noticesOpen = false;
      session.message = { text, error: false };
      render();
    }, long);
    await expect(card.locator(".said")).toContainText("Tuck Pennywhistle rolls");
    await settled(page);
    const small = await rect(card);
    expect(small.height, `what was said, cut at two lines: ${JSON.stringify(small)}`).toBeLessThanOrEqual(96);
    const more = card.getByRole("button", { name: "More" });
    await expect(more).toBeVisible();
    await more.click();
    await expect(card.getByRole("button", { name: "Less" })).toBeVisible();
    const open = await rect(card);
    expect(open.height, "opened, it shows the rest").toBeGreaterThan(small.height + 20);
    // Growing upwards: its foot stays
    expect(open.bottom).toBeCloseTo(small.bottom, 0);
    await card.getByRole("button", { name: "Less" }).click();
    await card.getByRole("button", { name: /^Dismiss/ }).click();
    await expect(card).toBeHidden();
  });

  test("opened by More it is no more than 30% of the map high and scrolls, keeps off the party, and a new message puts it back to its short form", async () => {
    const { page } = gm;
    const card = page.locator(".notices");
    // Red's lower than the short card's top, and so under the opened card's
    // place at the lower left
    await redAt(0.12, 0.7);
    const line = "Tuck Pennywhistle rolls 1d20: 4. The wire was taut. The door was barred. The cellar was dark and damp and smelled of old cheese and older rats.";
    await page.evaluate((text) => {
      const { session, render } = window.charming;
      session.noticesOpen = false;
      session.message = { text: Array(8).fill(text).join(" "), error: false };
      render();
    }, line);
    await expect(card.locator(".said")).toContainText("Tuck Pennywhistle rolls");
    await settled(page);
    const red = await rect(page.locator('.map-tokens > .token[data-name="Red"]'));
    const short = await rect(card);
    expect(meets(short, red), `the short card ${JSON.stringify(short)} is over Red ${JSON.stringify(red)}`).toBe(false);
    await card.getByRole("button", { name: "More" }).click();
    await expect(card.getByRole("button", { name: "Less" })).toBeVisible();
    await settled(page);
    await picture("more-open");
    const stage = await rect(page.locator(".map-stage"));
    const open = await rect(card);
    expect(open.height, `the opened card ${JSON.stringify(open)} in a map ${stage.height}px high`).toBeLessThanOrEqual(stage.height * 0.3);
    expect(open.height, "and it is taller than the short card").toBeGreaterThan(short.height);
    expect(await card.evaluate((n) => n.scrollHeight > n.clientHeight), "it scrolls inside").toBe(true);
    expect(meets(open, red), `the opened card ${JSON.stringify(open)} is over Red ${JSON.stringify(red)}`).toBe(false);

    // What comes next is said in the short form: More opened what was shown when it was pressed
    expect((await jab("red")).body.kind).toBe("accepted");
    expect((await jab("blue")).body.kind).toBe("accepted");
    await expect(card.locator(".waits")).toContainText("requested");
    await expect(card.locator(".notices-more")).toHaveAttribute("aria-expanded", "false");
    await expect(card).not.toHaveClass(/open/);
    await card.getByRole("button", { name: "Approve" }).click();
    await expect(card).toBeHidden();
  });
});

test.describe("a newcomer on a phone, with a long message", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 }, hasTouch: true });
    id = await table(gm, "duel_fight", [player]);
    await play(player, id, "Red");
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("notices and the dock take a third of the screen at most, and never cover the zoom bar", async () => {
    const { page } = player;
    const text = "Tuck Pennywhistle rolls 1d20: 4. Tuck Pennywhistle makes a STR save: 4, needing 5 or less. It holds. Meanwhile: a question. The wire was taut. The door was barred. The cellar was dark and damp and smelled of old cheese and older rats. Nettle looks about. 5 more in the Log.";
    for (const open of [false, true]) {
      await page.evaluate(([text, open]) => {
        const { session, render } = window.charming;
        session.message = { text, error: false };
        session.noticesOpen = open;
        render();
      }, [text, open]);
      await expect(page.locator(".notices .said")).toContainText("Tuck Pennywhistle rolls");
      await settled(page);
      if (shots) {
        await page.screenshot({ path: `${shots}/phone-${open ? "more" : "small"}.png` });
      }
      const m = await page.evaluate(() => {
        const box = (s) => document.querySelector(s)?.getBoundingClientRect() ?? null;
        const notices = box(".notices");
        const dock = box(".turn-dock");
        const controls = box(".map-view-buttons");
        const over = (a, b) => a && b && a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
        return {
          taken: Math.round(innerHeight - Math.min(notices.top, dock.top)),
          high: innerHeight,
          notices: Math.round(notices.height),
          dock: Math.round(dock.height),
          coversZoom: over(notices, controls) || over(dock, controls),
        };
      });
      expect(m.taken, `notices and the dock take ${m.taken} of ${m.high}px (${JSON.stringify(m)}), open: ${open}`).toBeLessThanOrEqual(Math.ceil(m.high / 3));
      expect(m.coversZoom, `zoom bar covered, ${JSON.stringify(m)}, open: ${open}`).toBe(false);
    }
    await page.getByRole("button", { name: /^Dismiss/ }).click();
  });
});

test.describe("a reminder, in each of the GM's windows", () => {
  let gm, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_square", []);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("shows in a window of the Log alone, as in the first, held, and Done in one clears both", async () => {
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const { entities } = (await api(gm, "GET", `/worlds/${id}/entities`)).body;
    const red = entities.find((e) => e.name === "Red").id;
    expect((await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "trigger",
      map: maps[0].id,
      add: { on: "enter", cells: [{ x: "3", y: "3" }], who: { kind: "seats" }, remind: "The wire in the hall is taut." },
    })).body.kind).toBe("accepted");
    await enter(gm, id);
    await gmTab(gm, "Map");
    // The second window, with the Log alone: no map, no time
    const second = await gm.context.newPage();
    const problems = [];
    second.on("pageerror", (e) => problems.push(e.message));
    await second.goto(`${new URL(gm.page.url()).origin}/#world/${encodeURIComponent(id)}/window/log`);
    await expect(second.locator(".table-panel")).toBeVisible();
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: red, at: { x: "3", y: "3" } })).body.kind).toBe("accepted");
    for (const page of [gm.page, second]) {
      await expect(page.locator(".notices .map-reminders")).toContainText("The wire in the hall is taut.");
    }
    // It draws the eye as it comes, in each window
    await expect(second.locator(".notice-reminders")).toHaveClass(/fresh/);
    if (shots) {
      await second.screenshot({ path: `${shots}/reminder-second.png` });
      await gm.page.screenshot({ path: `${shots}/reminder-first.png` });
    }
    // Held where it was chosen, over the part of the window it was put in
    const card = second.locator(".notices");
    const at = await rect(card);
    // Held for a while: the card stays where it was
    await second.waitForTimeout(1200);
    const later = await rect(card);
    expect(later.x).toBeCloseTo(at.x, 0);
    expect(later.y).toBeCloseTo(at.y, 0);
    expect(later.bottom).toBeLessThanOrEqual(768);
    await second.locator(".notices .map-reminders").getByRole("button", { name: "Done" }).click();
    await expect(second.locator(".notices .map-reminders")).toHaveCount(0);
    await expect(gm.page.locator(".notices .map-reminders")).toHaveCount(0);
    expect(problems).toEqual([]);
    expect(gm.problems).toEqual([]);
    await second.close();
  });

  test("a long note is shown whole, never cut at two lines with More (the table of 2026-12-20)", async () => {
    const id = await table(gm, "duel_square", []);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const { entities } = (await api(gm, "GET", `/worlds/${id}/entities`)).body;
    const red = entities.find((e) => e.name === "Red").id;
    const note = "The marsh-kin have seen the party. They do not attack first: play the parley, or start the fight if the party draws steel, and say that the village stirs, the dogs bark, the doors close and the lamps go out one by one.";
    expect((await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "trigger",
      map: maps[0].id,
      add: { on: "enter", cells: [{ x: "3", y: "3" }], who: { kind: "seats" }, remind: note },
    })).body.kind).toBe("accepted");
    await enter(gm, id);
    await gmTab(gm, "Map");
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: red, at: { x: "3", y: "3" } })).body.kind).toBe("accepted");
    const text = gm.page.locator(".notices .map-reminder p", { hasText: "the lamps go out one by one" });
    await expect(text).toBeVisible();
    const cut = await text.evaluate((n) => n.scrollHeight > n.clientHeight + 1);
    expect(cut).toBe(false);
    const lines = await text.evaluate((n) => Math.round(n.getBoundingClientRect().height / parseFloat(getComputedStyle(n).lineHeight)));
    expect(lines).toBeGreaterThan(2);
    await expect(gm.page.locator(".notices-more")).toBeHidden();
  });

  test("rings plainly for four seconds, and Show on map is in every window, opening the note's map in the one with a map", async () => {
    const id = await table(gm, "duel_traps", []);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const { entities } = (await api(gm, "GET", `/worlds/${id}/entities`)).body;
    const red = entities.find((e) => e.name === "Red").id;
    const other = maps.find((m) => m.name !== maps[0].name);
    expect((await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "trigger",
      map: other.id,
      add: { on: "enter", cells: [{ x: "1", y: "1" }], who: { kind: "seats" }, remind: "Something clicks underfoot." },
    })).body.kind).toBe("accepted");
    await enter(gm, id);
    await gmTab(gm, "Map");
    const first = gm.page;
    await expect(first.locator(".map-chooser select[aria-label=Map]").first()).toHaveValue(String(maps[0].id));
    const second = await gm.context.newPage();
    await second.goto(`${new URL(first.url()).origin}/#world/${encodeURIComponent(id)}/window/log`);
    await expect(second.locator(".table-panel")).toBeVisible();
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: red, map: other.id, at: { x: "1", y: "1" } })).body.kind).toBe("accepted");
    for (const page of [first, second]) {
      await expect(page.locator(".notices .map-reminders")).toContainText("Something clicks underfoot.");
    }
    // The ring is on the card, which has the ground: a thick line, for four seconds
    const ring = await second.locator(".notice-reminders.fresh .map-reminders").evaluate((n) => {
      const a = n.getAnimations().find((x) => x.animationName === "reminder-fresh");
      const t = a?.effect.getComputedTiming();
      a?.pause();
      if (a) {
        a.currentTime = t.duration / 2;
      }
      return { lasts: t ? t.duration * t.iterations : 0, shadow: getComputedStyle(n).boxShadow };
    });
    expect(ring.lasts, "it rings for about four seconds").toBeGreaterThanOrEqual(3500);
    expect(ring.shadow, "a ring at least 6px thick").toMatch(/inset/);
    expect(Number(ring.shadow.match(/(\d+)px inset/)?.[1]), `the ring ${ring.shadow}`).toBeGreaterThanOrEqual(6);
    // Every window's reminder says Show on map
    await expect(second.locator(".notices .map-reminders").getByRole("button", { name: "Show on map" })).toBeVisible();
    await expect(first.locator(".notices .map-reminders").getByRole("button", { name: "Show on map" })).toBeVisible();
    // In the window with no map, it shows the map in the window which has one
    await second.locator(".notices .map-reminders").getByRole("button", { name: "Show on map" }).click();
    await expect(first.locator(".map-chooser select[aria-label=Map]").first()).toHaveValue(String(other.id));
    await expect.poll(() => first.locator(".map-ping").count()).toBeGreaterThan(0);
    expect(gm.problems).toEqual([]);
    await second.locator(".notices .map-reminders").getByRole("button", { name: "Done" }).click();
    await second.close();
  });

  test("Show on map in another browser shows the place in the window with a map", async ({ browser }) => {
    const id = await table(gm, "duel_traps", []);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const { entities } = (await api(gm, "GET", `/worlds/${id}/entities`)).body;
    const red = entities.find((e) => e.name === "Red").id;
    const other = maps.find((m) => m.name !== maps[0].name);
    expect((await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "trigger",
      map: other.id,
      add: { on: "enter", cells: [{ x: "1", y: "1" }], who: { kind: "seats" }, remind: "Something stirs upstairs." },
    })).body.kind).toBe("accepted");
    await enter(gm, id);
    await gmTab(gm, "Map");
    const chosen = gm.page.locator(".map-chooser select[aria-label=Map]").first();
    await expect(chosen).toHaveValue(String(maps[0].id));
    // A browser of its own, which shares nothing with the first but the server
    const away = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    await away.page.goto(`${new URL(gm.page.url()).origin}/#world/${encodeURIComponent(id)}/window/log`);
    await expect(away.page.locator(".table-panel")).toBeVisible();
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: red, map: other.id, at: { x: "1", y: "1" } })).body.kind).toBe("accepted");
    const note = away.page.locator(".notices .map-reminders");
    await expect(note).toContainText("Something stirs upstairs.");
    await note.getByRole("button", { name: "Show on map" }).click();
    await expect(chosen).toHaveValue(String(other.id));
    await expect.poll(() => gm.page.locator(".map-ping").count()).toBeGreaterThan(0);
    expect(away.problems).toEqual([]);
    expect(gm.problems).toEqual([]);
    await note.getByRole("button", { name: "Done" }).click();
    await away.context.close();
  });

  test("a ring respects reduced motion: it is still, and as thick", async () => {
    const id = await table(gm, "duel_square", []);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const { entities } = (await api(gm, "GET", `/worlds/${id}/entities`)).body;
    const red = entities.find((e) => e.name === "Red").id;
    expect((await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "trigger",
      map: maps[0].id,
      add: { on: "enter", cells: [{ x: "3", y: "3" }], who: { kind: "seats" }, remind: "A still ring." },
    })).body.kind).toBe("accepted");
    await gm.page.emulateMedia({ reducedMotion: "reduce" });
    await enter(gm, id);
    await gmTab(gm, "Map");
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: red, at: { x: "3", y: "3" } })).body.kind).toBe("accepted");
    const note = gm.page.locator(".notice-reminders.fresh .map-reminders");
    await expect(note).toBeVisible();
    const still = await note.evaluate((n) => ({ animated: n.getAnimations().length, shadow: getComputedStyle(n).boxShadow }));
    expect(still.animated).toBe(0);
    expect(Number(still.shadow.match(/(\d+)px inset/)?.[1]), still.shadow).toBeGreaterThanOrEqual(6);
    await gm.page.emulateMedia({ reducedMotion: "no-preference" });
    await gm.page.locator(".notices .map-reminders").getByRole("button", { name: "Done" }).click();
  });
});
