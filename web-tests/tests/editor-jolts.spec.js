// @ts-check
// The Editor's small jolts (see What a review of the Editor found in
// BACKLOG.md): a notice does not push the columns down, a check's error
// is said on the Editor, saying a design with no characters is not the
// fault of what was just made, and the guide opens the Editor on its
// first page.

const { expect, test } = require("@playwright/test");
const { firstScreen, signedIn } = require("./helpers");

test.describe("the Editor's small jolts", () => {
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

  test("a notice keeps the columns where they are, the check is said, and the guide opens the first page", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Jolts ${Date.now().toString(36)}`;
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
    await expect(form.getByRole("heading", { name: "What will you make?" })).toBeVisible();

    // The check's error, on the Editor, and not the monster's
    await form.getByRole("button", { name: "New monster" }).click();
    await page.getByLabel("Name of the new monster").fill("Jolt");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    const checked = page.locator(".ed-checked");
    await expect(checked).toContainText("it is not in what you made here");
    await expect(checked).toContainText("no characters yet");

    // A notice of a making keeps the columns where they are
    await kinds.getByRole("button", { name: "What to make" }).click();
    await expect(page.locator(".ed > .said")).toHaveText("");
    const top = async () => (await kinds.boundingBox()).y;
    const before = await top();
    await form.getByRole("button", { name: "New monster" }).click();
    await page.getByLabel("Name of the new monster").fill("Jolt two");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(page.locator(".ed > .said")).toContainText("Made Jolt two");
    expect(await top()).toBe(before);

    await checked.getByRole("button", { name: "Make a character in the Party tab" }).click();
    await page.getByRole("button", { name: "Guide me" }).click();
    await page.getByRole("button", { name: /The cast/ }).first().click();

    // The guide's way to the Editor is its first page, not the last kind
    await page.getByRole("button", { name: "The Editor", exact: true }).click();
    await expect(form.getByRole("heading", { name: "What will you make?" })).toBeVisible();
  });
});
