// @ts-check
// A design's own row with a mistake opens in its form (see The Editor in
// docs/page/editor.md): while the design does not load, its own rows are
// still listed under their kinds, as they are written, the one the check
// found a mistake in marked, its mistake shown on its field in the form,
// and mended there. The game is Tryout's foes, whose Skills are one of four.

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, signedIn } = require("./helpers");

test.describe("a design's own row with a mistake", () => {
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

  test("is listed, marked, and mended in its form", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Mistaken ${Date.now().toString(36)}`;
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
    await expect(page.locator(".kept")).toContainText("Saved");

    // Its Skills misspelt, as a GM's text edit or an older design would have it
    const design = (await api(gm, "GET", `/designs/${id}`)).body;
    const [path, text] = Object.entries(design.files).find(([p, t]) => p.endsWith(".csv") && String(t).includes("skilled"));
    const [header, ...rows] = String(text).trimEnd().split("\n");
    const at = header.split(",").indexOf("SKILLS");
    const broken = rows.map((row) => {
      const cells = row.split(",");
      cells[at] = "Swimmng";
      return cells.join(",");
    });
    const saved = await api(gm, "PUT", `/designs/${id}/files/${path}`, { text: `${[header, ...broken].join("\n")}\n`, revision: design.revision });
    expect(saved.body.check.ok).toBe(false);

    // The Editor, opened on a design which does not load, still lists it
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await kinds.getByLabel("Find a kind").fill("foe");
    await kinds.getByRole("button", { name: "Foe", exact: true }).click();
    await expect(page.locator(".ed-list")).toContainText("its rows are listed as they are written");
    await kinds.getByLabel("Find a kind").fill("");
    const row = kinds.locator(".ed-tree-entry", { has: page.getByRole("button", { name: "Skilled", exact: true }) });
    await expect(row).toHaveClass(/mistaken/);
    await expect(row).toContainText("has a mistake");
    // The game's own are listed too, and carry no mark
    await expect(kinds.locator(".ed-tree-entry.mistaken")).toHaveCount(1);
    await expect(kinds.locator(".ed-tree-entry", { has: page.getByRole("button", { name: "Wolf", exact: true }) })).not.toHaveClass(/mistaken/);

    // Its form, with the value as written and the mistake on its field
    await row.getByRole("button", { name: "Skilled", exact: true }).click();
    await asForm(form);
    await expect(form.getByRole("heading", { name: "Skilled" })).toBeVisible();
    const wrong = form.locator(".ed-chip.wrong");
    await expect(wrong).toHaveCount(1);
    await expect(wrong).toContainText("Swimmng");
    await expect(form.locator(".ed-field.wrong .said.error").first()).toContainText("Swimmng");

    // Mended in the form, it is saved, and the mark and the mistake are gone
    await form.getByRole("button", { name: "Take Swimmng out of Skills" }).click();
    const add = form.getByLabel("Add to Skills");
    await add.fill("Swimming");
    await add.press("Enter");
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(form.locator(".ed-chip.wrong")).toHaveCount(0);
    await expect(form.locator(".ed-field.wrong")).toHaveCount(0);
    await expect(kinds.locator(".ed-tree-entry.mistaken")).toHaveCount(0);
    await expect(page.locator(".ed-list")).not.toContainText("its rows are listed as they are written");
    const after = (await api(gm, "GET", `/designs/${id}`)).body;
    expect(String(after.files[path])).toContain("Swimming");
    expect(String(after.files[path])).not.toContain("Swimmng");
  });
});
