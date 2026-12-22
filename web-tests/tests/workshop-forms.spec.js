// The Party and the triggers' forms, played through: a GM building a scenario
// leaves them as little as may be (see For a design in docs/page/making-a-character.md, and Triggers
// for the GM).
const { expect, test } = require("@playwright/test");
const { answered, firstScreen, signedIn } = require("./helpers");

test.describe("the workshop's forms", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** A design of Duel's, opened on its Party tab. */
  const duelDesign = async (label, from = "A copy of Duel Night") => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `${label} ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: from });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  const removeDesign = async () => {
    const page = gm.page;
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  };

  test("an open seat is added in the Party, for a player to make at the table", async () => {
    // See An open seat in For a design in docs/page/making-a-character.md
    await duelDesign("Seat");
    const page = gm.page;
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    await expect(party.locator(".ws-party-member").first()).toBeVisible();
    await expect(party.getByText("No characters yet.")).toHaveCount(0);
    const before = await party.locator(".ws-party-member").count();
    await party.getByRole("button", { name: "Add an open seat" }).click();
    const name = party.getByLabel("Name of the seat");
    await expect(name).toBeFocused();
    // A seat needs a name
    await party.getByRole("button", { name: "Add", exact: true }).click();
    await expect(party.getByLabel("Name of the seat")).toBeVisible();
    await name.fill("Novice");
    // Duel's character maker says which attribute is a level, so the seat is
    // asked for one, in the range the game gives it, starting at its least,
    // 0, not the default a made character has, 1 (see `level` in Choice
    // processes in docs/dsl/choice-processes.md)
    const level = party.getByLabel("Level of the seat");
    await expect(level).toHaveValue("0");
    await expect(level).toHaveAttribute("min", "0");
    await expect(level).toHaveAttribute("max", "20");
    await level.fill("21");
    await party.getByRole("button", { name: "Add", exact: true }).click();
    expect(await level.evaluate((e) => e.validity.rangeOverflow)).toBe(true);
    await expect(party.locator(".ws-party-member")).toHaveCount(before);
    await level.fill("0");
    await party.getByRole("button", { name: "Add", exact: true }).click();
    await expect(party.getByText("Novice is an open seat")).toBeVisible();
    await expect(party.locator(".ws-party-member")).toHaveCount(before + 1);
    const novice = party.locator(".ws-party-member").filter({ hasText: "Novice" });
    await expect(novice).toContainText("An open seat: a player makes this character at the table");
    // Nothing of the character maker for it: there is no character yet
    await expect(novice.getByRole("button", { name: /Edit Novice/ })).toHaveCount(0);
    await expect(novice.getByRole("button", { name: "Open Novice in the blocks" })).toBeVisible();
    // In the text, as a fifth edition scenario's Novice is, and in the scenario's players
    await novice.getByRole("button", { name: "Open Novice in the blocks" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).toHaveValue(/# An open seat: a player makes this character at the table\nentity "novice" \{\n  type = \w+\n  name = "Novice"\n[^}]*  LEVEL = 0\n\}/);
    await removeDesign();
  });

  test("an item is given with the values its type lets a GM set", async () => {
    // See Given by the GM, in For a design in docs/page/making-a-character.md
    const name = await duelDesign("Values");
    const page = gm.page;
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    await party.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Vale");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    const given = party.locator(".ws-party-member").filter({ hasText: "Vale" }).locator(".ws-party-given");

    await given.getByRole("button", { name: "Give Vale an item" }).click();
    // Nothing to set until an item is chosen, and an item of a type with
    // nothing to set offers nothing
    await expect(given.locator(".ws-party-values")).toBeHidden();
    await given.getByRole("searchbox", { name: "Find an item" }).fill("lucky");
    await given.getByRole("group", { name: "Items" }).getByRole("button", { name: "Lucky charm", exact: true }).click();
    const values = given.locator(".ws-party-values");
    await expect(values).toBeVisible();
    await expect(values.locator("legend")).toHaveText("Set as Lucky charm is given");
    await values.getByLabel("Bound").selectOption({ label: "Yes" });
    await values.getByLabel("Worth (gp)").fill("7");
    await given.getByRole("button", { name: "Give", exact: true }).click();
    await expect(party.getByText(/Vale holds Lucky charm/)).toBeVisible();
    await expect(given).toContainText(/Lucky charm, in .* \(.*Bound Yes.*Worth \(gp\) 7.*\)/);

    // Written in the item's block, so the world has it so
    await party.getByRole("button", { name: "Open Vale in the blocks" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).toHaveValue(/entity "vale_lucky_charm" \{[^}]*BOUND\s*= true[^}]*WORTH\s*= 7/);

    // Taken back and given again with nothing set, it has nothing written
    await page.getByRole("button", { name: "Party", exact: true }).click();
    await given.getByRole("button", { name: "Take back Lucky charm from Vale" }).click();
    await expect(party.getByText("Lucky charm is taken back from Vale.")).toBeVisible();
    await given.getByRole("button", { name: "Give Vale an item" }).click();
    await given.getByRole("searchbox", { name: "Find an item" }).fill("lucky");
    await given.getByRole("group", { name: "Items" }).getByRole("button", { name: "Lucky charm", exact: true }).click();
    await given.getByRole("button", { name: "Give", exact: true }).click();
    await expect(party.getByText(/Vale holds Lucky charm/)).toBeVisible();
    await expect(given).not.toContainText("Bound");
    await party.getByRole("button", { name: "Open Vale in the blocks" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).toHaveValue(/entity "vale_lucky_charm" \{[^}]*\n\}/);
    await expect(page.getByLabel("Text of party.charmrpg")).not.toHaveValue(/BOUND|WORTH/);
    await removeDesign();
  });

  test("a character is taught an ability its game lets it have, and it is taken away again", async () => {
    // See Given by the GM, in For a design in docs/page/making-a-character.md
    const name = await duelDesign("Teach");
    const page = gm.page;
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    await party.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Vale");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    const given = party.locator(".ws-party-member").filter({ hasText: "Vale" }).locator(".ws-party-given");

    await given.getByRole("button", { name: "Teach Vale an ability" }).click();
    // The game's abilities of a fighter, and not what is no ability, a school
    // or a charm
    const rows = given.getByRole("group", { name: "Abilities" });
    await expect(rows.getByRole("button", { name: "Feint", exact: true })).toBeVisible();
    await expect(rows.getByRole("button", { name: "The Blade", exact: true })).toHaveCount(0);
    await expect(rows.getByRole("button", { name: "Lucky charm", exact: true })).toHaveCount(0);
    // Nothing chosen, nothing taught
    await given.getByRole("button", { name: "Teach", exact: true }).click();
    await expect(given.getByRole("alert")).toHaveText("Choose an ability from the list.");
    await rows.getByRole("button", { name: "Feint", exact: true }).click();
    await given.getByRole("button", { name: "Teach", exact: true }).click();
    await expect(party.getByText("Vale is taught Feint.")).toBeVisible();
    await expect(given).toContainText("Feint, taught");
    await party.getByRole("button", { name: "Open Vale in the blocks" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).toHaveValue(/entity "vale" \{[^}]*abilities\s*= \[feint\]/);

    // What is taught is not offered again, and is taken away
    await page.getByRole("button", { name: "Party", exact: true }).click();
    await given.getByRole("button", { name: "Teach Vale an ability" }).click();
    await expect(given.getByRole("group", { name: "Abilities" }).getByRole("button", { name: "Feint", exact: true })).toHaveCount(0);
    await given.getByRole("button", { name: "Cancel" }).click();
    await given.getByRole("button", { name: "Take Feint away from Vale" }).click();
    await expect(party.getByText("Feint is taken away from Vale.")).toBeVisible();
    await expect(given).toContainText("Nothing yet.");

    // A kind with some only ready asks how it is known: ready as far as the
    // kind allows, or learnt and not ready, as `learn` leaves one in play
    await given.getByRole("button", { name: "Teach Vale an ability" }).click();
    const how = given.getByRole("group", { name: "How it is known" });
    await expect(how).toBeHidden();
    await rows.getByRole("button", { name: "Feint", exact: true }).click();
    await expect(how).toBeHidden();
    await given.getByRole("button", { name: "Change abilities" }).click();
    await rows.getByRole("button", { name: "High ward", exact: true }).click();
    await expect(how).toBeVisible();
    await expect(how.getByLabel("Ready as far as its kind allows")).toBeChecked();
    await how.getByLabel("Learnt, not ready until it is prepared").check();
    await given.getByRole("button", { name: "Teach", exact: true }).click();
    await expect(party.getByText("Vale is taught High ward, learnt and not ready.")).toBeVisible();
    await expect(given).toContainText("High ward, taught, not ready");
    await party.getByRole("button", { name: "Open Vale in the blocks" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).toHaveValue(/entity "vale" \{[^}]*abilities_learnt\s*= \[high_ward\]/);
    await page.getByRole("button", { name: "Party", exact: true }).click();
    await given.getByRole("button", { name: "Take High ward away from Vale" }).click();
    await expect(given).toContainText("Nothing yet.");
    await removeDesign();
  });

  test("where a character starts is chosen on the map's picture", async () => {
    // See Where the party starts in For a design in docs/page/making-a-character.md
    await duelDesign("Starts", "A copy of Duel Traps");
    const page = gm.page;
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    const red = party.locator(".ws-party-member").filter({ hasText: "Red" });
    await expect(red).toContainText("Starts on Trap Pit, at 1, 1");
    // Blue has no place written, and can be given one
    await expect(party.locator(".ws-party-member").filter({ hasText: "Blue" })).not.toContainText("Starts on");

    await red.getByRole("button", { name: "Choose where Red starts" }).click();
    const form = red.locator(".ws-party-starts");
    await expect(form.getByLabel("Starts on")).toHaveValue("pit");
    await expect(form.getByLabel("Column")).toHaveValue("1");
    await expect(form.locator(".st-map .rc-picked")).toHaveCount(1);
    // The picture is drawn whole, in the window, as it is at two sizes
    for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await page.setViewportSize(size);
      const box = await form.locator(".st-map").boundingBox();
      expect(box.width, `its width at ${size.width}`).toBeGreaterThan(200);
      expect(box.x + box.width, `its right edge at ${size.width}`).toBeLessThanOrEqual(size.width);
    }
    // Another map, and a cell clicked on it
    await form.getByLabel("Starts on").selectOption({ label: "The Cellar" });
    await expect(form.locator(".st-map .rc-picked")).toHaveCount(0);
    await form.locator('.st-map [data-cell="3,4"]').click({ force: true });
    await expect(form.getByLabel("Column")).toHaveValue("3");
    await expect(form.getByLabel("Row")).toHaveValue("4");
    await expect(form.locator(".st-map .rc-picked")).toHaveCount(1);
    await form.getByRole("button", { name: "Set", exact: true }).click();
    await expect(party.getByText("Red starts on The Cellar, at 3, 4.")).toBeVisible();
    await expect(red).toContainText("Starts on The Cellar, at 3, 4");

    // In the text, as written
    await red.getByRole("button", { name: "Open Red in the blocks" }).click();
    await expect(page.getByLabel("Text of scenario.charmrpg")).toHaveValue(/entity "red" \{[^}]*location\s*= cellar\s+at\s*= point\(3, 4\)/);

    // Blue is given a cell by its column and row, with no cell chosen first
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const blue = party.locator(".ws-party-member").filter({ hasText: "Blue" });
    await blue.getByRole("button", { name: "Choose where Blue starts" }).click();
    const set = blue.locator(".ws-party-starts");
    await set.getByRole("button", { name: "Set", exact: true }).click();
    await expect(set.getByRole("alert")).toHaveText("Click a cell on the map, or type its column and row.");
    await set.getByLabel("Column").fill("2");
    await set.getByLabel("Row").fill("5");
    await expect(set.locator(".st-map .rc-picked")).toHaveCount(1);
    await set.getByRole("button", { name: "Set", exact: true }).click();
    await expect(blue).toContainText("Starts on Trap Pit, at 2, 5");
    await removeDesign();
  });
});
