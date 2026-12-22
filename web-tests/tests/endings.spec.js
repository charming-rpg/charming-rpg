const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, headerButton, play, signedIn, table } = require("./helpers");

// Endings (see Endings in docs/dsl/scenarios.md): the GM ends the scenario with one of
// its endings, its rewards given, and the table is told which.
test.describe("endings", () => {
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

  test("the GM ends Duel Night with an ending, and the player is told it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);

    await (await headerButton(gm, "End the scenario...")).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "End the scenario" })).toBeVisible();
    const red = dialog.locator("label.ending").filter({ hasText: "Red wins" });
    await expect(red).toContainText("Rewards: Fame for both");
    await expect(red).toContainText("Blue's backers will want a rematch.");
    await expect(red.locator(".read-aloud blockquote")).toHaveText("The crowd roars for Red.");
    await expect(dialog.locator("label.ending").filter({ hasText: "No ending" })).toBeVisible();
    // No fight is running, so there is nothing to say of one
    await expect(dialog.locator(".ending-fight")).toHaveCount(0);
    // Blue is not down, so no ending is likely, and none is chosen for
    // the GM: ending needs one chosen
    await expect(dialog.locator(".ending-choose")).toHaveText("Choose the ending the table reached.");
    await expect(dialog.getByRole("radio", { checked: true })).toHaveCount(0);
    await dialog.getByRole("button", { name: "End the scenario" }).click();
    await expect(dialog).toBeVisible();
    await red.getByRole("radio").check();
    await dialog.getByRole("button", { name: "End the scenario" }).click();
    await expect(dialog).toBeHidden();

    // The table is told which, what to read out and what it gave, and not
    // the GM's notes
    const waits = player.page.locator(".waits");
    await expect(waits).toContainText("The scenario has ended: Red wins.");
    await expect(waits).toContainText("The crowd roars for Red.");
    await expect(waits).toContainText("Rewards: Fame for both");
    await expect(waits).not.toContainText("rematch");
    // Nothing more to run: a command is refused once it has ended, so none
    // is offered, and nor is an ask
    const offered = (await api(gm, "GET", `/worlds/${id}/commands`)).body;
    expect(offered.commands).toEqual([]);
    expect(offered.asks).toEqual([]);
    // Nothing more to end
    await expect(gm.page.locator(".bar button", { hasText: "End the scenario..." })).toHaveCount(0);
  });

  // A scenario's words name a character as it is now (see Words read as they
  // are shown in docs/dsl/text-templates.md): Red's player renames it, and the dialog, the table's
  // banner and the Log all say the new name
  test("an ending's words name a character its player has renamed", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const renamed = await api(player, "PUT", `/worlds/${id}/entities/red/name`, { name: "Ruby Vale" });
    expect(renamed.status).toBe(200);
    await enter(gm, id);

    await (await headerButton(gm, "End the scenario...")).click();
    const dialog = gm.page.getByRole("dialog");
    const red = dialog.locator("label.ending").filter({ hasText: "Red wins" });
    await expect(red.locator(".read-aloud blockquote")).toHaveText("The crowd roars for Ruby Vale.");
    await expect(red).toContainText("Blue's backers will want a rematch.");
    await expect(dialog.locator(".ending-problems")).toHaveCount(0);
    await red.getByRole("radio").check();
    await dialog.getByRole("button", { name: "End the scenario" }).click();
    await expect(dialog).toBeHidden();

    await expect(player.page.locator(".waits")).toContainText("The crowd roars for Ruby Vale.");
    const log = (await api(gm, "GET", `/worlds/${id}/log`)).body;
    const said = JSON.stringify(log);
    expect(said).toContain("The crowd roars for Ruby Vale.");
    expect(said).not.toContain("roars for Red");
  });

  // The next chapter reads the ending reached as `previous_ending()`, and the
  // GM may say it follows another, or none (see Endings in docs/dsl/scenarios.md)
  test("the next chapter follows the ending reached, or the one the GM chooses", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "Red wins" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();

    await (await headerButton(gm, "Next chapter")).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Scenario").selectOption({ label: "Duel Rematch" });
    const follows = dialog.getByLabel("Follows the ending");
    await expect(follows).toHaveValue("red_wins");
    await expect(follows.locator("option")).toHaveText(["Red wins (reached)", "A draw", "No ending"]);
    await expect(dialog.locator(".follows .hint")).toContainText("starts as this ending says");
    await follows.selectOption({ label: "A draw" });
    await dialog.getByRole("button", { name: "Start chapter" }).click();
    await expect(gm.page.locator(".said")).toContainText("Chapter 2 has started.");
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("The crowd wants a winner tonight.");
    await expect(gm.page.locator(".log")).not.toContainText("The crowd chants Red's name.");
    // The new chapter has not ended, though the last one did
    await expect(player.page.locator(".waits")).not.toContainText("The scenario has ended");
    const summary = (await api(gm, "GET", `/worlds/${id}`)).body;
    expect(summary.scenario).toBe("duel_rematch");
    expect(summary.ending ?? null).toBeNull();
  });

  // The ending's read-aloud may be long, and the card which holds it is over
  // the map's lower part (see What the session of a fifth edition scenario of
  // 2026-12-03 found): the card shows its first lines, and the whole is read
  // in a dialog of its own
  test("a long ending is read in a dialog, and the card at the foot over the map is short", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "Red wins" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    await expect(gm.page.locator(".waits")).toContainText("The scenario has ended: Red wins.");
    // As if the ending's words were a page long
    const long = Array.from({ length: 12 }, (_, i) => `Paragraph ${i + 1}: the crowd roars, and the sand drinks the last of the light.`).join("\n\n");
    await gm.page.evaluate((text) => {
      const { session, render } = window.charming;
      session.summary.ending = { ...session.summary.ending, read_aloud: text };
      render();
    }, long);
    const card = gm.page.locator(".notices");
    await expect(card.locator(".read-short")).toContainText("Paragraph 1:");
    // Three lines of it, and the card does not scroll
    expect((await card.locator(".read-short").boundingBox()).height, "the ending's part of the card").toBeLessThan(110);
    expect(await card.evaluate((n) => n.scrollHeight - n.clientHeight), "how far the card scrolls").toBeLessThanOrEqual(1);
    // The whole is in a place of its own
    await card.getByRole("button", { name: "Read the ending aloud" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText("Paragraph 12:");
    await expect(dialog.locator(".read-aloud blockquote")).toBeVisible();
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toBeHidden();
    // A player is not the one to read it aloud: theirs shows it whole
    await expect(player.page.locator(".waits")).toContainText("The scenario has ended: Red wins.");
    await player.page.evaluate((text) => {
      const { session, render } = window.charming;
      session.summary.ending = { ...session.summary.ending, read_aloud: text };
      render();
    }, long);
    await expect(player.page.getByRole("button", { name: "Show the whole ending" })).toBeVisible();
    await expect(player.page.getByRole("button", { name: "Read the ending aloud" })).toHaveCount(0);
  });

  test("the End dialog says a fight is still running, and what ending does to it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel");
    await panel.locator(".prepared").getByRole("button", { name: "Start Goblin rush" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(panel.locator("ol.order")).toContainText("Goblin");

    await (await headerButton(gm, "End the scenario...")).click();
    await expect(dialog.getByRole("heading", { name: "End the scenario" })).toBeVisible();
    await expect(dialog.locator(".ending-fight")).toContainText("A fight is still running");
    await expect(dialog.locator(".ending-fight")).toContainText("leaves it where it is");
  });

  test("Restart after an ending asks first, saying the ending and its rewards go, and Cancel leaves it ended", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "Red wins" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    await expect(player.page.locator(".waits")).toContainText("The scenario has ended: Red wins.");

    await (await headerButton(gm, "Restart")).click();
    const dialog = gm.page.getByRole("dialog", { name: "Start again from the beginning?" });
    await expect(dialog).toContainText("This game has ended");
    await expect(dialog).toContainText("the ending the table reached, and the experience and treasure");
    await dialog.getByRole("button", { name: "Keep playing" }).click();
    await expect(dialog).toBeHidden();
    // Still ended: nothing was restarted
    await expect(gm.page.locator(".said")).not.toContainText("The scenario started again.");
    await expect(player.page.locator(".waits")).toContainText("The scenario has ended: Red wins.");
  });
});
