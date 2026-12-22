// The workshop for a GM new to it (see The workshop for a GM new to it in
// BACKLOG.md): a place with no map, a design's own rows when it has errors,
// the graph's ways in, and Show me for the check's errors.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("the workshop for a GM new to it", () => {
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

  /** A new design on `system` from `from` (a copy), opened. */
  const design = async (system, from, then = "Guide me, a step at a time") => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Newbie ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: system });
    if (from) {
      await workshop.getByLabel("Start from").selectOption({ label: from });
    }
    await workshop.getByLabel(then).check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };
  const found = async (name) => (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
  const removed = async (name) => {
    expect((await api(gm, "DELETE", `/designs/${(await found(name)).id}`)).status).toBe(200);
  };

  test("the guide's Places step lists a place with no map, says so and offers to draw one", async () => {
    const name = await design("Pipsqueak", "A copy of The Burrow");
    const page = gm.page;
    await page.getByRole("button", { name: /Step 3: The places/ }).click();
    const step = page.locator(".gd-step");
    await expect(step).toContainText("3 The places");
    const burrow = step.locator("tr", { hasText: "The burrow" });
    await expect(burrow).toContainText("No map");
    await expect(step).toContainText("A place with no map: its creatures and things stand in no particular spot.");
    // What it says of itself, which was "Nothing said"
    await expect(burrow).toContainText("A dry hole under a root");
    await expect(step).not.toContainText("This game has no maps");
    await burrow.getByRole("button", { name: "Draw a map for The burrow" }).click();
    await expect(page.locator(".gd-said, .said").filter({ hasText: "The burrow has a map now" }).first()).toBeVisible();
    await expect(burrow).not.toContainText("No map:");
    const files = (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.files;
    const text = files["scenario.charmrpg"];
    expect(text).toMatch(/^map "burrow" \{/m);
    expect(text).toMatch(/grid\s+= "square"/);
    expect(text).toMatch(/^entity "market" \{/m);
    // Its other places still stand, and the design still loads
    const guide = (await api(gm, "GET", `/designs/${(await found(name)).id}/guide`)).body;
    expect(guide.loads).toBe(true);
    await removed(name);
  });

  /** A design on Duel's prizes with `text` as its rules, graphed, the Graph tab open. */
  const graphed = async (text) => {
    const name = await design("Duel", "A copy of Duel Prizes", "Show me everything");
    const page = gm.page;
    const made = await found(name);
    const body = (await api(gm, "GET", `/designs/${made.id}`)).body;
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/rules.charmrpg`, { text, revision: body.revision });
    expect(saved.body.check.ok, JSON.stringify(saved.body.check)).toBe(true);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.locator(".ws-tabs").getByRole("button", { name: "Graph", exact: true }).click();
    return name;
  };

  const rule = (key) =>
    [`rule "${key}" {`, "  applies_to = fighter", "  on         = event.round_passes", "", '  effect "change" {', "    attribute = self.FAME", "    by        = 1", "  }", "}", ""].join("\n");

  test("the graph's ways in list the design's own blocks which the whole graph stacks", async () => {
    const keys = ["cheered_a", "cheered_b", "cheered_c", "cheered_d", "cheered_e"];
    const name = await graphed(keys.map(rule).join("\n"));
    const side = gm.page.locator(".ws-graph .graph-side");
    await expect(side.getByRole("heading", { name: "The design's own" })).toBeVisible();
    for (const key of keys) {
      await expect(side.getByRole("button", { name: key, exact: true })).toBeVisible();
    }
    await removed(name);
  });

  test("Around it counts one wire as one wire", async () => {
    const name = await graphed('event "lonely" {}\n\nrule "hears_it" {\n  applies_to = fighter\n  on         = event.lonely\n}\n');
    const page = gm.page;
    await page.locator(".ws-graph .graph-side").getByRole("button", { name: "hears_it", exact: true }).click();
    await expect(page.locator(".ws-graph .said").first()).toHaveText(/^2 blocks, 1 wire\./);
    await expect(page.locator(".ws-graph .graph-drawing")).toHaveAttribute("aria-label", "2 blocks and 1 wire");
    await removed(name);
  });

  /** A copy of Duel Traps with `extra` added to its scenario file, opened at the Check panel. */
  const broken = async (extra) => {
    const name = await design("Duel", "A copy of Duel Traps", "Show me everything");
    const page = gm.page;
    const made = await found(name);
    const body = (await api(gm, "GET", `/designs/${made.id}`)).body;
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/scenario.charmrpg`, { text: `${body.files["scenario.charmrpg"]}\n${extra}`, revision: body.revision });
    expect(saved.status).toBe(200);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Check", exact: true }).click();
    return { name, id: made.id, check: page.getByLabel("Check", { exact: true }) };
  };
  const MARSH = (lines) => `map "marsh" {\n  type    = place\n  name    = "The Marsh"\n${lines}\n}\n`;

  test("Show me marks a map's missing size, its kind and its grid, each to put right at once", async () => {
    const page = gm.page;
    // A missing number of columns
    let made = await broken(MARSH('  grid    = "square"\n  rows    = 6\n  scale   = 5'));
    let problem = made.check.locator("li.error", { hasText: "columns" });
    await problem.getByRole("button", { name: "Show me" }).click();
    let step = page.getByRole("region", { name: "Step", exact: true });
    await expect(step.getByRole("heading", { name: "3 The places" })).toBeVisible();
    let field = step.getByLabel("Number of columns of The Marsh");
    await expect(field).toBeFocused();
    await expect(step.locator(".gd-fix.gd-marked")).toHaveCount(1);
    await field.fill("6");
    await field.blur();
    await expect(step.getByLabel("Number of columns of The Marsh")).toHaveCount(0);
    await expect.poll(async () => (await api(gm, "GET", `/designs/${made.id}`)).body.files["scenario.charmrpg"]).toMatch(/columns\s*= 6/);
    await removed(made.name);

    // A kind of map the game has not
    made = await broken('map "marsh" {\n  type    = place\n  name    = "The Marsh"\n  grid    = "blob"\n  columns = 6\n  rows    = 6\n  scale   = 5\n}\n');
    problem = made.check.locator("li.error", { hasText: "kind of place" });
    await problem.getByRole("button", { name: "Show me" }).click();
    step = page.getByRole("region", { name: "Step", exact: true });
    field = step.getByLabel("Kind of map of The Marsh");
    await expect(field).toBeFocused();
    await field.selectOption({ index: 1 });
    await expect(step.getByLabel("Kind of map of The Marsh")).toHaveCount(0);
    await removed(made.name);
  });

  test("in the Places and maps tab, No map and Draw a map do not touch", async () => {
    const name = await design("Pipsqueak", "A copy of The Burrow", "Show me everything");
    const page = gm.page;
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    const row = page.locator(".pl-place").first();
    const said = await row.getByText("No map", { exact: true }).boundingBox();
    const button = await row.getByRole("button", { name: "Draw a map for The burrow" }).boundingBox();
    expect(button.x - (said.x + said.width)).toBeGreaterThan(2);
    await removed(name);
  });
});
