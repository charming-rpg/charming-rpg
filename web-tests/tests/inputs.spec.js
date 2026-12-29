const { expect, test } = require("@playwright/test");
const { api, play, signedIn, table } = require("./helpers");

// Several inputs on an action (see Several inputs in docs/dsl/actions.md): a player chooses one or two
// to cheer for, then how loudly, each asked in turn in a dialog.
test.describe("inputs", () => {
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

  test("each input is asked for in turn, and enough must be chosen", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;

    await page.getByRole("button", { name: /^Cheer$/ }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Who for?");
    const choose = dialog.getByRole("button", { name: "Choose" });
    // Nothing ticked is too few.
    await expect(dialog).toContainText("0 of 1 to 2 chosen");
    await expect(choose).toBeDisabled();
    // Each option with the game's note beside it, and the rest without
    await expect(dialog.locator("label.choice", { hasText: "Red" }).locator(".option-note")).toHaveText("You");
    await expect(dialog.locator("label.choice", { hasText: "Blue" }).locator(".option-note")).toHaveCount(0);
    await dialog.getByRole("checkbox", { name: "Red" }).check();
    await dialog.getByRole("checkbox", { name: "Blue" }).check();
    await expect(dialog).toContainText("2 of 1 to 2 chosen");
    await choose.click();

    // The next input, with what was chosen kept.
    await expect(dialog).toContainText("How loud?");
    await dialog.getByRole("button", { name: "loudly" }).click();
    await expect(dialog).not.toBeVisible();
    await expect(page.locator(".log")).toContainText("Red cheer Red and Blue, loudly!");
  });

  // Where the least and the most are the same, one number says it, as the
  // picker of a longer list says it
  test("how many are wanted is one number where the least is the most", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const said = (options, asked) => player.page.evaluate(async ([options, asked]) => {
      const { inputStep } = await import("./actions.js");
      const next = { label: "Which?", options: Array.from({ length: options }, (_, i) => ({ label: `Option ${i + 1}`, input: i })), ...asked };
      const host = document.createElement("div");
      host.append(...inputStep(next, null, () => {}).filter(Boolean));
      return host.querySelector(".list-label, .picker-picked").textContent;
    }, [options, asked]);
    // Eight are boxes to tick, and nine a picker
    for (const options of [8, 9]) {
      expect(await said(options, { min: 1, max: 1 })).toBe("0 of 1 chosen");
      expect(await said(options, { max: 1 })).toBe("0 of 1 chosen");
      expect(await said(options, { count: 2 })).toBe("0 of 2 chosen");
      expect(await said(options, { min: 0, max: 1 })).toBe("0 of 0 to 1 chosen");
      expect(await said(options, { min: 2 })).toBe("0 of at least 2 chosen");
    }
  });

  // An action listed for each option of its first input carries the
  // option's note, e.g. a target which is no foe (see Several inputs in docs/dsl/actions.md)
  test("an action listed for a target says the target's note", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    const taunt = page.locator(".actions").getByRole("button", { name: /Taunt Ogre/ });
    await expect(taunt).toBeVisible();
    await expect(taunt.locator(".option-note")).toHaveCount(0);
    const ogre = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Ogre").id;
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: ogre, attribute: "FURY", value: { kind: "number", value: "2" } });
    await expect(taunt.locator(".option-note")).toHaveText("Angry");
    await expect(taunt).toHaveAccessibleName(/Taunt Ogre Angry/);
  });

  test("a choice can be cancelled, and nothing is taken", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;

    await page.getByRole("button", { name: /^Cheer$/ }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("checkbox", { name: "Blue" }).check();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog).not.toBeVisible();
    await expect(page.locator(".log")).not.toContainText("cheer");
  });

  // A choice in a reaction (see A choice in a reaction in docs/engine/rolls.md): a yes asks how, and the answer
  // carries it
  test("a reaction asks for its choice as it is answered yes", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    await api(gm, "POST", `/worlds/${id}/edits`, {
      kind: "set",
      entity: red,
      attribute: "FLOURISHES",
      value: { kind: "bool", value: true },
    });

    await page.getByRole("button", { name: /Swing/ }).click();
    await page.getByRole("button", { name: "Yes", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("How?");
    // Looked at where it opens, so a key chooses
    await expect(dialog.getByRole("button", { name: "with a bow" })).toBeFocused();
    await dialog.getByRole("button", { name: "with a wink" }).click();
    await expect(dialog).not.toBeVisible();
    await expect(page.locator(".log")).toContainText("Red flourishes with a wink.");
    await expect(page.locator(".said.error")).toHaveCount(0);
  });
});
