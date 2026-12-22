const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, play, signedIn, table } = require("./helpers");

// Own dice (see Own dice in docs/engine/randomness.md): a player has their seat roll its own
// dice, so their character's action stops for its faces, and the GM accepts
// the throw.
test.describe("own dice", () => {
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

  test("a player enters their action's dice, and the GM accepts them", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);

    // The player turns their seat's own dice on, in People.
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = player.page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Own dice: off" }).click();
    await expect(dialog.getByRole("button", { name: "Own dice: on" })).toBeVisible();
    await player.page.locator("#dialog-close").click();

    // The GM has each throw entered wait for them.
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "Accept dice: off" }).click();
    await expect(gm.page.getByRole("button", { name: "Accept dice: on" })).toBeVisible();

    await player.page.getByRole("button", { name: /Swing/ }).click();
    await expect(player.page.getByText("Waiting for you: Roll 1d20 for swing")).toBeVisible();
    // An action taken with their own dice has the first box focused, so
    // typing the face and Enter rolls it (A 11 of 2026-12-13)
    await expect(player.page.getByLabel("1st d20")).toBeFocused();
    await player.page.keyboard.type("15");
    await player.page.keyboard.press("Enter");

    // Only the GM can accept it.
    const waiting = "Waiting for the GM: Accept Red's 1d20 for swing: 15?";
    await expect(player.page.getByText(waiting)).toBeVisible();
    await expect(player.page.locator(".waits").getByRole("button", { name: "Accept" })).toHaveCount(0);
    await expect(gm.page.getByText(waiting)).toBeVisible();
    await gm.page.locator(".waits").getByRole("button", { name: "Accept" }).click();
    await expect(player.page.locator(".log").getByText(/^Red swings: /)).toBeVisible();
    await expect(player.page.getByText(waiting)).toBeHidden();
  });

  // A roll's final outcome (see The roll's moment in docs/engine/rolls.md): Red presses a
  // missed swing with a Feint for 5 more, and keeps the Feint if the swing
  // still misses. Entering the dice makes each case certain.
  test("a Feint pressed on a swing which still misses is kept", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "set",
      entity: red,
      attribute: "PRESSES",
      value: { kind: "bool", value: true },
    });
    await page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Own dice: off" }).click();
    await expect(dialog.getByRole("button", { name: "Own dice: on" })).toBeVisible();
    await page.locator("#dialog-close").click();

    const swing = async (face) => {
      await page.getByRole("button", { name: /Swing/ }).click();
      await page.getByLabel("1st d20").fill(face);
      await page.getByRole("button", { name: "Enter" }).click();
    };
    const log = page.locator(".log");
    // 2, and 5 more, is 7: still a miss, so the Feint is kept
    await swing("2");
    await expect(log.getByText(/^Red swings: 7/)).toBeVisible();
    await expect(log.getByText("Red's swing still misses, so the Feint is kept.")).toBeVisible();
    // 8, and 5 more, is 13: a hit, so the Feint is spent
    await swing("8");
    await expect(log.getByText(/^Red swings: 13/)).toBeVisible();
    await expect(log.getByText("Red's swing still misses, so the Feint is kept.")).toHaveCount(1);
    await expect(log.getByText("Red presses with a Feint.")).toHaveCount(2);
  });
});
