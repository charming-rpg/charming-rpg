// To hand, held at the foot of the GM's screen, on a laptop of 1366 by 768:
// the buttons a GM presses again and again stay where they are whatever it
// holds, and what it covers of the map is kept in sight (see To hand in
// PAGE.md)
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, gmTab, play, signedIn, table } = require("./helpers");

test.describe("To hand on a laptop", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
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

  /** Duel Traps in a fight, Red at the pit's foot, where To hand is. */
  async function inAFight() {
    const id = await table(gm, "duel_traps", []);
    const edits = (body) => api(gm, "POST", `/worlds/${id}/edits`, body);
    expect((await edits({ kind: "place", entity: "red", at: { x: "1", y: "7" } })).body.kind).toBe("accepted");
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    await enter(gm, id);
    await expect(gm.page.getByRole("tab", { name: "Map" })).toHaveAttribute("aria-selected", "true");
    await expect(gm.page.locator(".to-hand-turn")).toBeVisible();
    return { id, edits };
  }

  const box = async (locator) => {
    const b = await locator.boundingBox();
    return { x: Math.round(b.x), y: Math.round(b.y), width: Math.round(b.width), height: Math.round(b.height) };
  };

  /** The button, or nothing, at the middle of `at`, with whether it is disabled. */
  const under = (at) =>
    gm.page.evaluate(({ x, y }) => {
      const button = document.elementFromPoint(x, y)?.closest("button");
      return button ? { text: button.textContent, disabled: button.disabled } : null;
    }, { x: at.x + at.width / 2, y: at.y + at.height / 2 });

  test("End turn and the chosen one's actions stay where they are, and the chosen one is in sight", async () => {
    await inAFight();
    const hand = gm.page.locator(".to-hand");
    const end = hand.getByRole("button", { name: "End turn" });
    const before = await box(end);
    // Chosen from the turn order, back on the map: To hand grows, End turn
    // stays where it was
    await gmTab(gm, "Turns");
    await gm.page.locator(".turns-panel ol.order button.slot-name", { hasText: "Red" }).click();
    await gmTab(gm, "Map");
    const acts = gm.page.locator(".to-hand-acts");
    await expect(acts.getByRole("button", { name: "Guard" })).toBeVisible();
    expect(await box(end)).toEqual(before);
    // Red, at the pit's foot, is in sight above To hand, not under it
    const top = (await box(hand)).y;
    await expect.poll(async () => {
      const red = await box(gm.page.locator('.token[data-name="Red"]'));
      return red.y >= 0 && red.y + red.height <= top + 1;
    }).toBe(true);
    // The map's part shown is more than half the window
    const stage = await box(gm.page.locator(".map-stage"));
    expect(Math.min(top, stage.y + stage.height) - Math.max(stage.y, 0)).toBeGreaterThan(768 * 0.45);

    // Guard taken: it goes from what Red can do, and nothing takes its place
    // under the pointer, so a second click does nothing
    const guard = await box(acts.getByRole("button", { name: "Guard" }));
    const jab = await box(acts.getByRole("button", { name: "Jab" }));
    await acts.getByRole("button", { name: "Guard" }).click();
    await expect(acts.locator("button.act-gone")).toHaveText(["Guard"]);
    expect(await under(guard)).toEqual({ text: "Guard", disabled: true });
    expect(await box(acts.getByRole("button", { name: "Jab" }))).toEqual(jab);
    // Focus is on the frame of Red's actions, not on another action
    await expect(acts).toBeFocused();
    expect(await box(end)).toEqual(before);

    // A reminder coming is a card above To hand, and moves none of its buttons
    const handBefore = await box(hand);
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.reminders = [{ id: 1, map: 1, at: { x: "1", y: "1" }, title: "Red reached the door.", note: "The wire is taut.", trigger: "door" }];
      render();
    });
    const card = gm.page.locator(".notices .map-reminders");
    await expect(card).toContainText("Red reached the door.");
    expect(await box(hand)).toEqual(handBefore);
    expect(await box(end)).toEqual(before);
    expect(await under(before)).toEqual({ text: "End turn", disabled: false });
    const cardBox = await box(card);
    expect(cardBox.y + cardBox.height).toBeLessThanOrEqual(handBefore.y);
    // On a short tab, To hand is at the screen's foot still, End turn where
    // it was, and the card over the tab, not the tabs, which can be pressed
    await gmTab(gm, "Log");
    await expect.poll(async () => box(end)).toEqual(before);
    expect((await box(card)).y).toBeGreaterThan((await box(gm.page.locator(".gm-tabs"))).y + (await box(gm.page.locator(".gm-tabs"))).height);
    await gmTab(gm, "Map");
    expect(await box(end)).toEqual(before);
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.reminders = [];
      render();
    });

    // End turn: the next one is up, End turn where it was, and focus on who
    // is up, so a second press does not end the next one's turn
    const up = hand.locator(".to-hand-up");
    const was = await up.textContent();
    await end.click();
    await expect(up).not.toHaveText(was);
    await expect(up).toBeFocused();
    expect(await box(end)).toEqual(before);
  });

  test("a character down is said to hand, whoever's turn it is", async () => {
    const { edits } = await inAFight();
    await expect(gm.page.locator(".to-hand-down")).toHaveCount(0);
    expect((await edits({ kind: "set", entity: "red", attribute: "LIF", value: { kind: "number", value: "0" } })).body.kind).toBe("accepted");
    const down = gm.page.locator(".to-hand-down");
    await expect(down).toHaveText("Down: Red");
    // Choosing them from it
    await down.getByRole("button", { name: "Red" }).click();
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Red");
  });

  // The page opened scrolled 165px, as the list of worlds it was opened from
  // had been, and its header was two rows, Restart alone on the second
  test("the GM's page opens at its top, with a header of one row", async () => {
    const id = await table(gm, "duel_traps", []);
    await firstScreen(gm);
    // The first screen scrolled well down, as a long list of worlds leaves it
    await gm.page.evaluate(() => {
      const spacer = document.createElement("div");
      spacer.id = "spacer";
      spacer.style.height = "2000px";
      document.body.prepend(spacer);
    });
    await gm.page.getByRole("button", { name: new RegExp(`^${id} \\(`) }).click();
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await gm.page.evaluate(() => document.getElementById("spacer").remove());
    expect(await gm.page.evaluate(() => window.scrollY)).toBe(0);
    const bar = await box(gm.page.locator("header.bar"));
    expect(bar.y).toBe(0);
    expect(bar.height).toBeLessThan(64);
    // The rarer buttons are in More, last, which opens them
    const more = gm.page.locator("header.bar .bar-more");
    await more.locator("> summary").click();
    await expect(more.locator(".bar-more-card").getByRole("button")).toHaveText(["End the scenario...", "Next chapter", "House rules", "Discord", "Restart"]);
    await gm.page.keyboard.press("Escape");
    await expect(more.locator(".bar-more-card")).toBeHidden();
  });

  // Layers opened wholly below the fold, so pressing it seemed to do nothing
  test("Layers opens where it can be seen, and the map keeps its height", async () => {
    await inAFight();
    const stage = gm.page.locator(".map-stage");
    const high = (await box(stage)).height;
    await gm.page.getByRole("button", { name: "Layers", exact: true }).click();
    const options = gm.page.locator(".map-options");
    await expect(options).toBeVisible();
    await expect.poll(async () => {
      const rows = await box(options);
      const hand = await box(gm.page.locator(".to-hand"));
      return rows.y >= 0 && rows.y + rows.height <= hand.y + 1;
    }).toBe(true);
    expect((await box(stage)).height).toBe(high);
  });

  // Focus went to "Add … to the fight again", so one more Enter added the
  // encounter twice; after Approve it went to nothing
  test("focus after starting an encounter and approving time is on neither button again", async () => {
    const id = await table(gm, "duel_traps", []);
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start The ambush" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.getByRole("button", { name: "Add The ambush to the fight again" })).toBeVisible();
    await expect(gm.page.locator(".turns-up")).toBeFocused();
  });

  // The dialog of the fight's end came back over the rest's request for time,
  // whose Approve was then behind it
  test("the fight's end does not come back over a request for time, whose Approve keeps focus", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Start" }).click();
    await expect(gm.page.locator(".turns-up")).toBeFocused();
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect(dialog.getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    // Time asked for meanwhile, as a rest asks for it
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(gm.page.locator(".waits")).toContainText("requested");
    await dialog.getByRole("region", { name: "For the party, now the fight is over" }).getByRole("button", { name: "Award fame…" }).click();
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    await expect(dialog).toBeHidden();
    const approve = gm.page.getByRole("button", { name: "Approve" });
    await approve.click();
    await expect(approve).toHaveCount(0);
    expect(await gm.page.evaluate(() => document.activeElement === document.body)).toBe(false);
  });

  // Damage, Heal, Check and Save, and the numbers beside them, were under
  // 24px
  test("the chosen one's quick buttons to hand are 24px high at least", async () => {
    await inAFight();
    await gmTab(gm, "Turns");
    await gm.page.locator(".turns-panel ol.order button.slot-name", { hasText: "Red" }).click();
    await gmTab(gm, "Map");
    const quick = gm.page.locator(".to-hand-chosen").getByRole("button");
    await expect(quick.first()).toBeVisible();
    // What the game's line declares for it, a command here, is among them,
    // as a fifth edition game's Give item and Give gold are for a character
    await expect(quick.filter({ hasText: "Wound" })).toHaveCount(1);
    for (const b of await quick.all()) {
      expect((await box(b)).height).toBeGreaterThanOrEqual(24);
    }
  });
});
