// Each word a newcomer does not know is said where they first meet it, not
// only in the guide (see Words said where they are met in PAGE.md).
const { expect, test } = require("@playwright/test");
const { firstScreen, opened, signedIn } = require("./helpers");

test.describe("words said where they are met", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 390, height: 844 } });
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("a GM meets world, workshop, design, game system, scenario and seed, each said", async () => {
    const { page } = gm;
    await firstScreen(gm);
    // Under the heading which first names it
    const worlds = page.locator("section.worlds");
    await expect(worlds.locator(".world-words")).toHaveText(/^A world is one game being played, made from a scenario, the adventure/);
    const workshop = page.locator(".workshop-words");
    await expect(workshop).toContainText("Where you make scenarios and house rules of your own. Each is a design");
    await expect(workshop).toContainText("game systems here, the rules a game is played by");
    await expect(page.getByText("a game system this server has")).toHaveCount(0);
    // The words of New world, each under what it says
    await opened(page, "New world");
    const form = page.locator("form").filter({ has: page.getByRole("heading", { name: "New world" }) });
    for (const [label, words] of [
      ["Game system (optional)", "A game system is the rules a game is played by"],
      ["Scenario", "A scenario is the adventure the world plays"],
    ]) {
      const field = form.locator("label").filter({ hasText: new RegExp(`^${label.replace(/[()]/g, "\\$&")}`) }).first();
      const said = form.locator(".hint").filter({ hasText: words });
      await expect(said).toBeVisible();
      // Just under its field, not elsewhere in the form
      const [a, b] = [await field.boundingBox(), await said.boundingBox()];
      expect(b.y).toBeGreaterThan(a.y);
      expect(b.y - (a.y + a.height)).toBeLessThan(80);
    }
    await form.getByText("More options").click();
    await expect(form.getByText("The seed is the number the dice start from.")).toBeVisible();
  });

  test("a player meets world, said under Your worlds", async () => {
    await firstScreen(player);
    await expect(player.page.locator("section.worlds .world-words")).toBeVisible();
  });
});
