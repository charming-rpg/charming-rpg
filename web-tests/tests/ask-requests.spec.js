const { expect, test } = require("@playwright/test");
const { enter, play, signedIn, table } = require("./helpers");

// A player asks the GM for a check of their own (see Asks a player may ask
// for in PAGE.md): the duel's Check says `players_may_ask` for the ability and
// the skill, and keeps the DC for the GM.
for (const [name, viewport] of [["on a desk", undefined], ["on a phone", { width: 390, height: 844 }]]) {
  test.describe(`a player asks the GM for a check, ${name}`, () => {
    test.describe.configure({ mode: "serial" });
    let gm, player, id;

    test.beforeAll(async ({ browser }) => {
      gm = await signedIn(browser, "gm");
      player = await signedIn(browser, "player", viewport ? { viewport } : {});
      id = await table(gm, "duel_night", [player]);
      await play(player, id, "Red");
      await enter(gm, id);
    });

    test.afterEach(() => {
      expect(gm.problems).toEqual([]);
      expect(player.problems).toEqual([]);
    });

    test.afterAll(async () => {
      await gm.context.close();
      await player.context.close();
    });

    // On a phone the actions are a sheet over the map, opened from the dock
    async function actionsShown() {
      const dock = player.page.locator(".turn-dock");
      if (viewport && (await dock.count()) && !(await player.page.getByRole("button", { name: "Ask for a check…" }).isVisible())) {
        await dock.first().click();
      }
    }

    test("the GM approves it with a DC of their own, and the player is asked", async () => {
      await actionsShown();
      const button = player.page.getByRole("button", { name: "Ask for a check…" });
      await expect(button).toBeVisible();
      await button.click();
      const box = player.page.getByRole("dialog");
      await box.locator("label.field", { hasText: /^Skill/ }).locator("select").selectOption({ label: "Climbing" });
      await box.getByLabel("What it is about (optional)").fill("the wall");
      if (viewport) {
        const fits = await box.evaluate((n) => n.getBoundingClientRect().right <= window.innerWidth);
        expect(fits).toBe(true);
      }
      await box.getByRole("button", { name: "Ask the GM" }).click();
      await expect(player.page.getByText("You asked the GM for Check (Climbing), the wall. It waits for the GM.")).toBeVisible();

      // The GM has it where requests wait, and nobody is asked yet
      await expect(gm.page.getByText("Red asks for Check (Climbing), the wall.")).toBeVisible();
      await expect(player.page.getByRole("button", { name: "Roll for me" })).toBeHidden();
      await gm.page.getByRole("button", { name: "Approve", exact: true }).click();
      const approving = gm.page.getByRole("dialog");
      await expect(approving.locator("label.field", { hasText: /^Skill/ }).locator("select")).toHaveValue(/Climbing/);
      await approving.locator("label.field", { hasText: /^DC/ }).locator("input").fill("14");
      await approving.getByRole("button", { name: "Approve and ask" }).click();

      await actionsShown();
      await expect(player.page.getByText("Asked: Climbing check, DC 14")).toBeVisible();
      await expect(player.page.getByText("You asked the GM for")).toBeHidden();
      await player.page.getByRole("button", { name: "Roll for me" }).click();
      await expect(player.page.locator(".log")).toContainText("Red makes the check");
    });

    test("the GM may refuse, and the player reads it in their Log", async () => {
      await actionsShown();
      await player.page.getByRole("button", { name: "Ask for a check…" }).click();
      const box = player.page.getByRole("dialog");
      await box.locator("label.field", { hasText: /^Skill/ }).locator("select").selectOption({ label: "Hiding" });
      await box.getByRole("button", { name: "Ask the GM" }).click();
      await expect(gm.page.getByText("Red asks for Check (Hiding).")).toBeVisible();
      await gm.page.getByRole("button", { name: "Refuse" }).click();
      await expect(gm.page.getByText("Red asks for Check (Hiding).")).toBeHidden();
      await expect(player.page.getByText("You asked the GM for")).toBeHidden();
      await expect(player.page.locator(".log")).toContainText("(The GM does not ask Red for Check.)");
    });

    test("a request the ask cannot run is refused in the box, in the ask's words", async () => {
      await actionsShown();
      await player.page.getByRole("button", { name: "Ask for a check…" }).click();
      const box = player.page.getByRole("dialog");
      await box.getByRole("button", { name: "Ask the GM" }).click();
      await expect(box.getByRole("alert")).toContainText("Choose an ability or a skill for the check.");
    });
  });
}
