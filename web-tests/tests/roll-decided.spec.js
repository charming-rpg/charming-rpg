const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table, worldList } = require("./helpers");

// Deciding a roll (see Deciding a roll in docs/engine/gm.md): from the latest roll's
// line on the GM's Timeline the GM chooses how it came out, success or
// failure, or a grade where the game grades it. The action is undone and
// taken again with the dice it had and the outcome chosen, and the rules go
// on from it.
test.describe("deciding a roll", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const timeline = async () => {
    await gm.page.getByRole("button", { name: "Timeline", exact: true }).click();
    return gm.page.getByRole("dialog");
  };

  test("a graded roll is given the grade the GM chooses, with the dice it had", async () => {
    await player.page.getByRole("button", { name: /Swing/ }).click();
    const swings = player.page.locator(".log").getByText(/^Red swings: /);
    await expect(swings).toHaveCount(1);

    // Only the latest roll offers it: a second swing takes it from the first
    await player.page.getByRole("button", { name: /Swing/ }).click();
    await expect(swings).toHaveCount(2);
    const [, total, was] = (await swings.last().textContent()).match(/^Red swings: (\d+), (\w+), by /);
    let dialog = await timeline();
    await expect(dialog.getByRole("button", { name: /^Decide the roll of entry/ })).toHaveCount(1);
    await dialog.getByRole("button", { name: /^Decide the roll of entry/ }).click();
    // A graded roll offers the game's grades, by its labels
    for (const label of ["Miss", "Hit", "Crushing blow"]) {
      await expect(dialog.getByRole("button", { name: label, exact: true })).toBeVisible();
    }
    // Another grade than it had, or the Log would say the same whether or not
    // the GM's choice was taken
    const [label, grade] = was === "miss" ? ["Crushing blow", "crushing"] : ["Miss", "miss"];
    await dialog.getByRole("button", { name: label, exact: true }).click();
    await expect(dialog).toBeHidden();

    // The swing is made again with its dice, and is the grade chosen. The Log
    // keeps the one undone, as it takes nothing away
    await expect(swings).toHaveCount(3);
    await expect(swings.last()).toHaveText(new RegExp(`^Red swings: ${total}, ${grade}, by `));
    await expect(player.page.locator(".log")).toContainText("The GM undid");
    // The Timeline says who decided it
    dialog = await timeline();
    await expect(dialog).toContainText("from the GM");
  });

  test("a roll which passes or fails is turned the other way, and the rules go on from it", async () => {
    await (await worldList(gm)).getByRole("checkbox", { name: "Select Red" }).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Ask..." }).click();
    const ask = gm.page.getByRole("dialog");
    await ask.getByLabel("Ask").selectOption({ label: "Nerve" });
    await ask.getByRole("button", { name: "Ask", exact: true }).click();
    await player.page.getByRole("button", { name: "Roll for me" }).click();
    await player.page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
    const log = player.page.locator(".log");
    const said = await log.getByText(/^Red holds their nerve with Grit: /).textContent();
    const held = said.endsWith("held.");

    const dialog = await timeline();
    await dialog.getByRole("button", { name: /^Decide the roll of entry/ }).click();
    await dialog.getByRole("button", { name: held ? "Make it a failure" : "Make it a success" }).click();
    await expect(dialog).toBeHidden();
    await expect(log.getByText(held ? /Grit: \d+, shaken\./ : /Grit: \d+, held\./)).toHaveCount(1);
    // The same number as before, with the other outcome
    const again = await log.getByText(/^Red holds their nerve with Grit: /).last().textContent();
    expect(again.match(/: (\d+),/)[1]).toBe(said.match(/: (\d+),/)[1]);
  });
});
