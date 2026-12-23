const { expect, test } = require("@playwright/test");
const { api, passOn, play, signedIn, table } = require("./helpers");

/** What has focus, said as a person would: the actions' list, a button by
 * its name, or nothing. */
const focused = (page) =>
  page.evaluate(() => {
    const now = document.activeElement;
    if (now === document.body || now === null) {
      return "nothing";
    }
    return now.matches("section.actions") ? "the list" : now.textContent.trim();
  });

// Focus after an action which changes the actions offered (see After an
// action in Playing in docs/page/playing.md). Picking a lock in a fifth edition scenario, which
// opens the cage and offers Open, leaves focus on the list (looked at on
// 2026-12-12; Drop prone was where it was found); Healing Word, taken from its
// group of options and asked its slot in a box, left it on nothing. Guard, in
// `duel_melee`, goes from the list as it is used; Cheer asks who for and how
// loudly in a box first; and Shout, in `duel_shout`, is a group of options
// which shuts as one is taken, and then asks in a box, as Healing Word does.
test.describe("focus after an action which changes the actions offered", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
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

  const other = (page) => page.locator("section.actions details.cost-group.other");
  async function openOther(page) {
    if (!(await other(page).evaluate((n) => n.open))) {
      await other(page).locator(":scope > summary").click();
    }
  }

  test("an action which goes as it is used leaves focus on the list, not lost or on another action", async () => {
    const { page } = player;
    await openOther(page);
    const guard = page.locator("section.actions").getByRole("button", { name: /^Guard$/ });
    await guard.focus();
    await page.keyboard.press("Enter");
    await expect(guard).toHaveCount(0);
    await expect.poll(() => focused(page)).toBe("the list");
    // Let it go again, which brings the action back
    await page.waitForTimeout(500);
    expect(await focused(page)).toBe("the list");
  });

  test("an action which asks in a box first leaves focus on it, or on the list if it has gone", async () => {
    const { page } = player;
    await openOther(page);
    const cheer = page.locator("section.actions").getByRole("button", { name: /^Cheer$/ });
    await cheer.focus();
    await page.keyboard.press("Enter");
    const box = page.getByRole("dialog");
    await box.getByRole("checkbox", { name: "Blue" }).check();
    await box.getByRole("button", { name: "Choose" }).click();
    await box.getByRole("button", { name: "loudly" }).click();
    await expect(page.locator(".said")).toContainText("Red cheer");
    await expect(box).toBeHidden();
    await expect.poll(() => focused(page)).toMatch(/^(Cheer|the list)$/);
  });
});

// What Healing Word did in a fifth edition scenario, in `duel_shout`: Shout is a group
// of options, which shuts as one is taken, and then asks in a box.
test.describe("focus after an option of a group which asks in a box", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window" });
    const id = await table(gm, "duel_shout", [player]);
    await play(player, id, "Red");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("is on the list, not lost", async () => {
    // The group of its options is shut as one is taken, so the box closing has
    // no button to give the focus back to: it was left on nothing, and the
    // next key pressed went to what came first after where it had been
    const { page } = player;
    // Where it is listed, under Other or not, as nothing of this game costs
    const fold = page.locator("section.actions details.cost-group.other");
    if ((await fold.count()) && !(await fold.evaluate((n) => n.open))) {
      await fold.locator(":scope > summary").click();
    }
    const group = page.locator("section.actions details.choose-group", { hasText: "Shout at" });
    await group.locator("summary").focus();
    await page.keyboard.press("Enter");
    const troll = group.getByRole("button", { name: /^Shout at Troll$/ });
    await troll.focus();
    await page.keyboard.press("Enter");
    const box = page.getByRole("dialog");
    await expect(box).toContainText("How loud?");
    await box.getByRole("button", { name: "loudly" }).click();
    await expect(page.locator(".said")).toContainText("Red shouts loudly at Troll");
    await expect(box).toBeHidden();
    await expect.poll(() => focused(page)).toBe("the list");
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });
});

// What happens meanwhile, not an action of the player's own, may take the
// action which has focus from the list, as the GM changing the world does
// (a spell sold, a light lit, in The Dinner Bell): focus then goes to the
// Actions list as a whole, which does nothing on Enter, and never to
// another action's button, which a stray Enter would take (see After an
// action in Playing in docs/page/playing.md).
test.describe("focus when what happens meanwhile takes the action which has it from the list", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    test.setTimeout(120000);
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { model: "window" });
    id = await table(gm, "duel_melee", [player]);
    await play(player, id, "Red");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("is on the list, not lost or on the action which came to be where it was", async () => {
    const { page } = player;
    const fold = page.locator("section.actions details.cost-group.other");
    if ((await fold.count()) && !(await fold.evaluate((n) => n.open))) {
      await fold.locator(":scope > summary").click();
    }
    // The answer, once the player is on Guard, has no Guard
    let dropped = false;
    const read = (url) => url.pathname.endsWith("/views/play") || url.pathname.endsWith("/actions");
    const without = async (route) => {
      const response = await passOn(route);
      const body = await response.json();
      if (dropped) {
        const panel = body.panels?.find((c) => c.kind === "actions");
        if (panel) {
          panel.actions = panel.actions.filter((a) => a.label !== "Guard");
        }
      }
      await route.fulfill({ response, json: body });
    };
    await page.route(read, without);
    const guard = page.locator("section.actions").getByRole("button", { name: /^Guard$/ });
    await guard.focus();
    await expect(guard).toBeFocused();
    dropped = true;
    const set = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: "red", attribute: "LIF", value: { kind: "number", value: "3" } });
    expect(set.body.kind).toBe("accepted");
    await expect(guard).toHaveCount(0);
    await expect.poll(() => focused(page)).toBe("the list");
    await page.unroute(read, without);
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });
});
