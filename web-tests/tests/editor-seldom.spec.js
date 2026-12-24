// @ts-check
// The Editor's form of a kind of a big table (see The Editor's rare fields in
// docs/page/gm-screen.md): what fewer than one row in ten fills is folded
// together, last, as Seldom filled, which a beast with one opens by itself,
// and a list of any words is chips. The game is Bestiary, two dozen beasts,
// every one with hit points, half with traits, and an aura, a venom and a
// lair seldom filled.

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, signedIn } = require("./helpers");

test.describe("the Editor's form of a big table", () => {
  let gm;
  /** @type {string[]} */
  const made = [];
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });
  test.afterAll(async () => {
    for (const id of made) {
      await api(gm, "DELETE", `/designs/${id}`);
    }
    await gm?.context.close();
  });

  test("what the game's rows seldom fill is folded, and opens for one which has it; words are chips", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Seldom ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Bestiary" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    made.push(id);
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });
    await kinds.getByLabel("Find a kind").fill("beast");
    await kinds.getByRole("button", { name: "Beast", exact: true }).click();
    await page.getByRole("button", { name: "New beast" }).click();
    await page.getByLabel("Name of the new beast").fill("Plain");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Plain" })).toBeVisible();
    await asForm(form);

    // What every beast has is in the open, the rare is one fold, last, shut
    await expect(form.locator("legend")).toHaveText(["Basics", "Essentials"]);
    await expect(form.locator('input[data-field="HP"]')).toBeVisible();
    const rare = form.locator("details");
    await expect(rare).toHaveCount(1);
    await expect(rare.locator("summary")).toContainText("Seldom filled");
    await expect(rare.locator("summary")).toContainText("3 fields");
    await expect(rare).not.toHaveAttribute("open", "");
    await expect(form.locator('[data-field="AURA"]')).toBeHidden();
    await rare.locator("summary").click();
    for (const field of ["AURA", "VENOM", "LAIR"]) {
      await expect(form.locator(`input[data-field="${field}"]`)).toBeVisible();
    }
    await rare.locator("summary").click();

    // Traits are chips of any words: one typed is added, one with a ; refused
    const add = form.getByLabel("Add to Traits");
    await expect(form.locator('input[data-field="TRAITS"]')).toHaveCount(0);
    await add.fill("Keen smell");
    await add.press("Enter");
    await expect(form.getByRole("button", { name: "Take Keen smell out of Traits" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await add.fill("a;b");
    await add.press("Enter");
    await expect(page.getByText("add one at a time")).toBeVisible();
    await add.fill("Fast");
    await add.press("Enter");
    await expect(form.locator(".ed-chip")).toHaveText(["Keen smell×", "Fast×"]);
    await expect(form.locator(".ed-chip.wrong")).toHaveCount(0);
    await expect(page.locator(".kept")).toContainText("Saved");
    await form.getByRole("button", { name: "Take Keen smell out of Traits" }).click();
    await expect(form.locator(".ed-chip")).toHaveText(["Fast×"]);
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect.poll(async () => Object.values((await api(gm, "GET", `/designs/${id}`)).body.files).some((t) => /plain,Plain,.*,Fast,/.test(String(t)))).toBe(true);

    // A copy of one which has a rare value opens the fold by itself
    await kinds.getByLabel("Find a kind").fill("Beast 3");
    await kinds.getByRole("button", { name: /^Beast 3/ }).first().click();
    await form.getByRole("button", { name: "Copy Beast 3" }).click();
    await form.getByLabel("Name of the copy of Beast 3").fill("Hot");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Hot" })).toBeVisible();
    await asForm(form);
    await expect(form.locator("details")).toHaveAttribute("open", "");
    await expect(form.locator('input[data-field="AURA"]')).toHaveValue("Heat");
  });
});
