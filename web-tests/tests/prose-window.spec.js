// Long text in the Editor's forms and the Structure view: a field whose shape's
// value is prose opens in the window the blocks open it in (see Long text in
// the blocks in docs/page/gm-screen.md).
const { expect, test } = require("@playwright/test");
const { answered, asForm, firstScreen, inTree, signedIn } = require("./helpers");

test.describe("prose in the forms and the structure", () => {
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

  const removed = async (page, name) => {
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
    await expect(page.locator(".workshop-panel")).not.toContainText(name);
  };

  test("an encounter's read-aloud opens in the same window in the Structure view", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Prose structure ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Night" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open encounters.charmrpg" }).click();
    await page.getByLabel("View").selectOption("both");
    const text = page.getByLabel("Text of encounters.charmrpg");
    const structure = page.getByRole("region", { name: "Structure of encounters.charmrpg" });
    const opener = structure.getByRole("button", { name: "Open read_aloud of encounter goblin_rush in a window" });
    await opener.click();
    const dialog = page.getByRole("dialog");
    const wide = dialog.getByLabel("read_aloud of encounter goblin_rush, in its window");
    await expect(wide).toHaveValue("A horn sounds. Shapes drop from the top of the wall.");
    await wide.fill("A horn sounds.\nRun!");
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(text).toHaveValue(/read_aloud\s*=\s*"A horn sounds\.\\nRun!"/);
    // Escape leaves it as it was
    await opener.click();
    await dialog.getByLabel("read_aloud of encounter goblin_rush, in its window").fill("Nothing at all");
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(text).toHaveValue(/read_aloud\s*=\s*"A horn sounds\.\\nRun!"/);
    // A line of text which is not prose has no window
    await expect(structure.getByRole("button", { name: /^Open place of/ })).toHaveCount(0);
    await removed(page, name);
  });

  test("a definition's description opens in the same window in the Editor's form", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const workshop = page.locator(".workshop-panel");
    const name = `Prose editor ${Date.now().toString(36)}`;
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Whiskers" });
    await workshop.getByLabel("Start from").selectOption({ label: "House rules for the game" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: /^Food/ }).click();
    await inTree(page, "Cheese");
    const form = page.getByRole("region", { name: "Form" });
    const help = form.getByLabel("description", { exact: true });
    await form.getByRole("button", { name: "Open description in a window" }).click();
    const dialog = page.getByRole("dialog");
    const wide = dialog.getByLabel("description, in its window");
    await expect(wide).toHaveValue(await help.inputValue());
    await wide.fill("Spend them all.\nRanks 5 and 6 cost 2.");
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(help).toHaveValue("Spend them all.\nRanks 5 and 6 cost 2.");
    await form.getByRole("button", { name: "Change cheese" }).click();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open patches.charmrpg" }).click();
    await expect(page.getByLabel("Text of patches.charmrpg")).toHaveValue(/description\s*=\s*"Spend them all\.\\nRanks 5 and 6 cost 2\."/);
    await removed(page, name);
  });

  test("a design's own definition's description opens in the same window in the Editor's form", async () => {
    await firstScreen(gm);
    const { page } = gm;
    const workshop = page.locator(".workshop-panel");
    const name = `Prose own ${Date.now().toString(36)}`;
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    const form = page.getByRole("region", { name: "Form" });
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Monster", exact: true }).click();
    await inTree(page, "Goblin");
    await form.getByRole("button", { name: "Copy Goblin" }).click();
    await form.getByLabel("Name of the copy of Goblin").fill("Cave goblin");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Cave goblin" })).toBeVisible();
    await asForm(form);
    const description = form.locator('[data-field="description"]');
    await form.getByRole("button", { name: /^Open .* in a window$/ }).first().click();
    const dialog = page.getByRole("dialog");
    const wide = dialog.locator("textarea.blk-prose-window");
    await expect(wide).toHaveValue(await description.inputValue());
    await wide.fill("A small cave thing.\nIt hides in the dark.");
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(description).toHaveValue("A small cave thing.\nIt hides in the dark.");
    await expect(page.locator(".kept")).toContainText("Saved");
    await removed(page, name);
  });
});
