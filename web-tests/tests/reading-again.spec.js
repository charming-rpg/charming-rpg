const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, play, signedIn, table } = require("./helpers");

// What a window shows is read again as it is come back to, as another window
// or device may have changed it, and as its world's stream comes back (see
// Reading again in docs/page/module.md).
test.describe("reading again", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    // Their own models, so a page's stream can be cut
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** The window is come back to, as by clicking into it. */
  const comeBack = ({ page }) => page.evaluate(() => window.dispatchEvent(new Event("focus")));

  test("the first screen reads its worlds again as its window is come back to", async () => {
    await firstScreen(gm);
    // Made in another window, which this one hears nothing of
    const id = await table(gm, "duel_night");
    const world = gm.page.getByRole("button", { name: new RegExp(`^${id} \\(`) });
    await gm.page.waitForTimeout(300);
    await expect(world).toHaveCount(0);
    await comeBack(gm);
    await expect(world).toBeVisible();
  });

  test("New world's scenarios are read again as its window is come back to, with the form's fields kept", async () => {
    test.setTimeout(60000);
    const name = `Offered again ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    const design = made.body.id;
    try {
      await firstScreen(gm);
      await opened(gm.page, "New world");
      const form = gm.page.locator("form.new-world");
      const scenarios = form.getByLabel("Scenario");
      const offered = `${name} (yours, from the Workshop) · Duel`;
      const typed = `kept-${Date.now().toString(36)}`;
      await scenarios.selectOption({ label: "Duel Night · Duel" });
      await form.getByLabel("World id").fill(typed);
      await form.getByText("More options").click();
      await form.getByLabel("Seed (optional)").fill("77");
      // The field being typed in has the focus as the window is come back to
      await form.getByLabel("World id").focus();

      // Published in another window, which this one hears nothing of
      const revision = (await api(gm, "GET", `/designs/${design}`)).body.revision;
      expect((await api(gm, "POST", `/designs/${design}/publish`, { revision })).status).toBe(200);
      await gm.page.waitForTimeout(300);
      await expect(scenarios.locator("option", { hasText: name })).toHaveCount(0);
      await comeBack(gm);
      await expect(scenarios.locator("option", { hasText: name })).toHaveCount(1);
      await expect(scenarios).toHaveValue(/duel_night/);
      await expect(form.getByLabel("World id")).toHaveValue(typed);
      await expect(form.getByLabel("Seed (optional)")).toHaveValue("77");
      await expect(form.getByRole("button", { name: "Create" })).toBeEnabled();

      // Chosen, and then unpublished: it is not chosen any more, and it is said
      await scenarios.selectOption({ label: offered });
      // Past the three seconds between readings
      await gm.page.waitForTimeout(3100);
      expect((await api(gm, "DELETE", `/designs/${design}/publish`)).status).toBe(200);
      await comeBack(gm);
      await expect(scenarios.locator("option", { hasText: name })).toHaveCount(0);
      await expect(form).toContainText(`${name} is not offered any more`);
      await expect(form.getByRole("button", { name: "Create" })).toBeDisabled();
      await expect(form.getByLabel("World id")).toHaveValue(typed);
      await expect(form.getByLabel("Seed (optional)")).toHaveValue("77");
    } finally {
      await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
    }
  });

  test("a design's test worlds are read again as its window is come back to", async () => {
    const name = `Read again ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    const design = made.body.id;
    try {
      await gm.page.goto(`/#design/${encodeURIComponent(design)}/files`);
      await gm.page.reload();
      const tests = gm.page.getByRole("region", { name: "Test worlds" });
      await expect(tests).toContainText("None yet");
      // Played in another tab, which this one hears nothing of
      const played = await api(gm, "POST", `/designs/${design}/play`, {});
      expect(played.status).toBe(201);
      await gm.page.waitForTimeout(300);
      await expect(tests).toContainText("None yet");
      await comeBack(gm);
      await expect(tests).toContainText(played.body.id);
    } finally {
      await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
    }
  });

  test("a world's page reads it again as its window is come back to, its stream cut", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    // Its stream cut, the page hears nothing of what the GM does
    await page.route(new RegExp(`/api/v1/worlds/${id}/events`), (route) => route.abort());
    await page.evaluate(() => charming.session.streams.abort());
    const acted = await api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" });
    expect(acted.body).toMatchObject({ kind: "accepted" });
    await page.waitForTimeout(300);
    await expect(page.locator(".log").first()).not.toContainText("Blue");
    await comeBack(player);
    await expect(page.locator(".log").first()).toContainText("Blue");
  });

  test("Operator functions reads the server's worlds again as its window is come back to, and leaves a search be", async ({ browser }) => {
    const admin = await signedIn(browser, "admin", { model: "window" });
    try {
      await admin.page.getByRole("button", { name: "Operator functions" }).click();
      await expect(admin.page.getByRole("heading", { name: "Operator functions", level: 1 })).toBeVisible();
      // Made in another window, which this one hears nothing of
      const id = await table(gm, "duel_night");
      const world = admin.page.locator("#worlds-list").getByText(id, { exact: true });
      await admin.page.waitForTimeout(300);
      await expect(world).toHaveCount(0);
      // Someone typing in the search box is not read over
      await admin.page.getByLabel("Search").fill("zzz");
      await comeBack(admin);
      await admin.page.waitForTimeout(500);
      await expect(world).toHaveCount(0);
      await admin.page.getByLabel("Search").fill("");
      await admin.page.getByRole("heading", { name: "Operator functions", level: 1 }).click();
      await admin.page.evaluate(() => document.activeElement?.blur());
      await admin.page.evaluate(() => document.querySelectorAll("[data-typed]").forEach((n) => delete n.dataset.typed));
      // Coming back is read at most every three seconds
      await admin.page.waitForTimeout(3100);
      await comeBack(admin);
      await expect(world).toBeVisible();
      expect(admin.problems).toEqual([]);
    } finally {
      await admin.context.close();
    }
  });
});
