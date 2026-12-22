// Parts of the workshop's layout, measured as the page lays them out
// (see The workshop in PAGE.md): the encounter wizard's steps down its side as
// the guide's are, an ending's item reward keeping its size and place as its
// card changes, a block's × seen without pointing and large enough to hit,
// the text pane wrapping, and the Editor's list keeping to its column.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, showText, signedIn } = require("./helpers");

test.describe("the workshop's layout", () => {
  let gm;
  const cleanup = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    for (const id of cleanup) {
      for (const w of (await api(gm, "GET", `/designs/${id}`)).body.worlds ?? []) {
        await api(gm, "DELETE", `/worlds/${w.world}`);
      }
      await api(gm, "DELETE", `/designs/${id}`);
    }
    await gm.context.close();
  });

  /** A design copied from a scenario, open in the Files tab. */
  const design = async (system, from, label) => {
    const name = `${label} ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system, from });
    expect(made.status).toBe(201);
    cleanup.push(made.body.id);
    await firstScreen(gm);
    await gm.page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
    await gm.page.reload();
    await expect(gm.page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return made.body;
  };

  const box = async (locator) => locator.boundingBox();

  test("the encounter wizard's steps run down its side, as the guide's do, and above it on a phone", async () => {
    await design("duel", "duel_square", "Steps");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit ambush");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    const steps = build.locator(".en-steps ol > li > button");
    const count = await steps.count();
    expect(count).toBeGreaterThanOrEqual(5);
    const main = await box(build.locator(".en-main"));
    const at = [];
    for (let i = 0; i < count; i += 1) {
      at.push(await box(steps.nth(i)));
    }
    // A column: one under another, one width, all beside the step and not above it
    for (let i = 1; i < count; i += 1) {
      expect(at[i].y).toBeGreaterThan(at[i - 1].y + at[i - 1].height - 1);
      expect(at[i].x).toBe(at[0].x);
      expect(at[i].width).toBe(at[0].width);
    }
    expect(at[0].x + at[0].width).toBeLessThanOrEqual(main.x);
    expect(main.y).toBeLessThan(at[1].y);
    // As the guide draws its own: the same grid, and the open step marked as its
    expect(await build.locator(".en-layout").evaluate((n) => getComputedStyle(n).gridTemplateColumns.split(" ").length)).toBe(2);
    await expect(steps.nth(0)).toHaveAttribute("aria-current", "step");
    expect(await steps.nth(0).evaluate((n) => getComputedStyle(n).boxShadow)).not.toBe("none");
    expect(await steps.nth(1).evaluate((n) => getComputedStyle(n).boxShadow)).toBe("none");
    // The step's own name is still a button of its own
    await build.getByRole("button", { name: "Step 2: Where", exact: false }).click();
    await expect(build.getByLabel("Place", { exact: true })).toBeVisible();

    // At 390 wide: the steps above, whole and not sideways
    await page.setViewportSize({ width: 390, height: 800 });
    const narrow = await box(build.locator(".en-steps"));
    const rest = await box(build.locator(".en-main"));
    expect(rest.y).toBeGreaterThan(narrow.y + narrow.height - 1);
    for (let i = 0; i < count; i += 1) {
      const b = await box(steps.nth(i));
      expect(b.x).toBeGreaterThanOrEqual(0);
      expect(b.x + b.width).toBeLessThanOrEqual(390);
      expect(b.height).toBeGreaterThanOrEqual(24);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    await page.setViewportSize({ width: 1280, height: 720 });
  });

  test("an ending's item reward keeps its size and place as its card changes, its picker a fixed width, its card named", async () => {
    const schools = ["Sword", "Shield", "Bow", "Fist", "Spear", "Whip", "Chain", "Net", "Dagger", "Staff"]
      .map((n, i) => `definition "${n.toLowerCase()}_school" {\n  type        = school\n  name        = "${n} school"\n  description = "${`Where fighters learn the ${n.toLowerCase()}. `.repeat(1 + 3 * (i % 3))}"\n}\n`)
      .join("\n");
    const made = await design("duel", "duel_prizes", "Reward");
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/schools.charmrpg`, {
      text: `procedure "give_school" {\n  label = "A school"\n  param "to" {\n    type  = purse\n    label = "To"\n  }\n  param "school" {\n    type  = definition(school)\n    label = "School"\n  }\n  effect "change" {\n    attribute = param.to.GOLD\n    by        = 1\n  }\n}\n\n${schools}`,
      revision: made.revision,
    });
    expect(saved.status).toBe(200);
    expect(JSON.stringify(saved.body.check)).toContain('"ok":true');
    const page = gm.page;
    await page.reload();
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill("Schooled");
    await form.getByLabel("Add a reward").selectOption({ label: "A school" });
    const reward = form.locator(".ending-reward").first();
    const search = reward.getByRole("searchbox", { name: "Find school" });
    await search.fill("school");
    const pick = (name) => reward.getByRole("group").getByRole("button", { name, exact: true });
    // What the row is: its box, and where its buttons and To are
    const shape = async () => ({
      row: await box(reward),
      remove: await box(reward.getByRole("button", { name: "Remove A school" })),
      to: await box(reward.getByRole("combobox", { name: "To", exact: true })),
      field: await box(reward.locator(".field:has(.picker)")),
    });
    await pick("Sword school").click();
    const card = reward.locator(".picker-peek");
    await expect(card).toContainText("Where fighters learn the sword.");
    // The card is named for its item
    await expect(card.locator(".picker-card-name")).toHaveText("Sword school");
    const first = await shape();
    // Another, whose description is longer, and another, as short
    for (const [name, text] of [["Fist school", "the fist."], ["Shield school", "the shield."], ["Staff school", "the staff."]]) {
      await reward.getByRole("button", { name: "Change school" }).click();
      await search.fill("school");
      await pick(name).click();
      await expect(card).toContainText(text);
      await expect(card.locator(".picker-card-name")).toHaveText(name);
      expect(await shape()).toEqual(first);
    }
    // The picker's width is fixed, whatever the pointer is over
    await reward.getByRole("button", { name: "Change school" }).click();
    const widths = new Set();
    for (const name of ["Sword school", "Net school", "Dagger school", "Whip school"]) {
      await pick(name).hover();
      await expect(card.locator(".picker-card-name")).toHaveText(name);
      widths.add((await box(reward.locator(".field:has(.picker)"))).width);
      widths.add((await box(reward.locator(".picker"))).width);
    }
    expect(widths.size).toBe(1);
    expect([...widths][0]).toBeLessThanOrEqual(520);
    // Under 32rem, not the 510px list the card was once drawn under
    expect((await box(card)).width).toBeLessThanOrEqual([...widths][0]);
  });

  test("a block's × is seen without pointing at it, at least 24 by 24, as the top-level block's is", async () => {
    await design("uugh", "morning_bonk", "Cross");
    const page = gm.page;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    // A top-level block's
    const top = page.getByRole("button", { name: "Remove entity burrow" });
    await expect(top).toBeVisible();
    // A stacked block's, in a rule: shown with the pointer elsewhere
    const rule = page.getByRole("region", { name: "rule rabbit_bonked" });
    const effect = rule.getByRole("group", { name: /^effect / }).first();
    const stacked = effect.getByRole("button", { name: /^Remove effect / });
    await page.mouse.move(2, 2);
    await expect(stacked).toBeVisible();
    for (const x of [top, stacked]) {
      const b = await box(x);
      expect(b.width).toBeGreaterThanOrEqual(24);
      expect(b.height).toBeGreaterThanOrEqual(24);
      // Quiet, not hidden
      expect(Number(await x.evaluate((n) => getComputedStyle(n.closest(".blk-tools") ?? n).opacity))).toBeGreaterThanOrEqual(0.5);
    }
    // The two are drawn alike: one ground, one colour, one size
    const look = (x) => x.evaluate((n) => ({ bg: getComputedStyle(n).backgroundColor, color: getComputedStyle(n).color, size: getComputedStyle(n).fontSize }));
    expect(await look(stacked)).toEqual(await look(top));
    // Seen by keyboard focus, whole
    await effect.locator(".blk-head").focus();
    expect(Number(await stacked.evaluate((n) => getComputedStyle(n.closest(".blk-tools")).opacity))).toBe(1);
    // Pointing at the block moves nothing else in its head
    const head = effect.locator(".blk-head");
    const before = await box(head);
    const label = await box(head.locator(":scope > *").first());
    await head.hover();
    expect(await box(head)).toEqual(before);
    expect(await box(head.locator(":scope > *").first())).toEqual(label);
    // The block's other tools stay in line, none under another
    const tools = effect.locator(":scope > .blk-head .blk-tools button, :scope > .blk-top .blk-tools button");
    if ((await tools.count()) > 1) {
      const a = await box(tools.nth(0));
      const b = await box(tools.nth(1));
      expect(b.x).toBeGreaterThanOrEqual(a.x + a.width - 0.5);
      expect(Math.abs(a.y - b.y)).toBeLessThan(1);
    }
  });

  test("the text pane wraps a long line at 1440, not scrolling sideways", async () => {
    await design("duel", "duel_square", "Wrap");
    const page = gm.page;
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg", { exact: true });
    await expect(text).toBeVisible();
    const before = await text.inputValue();
    const long = `# ${"a long line of words which goes on past the pane's edge, ".repeat(12)}\n`;
    await text.fill(long + before);
    const measured = await text.evaluate((t) => ({ wide: t.scrollWidth, shown: t.clientWidth }));
    expect(measured.wide).toBeLessThanOrEqual(measured.shown);
  });

  test("the Editor's tree keeps to its column, a long name wrapping, never over the form", async () => {
    await design("duel", "duel_square", "Long key");
    const page = gm.page;
    await page.setViewportSize({ width: 1920, height: 1080 });
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Fighter", exact: true }).click();
    await page.getByRole("button", { name: "New fighter" }).click();
    // A long name, whose key of 46 letters a play-tester's a fifth edition game spilled
    // over the form at every width (2026-12-10), wraps in the tree
    await page.getByLabel("Name of the new fighter").fill("Amulet of proof against detection and location");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    const form = page.getByRole("region", { name: "Form" });
    await expect(form.getByRole("heading", { name: "Amulet of proof against detection and location" })).toBeVisible();
    const tree = page.locator(".ed-kinds-list");
    await expect(tree.locator(".ed-tree-entry", { hasText: "Amulet of proof against detection and location" })).toBeVisible();
    for (const [width, height] of [
      [2560, 1440],
      [1920, 1080],
      [1280, 800],
    ]) {
      await page.setViewportSize({ width, height });
      const formLeft = (await box(page.locator(".ed-form"))).x;
      const measured = await tree.evaluate((list) => {
        const rows = [...list.querySelectorAll("li > button, li .hint")];
        return {
          right: Math.max(...rows.map((n) => n.getBoundingClientRect().right)),
          sideways: list.scrollWidth - list.clientWidth,
        };
      });
      expect(measured.right, `${width}x${height}`).toBeLessThanOrEqual(formLeft);
      expect(measured.sideways, `${width}x${height}`).toBeLessThanOrEqual(0);
    }
  });
});
