const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// Graded outcomes (see Outcomes in docs/dsl/rolls.md): a roll's grade, extras and margin, in the
// log and on the GM's Timeline.
test.describe("a graded roll", () => {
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

  test("shows its grade and margin, and the Timeline says why", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await player.page.getByRole("button", { name: /Swing/ }).click();

    // The message reads the grade and the margin
    await gmTab(gm, "Log");
    const said = gm.page.locator(".log").getByText(/^Red swings: /);
    await expect(said).toBeVisible();
    const [, total, grade, margin] = (await said.textContent()).match(
      /^Red swings: (\d+), (miss|hit|crushing), by (-?\d+)\.$/,
    );
    const expected = total >= 18 ? "crushing" : total >= 10 ? "hit" : "miss";
    expect(grade).toBe(expected);
    expect(Number(margin)).toBe(total - 10);

    // The Timeline gives the grade, a loud swing, and the margin, with
    // what the grades read
    await gm.page.getByRole("button", { name: "Timeline" }).click();
    const dialog = gm.page.getByRole("dialog");
    const loud = total <= 2 ? ", loud" : "";
    await expect(dialog).toContainText(
      `swing 1d20 = ${total} ${grade}${loud}, margin ${margin} (from this.margin = ${margin})`,
    );
  });
});
