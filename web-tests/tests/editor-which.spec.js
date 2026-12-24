// A new one asks which kind it is where the game has kinds like its own
// (see Which kind a new one is, in The Editor's first page and its kinds in
// PAGE.md): Duel's monster and fighter are both marked `often`, in one
// group, and both are fighters, so New monster offers both, and choosing
// the other makes a fighter. A kind with none like it asks nothing.
const { expect, test } = require("@playwright/test");
const { asForm, firstScreen, signedIn } = require("./helpers");

test.describe("which kind a new one is", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });
  test.afterAll(async () => {
    await gm?.context.close();
  });

  test("New monster asks monster or fighter, and a charm asks nothing", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Which ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const form = page.getByRole("region", { name: "Form" });

    // From the first page: Monster is chosen, Fighter is the other
    await form.getByRole("button", { name: "New monster" }).click();
    const which = page.getByRole("group", { name: "Which kind is it?" });
    await expect(which.getByRole("radio")).toHaveCount(2);
    await expect(which.getByRole("radio", { name: /^Monster/ })).toBeChecked();
    await expect(which.getByRole("radio", { name: /^Fighter/ })).not.toBeChecked();
    await page.getByLabel("Name of the new monster").fill("Typed first");

    // Choosing the other makes it a fighter, with the name kept
    await which.getByRole("radio", { name: /^Fighter/ }).check();
    await expect(page.getByRole("heading", { name: "Fighter", exact: true })).toBeVisible();
    await expect(page.getByLabel("Name of the new fighter")).toHaveValue("Typed first");
    await expect(which.getByRole("radio", { name: /^Fighter/ })).toBeChecked();
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Typed first" })).toBeVisible();
    await asForm(form);
    await expect(form.locator('[data-field="DREAD"]')).toHaveCount(0);

    // A charm has no kind like it in its group, so it asks nothing
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "What to make" }).click();
    await form.getByRole("button", { name: "New charm" }).click();
    await expect(page.getByLabel("Name of the new charm")).toBeVisible();
    // Give it the time the question would take, then look
    await page.waitForTimeout(500);
    await expect(page.getByRole("group", { name: "Which kind is it?" })).toHaveCount(0);
  });
});
