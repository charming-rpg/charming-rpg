const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, headerButton, play, settled, signedIn, table } = require("./helpers");

// The GM's ending card (see Ending the scenario on the page in docs/page/gm-screen.md) at a
// laptop's size, found by a look at a fifth edition scenario's ending (2026-12-18):
// over the map, its rewards line was cut and its scroll bar took no pointer, so
// the wheel zoomed the map behind it; and on the Party tab it slid 16px across
// as a dialog opened.

test.describe("the GM's ending card", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
    id = await table(gm, "duel_long_ending", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "A grudge" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    // The card is drawn with the ending's own long words and rewards (the
    // scenario's, see duel_long_ending), so no test writes into the page's
    // state for the page's refresh of the summary to replace
    await expect(gm.page.getByText("The scenario has ended: A grudge.")).toBeVisible();
    await settled(gm.page);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("over the map it scrolls under the wheel, and the map is not zoomed", async () => {
    await gmTab(gm, "Map");
    const card = gm.page.locator(".notices");
    await expect(card.locator(".read-short")).toBeVisible();
    await expect(card).toHaveClass(/on-map/);
    const room = await card.evaluate((n) => n.scrollHeight - n.clientHeight);
    expect(room, "the card is taller than its room, so it scrolls").toBeGreaterThan(0);
    // The pointer is the card's, over its text and over its scroll bar
    const box = await card.boundingBox();
    for (const x of [box.x + box.width / 2, box.x + box.width - 3]) {
      const own = await gm.page.evaluate(([px, py]) => document.elementFromPoint(px, py)?.closest(".notices") != null, [x, box.y + box.height / 2]);
      expect(own, `the card takes the pointer at x ${Math.round(x)}`).toBe(true);
    }
    const zoom = () => gm.page.locator(".map-view-buttons").innerText();
    const before = await zoom();
    await gm.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await gm.page.mouse.wheel(0, 2000);
    await expect.poll(() => card.evaluate((n) => n.scrollTop)).toBeGreaterThan(0);
    expect(await card.evaluate((n) => n.scrollTop), "the card scrolled").toBeGreaterThan(0);
    expect(await card.evaluate((n) => n.scrollHeight - n.clientHeight - n.scrollTop), "to its last line").toBeLessThanOrEqual(1);
    await expect(card).toContainText("The last reward.");
    expect(await zoom(), "the map's zoom").toEqual(before);
    // Wheeled on at the end, still not the map's
    await gm.page.mouse.wheel(0, 2000);
    // Held for a while: a wheel the card does not use must not reach the map
    await gm.page.waitForTimeout(300);
    expect(await zoom(), "the map's zoom, at the card's end").toEqual(before);
  });

  test("Read the ending aloud gives the rewards too", async () => {
    await gmTab(gm, "Map");
    await gm.page.locator(".notices").getByRole("button", { name: "Read the ending aloud" }).click();
    await expect(gm.page.getByRole("dialog")).toContainText("The last reward.");
    await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
  });

  test("on the Party tab it does not slide across as a dialog opens", async () => {
    await gmTab(gm, "Party");
    await gm.page.evaluate(() => {
      const spacer = document.createElement("div");
      spacer.id = "test-spacer";
      spacer.style.height = "3000px";
      document.body.append(spacer);
    });
    await settled(gm.page);
    const card = gm.page.locator(".notices");
    const at = async () => {
      const b = await card.boundingBox();
      return { x: Math.round(b.x), y: Math.round(b.y), width: Math.round(b.width), height: Math.round(b.height) };
    };
    const before = await at();
    await card.getByRole("button", { name: "Read the ending aloud" }).dispatchEvent("click");
    await expect(gm.page.getByRole("dialog")).toBeVisible();
    // Held for a while: the card must not jump as the dialog opens
    await gm.page.waitForTimeout(300);
    expect(await at(), "the card with the dialog open").toEqual(before);
    await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
    // Held for a while: the card must not jump as the dialog closes
    await gm.page.waitForTimeout(300);
    expect(await at(), "the card with the dialog closed").toEqual(before);
    await gm.page.evaluate(() => document.getElementById("test-spacer")?.remove());
  });
  // The table of 2026-12-20, at 1366 by 768: the card was a scrolling box with
  // the read-aloud's lines and Read the ending aloud first, and what the GM
  // acts on, what the ending gave and End session, out of sight below
  test("what the ending gave and End session are in sight, not below a scroll, and never cut", async () => {
    // A world of its own, with a session being played, ended with a few lines
    // and long rewards (see duel_long_ending): nothing is written into the
    // page for its refresh of the summary to replace
    const played = await table(gm, "duel_long_ending", [player]);
    await play(player, played, "Red");
    expect((await api(gm, "POST", `/worlds/${played}/session`, { kind: "start" })).status).toBe(200);
    await enter(gm, played);
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "The village's thanks" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    await gmTab(gm, "Map");
    await expect(gm.page.locator(".notices")).toContainText("The scenario has ended: The village's thanks.");
    await settled(gm.page);
    const card = gm.page.locator(".notices");
    await expect(card.locator(".read-short")).toBeVisible();
    const inside = async (locator) => {
      const [a, b] = [await card.boundingBox(), await locator.boundingBox()];
      return b.y >= a.y - 1 && b.y + b.height <= a.y + a.height + 1;
    };
    const rewards = card.locator(".whole", { hasText: "Rewards:" });
    await expect(rewards).toBeVisible();
    expect(await rewards.evaluate((n) => n.scrollHeight > n.clientHeight + 1), "the rewards are not cut").toBe(false);
    expect(await inside(rewards), "the rewards are in the card's sight").toBe(true);
    expect(await inside(card.getByRole("button", { name: /^End session 1/ })), "End session is in the card's sight").toBe(true);
    expect(await card.evaluate((n) => n.scrollTop), "the card is not scrolled").toBe(0);
  });
});
