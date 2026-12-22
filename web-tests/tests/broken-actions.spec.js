const { expect, test } = require("@playwright/test");
const { api, choose, enter, gmTab, play, signedIn, table } = require("./helpers");

// An error in a game's own rules, in an action: a player sees the action by
// its name, with "tell the GM", and never its id, the server's path or the
// error; the GM is given the error and where it is, to report it.
// `duel_broken` has one action whose `when` cannot be worked out.
test.describe("an action whose rules have an error", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
    id = await table(gm, "duel_broken", [player]);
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

  test("a player is told to ask the GM, with no id or path", async () => {
    const { page } = player;
    const text = await page.locator(".actions").textContent();
    expect(text).toContain("Cast broken spell");
    expect(text).toContain("the game has an error; tell the GM");
    expect(text).not.toContain("cast_broken_spell");
    expect(text).not.toContain(".charmrpg");
    expect(text).not.toContain("Error:");
    // And as the server answers the page
    const { body } = await api(player, "GET", `/worlds/${id}/actions`);
    const broken = body.actions.find((a) => a.action === "cast_broken_spell");
    expect(broken.label).toBe("Cast broken spell");
    expect(broken.unavailable).toBe("cannot be taken now: the game has an error; tell the GM");
  });

  test("the GM is given the error and where it is", async () => {
    const { body } = await api(gm, "GET", `/worlds/${id}/actions`);
    const broken = body.actions.find((a) => a.action === "cast_broken_spell");
    expect(broken.label).toBe("Cast broken spell");
    expect(broken.unavailable).toMatch(/^Error: .*\.charmrpg:\d+:\d+\)$/);
  });

  // The sentence is plain, and the place of the rule is in a small fold for the author, for the GM
  // alone; the server's log and the Timeline keep it whole
  test("the GM reads the sentence plain, with the file and line in a fold for the author", async () => {
    await enter(gm, id);
    await choose(gm, "Red");
    await gmTab(gm, "Chosen");
    await gm.page.getByRole("group", { name: "The game's commands" }).getByRole("button", { name: /^Commands for Red/ }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find commands" }).fill("break");
    await dialog.getByRole("searchbox", { name: "Find commands" }).press("Enter");
    await expect(dialog.getByRole("heading", { name: "Break it: Red" })).toBeVisible();
    await dialog.getByRole("button", { name: "Break it", exact: true }).click();
    const said = dialog.locator(".said.error");
    await expect(said).toBeVisible();
    const fold = said.locator("details.for-author");
    await expect(fold).toHaveCount(1);
    await expect(fold.locator("summary")).toHaveText("For the author");
    // In the fold, not in the sentence, and the path is the content's own
    await expect(fold).toContainText(/scenario\.charmrpg, line \d+/);
    expect(await fold.textContent()).not.toContain("/app/");
    const sentence = (await said.evaluate((n) => n.firstChild.textContent)) ?? "";
    expect(sentence).not.toContain(".charmrpg");
    expect(sentence).not.toMatch(/\(at /);
    // The Timeline keeps the place whole
    const { body } = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    expect(JSON.stringify(body)).toMatch(/\.charmrpg:\d+:\d+/);
  });

  test("a player has the place nowhere", async () => {
    const { page } = player;
    await expect(page.locator(".for-author")).toHaveCount(0);
    expect(await page.locator("body").innerText()).not.toContain(".charmrpg");
  });
});
