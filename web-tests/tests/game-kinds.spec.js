const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, signedIn } = require("./helpers");

// Which game systems are for playing and which are examples or fixtures: the
// server says it, and the page lists the games to play first and the rest
// under Examples, wherever a game is chosen (see Making a character in
// docs/page/making-a-character.md)
test.describe("which games are real", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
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

  test("the server says what each game system is for", async () => {
    const { body } = await api(gm, "GET", "/content");
    const kinds = Object.fromEntries(body.systems.map((s) => [s.id, s.kind]));
    expect(kinds.uugh).toBe("example");
    expect(kinds.whiskers).toBe("example");
    expect(kinds.duel).toBe("test");
    expect(kinds.tryout).toBe("test");
  });

  test("a game to play comes first, and the rest are under Examples", async () => {
    await firstScreen(gm);
    // The helpers the lists are made with
    const made = await gm.page.evaluate(async () => {
      const { gamesFirst, kindTag } = await import("/app.js");
      const systems = [{ id: "a", kind: "example" }, { id: "b" }, { id: "c", kind: "test" }, { id: "d", kind: "game" }];
      return { order: gamesFirst(systems).map((s) => s.id), tags: systems.map((s) => kindTag(s)) };
    });
    expect(made.order).toEqual(["b", "d", "a", "c"]);
    expect(made.tags).toEqual(["Example", "", "Test", ""]);

    // New world: the game system to narrow by, its Examples
    await opened(gm.page, "New world");
    const form = gm.page.locator("form").filter({ hasText: "New world" });
    const narrow = form.getByLabel("Game system (optional)");
    await expect(narrow.locator('optgroup[label="Examples"] option', { hasText: /^Uugh!$/ })).toHaveCount(1);
    await expect(narrow.locator('optgroup[label="Examples"] option', { hasText: /^Duel$/ })).toHaveCount(1);
    await expect(narrow.locator("option").first()).toHaveText("All game systems");

    // New design, the same
    const workshop = gm.page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    const system = workshop.getByLabel("Game system").first();
    await expect(system.locator('optgroup[label="Examples"] option', { hasText: /^Uugh!$/ })).toHaveCount(1);
    await expect(system.locator('optgroup[label="Examples"] option', { hasText: /^Duel$/ })).toHaveCount(1);
  });

  test("a card to make a character in says it is an example, or a test", async () => {
    await firstScreen(player);
    const page = player.page;
    await page.getByRole("button", { name: "Make a character", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Examples" })).toBeVisible();
    const dicey = page.locator(".game-choice").filter({ has: page.getByRole("heading", { name: /^Dicey/ }) });
    await expect(dicey.locator(".game-kind")).toHaveText("Example");
    const tryout = page.locator(".game-choice").filter({ has: page.getByRole("heading", { name: /^Tryout/ }) });
    await expect(tryout.locator(".game-kind")).toHaveText("Test");
    // Each is under the Examples heading (a real game, as Pipsqueak is, is above it)
    const heading = await page.getByRole("heading", { name: "Examples" }).boundingBox();
    for (const card of [dicey, tryout]) {
      expect((await card.boundingBox()).y).toBeGreaterThan(heading.y);
    }
    await page.getByRole("button", { name: "Cancel", exact: true }).click();
  });
});
