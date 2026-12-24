// The workshop's small things (see The workshop in PAGE.md): asking in the
// page's own dialog and not the browser's, the header on one row, the
// encounter builder's order below 1,500 pixels, and the guide's skipped
// steps kept.
const { expect, test } = require("@playwright/test");
const { answerWith, api, firstScreen, inBuilder, signedIn } = require("./helpers");

test.describe("the workshop, tidied", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** A design copied from one of Duel's scenarios, opened. */
  const design = async (from, then = "Show me everything") => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Tidy ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    if (from) {
      await workshop.getByLabel("Start from").selectOption({ label: `A copy of ${from}` });
    }
    await workshop.getByLabel(then).check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  const removed = async (name) => {
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  test("taking something out asks in the page's own dialog, with named buttons, and the browser's box is never used", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    const boxes = [];
    page.removeAllListeners("dialog");
    page.on("dialog", (d) => {
      boxes.push(d.message());
      d.accept();
    });

    // A file: asked by its name, and the choice is the GM's. The test presses
    // the buttons itself, so the page's questions are held for it.
    await answerWith(page, "hold");
    await page.getByRole("button", { name: "Remove this file" }).click();
    const dialog = page.getByRole("alertdialog");
    await expect(dialog.getByRole("heading", { name: /^Remove .+\.charmrpg\?$/ })).toBeVisible();
    await expect(dialog.getByRole("button", { name: "Remove file" })).toHaveClass(/danger/);
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog).toBeHidden();
    await page.getByRole("button", { name: "Remove this file" }).click();
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    // An attribute taken out, in the structure, which asks the same way
    await page.getByLabel("View").selectOption("structure");
    await page.getByLabel("More for `gm`").first().click();
    await page.getByRole("button", { name: "Remove `gm`" }).first().click();
    await expect(dialog.getByRole("heading", { name: /^Take `gm` out\?$/ })).toBeVisible();
    await expect(dialog.getByRole("button", { name: "Take it out" })).toBeVisible();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog).toBeHidden();

    expect(boxes).toEqual([]);
    page.removeAllListeners("dialog");
    page.on("dialog", (d) => d.accept());
    await removed(name);
  });

  test("a question asked over an open dialog leaves that dialog in place, whichever way it is answered", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    await answerWith(page, "hold");
    await page.getByRole("button", { name: "Versions" }).click();
    const open = page.getByRole("dialog");
    await expect(open.getByText(/^Revision 1,/)).toBeVisible();
    const question = async () => {
      await page.evaluate(() => {
        window.__answer = window.charming.ask(["It goes for good."], "Remove it", "Keep it", { title: "Remove the thing?", danger: true });
      });
      const box = page.getByRole("alertdialog", { name: "Remove the thing?" });
      await expect(box.getByRole("heading", { name: "Remove the thing?" })).toBeVisible();
      await expect(box).toContainText("It goes for good.");
      await expect(box.getByRole("button", { name: "Remove it" })).toHaveClass(/danger/);
      // Both are open, the question over the dialog
      await expect(open.getByText(/^Revision 1,/)).toBeVisible();
      return box;
    };
    // Cancelled, the dialog under it is as it was
    let box = await question();
    await box.getByRole("button", { name: "Keep it" }).click();
    await expect(box).toBeHidden();
    expect(await page.evaluate(() => window.__answer)).toBe(false);
    await expect(open.getByText(/^Revision 1,/)).toBeVisible();
    // Escape is no too
    box = await question();
    await page.keyboard.press("Escape");
    await expect(box).toBeHidden();
    expect(await page.evaluate(() => window.__answer)).toBe(false);
    await expect(open.getByText(/^Revision 1,/)).toBeVisible();
    // And yes leaves it as well
    box = await question();
    await box.getByRole("button", { name: "Remove it" }).click();
    expect(await page.evaluate(() => window.__answer)).toBe(true);
    await expect(open.getByText(/^Revision 1,/)).toBeVisible();
    await answerWith(page, "yes");
    await page.keyboard.press("Escape");
    await removed(name);
  });

  test("the header is two rows at 1920 and 1366 pixels, even with Play again naming what it replaces", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(/-test-\d+$/);
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    // Short to see, and whole to a screen reader
    const again = page.getByRole("button", { name: /^Play again \(replaces / });
    await expect(again).toHaveText("Play again");
    for (const width of [1920, 1366]) {
      await page.setViewportSize({ width, height: 900 });
      // The controls of the header are on at most two lines: the title and
      // the buttons (the menu More opens is not one)
      const tops = await page.locator(".ws-header").evaluate((header) =>
        [...header.querySelectorAll("button, h1, a, summary")].filter((e) => e.offsetParent !== null && !e.closest(".ws-more-list")).map((e) => Math.round(e.getBoundingClientRect().top)),
      );
      const rows = [...new Set(tops.map((t) => Math.round(t / 25)))];
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-header-${width}.png` });
      expect(rows.length, `${width} wide: ${tops}`).toBeLessThanOrEqual(2);
    }
    await removed(name);
  });

  test("the encounter builder has its map, difficulty and Play it before the catalogue below 1,500 pixels, and the difficulty is a box", async () => {
    const name = await design("Duel Square");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit fight");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    await inBuilder(page);
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await build.getByLabel("Place", { exact: true }).selectOption("pit");
    const map = build.getByRole("img", { name: "Map of Square Pit" });
    await expect(map).toBeVisible();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    const difficulty = build.locator(".en-difficulty");
    await expect(difficulty).toContainText("Difficulty:");
    expect(await difficulty.evaluate((d) => getComputedStyle(d).borderTopWidth)).toBe("1px");
    const play = build.getByRole("button", { name: "Play Pit fight" });
    const catalogue = build.locator(".en-catalogue-box");

    await page.setViewportSize({ width: 1300, height: 900 });
    await expect(map).toBeVisible();
    const narrow = { map: await map.boundingBox(), difficulty: await difficulty.boundingBox(), play: await play.boundingBox(), catalogue: await catalogue.boundingBox() };
    expect(narrow.map.y).toBeLessThan(narrow.catalogue.y);
    expect(narrow.difficulty.y).toBeLessThan(narrow.catalogue.y);
    expect(narrow.play.y).toBeLessThan(narrow.catalogue.y);

    // With room for two columns the catalogue is beside the map
    await page.setViewportSize({ width: 1920, height: 1080 });
    await expect(map).toBeVisible();
    const wide = { map: await map.boundingBox(), catalogue: await catalogue.boundingBox() };
    expect(wide.catalogue.x).toBeLessThan(wide.map.x);
    await removed(name);
  });

  test("a step skipped in the guide is still skipped when the design is opened again", async () => {
    const name = await design(null, "Guide me, a step at a time");
    const page = gm.page;
    const steps = page.getByRole("navigation", { name: "Steps" });
    await expect(steps).toBeVisible();
    const step = page.getByRole("region", { name: "Step", exact: true });
    await step.getByRole("button", { name: "Skip" }).click();
    await expect(steps.getByRole("button", { name: /, skipped$/ })).toHaveCount(1);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Guide me" }).click();
    await expect(steps.getByRole("button", { name: /, skipped$/ })).toHaveCount(1);
    await removed(name);
  });
});
