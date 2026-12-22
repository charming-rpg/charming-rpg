// @ts-check
// The Editor's form for an attack, as a stat block's (see Forms derived from
// the game system in MVP44.md): a new one is born with no error, and a copy
// names itself; its numbers are in sections and its rare ones folded; its
// preview is a stat block line; the list tells the Bites apart by their
// foe; and a foe's form makes its attack beside its list of them. The game
// is Tryout's foes and their attacks (web-tests/content/systems/tryout).

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, inTree, signedIn } = require("./helpers");

/** The design's one error is that it has no party yet, not an attack's. */
const onlyTheParty = async (page) => {
  const check = page.getByLabel("Check");
  await expect(check).toContainText("1 error");
  await expect(check).toContainText("no characters");
  await expect(check).not.toContainText("ATTACK");
  await expect(check).not.toContainText("`default`");
};

test.describe("the Editor's form for an attack", () => {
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

  test("a new attack has no error, a copy names itself, the rare is folded and the preview is its line", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Attacks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Tryout" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });
    await kinds.getByLabel("Find a kind").fill("foe attack");
    await kinds.getByRole("button", { name: "Foe attack", exact: true }).click();

    // The list tells the attacks of one name apart by whose they are
    await kinds.getByRole("button", { name: "What Foe attack holds" }).click();
    const entries = kinds.locator(".ed-tree-entry");
    await expect(entries.getByRole("button", { name: "Bite (Wolf)", exact: true })).toBeVisible();
    await expect(entries.getByRole("button", { name: "Bite (Marsh hag)", exact: true })).toBeVisible();
    await expect(entries.getByRole("button", { name: "Bite", exact: true })).toHaveCount(0);
    // And one with a name of its own is left as it is
    await expect(entries.getByRole("button", { name: "Claw", exact: true })).toBeVisible();

    // A new one: no Attack to fill, and no error under it
    await page.getByRole("button", { name: "New foe attack" }).click();
    await page.getByLabel("Name of the new foe attack").fill("Fang");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Fang" })).toBeVisible();
    await asForm(form);
    await expect(form.locator('[data-field="ATTACK"]')).toHaveCount(0);
    await expect(page.locator(".kept")).toContainText("Saved");
    await onlyTheParty(page);
    await expect(form.locator(".error, .wrong")).toHaveCount(0);
    await expect(form).not.toContainText("has no `default`");

    // Its numbers are in sections, in words, and the rare is folded
    await expect(form.locator("legend")).toHaveText(["Basics", "Attack", "Damage"]);
    await expect(form.getByText("Reach (feet)", { exact: true })).toBeVisible();
    await expect(form.getByText("Number of dice", { exact: true })).toBeVisible();
    const rare = form.locator("details");
    await expect(rare).toHaveCount(1);
    await expect(rare.locator("summary")).toContainText("Riders and rare cases");
    await expect(rare).not.toHaveAttribute("open", "");
    await expect(form.locator('[data-field="VENOM"]')).toBeHidden();
    await rare.locator("summary").click();
    await expect(form.locator('[data-field="VENOM"]')).toBeVisible();
    await rare.locator("summary").click();

    // The preview is its line, as a stat block has it, not its columns
    await form.locator('input[data-field="DICE_COUNT"]').fill("1");
    await form.locator('input[data-field="DICE_SIDES"]').fill("8");
    await form.locator('input[data-field="DICE_SIDES"]').press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    const preview = page.getByRole("complementary", { name: "Preview" });
    await expect(preview).toContainText("Fang. Reach 5 ft. Hit: 1d8.");
    await expect(preview).not.toContainText("Drawn from its sections");
    await expect(preview).not.toContainText("VENOM");

    // A copy keeps its numbers and names itself, not the one it came from; a
    // rare value opens the fold
    await inTree(page, "Claw");
    await form.getByRole("button", { name: "Copy Claw" }).click();
    await form.getByLabel("Name of the copy of Claw").fill("Rake");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Rake" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await onlyTheParty(page);
    await expect(form.locator("details")).toHaveAttribute("open", "");
    await expect(form.locator('input[data-field="VENOM"]')).toHaveValue("marsh fever");
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    const rake = (await api(gm, "GET", `/designs/${id}/kinds/foe_attacks/entries/rake`)).body;
    // Not the Claw's: the cell is left empty, and the key fills it
    expect(Object.fromEntries(rake.fields).ATTACK).toBe("");
    // Nor its words, which would be stale once its dice change: left empty,
    // so the game writes them from the Rake's own numbers (`not_copied`)
    expect(Object.fromEntries(rake.fields).description).toBe("");
    expect(Object.fromEntries(rake.fields).DICE_SIDES).toBe("4");
    await form.locator('input[data-field="DICE_SIDES"]').fill("10");
    await form.locator('input[data-field="DICE_SIDES"]').press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByRole("complementary", { name: "Preview" })).toContainText("Rake. Reach 5 ft. Hit: 1d10");
    await expect(page.getByRole("complementary", { name: "Preview" })).not.toContainText("Rakes the unwary");

    // Measured by eye at both sizes: the form fits, the fold closed
    await inTree(page, "Fang");
    for (const [width, height] of [
      [1366, 768],
      [1920, 1080],
    ]) {
      await page.setViewportSize({ width, height });
      const room = await form.evaluate((n) => ({ over: n.scrollWidth - n.clientWidth, fields: n.querySelectorAll("input:not([type=hidden]), select, textarea").length }));
      expect(room.over, `${width}x${height}`).toBeLessThanOrEqual(1);
      // Name, key, description, and about a dozen numbers: not fifty
      expect(room.fields, `${width}x${height}`).toBeLessThanOrEqual(14);
    }
    await page.setViewportSize({ width: 1280, height: 860 });
  });

  test("a foe's form makes its attack beside its list of them", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Foes ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Tryout" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });
    await kinds.getByLabel("Find a kind").fill("foe");
    await kinds.getByRole("button", { name: "Foe", exact: true }).click();
    await page.getByRole("button", { name: "New foe" }).click();
    await page.getByLabel("Name of the new foe").fill("Scrapper");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Scrapper" })).toBeVisible();
    await asForm(form);

    // Its Attacks list says where an attack is made, and makes one
    await form.getByRole("button", { name: "New foe attack for Attacks" }).click();
    await form.getByLabel("Name of the new foe attack").fill("Swipe");
    await form.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("button", { name: "Take Swipe out of Attacks" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await onlyTheParty(page);

    // It is an attack of its own, in its own list, with no error
    await kinds.getByLabel("Find a kind").fill("foe attack");
    await kinds.getByRole("button", { name: "Foe attack", exact: true }).click();
    await kinds.getByRole("button", { name: "What Foe attack holds" }).click();
    await expect(kinds.locator(".ed-tree-entry").getByRole("button", { name: "Swipe", exact: true })).toBeVisible();
  });
});
