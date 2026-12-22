// @ts-check
// The Editor's field for a set of fixed values (see Fixed values in docs/dsl/entity-types.md
// and The Editor's flags and hints in PAGE.md): chips chosen from them, a typed value
// not among them refused with the nearest, one already in the row marked
// wrong and removable, and `charming-rpg check` refusing a cell. The game is
// Tryout's foes, whose Skills are one of four.

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, signedIn } = require("./helpers");

test.describe("the Editor's field for fixed values", () => {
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

  test("it offers the values, refuses what is not among them, and marks a wrong one it is given", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Values ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Tryout" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    made.push(id);
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });
    await kinds.getByLabel("Find a kind").fill("foe");
    await kinds.getByRole("button", { name: "Foe", exact: true }).click();
    await page.getByRole("button", { name: "New foe" }).click();
    await page.getByLabel("Name of the new foe").fill("Skilled");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Skilled" })).toBeVisible();
    await asForm(form);

    // The field offers the four, and no longer says each is after a semicolon
    const add = form.getByLabel("Add to Skills");
    await expect(form.locator("#ed-values-SKILLS option")).toHaveCount(4);
    await expect(form.locator("#ed-values-SKILLS option").first()).toHaveAttribute("value", "Climbing");
    const field = form.locator(".ed-field", { has: page.locator(`input[aria-label="Add to Skills"]`) });
    await expect(field).toContainText("Pick from the list");
    await expect(field).not.toContainText("semicolon");

    // One not among them is refused, with the nearest, and nothing is added
    await add.fill("Stelth");
    await add.press("Enter");
    await expect(page.getByText('Skills: "Stelth" is not one of the values of Skills; did you mean "Stealth"?')).toBeVisible();
    await expect(form.locator(".ed-chip")).toHaveCount(0);

    // One of them is added, and a different case is the same one
    await add.fill("Stealth");
    await add.press("Enter");
    await expect(form.getByRole("button", { name: "Take Stealth out of Skills" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await add.fill("swimming");
    await add.press("Enter");
    await expect(form.getByRole("button", { name: "Take Swimming out of Skills" })).toBeVisible();
    await expect(form.locator("#ed-values-SKILLS option")).toHaveCount(2);
    await expect(form.locator(".ed-chip.wrong")).toHaveCount(0);

    // A wrong one written in the row's blocks is a chip marked so in its form, removable
    await form.getByRole("group", { name: /^Show .* as$/ }).getByRole("button", { name: "Blocks", exact: true }).click();
    const cell = form.getByRole("textbox", { name: "SKILLS of definition skilled" });
    await cell.fill("Stealth;Swimmng;Climbing");
    await cell.press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    await asForm(form);
    const wrong = form.locator(".ed-chip.wrong");
    await expect(wrong).toHaveCount(1);
    await expect(wrong).toContainText("Swimmng");
    await expect(wrong).toHaveAttribute("title", /not one of/);
    await expect(form.locator(".ed-chip").filter({ hasNotText: "Swimmng" })).toHaveCount(2);
    await form.getByRole("button", { name: "Take Swimmng out of Skills" }).click();
    await expect(form.locator(".ed-chip.wrong")).toHaveCount(0);
    await expect(page.locator(".kept")).toContainText("Saved");

    // A cell written with a wrong one: the check refuses it, in the game's words
    const filesNow = async () => (await api(gm, "GET", `/designs/${id}`)).body;
    await expect.poll(async () => Object.values((await filesNow()).files).some((t) => String(t).includes("Stealth;Climbing"))).toBe(true);
    const design = await filesNow();
    const [path, text] = Object.entries(design.files).find(([, t]) => String(t).includes("Stealth;Climbing"));
    const saved = await api(gm, "PUT", `/designs/${id}/files/${path}`, { text: text.replace("Stealth;Climbing", "Stealth;Swimmng"), revision: design.revision });
    const problems = saved.body.check.errors.map((e) => `${e.message}. ${e.help ?? ""}`).join("\n");
    expect(problems).toContain("`Swimmng` is not one of Climbing, Perception, Stealth, Swimming (column `SKILLS`)");
    expect(problems).toContain("did you mean `Swimming`?");
  });
});
