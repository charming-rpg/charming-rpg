// A companion made as a character is made, seen on its sheet (see Companions in docs/engine/characters.md).
const { test, expect } = require("@playwright/test");
const { api, signedIn } = require("./helpers");

const sheet = (page) => page.locator("#wz-side .wz-wide");
const next = (page) => page.getByRole("button", { name: "Next", exact: true });

async function onTo(page, name) {
  await next(page).click();
  await expect(page.locator(".wz-step h2")).toHaveText(name);
}

test.describe("a companion made with a character", () => {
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

  test("a hireling chosen, its strength and hit points rolled, is on the sheet, and goes with the character", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /^Make a Retinue/ }).click();
    await page.getByLabel("Name").fill("Maren");
    await onTo(page, "Hireling");
    // None yet: the sheet has its list, and "None"
    await expect(sheet(page)).not.toContainText("Porter");
    await page.locator(".wz-pick").filter({ hasText: "Porter" }).click();
    // Chosen, it is on the sheet before it is rolled for
    await expect(sheet(page)).toContainText("Porter");
    await onTo(page, "Hireling's strength");
    await page.getByRole("button", { name: /^Roll 2d6/ }).click();
    await expect(page.locator(".wz-die")).toHaveCount(2);
    await onTo(page, "Hireling's hit points");
    await page.getByRole("button", { name: /^Roll 1d6/ }).click();
    await expect(page.locator(".wz-die")).toHaveCount(1);
    await onTo(page, "Review");
    await expect(sheet(page)).toContainText("Porter");
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Maren is in your library")).toBeVisible();
    // The finished character carries it, as the library keeps it
    const { body } = await api(ann, "GET", "/characters?system=retinue");
    const made = body.systems[0].characters.find((c) => c.name === "Maren");
    const kept = made.items.find((i) => i.companion);
    expect(kept.definition).toBe("porter");
    expect(Object.keys(kept.values).sort()).toEqual(["HP", "STR"]);
    await api(ann, "DELETE", `/characters/${made.id}`);
  });
});
