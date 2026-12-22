const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// Abilities (see Abilities in docs/dsl/abilities.md): a player sees their character's on its sheet,
// uses one up, and has it back when the GM calls a breather.
test.describe("abilities", () => {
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

  test("a trick is used up, and a breather gives it back", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    const sheet = async () => {
      await page.getByRole("button", { name: "Sheet" }).click();
      const dialog = page.getByRole("dialog");
      await expect(dialog.locator(".ability-kind")).toHaveText("Tricks");
      const text = await dialog.locator(".ability").textContent();
      await page.keyboard.press("Escape");
      return text;
    };
    expect(await sheet()).toBe("Feint (1 of 1 left)");

    await page.getByRole("button", { name: /^Feint$/ }).click();
    await expect(page.locator(".log")).toContainText("Red feints.");
    const feint = page.getByRole("button", { name: /Feint/ });
    await expect(feint).toBeDisabled();
    await expect(feint).toContainText("Feint has no uses left");
    expect(await sheet()).toBe("Feint (0 of 1 left)");

    // The GM calls a breather for Red, through the game's own command.
    await enter(gm, id);
    await gmTab(gm, "The world");
    await gm.page.getByRole("checkbox", { name: "Select Red" }).check();
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog");
    // Duel has more commands than a drop-down holds, so they are found by name
    await dialog.getByRole("searchbox", { name: "Find command" }).fill("breather");
    await dialog.getByRole("button", { name: "Breather", exact: true }).click();
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(page.getByRole("button", { name: /^Feint$/ })).toBeEnabled();
    expect(await sheet()).toBe("Feint (1 of 1 left)");
  });
});
