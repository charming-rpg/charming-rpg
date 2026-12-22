// The sheet beside the character maker: a group's button, and a distance on
// one line (a play-test of a fifth edition game).
const { test, expect } = require("@playwright/test");
const { api, contrast, signedIn } = require("./helpers");

const next = (page) => page.getByRole("button", { name: "Next", exact: true });

test.describe("the sheet beside the character maker", () => {
  let ann;
  test.beforeEach(async ({ browser }) => {
    ann = await signedIn(browser, "player", { model: "window" });
  });
  test.afterEach(async () => {
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test("a group's button goes where something is still to choose, and is gone once nothing is", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: "Make a Tryout character" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    const scores = page.locator(".wz-wide .sheet-group").filter({ hasText: "Scores" });
    await expect(scores.locator(".sheet-open-step")).toHaveText("Go to Scores");
    await page.getByLabel("Name", { exact: true }).fill("Pip");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Roll");
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    await expect(page.locator(".wz-throw")).toHaveCount(3);
    // Each throw given out once, as creation.spec.js does: a value rolled
    // twice is offered once, and given twice
    const totals = await page.locator(".wz-throw .wz-throw-total").allTextContents();
    const rolled = totals.map((t) => t.replace("= ", "").trim());
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Scores");
    for (const [i, id] of ["MIGHT", "GRACE", "WITS"].entries()) {
      await page.locator(`#wz-pick-${id}`).selectOption(rolled[i]);
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Wares");
    // Done, the group names no step: a button to a step with nothing left
    // to change only sends the player where there is nothing to do
    await expect(scores.locator(".sheet-open-step")).toHaveCount(0);
  });

  test("a change to a label the sheet has twice is said with its box", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: "Make a Tryout character" }).click();
    await page.getByLabel("Name", { exact: true }).fill("Pip");
    await next(page).click();
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    await expect(page.locator(".wz-throw")).toHaveCount(3);
    const totals = await page.locator(".wz-throw .wz-throw-total").allTextContents();
    const rolled = totals.map((t) => t.replace("= ", "").trim());
    await next(page).click();
    for (const [i, id] of ["MIGHT", "GRACE", "WITS"].entries()) {
      await page.locator(`#wz-pick-${id}`).selectOption(rolled[i]);
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Wares");
    // One group is every ware there is, so no All beside it, and no filter
    await expect(page.locator(".wz-pick").first()).toBeVisible();
    await expect(page.locator(".wz-filters")).toHaveCount(0);
    await page.locator(".wz-pick").first().hover();
    const labels = page.locator("#wz-changes .wz-changes-label");
    await expect(labels.filter({ hasText: "Gear: Carried" })).toHaveCount(1);
    await expect(labels.filter({ hasText: "Pack: Carried" })).toHaveCount(1);
  });

  test("a row named for what is in it says both names when a preview changes what is in it", async () => {
    // The maker's recording, 2026-12-15: the main hand's row, named for the
    // weapon in it, showed the Dagger's figures under the Shortsword's name
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: "Make a Tryout character" }).click();
    await page.getByLabel("Name", { exact: true }).fill("Pip");
    await next(page).click();
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    await expect(page.locator(".wz-throw")).toHaveCount(3);
    const totals = await page.locator(".wz-throw .wz-throw-total").allTextContents();
    const rolled = totals.map((t) => t.replace("= ", "").trim());
    await next(page).click();
    for (const [i, id] of ["MIGHT", "GRACE", "WITS"].entries()) {
      await page.locator(`#wz-pick-${id}`).selectOption(rolled[i]);
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Wares");
    await page.locator(".wz-pick").filter({ hasText: "Rope" }).first().click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.mouse.move(0, 0);
    // Adding the Lamp leaves it last: the row changes what it is
    await page.locator(".wz-pick").filter({ hasText: "Lamp" }).first().hover();
    const change = page.locator("#wz-changes li").filter({ hasText: "Rope: worth 0.5" });
    await expect(change).toHaveCount(1);
    await expect(change).toContainText("Lamp: worth 1");
    await expect(change.locator(".wz-changes-label")).toHaveText("Gear");
  });

  test("a distance in a sheet's value keeps its number and unit on one line", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: "Make a Tryout character" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    const call = page.locator(".wz-wide .sheet-row").filter({ hasText: "Calls carry" }).locator(".sheet-value");
    expect(await call.first().textContent()).toContain("60 feet");
  });

  test("a step's instruction is read first: at the text's size and colour, in a box, not among the quiet notes", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: "Make a Tryout character" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    const instruction = page.locator(".wz-step .wz-instruction");
    await expect(instruction).toHaveText("What are you called?");
    const measure = () =>
      instruction.evaluate((node) => {
        const note = document.createElement("p");
        note.className = "wz-quiet";
        note.textContent = "A quiet note";
        node.parentElement.append(note);
        const quiet = getComputedStyle(note);
        const mine = getComputedStyle(node);
        const out = {
          size: parseFloat(mine.fontSize),
          quietSize: parseFloat(quiet.fontSize),
          colour: mine.color,
          quietColour: quiet.color,
          boxed: parseFloat(mine.borderLeftWidth) > 0,
        };
        note.remove();
        return out;
      });
    for (const [width, height, scheme] of [
      [390, 844, "light"],
      [1366, 768, "light"],
      [1366, 768, "dark"],
    ]) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({ colorScheme: scheme });
      const m = await measure();
      expect(m.size, `${width} ${scheme}`).toBeGreaterThan(m.quietSize);
      expect(m.colour, `${width} ${scheme}`).not.toBe(m.quietColour);
      expect(m.boxed).toBe(true);
      expect(await contrast(instruction), `${width} ${scheme}`).toBeGreaterThan(7);
      const box = await instruction.boundingBox();
      expect(box.x + box.width).toBeLessThanOrEqual(width);
    }
  });
});
