// Rows in the workshop which must line up (see The workshop in PAGE.md): the
// encounter wizard's list of creatures, its One roll box, and the attributes
// added to a block in the structure, measured as the page lays them out.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("the workshop's rows", () => {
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

  const shot = (name) => gm.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS ?? "test-results"}/${name}.png` });
  const SIZES = [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }];

  test("the wizard's creatures stand in columns, whatever their names and counts", async () => {
    await design("duel", "duel_square", "Rows");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit ambush");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    const next = () => build.getByRole("button", { name: "Next", exact: true }).click();
    await next();
    await next();
    for (const [find, count, who] of [["goblin", "3", "Goblin"], ["troll", "1", "Troll"], ["sellsword", "12", "Sellsword"]]) {
      await build.getByLabel("Find a creature", { exact: true }).fill(find);
      await build.getByLabel("How many", { exact: true }).fill(count);
      await build.getByRole("button", { name: `Add ${who}` }).click();
    }
    const rows = build.locator(".en-creatures > li");
    await expect(rows).toHaveCount(3);
    // The left edge of each cell in each row: a column is one place in every row
    const columns = () => rows.evaluateAll((lis) => lis.map((li) => [...li.children].filter((c) => !c.classList.contains("en-points")).map((c) => Math.round(c.getBoundingClientRect().x))));
    const aligned = async (size, where) => {
      const cells = await columns();
      await shot(`rows-wizard-${where}-${size.width}`);
      expect(cells[0].length).toBeGreaterThanOrEqual(5);
      expect(cells[1]).toEqual(cells[0]);
      expect(cells[2]).toEqual(cells[0]);
      // The One roll box among them, one place down the rows
      const boxes = await rows.evaluateAll((lis) => lis.map((li) => Math.round(li.querySelector(".en-group input").getBoundingClientRect().x)));
      expect(new Set(boxes).size).toBe(1);
    };
    for (const size of SIZES) {
      await page.setViewportSize(size);
      await aligned(size, "who");
    }
    // And with the map's cells and facing in the row
    await page.setViewportSize(SIZES[0]);
    await build.getByRole("button", { name: "Next", exact: true }).click();
    await expect(build.getByRole("button", { name: /^Add one Goblin on the map/ })).toBeVisible();
    for (const size of SIZES) {
      await page.setViewportSize(size);
      await aligned(size, "stand");
    }
  });

  test("attributes added in the structure line up with those written before them", async () => {
    await design("uugh", "morning_bonk", "Attrs");
    const page = gm.page;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("structure");
    const structure = page.getByRole("region", { name: "Structure of scenario.charmrpg" });
    const rabbit = structure.locator(".ws-block", { hasText: 'entity "rabbit"' }).first();
    for (const [key, value] of [["WARY", "1"], ["a_much_longer_attribute_name", "2"]]) {
      await rabbit.getByLabel(/^Name of a new attribute in entity "rabbit"/).fill(key);
      await rabbit.getByLabel(/^Value of a new attribute in entity "rabbit"/).fill(value);
      await rabbit.getByLabel(/^Value of a new attribute in entity "rabbit"/).press("Enter");
      await expect(rabbit.getByRole("textbox", { name: key, exact: true })).toHaveValue(value);
    }
    for (const size of SIZES) {
      await page.setViewportSize(size);
      await rabbit.scrollIntoViewIfNeeded();
      await shot(`rows-attributes-${size.width}`);
    }
    // A key, its value and its tools each begin at one place down the block, though the added key is longer than the rest
    for (const size of SIZES) {
      await page.setViewportSize(size);
      for (const part of [".ws-key", "input", ".ws-tools"]) {
        const at = await rabbit.locator(`.ws-body > .ws-attribute ${part}`).evaluateAll((ns) => ns.map((n) => Math.round(n.getBoundingClientRect().x)));
        expect(at.length).toBeGreaterThan(10);
        expect([part, [...new Set(at)].length]).toEqual([part, 1]);
      }
    }
  });
});
