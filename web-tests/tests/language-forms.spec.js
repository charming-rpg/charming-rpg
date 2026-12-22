const { expect, test } = require("@playwright/test");
const { answerWith, api, choose, enter, gmTab, play, signedIn, table } = require("./helpers");

// What a game says of its commands, inputs and actions, which the page uses:
// `fight` on a command, `option_ask` on an input, `housekeeping` on an action
// (see Commands in docs/dsl/commands.md, Several inputs in docs/dsl/actions.md and Actions in docs/dsl/actions.md). `duel` has a
// Surrender command for a monster in a fight, a question before a Taunt on an
// angry one, and a Tidy pack which is housekeeping.
test.describe("what a game says of its commands, inputs and actions", () => {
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

  /** The page's questions left for the test to answer, from here (a page
   * loaded again answers them itself). */
  const hold = (person) => answerWith(person.page, "hold");

  async function entityId(id, name) {
    return (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === name).id;
  }

  async function startFight(id) {
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(gm.page.locator(".turns-panel ol.order > li").first()).toBeVisible();
  }

  test("a command for a fight is offered on a creature in it, on its line, its card and as the fight ends, and runs", async () => {
    const id = await table(gm, "duel_night", [player]);
    // It is for a fight, so the game says so, and lists it alone with whom it is for
    const before = await api(gm, "GET", `/worlds/${id}/commands?fight=true`);
    expect(before.body.commands.map((c) => [c.command, c.fight])).toEqual([["surrender", true]]);
    expect(before.body.fits).toEqual({ surrender: [] });
    await startFight(id);
    await hold(gm);
    const ogre = await entityId(id, "Ogre");
    expect((await api(gm, "GET", `/worlds/${id}/commands?fight=true`)).body.fits.surrender).toEqual([ogre]);
    const { page } = gm;
    // On the creature's line in the Turns tab, and on no other's
    const order = page.locator(".turns-panel ol.order");
    await expect(order.getByRole("button", { name: "Surrender, Ogre" })).toBeVisible();
    await expect(order.getByRole("button", { name: /^Surrender,/ })).toHaveCount(1);
    // On its card, where it is chosen
    await choose(gm, "Ogre");
    const chosen = page.locator(".chosen-commands");
    await expect(chosen.getByRole("button", { name: "Surrender, Ogre" })).toBeVisible();
    // As the encounter ends, for each creature still standing
    await gmTab(gm, "Turns");
    await page.getByRole("button", { name: "End encounter" }).click();
    const ask = page.locator("#ask-dialog");
    await expect(ask).toContainText("End the encounter?");
    await expect(ask.getByRole("button", { name: "Surrender, Ogre" })).toBeVisible();
    // It runs from there, and the question goes, as the Ogre is out
    await ask.getByRole("button", { name: "Surrender, Ogre" }).click();
    const dialog = page.getByRole("dialog", { name: /Surrender: Ogre/ });
    await dialog.getByRole("button", { name: "Surrender", exact: true }).click();
    // None left standing, the question is asked again and the fight ends, as
    // the GM meant when they pressed End encounter, and what it calls for is offered
    await expect(page.getByRole("dialog")).toContainText("The encounter has ended");
    await page.keyboard.press("Escape");
    await expect(page.getByRole("button", { name: "Start encounter" })).toBeVisible();
    await gmTab(gm, "Log");
    await expect(page.locator(".log")).toContainText("Ogre surrenders, and is out of the fight.");
  });

  test("a command for a fight is run from the creature's line", async () => {
    const id = await table(gm, "duel_night", [player]);
    await startFight(id);
    const { page } = gm;
    await page.locator(".turns-panel ol.order").getByRole("button", { name: "Surrender, Ogre" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Surrender", exact: true }).click();
    await expect(page.locator(".turns-panel ol.order .slot-name", { hasText: "Ogre" })).toHaveCount(0);
    await gmTab(gm, "Log");
    await expect(page.locator(".log")).toContainText("Ogre surrenders, and is out of the fight.");
  });

  test("a question before an option is asked, and Cancel takes nothing", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await hold(player);
    const { page } = player;
    const ogre = await entityId(id, "Ogre");
    const taunt = page.locator(".actions").getByRole("button", { name: /Taunt Ogre/ });
    // None while the Ogre is calm
    await taunt.click();
    await expect(page.locator(".log")).toContainText("Red taunts Ogre.");
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: ogre, attribute: "FURY", value: { kind: "number", value: "2" } });
    await expect(taunt.locator(".option-note")).toHaveText("Angry");
    const before = await page.locator(".log p").count();
    await taunt.click();
    const asked = page.locator("#ask-dialog");
    await expect(asked).toContainText("Ogre is already angry. Taunt anyway?");
    // Cancel takes nothing
    await asked.getByRole("button", { name: "Cancel" }).click();
    await expect(asked).not.toBeVisible();
    expect(await page.locator(".log p").count()).toBe(before);
    // Yes takes it
    await taunt.click();
    await asked.getByRole("button", { name: "Yes" }).click();
    await expect(page.locator(".log p")).toHaveCount(before + 1);
    await expect(page.locator(".log p").last()).toContainText("Red taunts Ogre.");
  });

  test("a question is asked of the GM acting for a player too", async () => {
    const id = await table(gm, "duel_night", [player]);
    const ogre = await entityId(id, "Ogre");
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: ogre, attribute: "FURY", value: { kind: "number", value: "2" } });
    await enter(gm, id);
    await hold(gm);
    await choose(gm, "Red");
    const taunt = gm.page.locator(".detail").getByRole("button", { name: /Taunt Ogre/ });
    await taunt.click();
    const asked = gm.page.locator("#ask-dialog");
    await expect(asked).toContainText("Ogre is already angry. Taunt anyway?");
    await asked.getByRole("button", { name: "Cancel" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).not.toContainText("Red taunts Ogre.");
    await choose(gm, "Red");
    await taunt.click();
    await asked.getByRole("button", { name: "Yes" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red taunts Ogre.");
  });

  test("housekeeping is in the list out of a fight, and folded out of it in one", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const red = await entityId(id, "Red");
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: red, attribute: "TIDYING", value: { kind: "bool", value: true } });
    const { page } = player;
    const actions = page.locator("section.actions");
    // Out of a fight it is an action like any
    await expect(actions.getByRole("button", { name: "Tidy pack" })).toBeVisible();
    await expect(actions.locator("details.housekeeping")).toHaveCount(0);
    // In one it is folded, under Other
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    const fold = actions.locator("details.cost-group.other details.housekeeping");
    await expect(fold).toHaveCount(1);
    await expect(fold.locator(":scope > summary")).toHaveText("Housekeeping, for out of a fight (1)");
    await expect(actions.getByRole("button", { name: "Tidy pack" })).toBeHidden();
    // Still there to take, though it is not Red's turn
    await actions.locator("details.cost-group.other > summary").click();
    await fold.locator(":scope > summary").click();
    await expect(actions.getByRole("button", { name: "Tidy pack" })).toBeEnabled();
  });

  test("the GM's To hand lists housekeeping after the rest, though the game's files come first", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    // Blue is up, so what is open to Blue is what is to hand
    const blue = await entityId(id, "Blue");
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: blue, attribute: "TIDYING", value: { kind: "bool", value: true } });
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gm.page.locator(".turns-panel ol.order button.slot-name", { hasText: "Blue" }).click();
    const acts = gm.page.locator(".to-hand-acts button");
    await expect(acts.first()).toBeVisible();
    const names = (await acts.allInnerTexts()).map((n) => n.trim());
    // Tidy pack is declared before the swing, yet comes after it
    expect(names).toContain("Tidy pack");
    expect(names.at(-1)).toBe("Tidy pack");
  });

  test("one the game says stands by is listed in Start's who takes part, and not ticked", async () => {
    const id = await table(gm, "duel_night", [player]);
    const ogre = await entityId(id, "Ogre");
    const ticks = async () => {
      await enter(gm, id);
      await gmTab(gm, "Turns");
      await gm.page.getByRole("button", { name: "Start encounter" }).click();
      const dialog = gm.page.getByRole("dialog");
      return { dialog, ogre: dialog.getByRole("checkbox", { name: "Ogre" }), red: dialog.getByRole("checkbox", { name: "Red" }) };
    };
    // Ticked as any other, with no word from the game
    let boxes = await ticks();
    await expect(boxes.ogre).toBeChecked();
    await boxes.dialog.getByRole("button", { name: "Close" }).click();
    // Standing by, it is there to tick and not ticked, and a fight started so has the rest
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: ogre, attribute: "BYSTANDING", value: { kind: "bool", value: true } });
    boxes = await ticks();
    await expect(boxes.ogre).not.toBeChecked();
    await expect(boxes.red).toBeChecked();
    await boxes.dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".turns-panel ol.order .slot-name", { hasText: "Ogre" })).toHaveCount(0);
    await expect(gm.page.locator(".turns-panel ol.order .slot-name", { hasText: "Red" })).toHaveCount(1);
  });
});
