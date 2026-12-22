// The Endings tab (see The Endings tab in PAGE.md): a design's endings made
// with forms, their rewards chosen from what the game offers and written as
// the game's procedures, played in a test world, and read back.
const { expect, test } = require("@playwright/test");
const { answered, answerWith, api, asked, firstScreen, showText, signedIn } = require("./helpers");

test.describe("the Endings tab", () => {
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

  /** A design copied from Duel Prizes, open in the workshop. */
  const design = async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Prizes ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Prizes" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  const found = async (name) => {
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    return designs.find((d) => d.name === name);
  };

  /** Leaves nothing for the tests after: the design, and its worlds. */
  const removed = async (name) => {
    const made = await found(name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  const fileOf = async (name, path) => {
    const made = await found(name);
    return (await api(gm, "GET", `/designs/${made.id}`)).body.files[path];
  };

  test("an ending is made with two rewards, played, and gives them", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    // Each ending in its words, one written by hand among them
    await expect(list).toContainText("The crowd is pleased");
    await expect(list).toContainText("2 Fame each, 25 Gold pieces to The prize purse");
    await expect(list).toContainText("A grudge");

    await list.getByRole("button", { name: "New ending" }).click();
    // A neutral example, and Add a reward no wider than the fields
    await expect(form.getByLabel("Name", { exact: true })).toHaveAttribute("placeholder", "e.g. Treasure found");
    expect((await form.getByLabel("Add a reward").boundingBox()).width).toBeLessThan(520);
    await form.getByLabel("Name", { exact: true }).fill("Crowd goes wild");
    await form.getByLabel("Read aloud").fill("The arena shakes.");
    await form.getByLabel("GM's notes").fill("Tell the gate.");
    // Likely, as the form makes it
    const likely = form.getByRole("group", { name: "Likely when" });
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await likely.getByLabel("Condition 1 who").selectOption({ label: "Red" });
    await likely.getByLabel("Condition 1 what").selectOption({ label: "Life" });
    await likely.getByLabel("Condition 1 comparison").selectOption({ label: "is at most" });
    await likely.getByLabel("Condition 1 value").fill("0");

    // Fame, to each character in a seat
    await form.getByLabel("Add a reward").selectOption({ label: "Fame" });
    const fame = form.locator(".ending-reward").nth(0);
    await fame.getByRole("combobox", { name: "Fame", exact: true }).selectOption({ label: "3" });
    await expect(fame.getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("Each character in a seat");
    // Gold, to a new hoard which no seat plays
    await form.getByLabel("Add a reward").selectOption({ label: "Gold" });
    const gold = form.locator(".ending-reward").nth(1);
    await gold.getByLabel("Gold pieces").fill("40");
    // Only the purse fits gold here, so it is chosen
    const goldTo = gold.getByRole("combobox", { name: "To", exact: true });
    await expect(goldTo.locator("option:checked")).toHaveText("The prize purse");
    await goldTo.selectOption({ label: "New..." });
    await gold.getByLabel("Name of the new one").fill("Side purse");
    await gold.getByRole("button", { name: "Make it" }).click();
    await expect(gold.getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("Side purse");

    // The words, written from the rewards
    await form.getByRole("button", { name: "Write it from the rewards" }).click();
    await expect(form.getByLabel("In words")).toHaveValue("3 fame each, 40 gold pieces to Side purse");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toContainText("Saved and checked: no errors.");
    await expect(list).toContainText("3 fame each, 40 gold pieces to Side purse");
    // Remove is a little apart from Play it and Done, at their right
    await list.getByRole("button", { name: "Open Crowd goes wild" }).click();
    const play = await form.getByRole("button", { name: "Play it" }).boundingBox();
    const done = await form.getByRole("button", { name: "Done", exact: true }).boundingBox();
    const remove = await form.getByRole("button", { name: "Remove", exact: true }).boundingBox();
    expect(remove.x - (done.x + done.width)).toBeGreaterThan(40);
    expect(done.x).toBeGreaterThan(play.x);

    // The block, in the design's text: the game's procedures, and the new entity
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain('ending "crowd_goes_wild" {');
    const ending = await fileOf(name, "endings.charmrpg");
    expect(ending).toContain('ending "crowd_goes_wild" {');
    expect(ending).toMatch(/likely\s+= entity.red.LIF <= 0/);
    expect(ending).toContain('effect "award_fame" {');
    expect(ending).toContain("for_each = seated()");
    expect(ending).toContain("amount   = 3");
    expect(ending).toContain('effect "pay_purse" {');
    expect(ending).toContain("to     = entity.side_purse");
    expect(await fileOf(name, "scenario.charmrpg")).toContain('entity "side_purse" {');
    // The one written by hand is as it was
    expect(ending).toContain("likely  = entity.blue.LIF <= 0");

    // Play it makes a test world, and opens the End dialog in it
    await form.getByRole("button", { name: "Play it" }).click();
    await expect(page.getByRole("heading", { name: /^Charming · .+-test-1$/ })).toBeVisible();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "End the scenario" })).toBeVisible();
    const wild = dialog.locator("label.ending").filter({ hasText: "Crowd goes wild" });
    await expect(wild).toContainText("Rewards: 3 fame each, 40 gold pieces to Side purse");
    // The ending played is the one chosen
    await expect(wild.getByRole("radio")).toBeChecked();
    await wild.getByRole("radio").check();
    await dialog.getByRole("button", { name: "End the scenario" }).click();
    await expect(dialog).toBeHidden();
    // The rewards reached the sheets and the purse
    const made = (await found(name)).id;
    const world = (await api(gm, "GET", `/designs/${made}`)).body.worlds.at(-1).world;
    for (const [entity, attribute, value] of [["red", "FAME", "3"], ["blue", "FAME", "3"], ["side_purse", "GOLD", "40"]]) {
      const explained = await api(gm, "GET", `/worlds/${world}/entities/${entity}/explain/${attribute}`);
      expect(JSON.stringify(explained.body), `${entity} ${attribute}`).toContain(value);
    }

    await removed(name);
  });

  test("a reward row the GM tabs or scrolls to in a long ending is above its Play it and Done bar, at 1366x768 and 1920x1080", async () => {
    test.setTimeout(90000);
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Many rewards");
    for (let i = 0; i < 6; i++) {
      await form.getByLabel("Add a reward").selectOption({ label: "Gold" });
    }
    const rewards = form.locator(".ending-reward");
    await expect(rewards).toHaveCount(6);
    // How far up the bar's top is, and how far down the row's bottom
    const clear = async (what, locator) => {
      const bar = await form.locator(".buttons").boundingBox();
      const box = await locator.boundingBox();
      expect(box.y + box.height, what).toBeLessThanOrEqual(bar.y + 0.5);
    };
    for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await page.setViewportSize(size);
      const label = `${size.width}x${size.height}`;
      if (process.env.CHARMING_WEB_RESULTS) {
        await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/ending-bar-${label}.png` });
      }
      for (let i = 0; i < 6; i++) {
        await page.evaluate(() => window.scrollTo(0, 0));
        const field = rewards.nth(i).getByLabel("Gold pieces");
        await field.focus();
        await expect(field).toBeFocused();
        await clear(`${label}: the focused field of reward ${i + 1}`, field);
      }
      await page.evaluate(() => window.scrollTo(0, 0));
      await rewards.nth(5).evaluate((row) => row.scrollIntoView({ block: "end" }));
      await clear(`${label}: the last reward scrolled to the foot`, rewards.nth(5));
      if (process.env.CHARMING_WEB_RESULTS) {
        await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/ending-bar-scrolled-${label}.png` });
      }
    }
    await page.setViewportSize({ width: 1920, height: 1080 });
    await removed(name);
  });

  test("where a character in a seat and one of the scenario's own both fit, the GM chooses who", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Fame for all");
    // One fighter made for the scenario, as the party's treasure is
    await form.getByLabel("Add a reward").selectOption({ label: "Fame" });
    const first = form.locator(".ending-reward").nth(0).getByRole("combobox", { name: "To", exact: true });
    await expect(first.locator("option:checked")).toHaveText("Each character in a seat");
    // Each choice says plainly what it gives: one each, or one for the party
    const gives = form.locator(".ending-reward").nth(0).locator(".ending-gives");
    await expect(gives).toContainText("Each character in a seat is given this fame");
    await expect(gives).toContainText("one each");
    await first.selectOption({ label: "New..." });
    await form.getByLabel("Name of the new one").fill("Ghost");
    await form.getByRole("button", { name: "Make it" }).click();
    await expect(first.locator("option:checked")).toHaveText("Ghost");
    await expect(gives).toContainText("Gives this fame once, to Ghost");
    await expect(gives).toContainText("not one each");
    // A second reward has two fitting, so it asks, and Done will not guess
    await form.getByLabel("Add a reward").selectOption({ label: "Fame" });
    const second = form.locator(".ending-reward").nth(1).getByRole("combobox", { name: "To", exact: true });
    await expect(second.locator("option:checked")).toHaveText("Choose who...");
    await expect(second).toContainText("Each character in a seat");
    await expect(second).toContainText("Ghost");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".en-view .said")).toContainText("Say who Fame is given to");
    await second.selectOption({ label: "Each character in a seat" });
    await expect(second.locator("option:checked")).toHaveText("Each character in a seat");
    await expect(second.locator("option", { hasText: "Choose who..." })).toHaveCount(0);
    await removed(name);
  });

  test("the form keeps its field in hand, and what is typed, as it is drawn again", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    // Each key draws the form again, for its title, and the field is still
    // in hand, with the words typed in the others
    await form.getByLabel("Read aloud").fill("The arena shakes.");
    const field = form.getByLabel("Name", { exact: true });
    await field.focus();
    await field.pressSequentially("Crowd goes wild");
    await expect(field).toBeFocused();
    await expect(field).toHaveValue("Crowd goes wild");
    await expect(form.getByRole("heading", { name: "Crowd goes wild" })).toBeVisible();
    await expect(form.getByLabel("Read aloud")).toHaveValue("The arena shakes.");
    // A reward added, and its value typed, then another: each keeps its own
    await form.getByLabel("Add a reward").selectOption({ label: "Gold" });
    const gold = form.locator(".ending-reward").nth(0);
    await gold.getByLabel("Gold pieces").fill("40");
    await form.getByLabel("Add a reward").selectOption({ label: "Fame" });
    await expect(form.locator(".ending-reward")).toHaveCount(2);
    await expect(gold.getByLabel("Gold pieces")).toHaveValue("40");
    await expect(form.getByLabel("Name", { exact: true })).toHaveValue("Crowd goes wild");
    // Taking the first away leaves the second as it was
    await form.locator(".ending-reward").nth(1).getByRole("combobox", { name: "Fame", exact: true }).selectOption({ label: "3" });
    await gold.getByRole("button", { name: "Remove Gold" }).click();
    await expect(form.locator(".ending-reward")).toHaveCount(1);
    await expect(form.locator(".ending-reward").getByRole("combobox", { name: "Fame", exact: true }).locator("option:checked")).toHaveText("3");
    await removed(name);
  });

  test("an ending opens on its block, changed there, with the form a click away, and Open in the blocks goes to it in Files", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });

    // The first, on its own block alone, with no new block line
    const shownAs = form.getByRole("group", { name: "Show the ending as" });
    await expect(shownAs.getByRole("button", { name: "Blocks" })).toHaveAttribute("aria-pressed", "true");
    const block = form.getByRole("region", { name: "ending crowd_pleased" });
    await expect(block).toBeVisible();
    await expect(form.locator("[data-top]")).toHaveCount(1);
    await expect(form.locator(".blk-new-block")).toHaveCount(0);
    await expect(form.getByRole("button", { name: "Play it" })).toBeVisible();

    // Changed in its block, the file and the list follow
    await block.getByLabel("label of ending crowd_pleased", { exact: true }).fill("The crowd goes wild");
    await block.getByLabel("label of ending crowd_pleased", { exact: true }).press("Tab");
    await expect(list.getByRole("button", { name: "Open The crowd goes wild" })).toBeVisible();
    await expect(form.getByRole("heading", { name: "The crowd goes wild" })).toBeVisible();
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain('"The crowd goes wild"');

    // The form a click away, from the ending as it is now, and back
    await shownAs.getByRole("button", { name: "Form" }).click();
    await expect(form.getByLabel("Name", { exact: true })).toHaveValue("The crowd goes wild");
    await expect(form.locator(".ending-reward")).toHaveCount(2);
    await shownAs.getByRole("button", { name: "Blocks" }).click();
    await expect(block).toBeVisible();
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/endings-blocks.png` });
    }

    // A new one is made by the form's questions
    await list.getByRole("button", { name: "New ending" }).click();
    await expect(form.getByLabel("Name", { exact: true })).toHaveValue("");
    await expect(form.getByRole("group", { name: "Show the ending as" })).toHaveCount(0);

    // Open in the blocks: the Files tab, on its block, marked
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await shownAs.getByRole("button", { name: "Blocks" }).click();
    await form.getByRole("button", { name: "Open grudge in the blocks" }).click();
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("grudge");
    await removed(name);
  });

  test("an ending written by hand is edited, and one the form cannot make keeps its blocks", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });

    // One the form could have made opens in it, a click from its block
    await list.getByRole("button", { name: "Open The crowd is pleased" }).click();
    await form.getByRole("group", { name: "Show the ending as" }).getByRole("button", { name: "Form" }).click();
    await expect(form.getByLabel("Name", { exact: true })).toHaveValue("The crowd is pleased");
    await expect(form.getByLabel("Read aloud")).toHaveValue("The crowd roars.");
    const rewards = form.locator(".ending-reward");
    await expect(rewards).toHaveCount(2);
    await expect(rewards.nth(0).getByRole("combobox", { name: "Fame", exact: true }).locator("option:checked")).toHaveText("2");
    await expect(rewards.nth(0).getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("Each character in a seat");
    await expect(rewards.nth(1).getByLabel("Gold pieces")).toHaveValue("25");
    await expect(rewards.nth(1).getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("The prize purse");
    await expect(form.getByRole("group", { name: "Likely when" })).toContainText("Nothing chosen");
    // Changed, and its note kept as the GM wrote it
    await rewards.nth(1).getByLabel("Gold pieces").fill("30");
    await rewards.nth(0).getByRole("button", { name: "Remove Fame" }).click();
    await expect(rewards).toHaveCount(1);
    await form.getByRole("button", { name: "Write it from the rewards" }).click();
    await expect(form.getByLabel("In words")).toHaveValue("30 gold pieces to the prize purse");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toContainText("Saved and checked");
    // The words of an earlier save may still be there, so the file is read
    // once it holds this one's
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain("amount = 30");
    const edited = await fileOf(name, "endings.charmrpg");
    expect(edited).not.toContain("award_fame");
    expect(edited).toContain("Pay the purse out at the gate.");
    // The comment above it stays
    expect(edited).toContain("# Fame for each fighter, and gold into the purse");

    // One it cannot make says why, with its words alone to change
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await expect(form).toContainText("The form cannot show this ending's rewards");
    // Its likely is shown, and kept
    const likely = form.getByRole("group", { name: "Likely when" });
    await expect(likely.getByLabel("Condition 1 who").locator("option:checked")).toHaveText("Blue");
    await expect(likely.getByLabel("Condition 1 comparison").locator("option:checked")).toHaveText("is at most");
    await expect(form.locator(".ending-reward")).toHaveCount(0);
    await expect(form.getByRole("button", { name: "Write it from the rewards" })).toHaveCount(0);
    await form.getByLabel("In words").fill("Fame for Red, if Red stands, and a rematch");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    // "Saved" is still on the page from the save before, so it is the file
    // which says this one has reached the server
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain("a rematch");
    const grudge = await fileOf(name, "endings.charmrpg");
    expect(grudge).toMatch(/when\s+= entity.red.LIF > 0/);
    expect(grudge).toMatch(/likely\s+= entity.blue.LIF <= 0/);

    // Open in the blocks goes to its place in the file
    await form.getByRole("button", { name: "Open in the blocks" }).click();
    // In the blocks, as the file opens on them, not the text
    await expect(page.locator(".ws-panes")).toHaveAttribute("data-view", "blocks-maps");
    await expect(page.locator(".ws-file-bar")).toContainText("endings.charmrpg");

    await removed(name);
  });

  test("an ending is removed, asking first if a rule ends the scenario with it", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "Open A grudge" }).click();
    // Asked first, in the page's dialog, and Cancel keeps it
    await answerWith(page, "no");
    await form.getByRole("button", { name: "Remove", exact: true }).click();
    await expect.poll(async () => (await asked(page)).at(-1)?.title).toBe("Remove A grudge?");
    expect((await asked(page)).at(-1).text).toContain("Undo brings it back");
    await expect(page.locator("#ask-dialog")).toBeHidden();
    await expect(list).toContainText("A grudge");
    await answerWith(page, "yes");
    const kept = await fileOf(name, "endings.charmrpg");
    await form.getByRole("button", { name: "Remove", exact: true }).click();
    await expect(list).not.toContainText("A grudge");
    // Undo brings it back, as it was
    await page.getByRole("button", { name: "Undo removing A grudge" }).click();
    await expect(list).toContainText("A grudge");
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toBe(kept);
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await form.getByRole("button", { name: "Remove", exact: true }).click();
    await expect(list).not.toContainText("A grudge");
    // Said by its label, not its id
    await expect(page.getByText("Removed A grudge.")).toBeVisible();
    await expect(page.getByText("Removed grudge.")).toHaveCount(0);
    await expect(list).toContainText("The crowd is pleased");
    await expect.poll(() => fileOf(name, "endings.charmrpg")).not.toContain('ending "grudge"');

    // A rule which ends the scenario with one: asked first, and accepted
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "scenario.charmrpg" }).click();
    await showText(page);
    const text = page.locator(".ws-text");
    await text.fill(`${await text.inputValue()}
rule "wrap_up" {
  on = round_passes

  effect "end_scenario" {
    ending = ending.crowd_pleased
  }
}
`);
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    await list.getByRole("button", { name: "Open The crowd is pleased" }).click();
    // Asked in the page's own dialog, saying which rule, and Cancel keeps it
    await answerWith(page, "no");
    await form.getByRole("button", { name: "Remove", exact: true }).click();
    await expect.poll(async () => (await asked(page)).at(-1)?.title).toBe("Remove The crowd is pleased?");
    expect((await asked(page)).at(-1).text).toContain("A rule ends the scenario with The crowd is pleased, in scenario.charmrpg.");
    await expect(page.locator("#ask-dialog")).toBeHidden();
    await answerWith(page, "yes");
    await expect(list).toContainText("The crowd is pleased");
    await form.getByRole("button", { name: "Remove", exact: true }).click();
    await answered(page, "Remove it anyway");
    await expect(list).not.toContainText("The crowd is pleased");

    await removed(name);
  });
});
