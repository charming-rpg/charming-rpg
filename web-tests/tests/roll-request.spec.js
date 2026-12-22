const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table, worldList } = require("./helpers");

// A roll the GM asks for (see Asks and rolls on the page in docs/page/asks-and-rolls.md): the
// player is told what it is for, with what the GM gave it, and what it must
// beat or that the GM keeps that to themselves; sees only their own question
// to answer, though another's throw waits first; and enters as many dice as
// the roll makes.
test.describe("a roll request", () => {
  let gm, red, blue, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    red = await signedIn(browser, "player");
    blue = await signedIn(browser, "player2");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", [red, blue]);
    await play(red, id, "Red");
    await play(blue, id, "Blue");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
  });

  test.afterEach(() => {
    for (const who of [gm, red, blue]) {
      expect(who.problems).toEqual([]);
    }
  });

  test.afterAll(async () => {
    for (const who of [gm, red, blue]) {
      await who.context.close();
    }
  });

  /** The GM opens the ask for those named, Dare as chosen, and returns the dialog. */
  async function asking(names) {
    for (const name of names) {
      await (await worldList(gm)).getByRole("checkbox", { name: `Select ${name}` }).check();
    }
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Ask..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Ask").selectOption({ label: "Dare" });
    return dialog;
  }

  const send = (dialog) => dialog.getByRole("button", { name: "Ask", exact: true }).click();

  test("a player is told what it is for and what it must beat, and enters the dice it makes", async () => {
    const dialog = await asking(["Red"]);
    // The game's own choices: what to roll with, and whether the DC is told
    await expect(dialog.getByLabel("Roll with").locator("option:checked")).toHaveText("Normal");
    await expect(dialog.getByLabel("Tell the player the DC").locator("option:checked")).toHaveText("Yes");
    await dialog.getByLabel("DC", { exact: true }).fill("14");
    await send(dialog);
    await expect(red.page.getByText("Asked: Take the dare, DC 14", { exact: true })).toBeVisible();
    await expect(blue.page.getByText("Asked:")).toHaveCount(0);

    // With Advantage and the DC kept back
    await (await worldList(gm)).getByRole("checkbox", { name: "Select Red" }).check();
    await red.page.getByRole("button", { name: "Roll for me" }).click();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Ask..." }).click();
    const again = gm.page.getByRole("dialog");
    await again.getByLabel("Ask").selectOption({ label: "Dare" });
    await again.getByLabel("Roll with").selectOption({ label: "Advantage" });
    await again.getByLabel("Tell the player the DC").selectOption({ label: "No" });
    await send(again);
    await expect(
      red.page.getByText("Asked: Take the dare with Advantage, the GM keeps the DC to themselves", { exact: true }),
    ).toBeVisible();
    await red.page.getByRole("button", { name: "I'll roll" }).click();
    // Advantage rolls two dice, so two are asked for
    await expect(red.page.getByText("Waiting for you: Roll 2d20 for dare")).toBeVisible();
    await expect(red.page.getByText("For: Take the dare with Advantage, the GM keeps the DC to themselves")).toBeVisible();
    await red.page.getByLabel("1st d20").fill("3");
    await red.page.getByLabel("2nd d20").fill("17");
    await red.page.getByRole("button", { name: "Enter" }).click();
    await expect(red.page.locator(".log")).toContainText("Red takes the dare: 17, done.");
  });

  test("in a group, each player sees only their own question, and answers once the throw before is entered", async () => {
    const dialog = await asking(["Red", "Blue"]);
    await send(dialog);
    for (const who of [red, blue]) {
      await expect(who.page.getByText("Asked: Take the dare, DC 12", { exact: true })).toHaveCount(1);
    }

    // Red throws their own dice first
    await red.page.getByRole("button", { name: "I'll roll" }).click();
    await expect(red.page.getByText("Waiting for you: Roll 1d20 for dare")).toBeVisible();
    // Blue sees what waits, and has no button of Red's: theirs wait, and say so
    const waits = blue.page.locator(".waits");
    await expect(waits.getByText(/^Waiting for Red's player(, [^:]+)?: Roll 1d20 for dare/)).toBeVisible();
    await expect(waits.getByRole("button", { name: "Enter" })).toHaveCount(0);
    await expect(waits.getByText("Yours can be answered once the question above is.")).toBeVisible();
    await expect(waits.getByRole("button", { name: "Roll for me" })).toBeDisabled();
    await expect(waits.getByRole("button", { name: "I'll roll" })).toBeDisabled();
    // As the GM's answer for them does, for Blue's part
    for (const name of ["Answer for them", "Withdraw"]) {
      const buttons = gm.page.locator(".waits").getByRole("button", { name });
      await expect(buttons).toHaveCount(2);
      await expect(buttons.first()).toBeDisabled();
      await expect(buttons.last()).toBeDisabled();
    }

    await red.page.getByLabel("1st d20").fill("15");
    await red.page.getByRole("button", { name: "Enter" }).click();
    await expect(red.page.locator(".log")).toContainText("Red takes the dare: 15, done.");
    // Now it is Blue's to answer, and no engine words were met
    await expect(waits.getByRole("button", { name: "Roll for me" })).toBeEnabled();
    await waits.getByRole("button", { name: "Roll for me" }).click();
    await expect(blue.page.locator(".log")).toContainText(/The dare is done by \d of 2\./);
  });

  test("a param's options are said in words, and the key is what is sent", async () => {
    const dialog = await asking(["Red"]);
    // The GM reads the words the game gives, never prize_small or prize_big
    const prize = dialog.getByLabel("The prize");
    await expect(prize.locator("option")).toHaveText(["A small prize", "A big prize"]);
    await expect(prize.locator("option:checked")).toHaveText("A small prize");
    await expect(dialog).not.toContainText("prize_");
    await prize.selectOption({ label: "A big prize" });
    await send(dialog);
    await red.page.getByRole("button", { name: "Roll for me" }).click();
    // What the ask was given is the key, which the game's own rule read
    await expect(red.page.locator(".log")).toContainText(/Red takes the dare for a big prize: \d+, (done|failed)\./);
  });
});
