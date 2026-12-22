// The Endings tab's Likely when, chosen from what the game offers and never
// written, an expression which cannot be read said beside its field, and an
// item reward chosen by name, or made there, with the rewards in a row (see
// The Endings tab in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("the Endings tab's choices", () => {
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

  /** A design copied from Duel Prizes, open in its Endings tab. */
  const design = async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Choices ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Prizes" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    return name;
  };

  const fileOf = async (name, path) => {
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    return (await api(gm, "GET", `/designs/${made.id}`)).body.files[path];
  };

  const removed = async (name) => {
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  test("Back to the design from a test world opens the Endings tab it was played from", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(/-test-\d+$/);
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByRole("button", { name: "Endings", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByRole("region", { name: "Endings", exact: true })).toBeVisible();
    await removed(name);
  });

  test("Back to the design from a test world opens the file which was open, not scenario.charmrpg", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open endings.charmrpg" }).click();
    await expect(page.getByRole("button", { name: "Open endings.charmrpg" })).toHaveAttribute("aria-current", "true");
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(/-test-\d+$/);
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByRole("button", { name: "Open endings.charmrpg" })).toHaveAttribute("aria-current", "true");
    await removed(name);
  });

  test("Likely when offers the seats first, the game's labelled words, and narrows as it is typed", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Offers");
    const likely = form.getByRole("group", { name: "Likely when" });
    await likely.getByRole("button", { name: "Add a condition" }).click();
    const texts = (select) => select.locator("option").allTextContents();
    const who = likely.getByLabel("Condition 1 who");
    const what = likely.getByLabel("Condition 1 what");
    // The seats come first, and each of the scenario's own after them
    expect((await texts(who)).slice(0, 2)).toEqual(["Every character in a seat", "Any character in a seat"]);
    await who.selectOption({ label: "Red" });
    // What the game labels, in its words, and not the program's own keys
    // Nothing is chosen until the GM chooses
    await expect(what.locator("option:checked")).toHaveText("Choose what is said");
    const all = (await texts(what)).filter((t) => t !== "Choose what is said");
    expect(all[0]).toBe("Life");
    expect(all.length).toBeGreaterThan(8);
    expect(all.filter((t) => t === t.toLowerCase() && !/^(has|does not have|is) /.test(t))).toEqual([]);
    expect(new Set(all).size).toBe(all.length);
    // A box to type in narrows what, and keeps the one chosen
    const filter = likely.getByLabel("Filter what, condition 1");
    await what.selectOption({ label: "Life" });
    await filter.fill("guar");
    await expect.poll(() => texts(what)).toEqual(["Life", "has Guarded", "does not have Guarded"]);
    await filter.fill("");
    await expect.poll(async () => (await texts(what)).length).toBe(all.length);
    // And who, once there are many
    const filterWho = likely.getByLabel("Filter who, condition 1");
    await expect(filterWho).toHaveCount((await texts(who)).length > 8 ? 1 : 0);
    await removed(name);
  });

  test("Likely when is chosen in sentences, written as the expression, and read back", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Both down");
    const likely = form.getByRole("group", { name: "Likely when" });
    // No code to type: a sentence of the game's own words
    await expect(likely.getByRole("textbox")).toHaveCount(0);
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await likely.getByLabel("Condition 1 who").selectOption({ label: "Every character in a seat" });
    await likely.getByLabel("Condition 1 what").selectOption({ label: "Life" });
    await likely.getByLabel("Condition 1 comparison").selectOption({ label: "is at most" });
    await likely.getByLabel("Condition 1 value").fill("0");
    await expect(likely).toContainText("all([for c in seated() : c.LIF <= 0])");
    // A second, a status, and any of them
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await likely.getByLabel("Condition 2 who").selectOption({ label: "Red" });
    await likely.getByLabel("Condition 2 what").selectOption({ label: "does not have Guarded" });
    await likely.getByLabel("How many must be true").selectOption({ label: "Any of these is true" });
    await expect(likely).toContainText("all([for c in seated() : c.LIF <= 0]) || !has_status(entity.red, status.guarded)");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toContainText("Saved and checked: no errors.");
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toMatch(/likely\s+= all\(\[for c in seated\(\) : c\.LIF <= 0\]\) \|\| !has_status\(entity\.red, status\.guarded\)/);

    // Read back as the same sentences, from another ending and back
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await list.getByRole("button", { name: "Open Both down" }).click();
    await expect(likely.getByLabel("Condition 1 who").locator("option:checked")).toHaveText("Every character in a seat");
    await expect(likely.getByLabel("Condition 2 what").locator("option:checked")).toHaveText("does not have Guarded");
    await expect(likely.getByLabel("How many must be true").locator("option:checked")).toHaveText("Any of these is true");

    // One written by hand which the choices cannot say stays as it is
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Odd");
    await likely.getByRole("button", { name: "Write Likely when as an expression" }).click();
    await likely.getByLabel("Likely when, as written").fill("!(entity.red.LIF > 0 && entity.blue.LIF > 0)");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toMatch(/likely\s+= !\(entity\.red\.LIF > 0 && entity\.blue\.LIF > 0\)/);
    await list.getByRole("button", { name: "Open Both down" }).click();
    await list.getByRole("button", { name: "Open Odd" }).click();
    await expect(likely.getByLabel("Likely when, as written")).toHaveValue("!(entity.red.LIF > 0 && entity.blue.LIF > 0)");
    await removed(name);
  });

  test("an expression which cannot be read is said beside the field, and the header does not say Saved for a design which does not read", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Words");
    const likely = form.getByRole("group", { name: "Likely when" });
    await likely.getByRole("button", { name: "Write Likely when as an expression" }).click();
    await likely.getByLabel("Likely when, as written").fill("every character is down");
    // Said in words, in the field's own group
    await expect(likely.getByRole("alert")).toContainText("Charming cannot read this condition");
    await expect(likely.getByLabel("Likely when, as written")).toHaveAttribute("aria-invalid", "true");
    // In a GM's words, with what to do; the parser's own words behind Details
    await expect(likely.getByRole("alert")).toContainText("Charming read `every` as a whole condition, then found `character is down` after it. Join them with `&&` (and) or `||` (or).");
    await expect(likely.getByText("expected newline or eof")).toBeHidden();
    await likely.getByText("Details", { exact: true }).click();
    await expect(likely.getByText("expected newline or eof")).toBeVisible();
    // The hint says it in words, with an example from this game
    await expect(likely.locator(".hint")).toContainText(/In this game, ".+" is written /);
    await likely.getByLabel("Likely when, as written").fill("entity.red.LIF > 0 and entity.blue.LIF > 0");
    await expect(likely.getByRole("alert")).toContainText("Write `&&` for `and`.");
    await likely.getByLabel("Likely when, as written").fill("(entity.red.LIF > 0");
    await expect(likely.getByRole("alert")).toContainText("A bracket `(` was opened and not closed. Add the closing `)`.");
    await likely.getByLabel("Likely when, as written").fill("entity.red.LIF >");
    await expect(likely.getByRole("alert")).toContainText("After an operator");
    await likely.getByLabel("Likely when, as written").fill("every character is down");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    // Said once: the band says only that nothing was saved, not the parser's words
    const band = page.locator(".en-view > .said");
    await expect(band).toContainText("Nothing was saved");
    await expect(band).not.toContainText("cannot read");
    await expect(page.getByText("Charming cannot read this condition")).toHaveCount(1);
    // Choose instead takes the typed words away, and the band with them
    await likely.getByRole("button", { name: "Choose Likely when instead" }).click();
    await expect(band).toHaveText("");
    await expect(band).not.toHaveClass(/error/);
    await likely.getByRole("button", { name: "Write Likely when as an expression" }).click();
    await likely.getByLabel("Likely when, as written").fill("every character is down");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    // Nothing was written
    expect(await fileOf(name, "endings.charmrpg")).not.toContain("every character");

    // One which reads but means nothing: kept, and the header says so
    await likely.getByLabel("Likely when, as written").fill("entity.nobody.LIF > 0");
    await expect(likely.getByRole("alert")).toHaveCount(0);
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".workshop .kept")).toHaveText("Saved, with errors");
    await removed(name);
  });

  test("a text attribute such as a side offers what the world holds, and a value written which is not one stays as written", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Plans");
    const likely = form.getByRole("group", { name: "Likely when" });
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await likely.getByLabel("Condition 1 who").selectOption({ label: "Red" });
    await likely.getByLabel("Condition 1 what").selectOption({ label: "Secret plan" });
    const value = likely.getByLabel("Condition 1 value");
    // What Red and Blue hold is offered to choose from
    await expect(value).toHaveAttribute("list", /^en-seen-/);
    const offered = await value.getAttribute("list");
    await expect(page.locator(`datalist[id="${offered}"] option`)).toHaveAttribute("value", "Keep the sword hidden");
    await value.fill("Keep the sword hidden");
    await expect(likely).toContainText('entity.red.PLAN == "Keep the sword hidden"');
    // Another value is still written, as written
    await value.fill("Burn the map");
    await expect(likely).toContainText('entity.red.PLAN == "Burn the map"');
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain('entity.red.PLAN == "Burn the map"');
    await list.getByRole("button", { name: "Open Plans" }).click();
    await expect(likely.getByLabel("Condition 1 value")).toHaveValue("Burn the map");
    await removed(name);
  });

  test("a reward's charm is chosen with the scenario's own first, made there, and every reward has its To on a row of its own", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Found");
    await form.getByLabel("Add a reward").selectOption({ label: "A charm" });
    await form.getByLabel("Add a reward").selectOption({ label: "Gold" });
    const charm = form.locator(".ending-reward").nth(0);
    const gold = form.locator(".ending-reward").nth(1);
    await gold.getByLabel("Gold pieces").fill("5");
    // Both chosen for the GM while only the prize purse fits
    await expect(charm.getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("The prize purse");
    await expect(gold.getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("The prize purse");
    // The To's New... makes who holds the charm, and says so; Gold's still says New...
    const charmTo = charm.getByRole("combobox", { name: "To", exact: true });
    await expect(charmTo.locator("option", { hasText: "New holder..." })).toHaveCount(1);
    await expect(charmTo.locator("option", { hasText: /^New\.\.\.$/ })).toHaveCount(0);
    await expect(gold.getByRole("combobox", { name: "To", exact: true }).locator("option", { hasText: /^New\.\.\.$/ })).toHaveCount(1);
    // New charm... is beside the charm's own choice, not the reward's other values
    const choice = await charm.getByRole("combobox", { name: "Charm", exact: true }).boundingBox();
    const button = await charm.getByRole("button", { name: "New charm…" }).boundingBox();
    expect(button.x).toBeGreaterThan(choice.x + choice.width - 2);
    expect(Math.abs(button.y + button.height - (choice.y + choice.height))).toBeLessThan(8);
    // Made there: no leaving the tab, and the reward's other values stay
    await charm.getByRole("button", { name: "New charm…" }).click();
    await charm.getByLabel("Name of the new one").fill("Rabbit foot");
    await charm.getByLabel("What the new one is").fill("Worn smooth.");
    // Its worth and weight, as its type declares them, as a hand-written one
    // has them; a number only
    await charm.getByLabel("Worth (gp) of the new one").fill("lots");
    await charm.getByRole("button", { name: "Make it" }).click();
    await expect(page.locator(".said").filter({ hasText: "Worth (gp) is a number" }).first()).toBeVisible();
    await charm.getByLabel("Worth (gp) of the new one").fill("30");
    await charm.getByLabel("Weight of the new one").fill("0.5");
    await charm.getByRole("button", { name: "Make it" }).click();
    await expect(charm.getByRole("combobox", { name: "Charm", exact: true }).locator("option:checked")).toHaveText("Rabbit foot");
    await expect(charm.getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("The prize purse");
    const made = await fileOf(name, "scenario.charmrpg");
    expect(made).toContain('definition "rabbit_foot" {');
    expect(made).toContain("type        = charm");
    expect(made).toContain('description = "Worn smooth."');
    expect(made).toContain("WORTH       = 30");
    expect(made).toContain("WEIGHT      = 0.5");
    // Two of it are said as a sentence, not as "Rabbit foot 2 how many"
    await charm.getByLabel("How many").fill("2");
    await form.getByRole("button", { name: "Write it from the rewards" }).click();
    await expect(form.getByLabel("In words")).toHaveValue("2 × Rabbit foot to the prize purse, 5 gold pieces to the prize purse");
    // The scenario's own first, where the game's are found by name after it
    await form.getByLabel("Add a reward").selectOption({ label: "A charm" });
    const second = form.locator(".ending-reward").nth(2);
    await expect(second.getByRole("combobox", { name: "Charm", exact: true }).locator("option").first()).toHaveText("Rabbit foot");
    // Each reward's To is under its values, at the same left edge
    const tos = [];
    for (const reward of [charm, gold]) {
      const values = await reward.getByLabel(reward === charm ? "Charm" : "Gold pieces").first().boundingBox();
      const to = await reward.getByRole("combobox", { name: "To", exact: true }).boundingBox();
      expect(to.y).toBeGreaterThan(values.y + values.height - 2);
      tos.push(to.x);
    }
    expect(Math.abs(tos[0] - tos[1])).toBeLessThan(2);
    await second.getByRole("button", { name: "Remove A charm" }).click();
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toContainText("Saved and checked: no errors.");
    const ending = await fileOf(name, "endings.charmrpg");
    expect(ending).toContain('effect "give_charm" {');
    expect(ending).toContain("charm = definition.rabbit_foot");
    await removed(name);
  });

  test("a reward's long choice of charms has one New charm… where a search finds nothing, and its form comes into view", async () => {
    const name = await design();
    const page = gm.page;
    await page.setViewportSize({ width: 1366, height: 768 });
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const got = (await api(gm, "GET", `/designs/${made.id}`)).body;
    // Enough charms for the choice to be found by name in a picker
    const charms = Array.from({ length: 10 }, (_, i) => `definition "bead_${i}" {\n  type = charm\n  name = "Bead ${i}"\n}\n`).join("\n");
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/beads.charmrpg`, { text: charms, revision: got.revision });
    expect(saved.status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Found");
    await form.getByLabel("Add a reward").selectOption({ label: "A charm" });
    const charm = form.locator(".ending-reward").nth(0);
    await expect(charm.getByRole("button", { name: "New charm…" })).toHaveCount(1);
    await charm.getByRole("searchbox").or(charm.getByPlaceholder("Find charm")).first().fill("jade");
    await expect(charm).toContainText("Nothing is called “jade”.");
    // The search's offer and the one beside the choice are one button
    await expect(charm.getByRole("button", { name: "New charm…" })).toHaveCount(1);
    await expect(charm.getByRole("button", { name: "New charm…" })).toBeVisible();
    await charm.getByRole("button", { name: "New charm…" }).click();
    await expect(charm.getByLabel("Name of the new one")).toHaveValue("jade");
    // The form came into view as it opened, at the size of a laptop
    await expect(charm.getByLabel("Name of the new one")).toBeInViewport();
    await expect(charm.getByRole("button", { name: "Make it" })).toBeInViewport();
    await removed(name);
  });

  test("the form uses the width: words beside rewards, a condition on one line in a box, the buttons together and in sight", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await form.getByRole("button", { name: "Form", exact: true }).click();
    const likely = form.getByRole("group", { name: "Likely when" });
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await likely.getByLabel("Condition 1 who").selectOption({ label: "Red" });
    await likely.getByLabel("Condition 1 what").selectOption({ label: "Life" });
    for (const [width, height] of [
      [1366, 768],
      [1920, 1080],
    ]) {
      await page.setViewportSize({ width, height });
      const box = (locator) => locator.evaluate((n) => {
        const r = n.getBoundingClientRect();
        return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width };
      });
      const where = await box(form.getByLabel("Read aloud"));
      const rewards = await box(form.getByRole("heading", { name: "Rewards" }));
      const pane = await box(form);
      // The rewards are beside the words, not under them, and the form fills its pane
      expect(rewards.left).toBeGreaterThan(where.right - 1);
      expect(rewards.top).toBeLessThan(where.bottom);
      const right = Math.max(rewards.left + 300, (await box(form.locator(".en-col").nth(1))).right);
      expect(right - pane.left).toBeGreaterThan(pane.width * 0.9);
      // A condition's controls on one line, in a box of its own
      const condition = form.locator(".en-condition").first();
      const tops = [];
      for (const control of await condition.locator(":scope > select, :scope > input, :scope > button").all()) {
        tops.push(Math.round((await box(control)).top));
      }
      expect(tops.length).toBeGreaterThanOrEqual(3);
      expect(Math.max(...tops) - Math.min(...tops)).toBeLessThan(8);
      expect(await condition.evaluate((n) => getComputedStyle(n).borderTopWidth)).not.toBe("0px");
      // Play it, Done and Remove together, in sight
      const [play, done, remove] = [await box(form.getByRole("button", { name: "Play it", exact: true })), await box(form.getByRole("button", { name: "Done", exact: true })), await box(form.getByRole("button", { name: "Remove", exact: true }))];
      for (const b of [play, done, remove]) {
        expect(b.bottom).toBeLessThanOrEqual(height);
        expect(b.top).toBeGreaterThanOrEqual(0);
      }
      expect(remove.right - play.left).toBeLessThan(400);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/endings-form-${width}.png` });
    }
    await page.setViewportSize({ width: 1280, height: 860 });
    await removed(name);
  });

  test("an ending's id is its first few words, without an apostrophe's s, and numbered where taken", async () => {
    const name = await design();
    const page = gm.page;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    for (const label of ["Sesk freed, the village's friends", "Sesk freed, the village's friends again"]) {
      await list.getByRole("button", { name: "New ending" }).click();
      await form.getByLabel("Name", { exact: true }).fill(label);
      await form.getByRole("button", { name: "Done", exact: true }).click();
      await expect(page.locator(".workshop > .said")).toContainText("Saved and checked: no errors.");
    }
    const ending = await fileOf(name, "endings.charmrpg");
    expect(ending).toContain('ending "sesk_freed_the_villages" {');
    expect(ending).toContain('ending "sesk_freed_the_villages_2" {');
    expect(ending).not.toContain("_s_");
    await removed(name);
  });
});
