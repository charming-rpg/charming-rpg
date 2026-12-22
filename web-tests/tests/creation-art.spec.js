// A picture on a definition offered in a step, drawn on its option in the
// character maker, and beside a sheet's row naming what was chosen (see An
// option's picture in docs/page/making-a-character.md).
const { test, expect } = require("@playwright/test");
const { api, signedIn } = require("./helpers");

const next = (page) => page.getByRole("button", { name: "Next", exact: true });

test.describe("pictures in the character maker", () => {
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

  test("an option with a picture shows it, and one with none shows none", async () => {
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

    const rope = page.locator(".wz-pick", { hasText: "Rope" });
    const art = rope.locator("img.wz-art");
    // Its name is its alt text, it comes from the game system's art, and it
    // loads as it is shown
    await expect(art).toHaveAttribute("alt", "Rope");
    await expect(art).toHaveAttribute("src", "art/tryout/rope.webp");
    await expect(art).toHaveAttribute("loading", "lazy");
    await expect.poll(() => art.evaluate((img) => img.complete && img.naturalWidth)).toBeGreaterThan(0);
    await expect(page.locator(".wz-pick", { hasText: "Lamp" }).locator("img.wz-art")).toHaveAttribute("src", "art/tryout/lamp.webp");
    // Cropped around where its definition says its subject is (`image_focus`,
    // 15), the lamp's, which says none, around the middle
    await expect(art).toHaveCSS("object-position", /^50% 15%$/);
    await expect(page.locator(".wz-pick", { hasText: "Lamp" }).locator("img.wz-art")).toHaveCSS("object-position", "50% 45%");
    // The candle has none, and keeps no room for one
    await expect(page.locator(".wz-pick", { hasText: "Candle" }).locator("img")).toHaveCount(0);
    // Across the card, one height whatever the picture, inside the card
    const box = await art.boundingBox();
    const card = await rope.boundingBox();
    expect(box.height).toBeGreaterThan(40);
    expect(box.width).toBeGreaterThan(card.width * 0.8);

    // What is chosen is shown beside the sheet's row naming it
    await rope.click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    const shown = page.locator(".sheet-row").filter({ hasText: "First ware" }).first();
    await expect(shown.locator("img.sheet-row-art")).toHaveAttribute("src", "art/tryout/rope.webp");
    await expect(shown.locator(".sheet-value")).toHaveText("Rope");
    await expect(shown.locator("img.sheet-row-art")).toHaveAttribute("alt", "");
  });
});
