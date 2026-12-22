// @ts-check
// The Editor opens on blocks: a row of a table drawn as a block, each of
// its values in a socket and written to its cell, the game's own to read,
// and the form a click away

const { expect, test } = require("@playwright/test");
const { answered, asForm, asked, firstScreen, inTree, signedIn } = require("./helpers");

test.describe("the Editor in blocks", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterAll(async () => {
    await gm?.context.close();
  });

  test("a row of a table is a block, each value written to its cell, and the game's own is read in one", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Stones ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Item", exact: true }).click();
    const form = page.getByRole("region", { name: "Form" });

    // The game's own, a row of its table, as a block to read: its values
    // in their sockets, which cannot be changed, and Copy to change one
    await inTree(page, "Stone");
    const stoneAs = form.getByRole("group", { name: "Show Stone as" });
    await expect(stoneAs.getByRole("button", { name: "Blocks" })).toHaveAttribute("aria-pressed", "true");
    const stone = form.getByRole("region", { name: "definition stone" });
    await expect(stone.getByLabel("BONK of definition stone")).toHaveValue("1");
    await expect(stone.getByLabel("BONK of definition stone")).toBeDisabled();
    await expect(stone.getByRole("button", { name: "Remove definition stone" })).toBeHidden();
    await expect(form.getByRole("button", { name: /^Open .* in the blocks$/ })).toHaveCount(0);

    // Copied, the design's own row is a block to change
    await form.getByRole("button", { name: "Copy Stone" }).click();
    await form.getByLabel("Name of the copy of Stone").fill("Big stone");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Big stone" })).toBeVisible();
    const big = form.getByRole("region", { name: "definition big_stone" });
    const bonk = big.getByLabel("BONK of definition big_stone");
    await expect(bonk).toHaveValue("1");
    await expect(bonk).toBeEnabled();
    await bonk.fill("4");
    await bonk.press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    // Text is written as it is, in its cell, with no quotes
    const description = big.getByLabel("description of definition big_stone");
    await description.fill("A big rock, two hands");
    await description.press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/editor-row-blocks.png` });
    }

    // The form says the same, a click away, and the choice is kept from
    // one shown to the next
    await asForm(form);
    await expect(form.locator('[data-field="BONK"]')).toHaveValue("4");
    await expect(form.locator('[data-field="description"]')).toHaveValue("A big rock, two hands");
    await inTree(page, "Stone");
    await expect(form.getByRole("group", { name: "Show Stone as" }).getByRole("button", { name: "Form" })).toHaveAttribute("aria-pressed", "true");
    await form.getByRole("group", { name: "Show Stone as" }).getByRole("button", { name: "Blocks" }).click();
    await inTree(page, "Big stone");

    // As text, the row in the design's own table
    await form.getByRole("button", { name: "Go to text" }).click();
    await expect(page.getByLabel("Text of items.csv")).toHaveValue(/\nbig_stone,Big stone,"A big rock, two hands",[^\n]*,4,10\n/);
    await page.getByRole("button", { name: "Editor" }).click();

    // The block's × takes the row out, asked once
    await inTree(page, "Big stone");
    await form.getByRole("region", { name: "definition big_stone" }).getByRole("button", { name: "Remove definition big_stone" }).click();
    await answered(page, "Take it out");
    expect((await asked(page)).filter((q) => q.yes === "Take it out")).toHaveLength(1);
    await expect(page.getByRole("navigation", { name: "Kinds" })).not.toContainText("Big stone");
    await expect(page.locator(".kept")).toContainText("Saved");
    await page.getByRole("button", { name: "Files" }).click();
    await page.getByRole("button", { name: "Open items.csv" }).click();
    await expect(page.getByLabel("Text of items.csv")).not.toHaveValue(/big_stone/);

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });
});
