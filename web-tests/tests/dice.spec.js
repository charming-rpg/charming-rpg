const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// Dice (see Dice in docs/dsl/dice.md): declared dice with symbols, and a die which explodes,
// in the log and on the GM's Timeline.
test.describe("a roll of declared dice", () => {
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

  test("counts its symbols, and the Timeline shows each die", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await player.page.getByRole("button", { name: /Parley/ }).click();

    // The message reads the symbols, and the grade worked out from them
    await gmTab(gm, "Log");
    const said = gm.page.locator(".log").getByText(/^Red parleys: /);
    await expect(said).toBeVisible();
    const [, success, failure, grade, advantage, bluster] = (await said.textContent()).match(
      /^Red parleys: (\d+) success, (\d+) failure, (rebuffed|heard), advantage (-?\d+), bluster (\d+)\.$/,
    );
    expect(grade).toBe(Number(success) > Number(failure) ? "heard" : "rebuffed");
    // The d6 explodes, so it is at least 1, and can be more than 6
    expect(Number(bluster)).toBeGreaterThanOrEqual(1);

    // The Timeline shows every die, and the symbols they showed
    await gm.page.getByRole("button", { name: "Timeline" }).click();
    const dialog = gm.page.getByRole("dialog");
    const entry = dialog.getByText(/parley 2d\[nerve\] \+ 1d\[doubt\] \+ 1d6! = /);
    await expect(entry).toBeVisible();
    const text = await entry.textContent();
    expect(text).toContain(`= ${bluster} (2d[nerve] + 1d[doubt] + 1d6!: `);
    expect(text).toContain(` ${grade}`);
    if (Number(success) > 0) {
      expect(text).toContain(`success ${success}`);
    }
    if (Number(advantage) !== 0) {
      expect(text).toContain(`advantage ${advantage}`);
    }
  });
});
