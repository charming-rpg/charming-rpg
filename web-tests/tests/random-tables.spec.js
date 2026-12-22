const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// Random tables (see Random tables in docs/dsl/tables.md): the GM rolls on one from the
// Dice tab, in the open, which the player's Log says, or secretly, which it
// does not.
test.describe("random tables", () => {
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

  const SHOUTS = /^What the crowd shouts: (\d)\. (Boo!|Again!|Encore!)( \(secret\))?$/;

  test("the GM rolls on a table in the open, and secretly", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Dice");
    const part = gm.page.locator(".table-roll");
    await expect(part.getByRole("heading", { name: "Roll on a table" })).toBeVisible();
    const roll = part.getByRole("button", { name: "Roll on What the crowd shouts, 1d6" });
    const said = part.locator(".table-roll-said");

    // In the open: said here, and in everyone's Log
    await roll.click();
    await expect(said).toHaveText(SHOUTS);
    const [, total, shout] = (await said.textContent()).match(SHOUTS);
    const line = `The GM rolls on What the crowd shouts: ${total}. ${shout}`;
    await expect(player.page.locator(".log").getByText(line)).toBeVisible();
    // The row its total chose
    expect(shout).toBe(Number(total) <= 2 ? "Boo!" : Number(total) <= 5 ? "Again!" : "Encore!");

    // Secretly: said here, and in the GM's Log, not the player's
    await part.getByRole("checkbox", { name: /Secret/ }).check();
    await roll.click();
    await expect(said).toContainText("(secret)");
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log").getByText(/^The GM rolls on What the crowd shouts: /)).toHaveCount(2);
    await expect(player.page.locator(".log").getByText(/^The GM rolls on What the crowd shouts: /)).toHaveCount(1);
  });

  // A table of wandering creatures: its row names a prepared encounter,
  // which the GM starts from beside the roll, in the Start dialog the Turns
  // tab opens
  test("a roll on a table of wandering creatures offers the encounter it names", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Dice");
    const part = gm.page.locator(".table-roll");
    await part.getByRole("button", { name: "Roll on What prowls the night, 1d2" }).click();
    const PROWL = /^What prowls the night: ([12])\. (Two goblins creep up\.|A band of goblins howls\.)$/;
    const said = part.locator(".table-roll-said");
    await expect(said).toHaveText(PROWL);
    const [, total] = (await said.textContent()).match(PROWL);
    const comes = total === "1" ? "Goblin pair" : "Goblin band";
    // Only the one its row names
    await expect(part.locator(".table-roll-starts button")).toHaveCount(1);
    await part.getByRole("button", { name: `Start ${comes}, which the roll chose` }).click();
    const dialog = gm.page.getByRole("dialog", { name: `Start ${comes}` });
    await expect(dialog).toBeVisible();
    if (comes === "Goblin band") {
      await dialog.getByRole("spinbutton", { name: /^How many Goblin/ }).fill("2");
    }
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(dialog).toBeHidden();
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel");
    await expect(panel.locator("ol.order li").filter({ hasText: "Goblin" })).toHaveCount(2);
    await expect(panel.locator(".prepared li").filter({ hasText: comes })).toContainText("(started)");
  });

  // A table whose roll does something (`rolled_by`): the Dice tab's Roll opens the command which
  // rolls it and does it, where the party is, in the open or secretly; Roll alone is the bare roll
  test("a table which says what its roll does runs that command from the Dice tab", async () => {
    const id = await table(gm, "duel_omens", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Dice");
    const part = gm.page.locator(".table-roll");
    const roll = part.getByRole("button", { name: "Roll on Omen of the night, 1d2" });
    await expect(part.locator(".table-roll-list li").filter({ hasText: "runs Read the omen" })).toBeVisible();
    const OMEN = /^Red reads the omen: (a star falls|the moon is hidden)\.$/;

    // In the open: the command's own dialog, for the fighters in seats, the GM choosing the one, and its message in everyone's Log
    await roll.click();
    const dialog = gm.page.getByRole("dialog", { name: "Read the omen: Red, Blue" });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole("checkbox", { name: /Secret/ })).not.toBeChecked();
    await dialog.getByRole("radio", { name: "Run on Red" }).check();
    await dialog.getByRole("button", { name: "Read the omen", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(player.page.locator(".log").getByText(OMEN)).toHaveCount(1);

    // Secretly: the Dice tab's Secret carries into the dialog, and the player's Log has no more
    await part.getByRole("checkbox", { name: /Secret/ }).check();
    await roll.click();
    await expect(dialog.getByRole("checkbox", { name: /Secret/ })).toBeChecked();
    await dialog.getByRole("radio", { name: "Run on Red" }).check();
    await dialog.getByRole("button", { name: "Read the omen", exact: true }).click();
    await expect(dialog).toBeHidden();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log").getByText(OMEN)).toHaveCount(2);
    await expect(player.page.locator(".log").getByText(OMEN)).toHaveCount(1);

    // The bare roll stays to hand, and says the row only
    await gmTab(gm, "Dice");
    await part.getByRole("checkbox", { name: /Secret/ }).uncheck();
    await part.getByRole("button", { name: "Roll on Omen of the night alone, without Read the omen" }).click();
    await expect(part.locator(".table-roll-said")).toHaveText(/^Omen of the night: [12]\. (A star falls|The moon is hidden)$/);
    await expect(gm.page.getByRole("dialog")).toHaveCount(0);
  });
});
