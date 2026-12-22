const { expect, test } = require("@playwright/test");
const { enter, gmTab, play, signedIn, table } = require("./helpers");

// The GM's own asks (see The GM's own asks in docs/engine/gm.md): from the Dice tab,
// the GM asks a player for a die, any the game rolls, or a roll on a random
// table, with a reason, and the player rolls it as they answer any ask.
test.describe("the GM's own asks", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.beforeEach(async () => {
    // Duel Fortune has Madame Zora's fortune deck, for a card drawn
    id = await table(gm, test.info().title.includes("card") ? "duel_fortune" : "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Dice");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const REASON = "Fate: how does the ferryman take you?";
  const playerLog = () => player.page.locator(".log");

  /** The GM ticks Red in the dialog the ask opened, gives the reason, and
   *  who sees, and asks. */
  async function askRed(seen = "Everyone") {
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("checkbox", { name: "Red" }).check();
    await dialog.getByLabel("Reason").fill(REASON);
    await dialog.getByLabel("Who sees what comes of it").selectOption({ label: seen });
    await dialog.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(dialog).toBeHidden();
  }

  test("a die from the pool, which the player rolls with the computer", async () => {
    await gm.page.locator(".dice-panel input[aria-label='Dice']").fill("1d12");
    await gm.page.getByRole("button", { name: "Ask a player to roll the pool" }).click();
    await expect(gm.page.getByRole("dialog", { name: "Ask for 1d12" })).toBeVisible();
    await askRed();

    // The GM sees it waiting; the player reads the reason, and what to roll
    await expect(gm.page.getByText(`Red: ${REASON} (Roll 1d12)`, { exact: true })).toBeVisible();
    await expect(player.page.getByText(`Asked: ${REASON} (Roll 1d12)`)).toBeVisible();
    await player.page.getByRole("button", { name: "Roll for me" }).click();
    await expect(playerLog()).toContainText(/Red rolls 1d12: ([1-9]|1[0-2])\./);
    await expect(player.page.getByText(`Asked: ${REASON}`)).toBeHidden();

    // The GM reads who rolled lately, newest first, without the Timeline:
    // who, what, what it came to, when, and why
    const total = (await playerLog().textContent()).match(/Red rolls 1d12: (\d+)\./)[1];
    const lately = gm.page.locator(".dice-panel .asked-lately li");
    await expect(lately).toHaveCount(1);
    await expect(lately.first()).toContainText(`Red · 1d12: ${total}`);
    await expect(lately.first()).toContainText(REASON);
    await expect(lately.first().locator("time")).toHaveText(/^\d{1,2}:\d{2}/);
  });

  test("a roll on a table, seen by the player and the GM, and their own die", async () => {
    await gm.page.getByRole("button", { name: "Ask a player to roll on What the crowd shouts" }).click();
    await expect(gm.page.getByRole("dialog", { name: "Ask for a roll on What the crowd shouts" })).toBeVisible();
    await askRed("The player and me");
    await expect(player.page.getByText(`Asked: ${REASON} (Roll on What the crowd shouts)`)).toBeVisible();

    // Their own die, entered: the row is chosen by it
    await player.page.getByRole("button", { name: "I'll roll" }).click();
    await player.page.getByRole("spinbutton", { name: "1st d6" }).fill("6");
    await player.page.getByRole("button", { name: "Enter" }).click();
    await expect(playerLog()).toContainText("Red rolls on What the crowd shouts: 6. Encore!");
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red rolls on What the crowd shouts: 6. Encore!");
    // Its row, and who saw it, in who rolled lately
    await gmTab(gm, "Dice");
    await expect(gm.page.locator(".dice-panel .asked-lately li").first()).toContainText("Red · What the crowd shouts: 6: Encore! (the player and you)");
  });

  test("a card, which the player draws and sees with its picture and words", async () => {
    await gm.page.getByRole("button", { name: "Ask a player to draw from Madame Zora's fortune deck" }).click();
    await expect(gm.page.getByRole("dialog", { name: "Ask for a card from Madame Zora's fortune deck" })).toBeVisible();
    await askRed();
    await expect(player.page.getByText(`Asked: ${REASON} (Draw a card from Madame Zora's fortune deck)`)).toBeVisible();
    // No die of their own to throw: one button
    await expect(player.page.getByRole("button", { name: "I'll roll" })).toHaveCount(0);
    await player.page.getByRole("button", { name: "Draw a card" }).click();

    // The top card, shown with its picture and words, and in the Log
    const shown = player.page.getByRole("dialog", { name: "Red drew The Tower" });
    await expect(shown).toBeVisible();
    await expect(shown).toContainText("What stands will fall.");
    const picture = shown.locator("figure.drawn-card img");
    await expect(picture).toHaveAttribute("src", "art/duel/the_tower.webp");
    await expect.poll(() => picture.evaluate((img) => img.complete && img.naturalWidth > 0)).toBe(true);
    await expect(playerLog()).toContainText("Red draws The Tower from Madame Zora's fortune deck.");

    // The GM reads the card, small, in who drew lately, and the deck counts it
    const lately = gm.page.locator(".dice-panel .asked-lately li").first();
    await expect(lately).toContainText("Red · Madame Zora's fortune deck: The Tower");
    await expect(lately.locator("figure.drawn-card.small img")).toHaveAttribute("src", "art/duel/the_tower.webp");
    await expect(gm.page.locator(".dice-panel .deck-ask")).toContainText("1 card, 1 discarded");
  });
});
