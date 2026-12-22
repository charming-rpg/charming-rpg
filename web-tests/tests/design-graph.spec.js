// A design's graph, in the workshop's Graph tab (see The graph in
// MVP44.md): the design with its game system, its own blocks drawn apart
// and offered as ways in, and a block of its own opened in the text.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("a design's graph", () => {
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

  const RULE = [
    'rule "cheered" {',
    "  applies_to = fighter",
    "  on         = event.round_passes",
    "",
    '  effect "change" {',
    "    attribute = self.FAME",
    "    by        = 1",
    "  }",
    "}",
    "",
  ].join("\n");

  test("a GM sees what the design's rule hears and changes, and opens it in the blocks", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Graphed ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Prizes" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const design = (await api(gm, "GET", `/designs/${made.id}`)).body;
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/rules.charmrpg`, {
      text: RULE,
      revision: design.revision,
    });
    expect(saved.status).toBe(200);
    expect(saved.body.check.ok).toBe(true);
    // The page reads the design as it is now
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();

    await page.locator(".ws-tabs").getByRole("button", { name: "Graph", exact: true }).click();
    const side = page.locator(".ws-graph .graph-side");
    await expect(side.getByRole("heading", { name: "The design's own" })).toBeVisible();
    await side.getByRole("button", { name: "cheered", exact: true }).click();

    // Around it: what it hears and what it changes, its own drawn apart
    const rule = page.locator('.ws-graph .graph-node[data-id="rule:cheered"]');
    await expect(rule).toBeVisible();
    await expect(rule).toHaveClass(/\bown\b/);
    const fame = page.locator('.ws-graph .graph-node[data-id="attribute:fighter.FAME"]');
    await expect(fame).toBeVisible();
    await expect(fame).not.toHaveClass(/\bown\b/);
    await expect(page.locator('.ws-graph .graph-node[data-id="event:round_passes"]')).toBeVisible();
    await expect(page.locator(".ws-graph .graph-key")).toContainText("the design's own, not its game system's");

    // Chosen, it is the design's, so it opens in the blocks at its line
    await rule.focus();
    await page.keyboard.press("Enter");
    await expect(side.getByRole("heading", { name: "cheered" })).toBeVisible();
    await expect(side.getByText("rules.charmrpg:1", { exact: true }).first()).toBeVisible();
    await side.getByRole("button", { name: "Open in the blocks" }).click();
    await expect(page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("cheered");
    await expect(page.locator(".ws-graph")).toBeHidden();
    await expect(page).toHaveURL(/\/files\/rules\.charmrpg$/);

    // The game system's is not the design's to open
    await page.locator(".ws-tabs").getByRole("button", { name: "Graph", exact: true }).click();
    await fame.focus();
    await page.keyboard.press("Enter");
    await expect(side.getByText(/^systems\/duel\/system\.charmrpg:\d+$/).first()).toBeVisible();
    await expect(side.getByRole("button", { name: "Open in the blocks" })).toHaveCount(0);

    // Findings are the design's alone
    await page.locator(".ws-graph").getByRole("button", { name: "Findings", exact: true }).click();
    const findings = page.locator(".ws-graph .graph-list").first();
    await expect(findings).not.toHaveText("Looking…");
    await expect(findings).not.toContainText("systems/duel");

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("on a game too large to draw whole, the Graph tab opens on the design's own blocks and the game's one step out", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Opened ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Prizes" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const design = (await api(gm, "GET", `/designs/${made.id}`)).body;
    // Events enough to take the design and its game past what is drawn whole
    const more = Array.from({ length: 15 }, (_, i) => `event "echo_${i}" {}\n`).join("\n");
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/rules.charmrpg`, { text: `${RULE}\n${more}`, revision: design.revision });
    expect(saved.body.check.ok).toBe(true);
    // The game is too large to draw whole, and the question is the design's own
    const whole = (await api(gm, "GET", `/designs/${made.id}/graph`)).body;
    expect(whole.nodes.length).toBeGreaterThan(120);
    const own = (await api(gm, "GET", `/designs/${made.id}/graph?own=true`)).body;
    expect(own.nodes.length).toBeLessThan(whole.nodes.length);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();

    await page.locator(".ws-tabs").getByRole("button", { name: "Graph", exact: true }).click();
    // Drawn at first, with nothing chosen: its own, and one of the game's
    const rule = page.locator('.ws-graph .graph-node[data-id="rule:cheered"]');
    await expect(rule).toBeVisible();
    await expect(rule).toHaveClass(/\bown\b/);
    const fame = page.locator('.ws-graph .graph-node[data-id="attribute:fighter.FAME"]');
    await expect(fame).toBeVisible();
    await expect(fame).not.toHaveClass(/\bown\b/);
    await expect(page.locator(".ws-graph .graph-wire").first()).toBeAttached();
    await expect(page.locator(".ws-graph .graph-node[data-id]")).toHaveCount(own.nodes.length);
    await expect(page.getByLabel("Question")).toHaveValue("own");
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });
});
