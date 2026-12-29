// @ts-check
// The Editor left for another tab and come back to shows what it showed
// (see The Editor's first page and its kinds in docs/page/gm-screen.md):
// the front page, a status, and one of the game's own, which was taken for
// one of the design's and said not to be in its files.

const { expect, test } = require("@playwright/test");
const { firstScreen, inTree, signedIn } = require("./helpers");

test.describe("the Editor come back to", () => {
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

  test("shows what it showed: the first page, a status, and one of the game's own", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Returns ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const tabs = page.locator(".ws-tabs");
    const editor = tabs.getByRole("button", { name: "Editor", exact: true });
    const away = async () => {
      await tabs.getByRole("button", { name: "Files", exact: true }).click();
      await expect(editor).toHaveAttribute("aria-pressed", "false");
      await editor.click();
      await expect(editor).toHaveAttribute("aria-pressed", "true");
    };
    await editor.click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });

    // The first page
    const front = form.getByRole("heading", { name: "What will you make?" });
    await expect(front).toBeVisible();
    await away();
    await expect(front).toBeVisible();

    // A status of the game's
    await kinds.getByRole("button", { name: "Statuses" }).click();
    await page.getByRole("button", { name: /^Show / }).first().click();
    const text = form.locator(".ed-game-text");
    await expect(text).toBeVisible();
    const status = await text.textContent();
    await away();
    await expect(text).toHaveText(status);

    // One of the game's own: it is still there, and nothing says it is not
    await kinds.getByRole("button", { name: "Monster", exact: true }).click();
    await inTree(page, "Goblin");
    await expect(form.locator(".ed-part-of")).toContainText("Part of Duel");
    await away();
    await expect(form).not.toContainText("is not in the design's files");
    await expect(form.getByRole("heading", { name: "Goblin" })).toBeVisible();
    await expect(form.locator(".ed-part-of")).toContainText("Part of Duel");
    await expect(page.getByRole("complementary", { name: "Preview" })).toContainText("Goblin");
  });
});
