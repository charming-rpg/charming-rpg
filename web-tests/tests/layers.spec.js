const { expect, test } = require("@playwright/test");
const { api, asked, choose, enter, firstScreen, headerButton, inTree, opened, passOn, showText, signedIn, worldId } = require("./helpers");

// Content Layers (see Content Layers in docs/dsl/content-layers.md): house rules chosen as a
// world is made, and Explain saying which gave a value. Uugh!'s House Rules
// and Fierce Rabbit are in the repository's content/layers.
test.describe("house rules", () => {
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

  test("a world is made with house rules, and Explain names the one which gave a value", async () => {
    await firstScreen(gm);
    const { page } = gm;
    await opened(page, "New world");
    const form = page.locator("form").filter({ hasText: "New world" });
    // None are offered until a scenario on their game system is chosen
    const rules = form.locator("fieldset.house-rules");
    await expect(rules).toBeHidden();
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    await expect(rules).toBeHidden();
    await form.getByLabel("Scenario").selectOption({ label: "Morning Bonk · Uugh!" });
    await expect(rules).toBeVisible();
    await expect(rules).toContainText("Stones hit harder, and a big bone to bonk with.");

    // One for any scenario goes under it, unless the GM says over; one for
    // this scenario alone goes over it
    await rules.getByLabel("House Rules 0.1.0").check();
    await expect(rules.getByLabel("Where House Rules goes")).toHaveValue("under");
    await rules.getByLabel("Fierce Rabbit 0.1.0").check();
    await expect(rules.getByLabel("Where Fierce Rabbit goes")).toHaveValue("over");
    await expect(rules.getByLabel("Where Fierce Rabbit goes")).toBeDisabled();

    const id = worldId("house");
    await form.getByLabel("World id").fill(id);
    await form.getByLabel("World name").fill(id);
    await form.getByRole("button", { name: "Create" }).click();
    await page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(page.getByRole("heading", { name: `Charming · ${id}` })).toBeVisible();

    // The rabbit is fiercer, and Explain says by which house rule
    await choose(gm, "Rabbit");
    // Uugh!'s creatures have no sheet, so their values are not folded away
    await expect(page.locator(".detail details.edit-values")).toHaveCount(0);
    await page.getByRole("button", { name: "Why is Strength 2?" }).click();
    const why = page.getByRole("region", { name: "Why Strength is 2" });
    await expect(why.locator(".set-by")).toHaveText(
      "A house rule: stronger_rabbit in Fierce Rabbit; the game says 0.",
    );
  });
});

test.describe("house rules in play", () => {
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

  test("the GM changes a world's house rules, after reading what it would do", async () => {
    await firstScreen(gm);
    const { page } = gm;
    await opened(page, "New world");
    const form = page.locator("form").filter({ hasText: "New world" });
    await form.getByLabel("Scenario").selectOption({ label: "Morning Bonk · Uugh!" });
    const id = worldId("rules");
    await form.getByLabel("World id").fill(id);
    await form.getByLabel("World name").fill(id);
    await form.getByRole("button", { name: "Create" }).click();
    await page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(page.getByRole("heading", { name: `Charming · ${id}` })).toBeVisible();

    await (await headerButton({ page }, "House rules")).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("House Rules 0.1.0").check();
    // What it would do, before it is done
    await expect(dialog).toContainText("Stone's BONK goes from 1 to 2");
    await dialog.getByRole("button", { name: "Change house rules" }).click();

    await choose(gm, "Stone");
    await page.getByRole("button", { name: "Why is Bonk 2?" }).click();
    const why = page.getByRole("region", { name: /^Why .* is 2$/ });
    await expect(why.locator(".set-by")).toHaveText("A house rule: harder_stones in House Rules; the game says 1.");

    // And what each patch changed, beside them
    await (await headerButton({ page }, "House rules")).click();
    // Open, with what each adds as well as what each patch changed
    await expect(page.getByRole("dialog").locator("details")).toHaveAttribute("open", "");
    await expect(page.getByRole("dialog")).toContainText("House Rules adds Big bone");
    await expect(page.getByRole("dialog")).toContainText("House Rules, harder_stones: sets BONK of table.items[\"stone\"]: 1 → 2");
    // Nothing is carried over, as no chapter starts
    await expect(page.getByRole("dialog")).not.toContainText("Carried over");
  });
});

test.describe("house rules for a character", () => {
  let ann;

  test.beforeAll(async ({ browser }) => {
    ann = await signedIn(browser, "player", { model: "window" });
  });

  test.afterEach(() => {
    expect(ann.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await ann.context.close();
  });

  test("a character is made with a house rule its player ticks", async () => {
    await firstScreen(ann);
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("checkbox", { name: /^Generous Dicey/ }).check();
    await page.getByRole("button", { name: "Make a Dicey character" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    await page.getByLabel("Name").fill("Bold");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    // Sixteen points, where the game gives fourteen
    await expect(page.locator(".wz-budgets")).toContainText("16 of 16");
    await page.getByRole("button", { name: "Raise Brawn" }).click();
    await expect(page.locator(".wz-budgets")).toContainText("15 of 16");
  });
});

test.describe("a character made with house rules", () => {
  let gm;
  let ann;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    ann = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(ann.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await ann.context.close();
  });

  /** Makes one of the draft's choices, from its latest revision. */
  async function pick(person, draft, step, choice) {
    const now = await api(person, "GET", `/drafts/${draft}`);
    const said = await api(person, "PUT", `/drafts/${draft}/steps/${step}`, { revision: now.body.revision, choice });
    expect(said.status, JSON.stringify(said.body)).toBe(200);
  }

  test("says so on its card, and its player is told as it is brought to a world without them", async () => {
    // A Dicey character with Generous Dicey's sixteen points
    const name = worldId("Sable");
    const made = await api(ann, "POST", "/drafts", { system: "dicey", layers: ["generous_dicey"] });
    expect(made.status).toBe(201);
    const draft = made.body.id;
    await pick(ann, draft, "name", { text: { text: name } });
    for (const [id, value] of [["BRAWN", "4"], ["FINESSE", "4"], ["GRIT", "4"], ["WITS", "4"], ["NERVE", "3"], ["CHARM", "3"]]) {
      await pick(ann, draft, "attributes", { value: { id, value } });
    }
    const now = await api(ann, "GET", `/drafts/${draft}`);
    expect((await api(ann, "POST", `/drafts/${draft}/steps/coin/roll`, { revision: now.body.revision })).status).toBe(200);
    await pick(ann, draft, "weapon", { picked: { chosen: ["paring_knife"] } });
    expect((await api(ann, "POST", `/drafts/${draft}/finish`, {})).status).toBe(201);

    await firstScreen(ann);
    const card = ann.page.locator(".who").filter({ hasText: name });
    await expect(card).toContainText("House rules: Generous Dicey");

    // A world without them, which the rules run
    const id = worldId("plain");
    expect((await api(gm, "POST", "/worlds", { id, name: id, system: "dicey", scenario: "dicey_start", seed: 1, role: "gm" })).status).toBe(201);
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect((await api(ann, "POST", `/worlds/${id}/join`, { code: invited.body.code })).status).toBe(200);
    await enter(ann, id);
    const seat = ann.page.getByRole("dialog").getByRole("listitem").first();
    await seat.getByRole("button", { name: `Put ${name} here` }).click();
    await expect.poll(async () => (await asked(ann.page)).at(-1)?.text).toContain("It was made with Generous Dicey, which this world does not have, and keeps what it chose.");
    await expect(ann.page.locator(".said")).toContainText("House rules: made with Generous Dicey, which this world does not have.");
  });
});

test.describe("house rules in the workshop", () => {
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

  test("a GM changes one of the game's own by a patch, and tries it under a scenario", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const name = `Hard stones ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "House rules for the game" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByLabel("Check")).toContainText("No errors.");

    // House rules have no party, encounters, endings, maps or guide, which
    // are a scenario's, and say where they are made
    for (const tab of ["Encounters", "Endings", "Party"]) {
      await expect(page.locator(".ws-tabs").getByRole("button", { name: tab, exact: true })).toBeHidden();
    }
    await expect(page.getByRole("button", { name: "Guide me" })).toBeHidden();
    await expect(page.getByRole("button", { name: "Draw the maps" })).toBeHidden();
    await expect(page.locator(".ws-layer-hint")).toContainText("These are house rules");
    await page.getByRole("button", { name: "The game's rules, in the Editor" }).click();
    await expect(page.getByRole("button", { name: "Editor", exact: true })).toHaveAttribute("aria-pressed", "true");

    // The game's own Stone, changed by a patch
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Item", exact: true }).click();
    await inTree(page, "Stone");
    const form = page.getByRole("region", { name: "Form" });
    await expect(form).toContainText("Change its values and press Change");
    await form.locator('[data-field="BONK"]').fill("3");
    await form.getByRole("button", { name: "Change Stone" }).click();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");

    // Tried under Morning Bonk, the stone bonks harder, by the house rule
    await page.getByRole("button", { name: "Play", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Under the scenario").selectOption({ label: "Morning Bonk" });
    await dialog.getByRole("button", { name: "Play" }).click();
    await expect(page.locator(".where")).toContainText("GM");
    await choose(gm, "Stone");
    await page.getByRole("button", { name: "Why is Bonk 3?" }).click();
    const why = page.getByRole("region", { name: /^Why .* is 3$/ });
    await expect(why.locator(".set-by")).toHaveText(`A house rule: change_stone in ${name}; the game says 1.`);

    // And a world of the server's made with it, as any house rules: New
    // world offers the GM's own, and the world's House rules list it
    await firstScreen(gm);
    await opened(page, "New world");
    const made = page.locator("form").filter({ hasText: "New world" });
    await made.getByLabel("Scenario").selectOption({ label: "Morning Bonk · Uugh!" });
    const rules = made.locator("fieldset.house-rules");
    await rules.getByLabel(new RegExp(`^ ?${name}.*\\(yours, from the Workshop\\)$`)).check();
    const id = worldId("mine");
    await made.getByLabel("World id").fill(id);
    await made.getByLabel("World name").fill(id);
    await made.getByRole("button", { name: "Create" }).click();
    await page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(page.getByRole("heading", { name: `Charming · ${id}` })).toBeVisible();
    await choose(gm, "Stone");
    await page.getByRole("button", { name: "Why is Bonk 3?" }).click();
    await expect(page.getByRole("region", { name: /^Why .* is 3$/ }).locator(".set-by")).toHaveText(
      `A house rule: change_stone in ${name}; the game says 1.`,
    );
    await (await headerButton({ page }, "House rules")).click();
    await expect(page.getByRole("dialog").getByRole("checkbox", { name })).toBeChecked();
  });
});

/** A new layer design on Whiskers, open in the Editor. */
async function layerOnWhiskers(page, name) {
  const workshop = page.locator(".workshop-panel");
  await workshop.getByRole("button", { name: "New design", exact: true }).click();
  await workshop.getByLabel("Name").first().fill(name);
  await workshop.getByLabel("Game system").first().selectOption({ label: "Whiskers" });
  await workshop.getByLabel("Start from").selectOption({ label: "House rules for the game" });
  await workshop.getByLabel("Show me everything").check();
  await workshop.getByRole("button", { name: "Make it" }).click();
  await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
  await page.getByRole("button", { name: "Editor", exact: true }).click();
}

test.describe("Show me in house rules", () => {
  // Its requests made by the window, not the worker, so a test can answer one
  let person;

  test.beforeAll(async ({ browser }) => {
    person = await signedIn(browser, "gm", { model: "window" });
  });

  test.afterEach(() => {
    expect(person.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await person.context.close();
  });

  test("Show me is offered for a fault in the house rules' own blocks, and not for one in the scenario they are tried under", async () => {
    await firstScreen(person);
    const { page } = person;
    const name = `Show me ${Date.now().toString(36)}`;
    await layerOnWhiskers(page, name);
    const id = (await api(person, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await showText(page);
    const text = page.getByLabel(/^Text of /);
    await text.fill(`${await text.inputValue()}\ncommand "idle" {\n}\n`);
    // A layer is checked under a scenario of the server's, whose files are
    // not the design's. No scenario of the tests' content warns of anything,
    // so the check's answer is given one
    const theirs = { file: "scenarios/theirs/endings.charmrpg", line: 3, message: "ending `lost` is never reached: no rule ends the scenario with it" };
    await page.route(`**/api/v1/designs/${id}/check`, async (route) => {
      const response = await passOn(route);
      const body = await response.json();
      await route.fulfill({ response, json: { ...body, warnings: [...(body.warnings ?? []), theirs] } });
    });
    await page.getByRole("button", { name: "Check", exact: true }).click();
    const check = page.getByLabel("Check", { exact: true });
    const under = check.locator("li", { has: page.locator(".problem-words", { hasText: "is never reached" }) });
    await expect(under).toBeVisible();
    await expect(under.getByRole("button", { name: "Show me" })).toHaveCount(0);
    const own = check.locator("li", { has: page.locator(".problem-words", { hasText: "needs its name" }) });
    await own.getByRole("button", { name: "Show me" }).click();
    const marked = page.locator(".blk-fault");
    await expect(marked).toHaveAttribute("data-field", "label");
    await expect(marked).toBeInViewport({ ratio: 1 });
    await page.unroute(`**/api/v1/designs/${id}/check`);
    expect((await api(person, "DELETE", `/designs/${id}`)).status).toBe(200);
  });
});

test.describe("the game's rules in the workshop", () => {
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

  test("one of the game's own written as a block is changed value by value", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const name = `Light cheese ${Date.now().toString(36)}`;
    await layerOnWhiskers(page, name);
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: /^Food/ }).click();
    await inTree(page, "Cheese");
    const form = page.getByRole("region", { name: "Form" });
    await expect(form).toContainText("Each change is a patch of the house rules");
    await form.getByLabel("BULK", { exact: true }).fill("1");
    await form.getByRole("button", { name: "Change cheese" }).click();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");

    await page.getByRole("button", { name: "Play", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Under the scenario").selectOption({ label: "The Cheese Run" });
    await dialog.getByRole("button", { name: "Play" }).click();
    await expect(page.locator(".where")).toContainText("GM");
    await choose(gm, "Cheese");
    await page.getByRole("button", { name: "Why is Bulk 1?" }).click();
    const why = page.getByRole("region", { name: /^Why .* is 1$/ });
    await expect(why.locator(".set-by")).toHaveText(`A house rule: change_cheese in ${name}; the game says 2.`);
  });

  test("a block is added inside one of the game's kinds of thing", async () => {
    await firstScreen(gm);
    const { page } = gm;
    await layerOnWhiskers(page, `Smells ${Date.now().toString(36)}`);
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    await kinds.getByRole("button", { name: "The game's rules" }).click();
    await page.getByLabel("Which of the game's rules").selectOption({ label: "Kinds of thing" });
    await page.getByRole("button", { name: "Show food" }).click();
    const form = page.getByRole("region", { name: "Form" });
    await form.getByLabel("Add inside food", { exact: true }).selectOption("attribute");
    await form.getByLabel("Its name", { exact: true }).fill("SMELL");
    await form.getByLabel("type", { exact: true }).fill("number");
    await form.getByLabel("default", { exact: true }).fill("0");
    await form.getByRole("button", { name: "Add the attribute" }).click();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Files" }).click();
    await expect(page.getByRole("button", { name: "Open patches.charmrpg" })).toBeVisible();
  });

  test("a block two levels down is changed, and a value is picked by what it is", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const workshop = page.locator(".workshop-panel");
    const name = `Five attributes ${Date.now().toString(36)}`;
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Dicey" });
    await workshop.getByLabel("Start from").selectOption({ label: "House rules for the game" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "The game's rules" }).click();
    await page.getByLabel("Which of the game's rules").selectOption({ label: "Making a character" });
    await page.getByRole("button", { name: "Show creation" }).click();
    const form = page.getByRole("region", { name: "Form" });

    // A step inside it, and an option inside that, taken away
    await form.getByRole("button", { name: "Change step.attributes" }).click();
    await form.getByLabel("Remove option CHARM").check();
    // Its label is text, picked as text, with no quotes to write
    await form.getByLabel("label of step attributes", { exact: true }).fill("Five attributes");
    await form.getByRole("button", { name: "Replace step.attributes" }).click();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open patches.charmrpg" }).click();
    const text = page.getByLabel("Text of patches.charmrpg");
    await expect(text).toHaveValue(/replace_block "step" "attributes" \{/);
    await expect(text).toHaveValue(/label += "Five attributes"/);
    await expect(text).toHaveValue(/option "BRAWN"/);
    await expect(text).not.toHaveValue(/option "CHARM"/);
  });
});
