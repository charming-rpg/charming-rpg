// Printing a sheet (see Printing a sheet in docs/page/sheets-and-themes.md): Print, wherever a sheet
// opens, draws every page of it one after another for the browser's print
// dialog, whose Save as PDF makes the file; and on paper nothing can be
// pressed, nothing runs over the page's width, and each page of the sheet has
// a sheet of paper of its own.
const fs = require("node:fs");
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, play, signedIn, table, worldId } = require("./helpers");

/** A PDF's pages, counted from its page objects. */
const pagesOf = (pdf) => (pdf.toString("latin1").match(/\/Type\s*\/Page[^s]/g) ?? []).length;

/** The page's print, with the dialog stood in for by a count, so the test
 * sees what the page drew for it. */
async function pressPrint(page, dialog) {
  await page.evaluate(() => {
    window.__printed = 0;
    window.print = () => {
      window.__printed += 1;
    };
  });
  await dialog.getByRole("button", { name: "Print", exact: true }).click();
  await page.waitForFunction(() => window.__printed === 1);
}

/** Asserts what a printed sheet is, on paper `width` CSS pixels wide, and
 * says its pages' texts. */
async function onPaper(page, width, colourScheme) {
  await page.setViewportSize({ width, height: 1000 });
  await page.emulateMedia({ media: "print", colorScheme: colourScheme });
  const sheet = page.locator("#print-sheet");
  await expect(sheet).toBeVisible();
  // The page around it is not printed
  await expect(page.locator("#dialog")).toBeHidden();
  await expect(page.locator("#app")).toBeHidden();
  // Nothing on it can be pressed, and the dotted line of a value which
  // explains itself is gone
  expect(await sheet.locator("button, input, textarea, select").evaluateAll((all) => all.filter((e) => e.offsetParent !== null || getComputedStyle(e).display !== "none").length)).toBe(0);
  await expect(sheet.locator(".asks, .sheet-tabs, .sheet-search, .sheet-compact, .sheet-act")).toHaveCount(0);
  // Nothing runs over the page's width
  const over = await sheet.evaluate((root, w) => {
    const out = [];
    for (const e of root.querySelectorAll("*")) {
      const box = e.getBoundingClientRect();
      if (box.width > 0 && box.right > w + 1) {
        out.push(`${e.className || e.tagName} ${Math.round(box.right)}`);
      }
    }
    return { out, wide: document.documentElement.scrollWidth - w };
  }, width);
  expect(over.out).toEqual([]);
  expect(over.wide).toBeLessThanOrEqual(1);
}

test.describe("printing a sheet", () => {
  let gm, player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterAll(async () => {
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  test("a library character's card prints every page, whole, on paper of either size", async () => {
    const name = worldId("Printed");
    const made = await api(player, "POST", "/characters", { system: "tryout", name, attributes: { MIGHT: { kind: "number", value: "3" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    const { page } = player;
    await firstScreen(player);
    await page.locator(".who").filter({ hasText: name }).getByRole("button", { name: `View ${name}` }).click();
    const dialog = page.getByRole("dialog");
    // A page the reader is not on is printed too, and a note is read, not typed
    await dialog.getByRole("tab", { name: "About" }).click();
    await dialog.getByLabel("Story", { exact: true }).fill("Born on the *marsh*.");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog.getByRole("status")).toHaveText("Saved.");
    await dialog.getByRole("tab", { name: "Main" }).click();
    const sheet = page.locator("#print-sheet");
    // A4's width less its margins, then US Letter's, each in both schemes
    for (const [paper, width, scheme] of [["a4", 704, "light"], ["letter", 725, "dark"]]) {
      // Making a PDF ends the print, as the dialog closing does, so each
      // paper is printed anew
      await page.emulateMedia({ media: "screen" });
      await page.setViewportSize({ width: 1366, height: 768 });
      await pressPrint(page, dialog);
      await expect(sheet.locator(".sheet-print-page")).toHaveCount(2);
      await expect(sheet.locator(".sheet-print-page-title")).toHaveText(["Main", "About"]);
      await expect(sheet.locator("h1.sheet-title")).toHaveText(name);
      await expect(sheet.locator(".sheet-notes-read em")).toHaveText("marsh");
      await onPaper(page, width, scheme);
      const pdf = await page.pdf({ format: paper === "a4" ? "A4" : "Letter", margin: { top: "12mm", bottom: "12mm", left: "12mm", right: "12mm" }, printBackground: true });
      fs.writeFileSync(`${process.env.CHARMING_WEB_RESULTS}/sheet-${paper}.pdf`, pdf);
      expect(pdf.subarray(0, 5).toString()).toBe("%PDF-");
      // Each page of the sheet has paper of its own
      expect(pagesOf(pdf)).toBe(2);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/sheet-print-${paper}.png`, fullPage: true });
    }

    // On screen it is not there, and once printed it is gone
    await page.emulateMedia({ media: "screen" });
    await expect(sheet).toBeHidden();
    await page.setViewportSize({ width: 1366, height: 768 });
    await page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
    await expect(sheet).toHaveCount(0);
    // The sheet on screen is as it was: its pages as tabs
    await expect(dialog.getByRole("tab", { name: "About" })).toBeVisible();
    await page.keyboard.press("Escape");
  });

  test("a player's own sheet in a world has Print, and its values do not explain themselves on paper", async () => {
    const id = await table(gm, "tryout_turns", [player], "tryout");
    await play(player, id, "Ash");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet", exact: true }).click();
    const dialog = page.getByRole("dialog");
    // Its values explain themselves on screen
    await expect(dialog.locator(".asks").first()).toBeVisible();
    await pressPrint(page, dialog);
    const sheet = page.locator("#print-sheet");
    await expect(sheet.locator(".sheet-print-page")).toHaveCount(2);
    await page.setViewportSize({ width: 704, height: 1000 });
    await onPaper(page, 704, "light");
    await expect(sheet).toContainText("Might");
    await page.emulateMedia({ media: "screen" });
    await page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
    // Closing and opening it again leaves one print, not two
    await page.setViewportSize({ width: 1366, height: 768 });
    await expect(page.locator("#print-sheet")).toHaveCount(0);
  });
  /** A sheet printed, as the others are: both pages, whole, on paper, named
   * by its character, and taken away once printed. */
  async function printsWhole(page, name) {
    const dialog = page.getByRole("dialog");
    await expect(dialog.locator(".sheet")).toBeVisible();
    await pressPrint(page, dialog);
    const sheet = page.locator("#print-sheet");
    await expect(sheet.locator(".sheet-print-page")).toHaveCount(2);
    await expect(sheet.locator(".sheet-print-page-title")).toHaveText(["Main", "About"]);
    await expect(sheet.locator("h1.sheet-title")).toHaveText(name);
    await onPaper(page, 704, "light");
    await page.emulateMedia({ media: "screen" });
    await page.setViewportSize({ width: 1366, height: 768 });
    await page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
    await expect(sheet).toHaveCount(0);
  }

  test("the GM's sheet dialog, of a character a player shows, has Print, and prints whole", async () => {
    const id = await table(gm, "tryout_turns", [player], "tryout");
    const name = worldId("Shown");
    const made = await api(player, "POST", "/characters", { system: "tryout", name, attributes: { MIGHT: { kind: "number", value: "3" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    expect((await api(player, "PUT", `/characters/${made.body.id}/shown`, { shown: true })).status).toBe(200);
    expect(id).toBeTruthy();
    await firstScreen(gm);
    const { page } = gm;
    await page.getByRole("button", { name: "GM page" }).click();
    await page.getByRole("tab", { name: /^My Players/ }).click();
    const card = page.locator(".gm-player").filter({ hasText: "player@example.org" });
    await card.getByRole("button", { name: `${name}'s sheet` }).click();
    await expect(page.getByRole("dialog")).toContainText("Might");
    await printsWhole(page, name);
  });

  test("a person's sheet in People, an offered character's, has Print, and prints whole", async () => {
    const id = await table(gm, "tryout_turns", [player], "tryout");
    const name = worldId("Offered");
    const made = await api(player, "POST", "/characters", { system: "tryout", name, attributes: { MIGHT: { kind: "number", value: "3" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    expect((await api(player, "POST", `/worlds/${id}/seats/ash`, { library: made.body.id })).status).toBe(200);
    await enter(gm, id);
    const { page } = gm;
    await page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await dialog.locator(".offer").filter({ hasText: name }).getByRole("button", { name: `Read ${name}'s sheet` }).click();
    await printsWhole(page, name);
    await dialog.getByRole("button", { name: "Back to People" }).click();
    await dialog.locator(".offer").filter({ hasText: name }).getByRole("button", { name: "Refuse" }).click();
  });
});
