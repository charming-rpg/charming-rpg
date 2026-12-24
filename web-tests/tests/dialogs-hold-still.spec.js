const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, gmTab, headerButton, play, signedIn, table, worldId } = require("./helpers");

// A dialog holds still (see Dialogs in PAGE.md): the page behind does not
// scroll while one is open, whether the wheel turns over the dialog or over
// the dimmed page, and a dialog taller than the screen scrolls inside itself,
// its title bar with Close always in sight. The recording of a character being
// made (2026-12-15) found a sheet's dialog scrolling the page behind it, its
// title bar scrolling away, and the ending's dialog left the page scrolled
// under it (batch 39 could not make it scroll again).

const SCREENS = [["1366x768", 1366, 768], ["a phone", 390, 844]];

/** The page made long, as a first screen with many characters or a table
 * with a long log is, so it has somewhere to scroll to, and scrolled a
 * little, so scrolling up has somewhere to go too. */
async function longPage(page) {
  await page.evaluate(() => {
    document.getElementById("test-spacer")?.remove();
    const spacer = document.createElement("div");
    spacer.id = "test-spacer";
    spacer.style.height = "4000px";
    document.body.append(spacer);
    scrollTo(0, 60);
  });
  expect(await page.evaluate(() => Math.round(scrollY))).toBe(60);
}

/** Where the page is, and how far across: what opening a dialog leaves. */
const placed = (page) =>
  page.evaluate(() => ({ y: Math.round(scrollY), x: Math.round(document.getElementById("app").getBoundingClientRect().x), width: Math.round(document.getElementById("app").getBoundingClientRect().width) }));

/** Opens a dialog by its button, with the page long and scrolled, and says
 * where the page was. A press by script, as a click would scroll it into view. */
async function opening(page, button) {
  await longPage(page);
  const was = await placed(page);
  await button.dispatchEvent("click");
  return was;
}

/** What holding still is, for the dialog open now: the page is where it was
 * as the dialog opened, and stays where it was under the wheel, over the
 * dialog and beside it; and with the body made taller than the screen, it
 * scrolls and the title bar stays in sight. */
async function holdsStill(page, label, was) {
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const view = page.viewportSize();
  const at = () => page.evaluate(() => Math.round(scrollY));
  expect(await placed(page), `${label}: the page as the dialog opened`).toEqual(was);
  const before = was.y;
  const box = await dialog.boundingBox();
  // Over the dialog, down and up, and over the page beside it
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, 900);
  await page.mouse.wheel(0, -900);
  await page.mouse.wheel(0, 900);
  await page.mouse.move(2, view.height - 2);
  await page.mouse.wheel(0, 900);
  await page.waitForTimeout(300);
  expect(await at(), `${label}: the page's scroll with the wheel turned`).toBe(before);
  const right = await page.evaluate(() => Math.round(document.getElementById("dialog").getBoundingClientRect().right));
  // The body, made taller than the screen
  await page.evaluate(() => {
    const filler = document.createElement("div");
    filler.id = "test-filler";
    filler.style.cssText = "height:3000px;flex:none";
    document.getElementById("dialog-body").append(filler);
  });
  await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/dialog-${label.replace(/[^a-z0-9]+/gi, "-")}.png` });
  const tall = await dialog.boundingBox();
  expect(tall.height, `${label}: the dialog is no taller than the screen`).toBeLessThanOrEqual(view.height);
  await page.mouse.move(tall.x + tall.width / 2, tall.y + tall.height / 2);
  await page.mouse.wheel(0, 5000);
  await page.waitForTimeout(300);
  const state = await page.evaluate(() => {
    const d = document.getElementById("dialog");
    const body = document.getElementById("dialog-body");
    const bar = d.querySelector("header").getBoundingClientRect();
    const close = document.getElementById("dialog-close").getBoundingClientRect();
    return {
      body: Math.round(body.scrollTop),
      dialog: Math.round(d.scrollTop),
      bar: [Math.round(bar.top), Math.round(bar.bottom)],
      close: [Math.round(close.top), Math.round(close.bottom)],
      dialogTop: Math.round(d.getBoundingClientRect().top),
      right: Math.round(d.getBoundingClientRect().right),
      scrollY: Math.round(scrollY),
    };
  });
  expect(state.body, `${label}: the body scrolls`).toBeGreaterThan(100);
  expect(state.dialog, `${label}: the dialog itself does not scroll`).toBe(0);
  expect(state.bar[0], `${label}: the title bar stays where it was`).toBeGreaterThanOrEqual(0);
  expect(state.bar[1], `${label}: the title bar is in sight`).toBeLessThanOrEqual(view.height);
  expect(state.close[0]).toBeGreaterThanOrEqual(state.dialogTop);
  expect(state.scrollY, `${label}: the page's scroll with the dialog scrolled`).toBe(before);
  expect(state.right, `${label}: the dialog's place`).toBe(right);
  await page.evaluate(() => document.getElementById("test-filler")?.remove());
}

test.describe("dialogs hold the page still", () => {
  let gm, player;
  const made = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    for (const id of made) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  for (const [name, width, height] of SCREENS) {
    test(`a library character's sheet, on ${name}, scrolls inside itself with its title bar in sight, and the page stays`, async () => {
      const title = worldId("Held");
      const created = await api(player, "POST", "/characters", { system: "tryout", name: title, attributes: { MIGHT: { kind: "number", value: "3" } } });
      expect(created.status).toBe(201);
      made.push(created.body.id);
      await player.page.setViewportSize({ width, height });
      await firstScreen(player);
      const was = await opening(player.page, player.page.locator(".who").filter({ hasText: title }).getByRole("button", { name: `View ${title}` }));
      await holdsStill(player.page, `the sheet of ${title} on ${name}`, was);
      await player.page.keyboard.press("Escape");
      await expect(player.page.getByRole("dialog")).toBeHidden();
      // Closed, the page scrolls as it did, and is not moved across
      expect(await player.page.evaluate(() => document.documentElement.style.overflow)).toBe("");
      await player.page.evaluate(() => scrollTo(0, 200));
      expect(await player.page.evaluate(() => Math.round(scrollY))).toBe(200);
    });
  }

  test("the Timeline, People and the ending's reading, in a world, hold the page still on a screen and a phone", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    for (const [name, width, height] of SCREENS) {
      await gm.page.setViewportSize({ width, height });
      await gmTab(gm, "Log");
      let was = await opening(gm.page, await headerButton(gm, "Timeline"));
      await holdsStill(gm.page, `the Timeline on ${name}`, was);
      await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
      await expect(gm.page.getByRole("dialog")).toBeHidden();
      was = await opening(gm.page, await headerButton(gm, "People"));
      await holdsStill(gm.page, `People on ${name}`, was);
      await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
      await expect(gm.page.getByRole("dialog")).toBeHidden();
    }
    // The ending, read aloud, on the tab it was seen on
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await (await headerButton(gm, "End the scenario...")).click();
    const end = gm.page.getByRole("dialog");
    await end.locator("label.ending").filter({ hasText: "Red wins" }).getByRole("radio").check();
    await end.getByRole("button", { name: "End the scenario" }).click();
    await expect(end).toBeHidden();
    // The ending as the server says it comes after the dialog closes, and
    // would draw over the long one put in its place
    await expect.poll(() => gm.page.evaluate(() => window.charming.session.summary.ending?.read_aloud)).toContain("The crowd roars");
    const long = Array.from({ length: 12 }, (_, i) => `Paragraph ${i + 1}: the crowd roars, and the sand drinks the last of the light.`).join("\n\n");
    await gm.page.evaluate((text) => {
      const { session, render } = window.charming;
      session.summary.ending = { ...session.summary.ending, read_aloud: text };
      render();
    }, long);
    for (const tab of ["Map", "Party", "Log"]) {
      await gmTab(gm, tab);
      const was = await opening(gm.page, gm.page.locator(".notices").getByRole("button", { name: "Read the ending aloud" }));
      await expect(gm.page.getByRole("dialog")).toContainText("Paragraph 12:");
      await holdsStill(gm.page, `the ending on ${tab}`, was);
      await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
      await expect(gm.page.getByRole("dialog")).toBeHidden();
    }
  });
});
