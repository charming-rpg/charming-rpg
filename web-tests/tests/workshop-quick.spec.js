// The workshop's quick fixes of batch 36, each measured: the Doors tool's
// options in a column and in view, a version on one line, a condition's
// Filter in the row of its Remove, new creatures put down by the middle of
// their map, and a long `message` opened in a window. With B36_SHOTS set to
// a folder, each is also photographed at 1366x768 and 1920x1080, for the eye.
const { expect, test } = require("@playwright/test");
const { answered, api, enter, firstScreen, inBuilder, settled, showText, signedIn, table } = require("./helpers");

const SIZES = [
  [1366, 768],
  [1920, 1080],
];

test.describe("the workshop's quick fixes", () => {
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

  /** A picture of the page at each size, when asked for. */
  const shot = async (name, look = null) => {
    const { page } = gm;
    const before = page.viewportSize();
    for (const [width, height] of SIZES) {
      await page.setViewportSize({ width, height });
      if (process.env.B36_SHOTS) {
        await look?.scrollIntoViewIfNeeded();
        await settled(page);
        await page.screenshot({ path: `${process.env.B36_SHOTS}/${name}-${width}.png` });
      }
    }
    await page.setViewportSize(before ?? { width: 1280, height: 720 });
  };

  /** A design copied from one of Duel's scenarios, open in the workshop. */
  const design = async (from) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Quick ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: from.system ?? "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: `A copy of ${from.scenario}` });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  /** Leaves nothing for the tests after: the design, and its worlds. */
  const removed = async (name) => {
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  const kept = (page) => expect(page.locator(".workshop .kept")).toHaveText(/^Saved/);

  test("the Doors tool's ticks are each beside their own words, in a column before what is picked, and in view", async () => {
    const id = await table(gm, "duel_square");
    await enter(gm, id);
    const { page } = gm;
    await page.locator(".map-toolbar").getByRole("button", { name: "Doors", exact: true }).click();
    const options = page.locator(".map-options");
    await expect(options.getByRole("group", { name: "Its keys" })).toBeVisible();
    await shot("door-options");
    for (const [width, height] of SIZES) {
      await page.setViewportSize({ width, height });
      await settled(page);
      const where = async (locator) => (await locator.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 };
      const panel = await where(options);
      const barred = await where(options.getByRole("checkbox", { name: "Barred" }));
      const keys = await where(options.getByRole("group", { name: "Its keys" }));
      const words = await where(options.locator("label", { hasText: /^\s*Barred\s*$/ }));
      // The box before its own words, on the same line
      expect(barred.x, `${width}x${height} the box is before its words`).toBeLessThanOrEqual(words.x + 4);
      expect(Math.abs(barred.y + barred.height / 2 - (words.y + words.height / 2)), `${width}x${height} on a line`).toBeLessThan(words.height);
      // What is picked comes after the ticks, in a column
      expect(keys.y, `${width}x${height} the keys come after`).toBeGreaterThan(barred.y + barred.height - 2);
      // The tick is in view, without scrolling the page, and so is the panel's top
      expect(barred.y, `${width}x${height} Barred in view`).toBeGreaterThanOrEqual(0);
      expect(barred.y + barred.height, `${width}x${height} Barred in view`).toBeLessThanOrEqual(height);
      expect(panel.y + panel.height, `${width}x${height} the panel in view`).toBeLessThanOrEqual(height + 1);
      // It floats above the tool's own line, which says how to use it, not over it
      const line = await where(page.locator(".map-status"));
      expect(line.height, `${width}x${height} the line is drawn`).toBeGreaterThan(0);
      expect(panel.y + panel.height, `${width}x${height} the box is above the tool's own line`).toBeLessThanOrEqual(line.y + 1);
      // and clear of the tools beside the map, in two columns at 1366 by 768, wherever the window was before
      const tools = await where(page.locator(".map-toolbar"));
      expect(panel.x, `${width}x${height} the box is right of the tools`).toBeGreaterThanOrEqual(tools.x + tools.width);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/doors-${width}.png` });
    }
    // Ticked, and the door made with it still
    await options.getByRole("checkbox", { name: "Barred" }).check();
    await expect(options.getByRole("checkbox", { name: "Barred" })).toBeChecked();
  });

  test("a version is one line, with Name it beside it", async () => {
    const name = await design({ scenario: "Duel Square" });
    const page = gm.page;
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg", { exact: true });
    for (let n = 1; n <= 5; n++) {
      await text.fill(`${await text.inputValue()}\n# Change number ${n}, to make a version of its own.\n`);
      await kept(page);
    }
    await page.getByRole("button", { name: "Versions" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("button", { name: "Name revision 1" })).toBeVisible();
    await shot("versions");
    for (const [width, height] of SIZES) {
      await page.setViewportSize({ width, height });
      const rows = dialog.locator(".ws-versions > li");
      const count = await rows.count();
      expect(count).toBeGreaterThan(4);
      for (let i = 0; i < count; i++) {
        const row = await rows.nth(i).boundingBox();
        const name = await rows.nth(i).getByRole("button", { name: /^(Name|Rename) revision/ }).boundingBox();
        // One line, with its button inside it, on that line
        expect(row.height, `${width}x${height} revision row ${i}`).toBeLessThan(40);
        expect(name.y, `${width}x${height} Name it row ${i}`).toBeGreaterThanOrEqual(row.y - 1);
        expect(name.y + name.height, `${width}x${height} Name it row ${i}`).toBeLessThanOrEqual(row.y + row.height + 1);
      }
      // The list does not scroll many times its height
      const list = await dialog.locator(".ws-versions").evaluate((n) => ({ scroll: n.scrollHeight, height: n.clientHeight }));
      expect(list.scroll).toBeLessThanOrEqual(list.height + 1);
    }
    // Naming one still works: the form opens under its line
    await dialog.getByRole("button", { name: "Name revision 1" }).click();
    await dialog.getByLabel("Name of revision 1").fill("Blank start");
    await dialog.getByRole("button", { name: "Keep" }).click();
    await expect(dialog.getByRole("listitem").last()).toContainText("Blank start · Revision 1,");
    await page.keyboard.press("Escape");
    await removed(name);
  });

  test("a version says what it changed by name, with all of it and the files under Details", async () => {
    const name = await design({ scenario: "Duel Square" });
    const page = gm.page;
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg", { exact: true });
    const before = await text.inputValue();
    const thing = (key, called) => `\nentity "${key}" {\n  name = "${called}"\n}\n`;
    const things = [thing("a", "Temple guard"), thing("b", "<b>Sesk</b>"), thing("c", "the pit"), thing("d", "Ovin"), thing("e", "Nib")];
    await text.fill(before + things.join(""));
    await kept(page);
    await page.getByRole("button", { name: "Versions" }).click();
    const dialog = page.getByRole("dialog");
    const row = dialog.locator(".ws-versions > li").first();
    // The first few on the line, a name shown as the text it is
    await expect(row.locator(".ws-version-said")).toHaveText(" · Added Temple guard, Added <b>Sesk</b>, Added the pit, and 2 more");
    await expect(row.locator("b")).toHaveCount(0);
    // A long line is cut short, and every button stays in the dialog
    const wide = await dialog.locator("#dialog-body").evaluate((n) => n.scrollWidth - n.clientWidth);
    expect(wide).toBeLessThanOrEqual(0);
    const details = row.getByRole("button", { name: /^Details of revision/ });
    await expect(details).toHaveAttribute("aria-expanded", "false");
    await details.click();
    await expect(details).toHaveAttribute("aria-expanded", "true");
    await expect(row.getByRole("listitem")).toHaveText(["Added Temple guard", "Added <b>Sesk</b>", "Added the pit", "Added Ovin", "Added Nib"]);
    await expect(row).toContainText(/Files and lines: scenario\.charmrpg \+\d+/);
    await shot("version-details");
    await details.click();
    await expect(row.getByRole("listitem")).toHaveCount(0);
    await page.keyboard.press("Escape");
    await removed(name);
  });

  test("a condition's Filter is in the row of its Remove", async () => {
    const name = await design({ scenario: "Duel Places" });
    const page = gm.page;
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    const likely = form.getByRole("group", { name: "Likely when" });
    await likely.getByRole("button", { name: "Add a condition" }).click();
    const filter = likely.getByLabel("Filter what, condition 1");
    await expect(filter).toBeVisible();
    await shot("condition-filter");
    for (const [width, height] of SIZES) {
      await page.setViewportSize({ width, height });
      const remove = await likely.getByRole("button", { name: "Remove condition 1" }).boundingBox();
      const what = await filter.boundingBox();
      // The same row: its middle is within the button's height
      expect(Math.abs(what.y + what.height / 2 - (remove.y + remove.height / 2)), `${width}x${height} Filter beside Remove`).toBeLessThan(remove.height);
      // And the sentence is one row of its box, not two
      const box = await likely.locator(".en-condition").first().boundingBox();
      expect(box.height, `${width}x${height} one row`).toBeLessThan(remove.height * 2 + 16);
    }
    await removed(name);
  });

  test("new creatures are put down by the middle of their map, on free cells", async () => {
    const name = await design({ scenario: "Duel Square" });
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit fight");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await inBuilder(page);
    await build.getByLabel("Place", { exact: true }).selectOption("pit");
    const map = build.getByRole("img", { name: "Map of Square Pit" });
    await expect(map).toBeVisible();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByLabel("How many", { exact: true }).fill("4");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(map.locator(".en-point")).toHaveCount(4);
    await shot("builder-creatures");
    const at = (await build.getByRole("button", { name: /^Remove the Goblin at / }).allTextContents()).map((t) => t.match(/(\d+), (\d+)/).slice(1).map(Number));
    expect(at.length).toBe(4);
    // The pit is 12 by 8, its middle (5.5, 3.5): each within three cells of it
    for (const [x, y] of at) {
      expect(Math.hypot(x - 5.5, y - 3.5), `Goblin at ${x}, ${y}`).toBeLessThanOrEqual(3.5);
    }
    // On cells of their own, none where Red or Blue stand
    expect(new Set(at.map((p) => p.join(","))).size).toBe(4);
    for (const taken of ["1,1", "8,1"]) {
      expect(at.map((p) => p.join(","))).not.toContain(taken);
    }
    await removed(name);
  });

  test("a long message of a rule is read in a window, and written from it", async () => {
    await design({ system: "Uugh!", scenario: "Morning Bonk" });
    const page = gm.page;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");
    const rule = page.getByRole("region", { name: "rule rabbit_bonked" });
    const message = rule.getByLabel("message of effect end_scenario of rule rabbit_bonked", { exact: true });
    // A short one is a line with no window to open
    await expect(rule.getByRole("button", { name: /^Open message in a window/ })).toBeHidden();
    const long = "Uugh eat tonight, and the rabbit is a long way off, and the hill is dark, and nobody says no.";
    await message.fill(long);
    await message.press("Enter");
    await expect(text).toHaveValue(new RegExp(long));
    await shot("long-message", message);
    for (const [width, height] of SIZES) {
      await page.setViewportSize({ width, height });
      // One line, at most 60 characters wide, however long it is
      const box = await message.evaluate((n) => {
        const probe = document.createElement("span");
        probe.style.cssText = `font:${getComputedStyle(n).font};position:absolute;visibility:hidden;width:60ch`;
        document.body.append(probe);
        const wide = probe.getBoundingClientRect().width;
        probe.remove();
        return { width: n.getBoundingClientRect().width, wide, rows: n.tagName === "TEXTAREA" ? n.rows : 1 };
      });
      expect(box.width, `${width}x${height} no wider than 60 characters`).toBeLessThanOrEqual(box.wide + 24);
      expect(box.rows).toBe(1);
    }
    // And opened in a window of its own, to read, and changed there
    const open = rule.getByRole("button", { name: "Open message in a window, for effect end_scenario of rule rabbit_bonked" });
    await expect(open).toBeVisible();
    await open.click();
    const dialog = page.getByRole("dialog");
    const wide = dialog.getByLabel("message of effect end_scenario of rule rabbit_bonked, in its window");
    await expect(wide).toHaveValue(long);
    await wide.fill(`${long} Really.`);
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(text).toHaveValue(new RegExp(`message\\s*=\\s*"${long.replaceAll(".", "\\.")} Really\\."`));
    // Escape leaves it as it was
    await open.click();
    await dialog.getByLabel("message of effect end_scenario of rule rabbit_bonked, in its window").fill("Nothing at all");
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(text).toHaveValue(new RegExp(`message\\s*=\\s*"${long.replaceAll(".", "\\.")} Really\\."`));
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });
});
