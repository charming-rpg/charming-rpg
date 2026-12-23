const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, passOn, play, signedIn, table } = require("./helpers");

// A page keeps in step with its world as others change it: what comes while
// it acts is not lost, every kind of change is read again, and what the
// players see says nothing of the GM's words (see Drawing what was heard in
// PAGE.md).
test.describe("a page in step with its world", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    // Their own models, so the pages' requests can be held back
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** The GM acts as a fighter. */
  const gmActs = (id, who, action) =>
    api(gm, "POST", `/worlds/${id}/actions`, { action, inputs: {} }, { "Charming-Character": who });

  test("what another does while the page acts is shown once it has finished", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    // The summary an action's reading begins with, as it was then, held back
    let read = null;
    let release;
    const released = new Promise((done) => { release = done; });
    await page.route(new RegExp(`/api/v1/worlds/${id}$`), async (route) => {
      if (read || route.request().method() !== "GET") {
        return route.continue();
      }
      read = await passOn(route);
      await released;
      await route.fulfill({ response: read });
    });
    await page.getByRole("button", { name: /Jab/ }).click();
    await expect.poll(() => read !== null).toBe(true);
    // Another's action lands after that summary was read
    expect((await gmActs(id, "blue", "jab")).body).toMatchObject({ kind: "accepted" });
    await page.waitForTimeout(500);
    release();
    // With no further action of this page, it says what came meanwhile, after
    // its own result, which it does not replace
    await expect(page.locator("#app .said")).toContainText(/^Red .*Meanwhile: Blue /s);
  });

  test("house rules changed in play are read by a player's page", async () => {
    const id = await table(gm, "morning_bonk", [player], "uugh");
    await enter(player, id);
    await expect(player.page.getByText("Your worlds")).toHaveCount(0);
    const wanted = { under: ["house_rules"], over: [] };
    expect((await api(gm, "PUT", `/worlds/${id}/layers`, wanted)).status).toBe(200);
    await expect(player.page.locator("#announced")).toContainText("Meanwhile");
  });

  test("a chapter starting is read by a player's page", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const started = await api(gm, "POST", `/worlds/${id}/chapters`, { scenario: "duel_dawn" });
    expect(started.status).toBe(200);
    await expect(player.page.locator("#app .said")).toContainText("Chapter 2");
  });

  test("a seat taken is shown in People at once", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText("Blue (free to play)");
    expect((await api(player, "POST", `/worlds/${id}/seats/blue`, {})).status).toBe(200);
    await expect(dialog).toContainText("Blue (played by");
    expect((await api(player, "DELETE", `/worlds/${id}/seats/blue`)).status).toBe(200);
    await expect(dialog).toContainText("Blue (free to play)");
  });

  test("a player the GM removes is told at once, and the page stops offering actions", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await expect(player.page.getByRole("button", { name: /Jab/ })).toBeVisible();
    const me = (await api(player, "GET", "/me")).body.user.id;
    expect((await api(gm, "DELETE", `/worlds/${id}/members/${encodeURIComponent(me)}`)).status).toBe(200);
    // No request of theirs: the stream says so, and the page is shut out
    // with the server's words, back at the first screen
    await expect(player.page.getByText("you are not a member of world")).toBeVisible({ timeout: 8000 });
    await expect(player.page.getByRole("button", { name: /Jab/ })).toHaveCount(0);
  });

  test.describe("the Undo dialog", () => {
    /** A world with something done in it, and the dialog open. */
    async function opened() {
      const id = await table(gm, "duel_night", [player]);
      await enter(gm, id);
      expect((await gmActs(id, "red", "jab")).body).toMatchObject({ kind: "accepted" });
      await gmTab(gm, "Log");
      await gm.page.getByRole("button", { name: "Undo..." }).click();
      const dialog = gm.page.getByRole("dialog");
      const entries = dialog.locator("ol.undo li");
      await expect(entries).not.toHaveCount(0);
      return { id, dialog, entries };
    }

    test("follows the world as it changes", async () => {
      const { id, dialog, entries } = await opened();
      const before = await entries.count();
      expect((await gmActs(id, "blue", "jab")).body).toMatchObject({ kind: "accepted" });
      await expect(entries).toHaveCount(before + 1);
      await expect(dialog.locator("ol.undo li").first().getByRole("button")).toContainText("Blue");
    });

    test("keeps the elements of an entry it draws again", async () => {
      const { id, dialog, entries } = await opened();
      const before = await entries.count();
      // Drawn by Preact, an entry stays the element it was, keyed by its tick
      await entries.last().getByRole("button").evaluate((b) => { b.dataset.kept = "yes"; b.focus(); });
      expect((await gmActs(id, "blue", "jab")).body).toMatchObject({ kind: "accepted" });
      await expect(entries).toHaveCount(before + 1);
      await expect(dialog.locator("ol.undo li button[data-kept]")).toHaveCount(1);
      await expect(dialog.locator("ol.undo li button[data-kept]")).toBeFocused();
    });

    test("refuses to undo what it did not show, if the world moved before the press", async () => {
      const { id, dialog } = await opened();
      let moved = false;
      // Another acts as the press is sent, before the list is drawn again
      await gm.page.route(`**/api/v1/worlds/${id}/undo`, async (route) => {
        if (route.request().method() !== "POST") {
          return route.continue();
        }
        if (moved) {
          return route.continue();
        }
        moved = true;
        await gmActs(id, "blue", "jab");
        await route.continue();
      });
      await dialog.locator("ol.undo li").first().getByRole("button").click();
      await expect(gm.page.locator("#app .said")).toContainText("moved on since you looked");
      // Nothing was undone: the first action is still in the Log
      await gm.page.keyboard.press("Escape");
      await gmTab(gm, "Log");
      await expect(gm.page.locator(".log")).not.toContainText("The GM undid");
    });
  });

  test("a table display says nothing of what happens", async () => {
    const id = await table(gm, "duel_square", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Time");
    const [shown] = await Promise.all([
      gm.context.waitForEvent("page"),
      gm.page.getByRole("button", { name: "Table display" }).click(),
    ]);
    try {
      await expect(shown.getByRole("heading", { name: /^Table display · / })).toBeVisible();
      expect((await gmActs(id, "blue", "jab")).body).toMatchObject({ kind: "accepted" });
      // The player's page is told, so the display has been told too
      await expect(player.page.locator("#app .said")).toContainText(/^Meanwhile: /);
      await shown.waitForTimeout(500);
      await expect(shown.locator(".said")).not.toContainText("Meanwhile");
    } finally {
      await shown.close();
    }
  });
});
