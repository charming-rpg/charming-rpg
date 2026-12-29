// @ts-check
// Long text written as a heredoc, `<<-EOT` to `EOT`, is text to the
// Editor: shown as its lines, in the blocks and the form, and written back
// as a heredoc, so the file keeps its form (see The Editor's flags and
// hints in docs/page/gm-screen.md).

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, inTree, signedIn } = require("./helpers");

test.describe("text written as a heredoc", () => {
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

  test("is shown as its lines, and changed, stays a heredoc", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Heredoc ${Date.now().toString(36)}`;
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
    await kinds.getByRole("button", { name: "Monster", exact: true }).click();

    // The game's own opens on its card, its values a press away: its
    // description in the blocks is its two lines
    await inTree(page, "Goblin");
    await form.getByRole("button", { name: "Its values" }).click();
    const goblin = form.getByRole("region", { name: "definition goblin" });
    await expect(goblin.getByLabel("description of definition goblin")).toHaveValue("A small, quick thing, all teeth.\nIt runs when it is hurt.");

    // Copied, its form shows the text, and a change is written as a heredoc
    await form.getByRole("button", { name: "Copy Goblin" }).click();
    await form.getByLabel("Name of the copy of Goblin").fill("Cave goblin");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Cave goblin" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await asForm(form);
    const description = form.locator('[data-field="description"]');
    await expect(description).toHaveValue("A small, quick thing, all teeth.\nIt runs when it is hurt.");
    await description.fill("A small cave thing.\nIt hides in the dark.");
    await description.press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");

    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    const files = (await api(gm, "GET", `/designs/${made.id}`)).body.files;
    const text = Object.values(files).find((t) => t.includes('definition "cave_goblin"'));
    expect(text).toContain("description = <<-EOT\n    A small cave thing.\n    It hides in the dark.\n  EOT");
    expect(text).not.toContain('"A small cave thing.');
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });
});
