// Homebrew which does what it says (see What a definition gives in docs/dsl/abilities.md,
// and What it gives and Statuses in the Editor in PAGE.md): what an item
// gives, made with the workshop's form and a status made with its own, and
// in play an item's grants for the GM, a hidden one revealed, and Explain
// naming the item which gives a bonus.
const { expect, test } = require("@playwright/test");
const { answered, asForm, choose, enter, firstScreen, inTree, play, signedIn, table, worldList } = require("./helpers");

test.describe("homebrew", () => {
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

  test("a GM makes an item which gives a status while bound, and a status of their own, with forms", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Charms ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });

    // A charm of the design's own, and what it gives, chosen
    await kinds.getByRole("button", { name: "Charm", exact: true }).click();
    // The game's own charm says what it gives, to learn from
    await inTree(page, "Lucky charm");
    await expect(form.locator("fieldset.gives")).toContainText("While bound: +2 Defence");
    await expect(form.locator("fieldset.gives")).toContainText("hidden until it is given");
    await page.getByRole("button", { name: "New charm" }).click();
    await page.getByLabel("Name of the new charm").fill("Bright charm");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Bright charm" })).toBeVisible();
    await asForm(form);
    const gives = form.locator("fieldset.gives");
    await expect(gives.locator("legend").first()).toHaveText("What it gives");
    // Only what a fighter, who can wear a charm, can have, found by name
    await gives.getByRole("button", { name: "Add what it gives" }).click();
    await gives.getByRole("searchbox", { name: "Find what it gives" }).fill("guard");
    const offered = gives.getByRole("group", { name: "Gives" });
    await expect(offered.locator(".picker-option")).toHaveText(["Guarded guarded"]);
    await expect(offered.getByRole("status")).toHaveText(/^Gives: 1 of \d+$/);
    await gives.getByRole("searchbox", { name: "Find what it gives" }).fill("");
    await gives.getByRole("button", { name: "Add what it gives" }).click();
    await gives.getByRole("button", { name: "Add what it gives" }).click();
    await offered.getByRole("button", { name: "Guarded guarded", exact: true }).click();
    // Chosen, the list closes, saying what is chosen
    await expect(offered.locator(".picker-current-label")).toHaveText("Guarded");
    await expect(offered.getByRole("searchbox")).toBeHidden();
    await gives.getByLabel("While bound", { exact: true }).check();
    await gives.getByLabel("Label", { exact: true }).fill("While bound: +2 Defence");
    await gives.getByRole("button", { name: "Add it" }).click();
    // Written apart, beside the charm, and read back as it was chosen
    await expect(gives.getByRole("button", { name: "Remove what bright_charm gives: guarded" })).toBeVisible();
    await expect(gives.getByLabel("While bound", { exact: true })).toBeChecked();
    await expect(gives.getByLabel("Label", { exact: true })).toHaveValue("While bound: +2 Defence");
    await expect(gives.locator(".gives-row").first().locator(".picker-current-label")).toHaveText("Guarded");
    // What is typed in a grant's form stays as the form is drawn again,
    // as another field of the charm is changed
    await gives.getByLabel("Label", { exact: true }).fill("Not saved yet");
    await form.locator('[data-field="description"]').fill("A bright charm.");
    await form.locator('[data-field="description"]').press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(gives.getByLabel("Label", { exact: true })).toHaveValue("Not saved yet");
    await gives.getByLabel("Label", { exact: true }).fill("While bound: +2 Defence");

    // A hidden one, from the bearer's fame, which the form asks for
    await gives.getByRole("button", { name: "Add what it gives" }).click();
    const second = gives.locator(".gives-row").last();
    // Found by typing, and chosen by Enter
    await second.getByRole("searchbox", { name: "Find what it gives" }).fill("feint");
    await second.getByRole("searchbox", { name: "Find what it gives" }).press("Enter");
    await expect(second.locator(".picker-current-label")).toHaveText("Feint");
    await second.getByLabel("From the bearer's fame", { exact: true }).check();
    await second.getByRole("button", { name: "Add it" }).click();
    await expect(second.locator(":scope > p[role=status]")).toHaveText("From the bearer's fame needs Fame.");
    await second.getByLabel("Fame", { exact: true }).fill("3");
    await second.getByLabel("Hidden from the player until it is given").check();
    await second.getByRole("button", { name: "Add it" }).click();
    await expect(gives.getByRole("button", { name: "Remove what bright_charm gives: feint" })).toBeVisible();

    // Its block a click from its form, the one shown alone
    const charmAs = form.getByRole("group", { name: "Show Bright charm as" });
    await expect(charmAs.getByRole("button", { name: "Form" })).toHaveAttribute("aria-pressed", "true");
    await charmAs.getByRole("button", { name: "Blocks" }).click();
    await expect(form.getByRole("region", { name: "definition bright_charm" })).toBeVisible();
    await expect(form.locator("[data-top]")).toHaveCount(1);
    await charmAs.getByRole("button", { name: "Form" }).click();
    await expect(form.locator('[data-field="description"]')).toHaveValue("A bright charm.");

    // A status of the design's own, with its form
    await kinds.getByRole("button", { name: "Statuses" }).click();
    await page.getByRole("button", { name: "New status" }).click();
    await page.getByLabel("Name of the new status").fill("Shining");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Shining" })).toBeVisible();
    await form.getByLabel("On", { exact: true }).selectOption("fighter");
    await form.getByLabel("Description").fill("Bright and hard to hit.");
    await form.getByRole("button", { name: "Add a bonus" }).click();
    await form.getByLabel("Which number", { exact: true }).selectOption("DEFENCE");
    await form.getByLabel("What it adds", { exact: true }).fill("3");
    // Two less from every cut against it, never below none
    await form.getByRole("button", { name: "Add a roll change" }).click();
    await form.getByLabel("Whose rolls", { exact: true }).selectOption("rolled_against");
    // The roll tags are a picker, found by typing, each to tick
    const tags = form.locator(".roll-tags");
    const all = await tags.locator("input[type=checkbox]").count();
    expect(all).toBeGreaterThan(3);
    await tags.getByRole("searchbox", { name: "Find a roll tag" }).fill("cut");
    await expect.poll(() => tags.locator("input[type=checkbox]").count()).toBeLessThan(all);
    await tags.getByRole("checkbox", { name: "Cut", exact: true }).check();
    await form.getByLabel("Or adds, dice or a number", { exact: true }).fill("-2");
    await form.getByLabel("At least", { exact: true }).fill("0");
    await form.getByRole("button", { name: "Save", exact: true }).click();
    await expect(form.getByText("Saved shining.", { exact: true })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    // What the form keeps as written is in its block, a click away, and
    // Open in the blocks goes to it in Files
    await expect(form).toContainText("change it in its Blocks");
    const statusAs = form.getByRole("group", { name: /^Show .* as$/ });
    await statusAs.getByRole("button", { name: "Blocks" }).click();
    await expect(form.getByRole("region", { name: "status shining" })).toBeVisible();
    // Its roll change's `add = -2` is a roll, a number, not refused as text
    await expect(form.getByRole("region", { name: "status shining" })).not.toContainText("A roll goes here");
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/editor-status-blocks.png` });
    }
    await form.getByRole("button", { name: /^Open .* in the blocks$/ }).click();
    await expect(page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("shining");
    // Its one error is the party still to come, as a design just made has
    await expect(page.getByLabel("Check")).toContainText("1 error");
    await expect(page.getByLabel("Check")).toContainText("no characters to play yet");

    await page.getByRole("button", { name: "Files" }).click();
    await page.getByRole("button", { name: "Open gives.charmrpg" }).click();
    const given = page.getByLabel("Text of gives.charmrpg");
    await expect(given).toHaveValue(/grant "guarded" \{\n  of     = definition\.bright_charm\n  status = guarded\n  label  = "While bound: \+2 Defence"\n  when   = while_bound\(self\)\n\}/);
    await expect(given).toHaveValue(/grant "feint" \{\n  of      = definition\.bright_charm\n  ability = feint\n  when    = from_fame\(self, bearer, 3\)\n  hidden  = true\n\}/);
    await page.getByRole("button", { name: "Open statuses.charmrpg" }).click();
    const statuses = page.getByLabel("Text of statuses.charmrpg");
    await expect(statuses).toHaveValue(/status "shining" \{\n  applies_to\s+= fighter\n/);
    await expect(statuses).toHaveValue(/bonus \{\n    DEFENCE = 3\n  \}/);
    await expect(statuses).toHaveValue(/roll_modifier \{\n    holder\s+= "rolled_against"\n    rolls\s+= \[cut\]\n    add\s+= -2\n    at_least\s+= 0\n  \}/);

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("the GM sees what an item gives and reveals a hidden grant, and Explain names the item", async () => {
    const id = await table(gm, "duel_charms", [player]);
    await enter(gm, id);
    // Found by its name, as it is folded under Red, who holds it
    const list = await worldList(gm);
    await list.getByRole("searchbox", { name: "Find in the world" }).fill("charm");
    await list.getByRole("button", { name: "Red's charm", exact: true }).click();
    await expect(gm.page.locator(".detail h3").first()).toHaveText("Red's charm");
    const detail = gm.page.locator(".detail");
    await expect(detail.getByRole("heading", { name: "What it gives" })).toBeVisible();
    const gives = detail.locator("ul.gives li");
    await expect(gives.first()).toContainText("While bound: +2 Defence (gives it now)");
    await expect(gives.nth(1)).toContainText("While bound: +30 Stride (gives it now)");
    await expect(gives.nth(2)).toContainText("From fame 3, bound: a feint (not now) Hidden from its player.");
    await detail.getByRole("button", { name: "Reveal From fame 3, bound: a feint" }).click();
    await expect(gives.nth(2)).toContainText("Hidden, told to its player.");
    await expect(detail.getByRole("button", { name: /^Reveal / })).toHaveCount(0);

    // On Red, the charm's status says what gives it, where End would be
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("");
    await choose(gm, "Red");
    await expect(detail).toContainText("given by Red's charm, so it lasts while that gives it");
    await expect(detail.getByRole("button", { name: "End Guarded" })).toHaveCount(0);

    // The player's Explain says the charm gives the bonus
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    await page.getByRole("button", { name: /^Why is Defence \d+\?$/ }).click();
    const why = page.getByRole("region", { name: /^Why Defence is \d+$/ });
    await expect(why).toContainText("Guarded, given by Red's charm: While bound: +2 Defence");
    // A read opened in place says the parts on it too, named by the item
    await page.getByRole("button", { name: /^Why is Reach \d+\?$/ }).click();
    const reach = page.getByRole("region", { name: /^Why Reach is \d+$/ });
    await reach.getByRole("button", { name: /^Red's Stride/ }).click();
    await expect(reach.locator(".why-sub")).toContainText("Fleet, given by Red's charm: While bound: +30 Stride");
  });
});
