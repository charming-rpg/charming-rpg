const { expect, test } = require("@playwright/test");
const { choose, enter, gmTab, play, signedIn, table, worldList } = require("./helpers");

// The GM asks for a roll (see Asks in docs/dsl/asks.md): from a selection or a fighter's
// line, openly or secretly, and the player answers with the computer's
// dice or their own.
test.describe("asks", () => {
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

  // In The world, its tab shown
  const tick = async (name) => (await worldList(gm)).getByRole("checkbox", { name: `Select ${name}` });
  // The Log, its tab shown
  const gmLog = async () => {
    await gmTab(gm, "Log");
    return gm.page.locator(".log");
  };
  const playerLog = () => player.page.locator(".log");

  /** The GM asks those ticked, by the ask's label, Secret as it starts. */
  async function ask(label, names) {
    for (const name of names) {
      await (await tick(name)).check();
    }
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Ask..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Ask").selectOption({ label });
    return dialog;
  }

  test("the player rolls with the computer, the GM answers for Blue, and together follows", async () => {
    const dialog = await ask("Nerve", ["Red", "Blue"]);
    await expect(dialog.getByRole("checkbox", { name: /^Secret/ })).not.toBeChecked();
    await dialog.getByLabel("Against what").fill("the ghost");
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(gm.page.getByText("Red: Hold your nerve against the ghost (0 of 2 answered)", { exact: true })).toBeVisible();

    // The player is asked, and chooses how, then the computer rolls.
    await expect(player.page.getByText("Asked: Hold your nerve against the ghost")).toBeVisible();
    await player.page.getByRole("button", { name: "Roll for me" }).click();
    await player.page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
    await expect(playerLog()).toContainText("Red holds their nerve with Grit");
    await expect(player.page.getByText("Asked: Hold your nerve")).toBeHidden();

    // Blue's is the GM's to answer, as nobody holds the seat, and the GM
    // sees how many have answered.
    await expect(gm.page.getByText("Blue: Hold your nerve against the ghost (1 of 2 answered)", { exact: true })).toBeVisible();
    await gm.page.getByRole("button", { name: "Answer for them" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Wits" }).click();
    await expect(await gmLog()).toContainText("Blue holds their nerve with Wits");
    await expect(await gmLog()).toContainText(/Nerve held by \d of 2\./);
  });

  test("the player rolls their own dice, and the page remembers", async () => {
    const dialog = await ask("Nerve", ["Red"]);
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await player.page.getByRole("button", { name: "I'll roll" }).click();
    await player.page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
    await expect(player.page.getByText("Waiting for you: Roll 1d20 for nerve")).toBeVisible();
    // The box has the focus: the faces are typed and sent from the keyboard
    await expect(player.page.getByLabel("1st d20")).toBeFocused();
    await player.page.keyboard.type("15");
    await player.page.keyboard.press("Enter");
    await expect(playerLog()).toContainText("Red holds their nerve with Grit: 15, held.");

    // Asked again, their own dice come first.
    await (await tick("Red")).uncheck();
    const again = await ask("Nerve", ["Red"]);
    await again.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(player.page.getByRole("button", { name: "I'll roll" })).toHaveClass(/main/);

    // The GM can roll for them instead of waiting.
    await player.page.getByRole("button", { name: "I'll roll" }).click();
    await player.page.getByRole("dialog").getByRole("button", { name: "Wits" }).click();
    await gm.page.getByRole("button", { name: "Roll for them" }).click();
    await expect(playerLog()).toContainText("(The GM rolled for Red.)");
    await expect(playerLog()).toContainText("Red holds their nerve with Wits");
  });

  test("what the player types of their own dice stays as the page is drawn again", async () => {
    const dialog = await ask("Nerve", ["Red"]);
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await player.page.getByRole("button", { name: "I'll roll" }).click();
    await player.page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
    const face = player.page.getByLabel("1st d20");
    await face.click();
    await player.page.keyboard.type("1");
    // As a notice does.
    await player.page.evaluate(() => charming.render());
    await expect(face).toHaveValue("1");
    await expect(face).toBeFocused();
    await player.page.keyboard.type("5");
    await expect(face).toHaveValue("15");
    await player.page.getByRole("button", { name: "Enter" }).click();
    await expect(playerLog()).toContainText("Red holds their nerve with Grit: 15");
  });

  test("the ask dialog has focus on its first field as it opens", async () => {
    await (await tick("Red")).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Ask..." }).click();
    await expect(gm.page.getByRole("dialog").getByLabel("Ask")).toBeFocused();
    await gm.page.keyboard.press("Escape");
  });

  test("a secret ask, and a secret command, tell the player nothing", async () => {
    const dialog = await ask("Notice", ["Red"]);
    await expect(dialog.getByRole("checkbox", { name: /^Secret/ })).toBeChecked();
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(await gmLog()).toContainText("Red notices on a");

    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const command = gm.page.getByRole("dialog");
    await command.getByRole("checkbox", { name: /^Secret/ }).check();
    await command.getByRole("button", { name: "Run" }).click();
    await expect(await gmLog()).toContainText("Red is wounded.");

    // The player sees the wound on the sheet, and reads nothing of either.
    await player.page.reload();
    await expect(playerLog()).toBeVisible();
    await expect(playerLog()).not.toContainText("notices");
    await expect(playerLog()).not.toContainText("wounded");
    await expect(player.page.getByText(/^Asked:/)).toBeHidden();
  });

  test("the GM chooses how each answers a secret ask", async () => {
    const dialog = await ask("Nerve", ["Red", "Blue"]);
    await dialog.getByRole("checkbox", { name: /^Secret/ }).check();
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(gm.page.locator("#dialog-title")).toHaveText("Red: Nerve");
    await gm.page.getByRole("dialog").getByRole("button", { name: "Wits" }).click();
    await expect(gm.page.locator("#dialog-title")).toHaveText("Blue: Nerve");
    await gm.page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
    await expect(await gmLog()).toContainText("Red holds their nerve with Wits");
    await expect(await gmLog()).toContainText("Blue holds their nerve with Grit");
    await expect(await gmLog()).toContainText(/Nerve held by \d of 2\./);

    // The player was not asked, and reads nothing of it.
    await player.page.reload();
    await expect(playerLog()).toBeVisible();
    await expect(playerLog()).not.toContainText(/nerve/i);
    await expect(player.page.getByText(/^Asked:/)).toBeHidden();
  });

  test("the GM asks from a fighter's line, with its DC", async () => {
    // Red's line, to hand once Red is chosen, whatever tab is shown
    await choose(gm, "Red");
    await gmTab(gm, "Party");
    const red = gm.page.locator(".to-hand").filter({ has: gm.page.getByRole("button", { name: "Nerve: Red" }) });
    await red.getByRole("button", { name: "Nerve: Red" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(gm.page.locator("#dialog-title")).toHaveText("Nerve: Red");
    await expect(dialog.getByLabel("DC")).toHaveValue("12");
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(player.page.getByText("Asked: Hold your nerve against the dark")).toBeVisible();

    // The GM can withdraw it.
    await gm.page.getByRole("button", { name: "Withdraw" }).click();
    await expect(player.page.getByText("Asked: Hold your nerve")).toBeHidden();
    await expect(playerLog()).toContainText("(The GM no longer asks Red.)");
  });

  test("one Check: the ability first, which may be asked alone, then a skill", async () => {
    const dialog = await ask("Check", ["Red"]);
    // The ability comes before the skill, and a skill alone needs no ability
    const above = await dialog.getByRole("combobox", { name: "Ability", exact: true }).boundingBox();
    const below = await dialog.getByRole("combobox", { name: "Skill", exact: true }).boundingBox();
    expect(above.y).toBeLessThan(below.y);
    // An ability alone, with no skill
    await dialog.getByRole("combobox", { name: "Ability", exact: true }).selectOption("Might");
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(player.page.getByText("Asked: Might check, DC 10")).toBeVisible();
    await player.page.getByRole("button", { name: "Roll for me" }).click();
    await expect(playerLog()).toContainText("Red makes the check");

    // The skill alone, and the ability changed from the skill's own
    await (await tick("Red")).uncheck();
    const skill = await ask("Check", ["Red"]);
    await skill.getByRole("combobox", { name: "Skill", exact: true }).selectOption("Climbing");
    await skill.getByRole("combobox", { name: "Ability", exact: true }).selectOption("Wits");
    await skill.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(player.page.getByText("Asked: Wits (Climbing) check, DC 10")).toBeVisible();
  });
});
