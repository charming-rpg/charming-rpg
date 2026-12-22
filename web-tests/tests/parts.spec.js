const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// A roll's parts (see A roll's parts in docs/dsl/rolls.md): a cut's steel, and the fire a status adds,
// each with its tags and source, in the log and on the GM's Timeline.
test.describe("a roll in parts", () => {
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

  test("says each part, and where the status's came from", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await player.page.getByRole("button", { name: /^Kindle$/ }).click();
    await player.page.getByRole("button", { name: /^Cut$/ }).click();

    // The message reads the parts: the blade's die, and the status's fire
    await gmTab(gm, "Log");
    const said = gm.page.locator(".log").getByText(/^Red cuts: /);
    await expect(said).toBeVisible();
    const [, steel] = (await said.textContent()).match(/^Red cuts: (\d) steel, 2 fire \(Aflame\)\.$/);
    expect(Number(steel)).toBeGreaterThanOrEqual(1);

    // The Timeline shows each part's tags, after its dice
    await gm.page.getByRole("button", { name: "Timeline" }).click();
    const dialog = gm.page.getByRole("dialog");
    const entry = dialog.getByText(/ roll cut 1d6 = /);
    await expect(entry).toBeVisible();
    const text = await entry.textContent();
    expect(text).toContain(`= ${Number(steel) + 2} `);
    expect(text).toContain(`blade 1d6 [steel]: ${steel}`);
    expect(text).toContain("2 [fire] from Aflame");
    expect(text).not.toContain("roll modifier");
  });
});
