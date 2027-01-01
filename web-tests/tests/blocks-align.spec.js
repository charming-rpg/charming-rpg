// Blocks, in the workshop: a block's fields in two columns, each label as
// wide as that block's longest, so its sockets start at one edge (see
// Drawing with Preact in PAGE.md).
const { expect, test } = require("@playwright/test");
const { firstScreen, signedIn } = require("./helpers");

test.describe("blocks aligned", () => {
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

  /** The left edge of each field's socket in a block's own lines, and of its label's words. */
  const columns = (block) =>
    block.evaluate((b) => {
      const lines = [...b.children, ...(b.querySelector(":scope > .blk-top, :scope > .blk-hat")?.children ?? [])].filter((l) => l.classList.contains("blk-field"));
      return lines.map((l) => ({
        socket: Math.round(l.querySelector(".blk-rest")?.getBoundingClientRect().left ?? -1),
        label: Math.round(l.querySelector(".blk-label")?.getBoundingClientRect().width ?? -1),
        words: (() => {
          const box = l.querySelector(".blk-label");
          const kids = [...(box?.children ?? [])];
          return kids.length ? Math.round(Math.max(...kids.map((k) => k.getBoundingClientRect().right)) - box.getBoundingClientRect().left) : 0;
        })(),
      }));
    });

  const aligned = async (block, least) => {
    const found = await columns(block);
    expect(found.length).toBeGreaterThanOrEqual(least);
    expect(new Set(found.map((f) => f.socket)).size).toBe(1);
    return found;
  };

  test("a block's sockets start at one edge, each block's own, and a narrow pane gives the columns up", async () => {
    test.setTimeout(90000);
    await firstScreen(gm);
    const page = gm.page;
    const name = `Bonk aligned ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");

    // An entity's attributes, each by the game's label, of every length
    const rabbit = page.getByRole("region", { name: "entity rabbit" });
    await expect(rabbit.getByLabel("LIF of entity rabbit")).toBeVisible();
    const found = await aligned(rabbit, 3);
    // Its labels are of different lengths, which is what raggedness needs
    expect(Math.max(...found.map((f) => f.words)) - Math.min(...found.map((f) => f.words))).toBeGreaterThan(20);
    const uugh = page.getByRole("region", { name: "entity uugh" });
    const uughBefore = await columns(uugh);
    expect(uughBefore.length).toBeGreaterThanOrEqual(3);

    // The comment above a block is a note inside it, under its title and
    // over its fields, which stay in their columns; one with none has none
    const burrow = page.getByRole("region", { name: "entity burrow" });
    const note = burrow.locator(".blk-note");
    await expect(note).toHaveText("Where a frightened Rabbit goes; no way in for Uugh");
    await expect(rabbit.locator(".blk-note")).toHaveCount(0);
    const places = await burrow.evaluate((b) => {
      const box = (n) => n.getBoundingClientRect();
      const [block, title, its, field] = [b, ...[".blk-first", ".blk-note", ".blk-field"].map((s) => b.querySelector(s))].map(box);
      return { under: its.top >= title.bottom, over: its.bottom <= field.top, within: its.left >= block.left && its.right <= block.right };
    });
    expect(places).toEqual({ under: true, over: true, within: true });
    await aligned(burrow, 1);

    // A rule's own fields, and its effect's, each a grid of its own
    const rule = page.getByRole("region", { name: "rule rabbit_bonked" });
    await aligned(rule, 1);
    const ending = rule.getByRole("group", { name: "effect end_scenario of rule rabbit_bonked" });
    await expect(ending).toHaveClass(/blk-grid/);

    // A new attribute with a long name widens its own block's labels, and
    // every socket of that block moves together; nothing outside it moves
    const edge = (await columns(rabbit))[0].socket;
    await rabbit.getByLabel("Name of a new attribute of entity rabbit").fill("WARY_OF_EVERYTHING_THAT_MOVES");
    await rabbit.getByLabel("Value of a new attribute of entity rabbit").fill("1");
    await rabbit.getByRole("button", { name: "Add the attribute to entity rabbit" }).click();
    await expect(rabbit.getByLabel("WARY_OF_EVERYTHING_THAT_MOVES of entity rabbit")).toBeVisible();
    const wider = await aligned(rabbit, 4);
    expect(wider[0].socket).toBeGreaterThan(edge);
    // The label's column has a limit: a long name wraps within it
    const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
    expect(Math.max(...wider.map((f) => f.label))).toBeLessThanOrEqual(13.5 * 0.85 * rem + 2);
    expect(await columns(uugh)).toEqual(uughBefore);

    // A narrow pane gives the columns up: each socket under its label
    await page.setViewportSize({ width: 380, height: 800 });
    await expect(rabbit).toBeVisible();
    const narrow = await rabbit.evaluate((b) =>
      [...b.querySelectorAll(":scope > .blk-top > .blk-field")].map((l) => {
        const label = l.querySelector(".blk-label").getBoundingClientRect();
        const rest = l.querySelector(".blk-rest").getBoundingClientRect();
        return rest.top >= label.bottom - 1;
      }),
    );
    expect(narrow.length).toBeGreaterThanOrEqual(3);
    expect(narrow.every(Boolean)).toBe(true);
    await page.setViewportSize({ width: 1280, height: 860 });
  });

});
