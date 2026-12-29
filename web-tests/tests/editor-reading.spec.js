// @ts-check
// The Editor's words for the game's own and a copy of it (see What a review
// of the Editor found in BACKLOG.md): "Part of" the game, with where it is
// written for designers, folded; its values read as text, not as boxes; a
// copy's notice saying it can be changed, its values fields beside the
// game's, which are text; and each "?" a plain sentence first, 24 pixels at
// least, with what reads the field for designers, folded.

const { expect, test } = require("@playwright/test");
const { asForm, firstScreen, inTree, signedIn } = require("./helpers");

test.describe("the Editor's reading of the game's own", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterAll(async () => {
    await gm?.context.close();
  });

  test("the game's own is Part of the game, read as text, and its copy has fields and a plain ?", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Reading ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Item", exact: true }).click();
    const form = page.getByRole("region", { name: "Form" });

    // The game's own: its game's name, and where it is written folded
    await inTree(page, "Stone");
    await asForm(form);
    await expect(form.locator(".ed-part-of")).toContainText("Part of Uugh!");
    await expect(form.locator(".ed-part-of")).not.toContainText("items.csv");
    const designers = form.locator("details.ed-designers");
    await expect(designers).not.toHaveAttribute("open", "");
    await designers.locator("summary").click();
    await expect(designers).toContainText(/items\.csv, line \d+/);
    await expect(form.locator("input:not([type=hidden]), textarea, select")).toHaveCount(0);
    // Empty values are left out: Stone has no tags beyond its own
    const labels = await form.locator(".ed-read dt").allTextContents();
    expect(labels.length).toBeGreaterThan(0);
    await expect(form.locator(".ed-read dd:empty")).toHaveCount(0);
    // Uugh!'s items have no card of the game's: the values are not folded
    await expect(form.getByRole("button", { name: "Its values" })).toHaveCount(0);
    await expect(form.locator(".ed-read dt").first()).toBeVisible();

    // Its read-only block has no pill round its values; the copy's have
    await form.getByRole("group", { name: "Show Stone as" }).getByRole("button", { name: "Blocks" }).click();
    const readBackground = await form.getByLabel("BONK of definition stone").evaluate((e) => getComputedStyle(e).backgroundColor);
    expect(readBackground).toBe("rgba(0, 0, 0, 0)");

    await form.getByRole("button", { name: "Copy Stone" }).click();
    await form.getByLabel("Name of the copy of Stone").fill("Reading stone");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(page.locator(".ed > .said")).toContainText("It is yours now: change any of its values.");
    const bonk = form.getByLabel("BONK of definition reading_stone");
    await expect(bonk).toBeEnabled();
    const ownBackground = await bonk.evaluate((e) => getComputedStyle(e).backgroundColor);
    expect(ownBackground).not.toBe("rgba(0, 0, 0, 0)");

    // "?": at least 24 pixels, a plain sentence, then the program's side
    await asForm(form);
    const why = form.getByRole("button", { name: "Why Throw modifier?" });
    const box = await why.boundingBox();
    expect(box?.width).toBeGreaterThanOrEqual(24);
    expect(box?.height).toBeGreaterThanOrEqual(24);
    await why.click();
    const field = form.locator(".ed-field", { has: page.getByRole("button", { name: "Why Throw modifier?" }) });
    const said = field.locator(".ed-why");
    await expect(said).toBeVisible();
    const fold = said.locator("details.ed-designers");
    await expect(fold).not.toHaveAttribute("open", "");
    await expect(said.locator("> p")).not.toHaveText("");
    await fold.locator("summary").click();
    await expect(fold).toContainText(/The action Throw \([^)]*\.charmrpg:\d+\) reads it\./);
  });

  test("the game's own with a card opens on it, its values one press away, closed for each one chosen", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Carded ${Date.now().toString(36)}`;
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
    const preview = page.getByRole("complementary", { name: "Preview" });
    await kinds.getByLabel("Find a kind").fill("foe attack");
    await kinds.getByRole("button", { name: "Foe attack", exact: true }).click();
    await kinds.getByRole("button", { name: "What Foe attack holds" }).click();

    // Its sheet, once, in the form itself and not at its side, with Copy
    // above it and its values folded away
    await inTree(page, "Claw");
    await expect(preview).toContainText("Claw");
    await expect(preview.locator(".sheet")).toBeVisible();
    await expect(preview).toHaveCount(1);
    await expect(preview).toHaveCSS("float", "none");
    await expect(preview.getByRole("heading", { name: "Preview" })).toBeHidden();
    await expect(form.getByRole("button", { name: "Copy Claw" })).toBeVisible();
    const top = async (l) => (await l.boundingBox()).y;

    // The card starts high on a laptop's screen, the notice's line kept
    await page.setViewportSize({ width: 1366, height: 768 });
    await page.evaluate(() => window.scrollTo(0, 0));
    expect(await top(preview.locator(".sheet"))).toBeLessThanOrEqual(530);
    await page.setViewportSize({ width: 1280, height: 860 });

    const values = form.getByRole("button", { name: "Its values" });
    const fold = form.locator(".ed-values");
    await expect(values).toHaveAttribute("aria-expanded", "false");
    await expect(fold).toHaveCount(0);
    expect(await top(form.getByRole("button", { name: "Copy Claw" }))).toBeLessThan(await top(preview));

    // Its card's parts one under another, and Whole sheet still in reach
    await preview.getByRole("button", { name: "Card", exact: true }).click();
    await expect(preview.locator(".sheet-form")).toHaveCSS("display", "grid");
    // As wide as a card, not what Card and Whole sheet leave of one
    expect((await preview.locator(".sheet-form").boundingBox()).width).toBeGreaterThanOrEqual(300);
    await preview.getByRole("button", { name: "Whole sheet" }).click();
    await expect(preview.locator(".sheet-form")).toHaveCount(0);

    // Kinds taller than the form leave no gap above it
    await kinds.evaluate((n) => (n.style.minHeight = "2000px"));
    const heading = await page.locator(".ed-list").boundingBox();
    expect((await form.boundingBox()).y - (heading.y + heading.height)).toBeLessThanOrEqual(20);
    await kinds.evaluate((n) => (n.style.minHeight = ""));

    // One press opens them, above the card, the button where it was
    const at = await values.boundingBox();
    await values.click();
    await expect(values).toHaveAttribute("aria-expanded", "true");
    await expect(fold.getByRole("region", { name: "definition hag_claw" })).toBeVisible();
    expect(await values.boundingBox()).toEqual(at);
    expect(await top(fold)).toBeLessThan(await top(preview));

    // The next chosen is closed again, and so is the first chosen again
    await inTree(page, "Bite (Wolf)");
    await expect(preview).toContainText("Bite");
    await expect(fold).toHaveCount(0);
    await values.click();
    await inTree(page, "Claw");
    await expect(preview).toContainText("Claw");
    await expect(fold).toHaveCount(0);

    // Form, or Blocks, opens them, even once closed again
    await asForm(form);
    await expect(fold.locator(".ed-read dt").first()).toBeVisible();
    await values.click();
    await expect(fold).toHaveCount(0);
    await asForm(form);
    await expect(fold).toBeVisible();

    // The design's own copy keeps its preview at the side
    await form.getByRole("button", { name: "Copy Claw" }).click();
    await form.getByLabel("Name of the copy of Claw").fill("Talon");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Talon" })).toBeVisible();
    await expect(preview).toHaveCSS("float", "right");
    await expect(values).toHaveCount(0);
  });
});
