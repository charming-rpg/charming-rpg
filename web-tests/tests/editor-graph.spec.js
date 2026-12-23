// @ts-check
// The graph and the Editor, each opening the other (see The graph in
// MVP44.md and The Graph and the Editor in PAGE.md): a node of the graph
// opens its form in the Editor, a field's Why? opens the graph at its node,
// and a form has the graph around it beside it.

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, inTree, signedIn } = require("./helpers");

test.describe("the graph and the Editor", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });
  test.afterAll(async () => {
    await gm?.context.close();
  });

  /** A design on Uugh! with Stone copied as "Graphed stone", in the Editor. */
  async function withCopy() {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Graphed ${Date.now().toString(36)}`;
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
    await inTree(page, "Stone");
    await form.getByRole("button", { name: "Copy Stone" }).click();
    await form.getByLabel("Name of the copy of Stone").fill("Graphed stone");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(page.locator(".ed > .said")).toContainText("It is yours now");
    await asForm(form);
    return { page, form, name };
  }

  const THINGS = [
    'status "mired" {',
    "  applies_to = fighter",
    '  label      = "Mired"',
    "  bonus {",
    "    STRIDE = -10",
    "  }",
    "}",
    "",
    'definition "mud_charm" {',
    "  type = charm",
    '  name = "Mud charm"',
    '  grant "mire" {',
    "    status = mired",
    '    label  = "While bound: mired"',
    "    when   = while_bound(self)",
    "  }",
    "}",
    "",
    'rule "mired_tick" {',
    "  applies_to = fighter",
    "  on         = event.round_passes",
    '  effect "change" {',
    "    attribute = self.FAME",
    "    by        = 1",
    "  }",
    "}",
    "",
  ].join("\n");

  /** A design on Duel with an own charm which gives an own status, and a rule. */
  async function withThings(person = gm) {
    await firstScreen(person);
    const page = person.page;
    const name = `Wired ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Prizes" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const made = (await api(person, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const design = (await api(person, "GET", `/designs/${made.id}`)).body;
    const saved = await api(person, "PUT", `/designs/${made.id}/files/things.charmrpg`, { text: THINGS, revision: design.revision });
    expect(saved.body.check.ok).toBe(true);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return { page, form: page.getByRole("region", { name: "Form" }), id: made.id };
  }

  /** The Graph tab asked around `id`, which it chooses. */
  async function chosen(page, id) {
    const graph = page.locator(".ws-graph");
    await graph.getByLabel("Question").selectOption("around");
    await graph.getByLabel("Block", { exact: true }).fill(id);
    await graph.getByRole("button", { name: "Show", exact: true }).click();
    await graph.locator(`.graph-node[data-id="${id}"]`).focus();
    await page.keyboard.press("Enter");
  }

  test("a node of the graph opens its form in the Editor, and one with no form keeps its text", async () => {
    const { page, form, id } = await withThings();
    const tabs = page.locator(".ws-tabs");
    const editor = tabs.getByRole("button", { name: "Editor", exact: true });
    const graph = page.locator(".ws-graph");
    const side = graph.locator(".graph-side");
    const toGraph = () => tabs.getByRole("button", { name: "Graph", exact: true }).click();

    // One of the design's own, a charm: its form, not its text
    await toGraph();
    await chosen(page, "definition:mud_charm");
    await side.getByRole("button", { name: "Open in the Editor" }).click();
    await expect(editor).toHaveAttribute("aria-pressed", "true");
    await expect(form.getByRole("heading", { name: "Mud charm" })).toBeVisible();

    // One of its own statuses: its form in Statuses
    await toGraph();
    await chosen(page, "status:mired");
    await side.getByRole("button", { name: "Open in the Editor" }).click();
    await expect(editor).toHaveAttribute("aria-pressed", "true");
    await expect(form.getByRole("heading", { name: "Mired" })).toBeVisible();
    await expect(form.getByLabel("Label")).toHaveValue("Mired");

    // The game's own opens as the Editor shows it: part of the game
    await toGraph();
    await chosen(page, "definition:lucky_charm");
    await side.getByRole("button", { name: "Open in the Editor" }).click();
    await expect(editor).toHaveAttribute("aria-pressed", "true");
    await expect(form.locator(".ed-part-of")).toContainText("Part of Duel");
    await expect(form.getByRole("heading", { name: "Lucky charm" })).toBeVisible();

    // A rule has no form: nothing to open, its text as it was
    await toGraph();
    await chosen(page, "rule:mired_tick");
    await expect(side.getByRole("heading", { name: /mired.tick/i })).toBeVisible();
    await expect(side.getByRole("button", { name: "Open in the Editor" })).toHaveCount(0);
    await expect(side.getByRole("button", { name: "Open in the blocks" })).toBeVisible();
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  });

  test("a question chosen while the game is read is kept, and the first picture does not replace it", async ({ browser }) => {
    // The page's own model, so its requests are seen and held (see `signedIn`)
    const own = await signedIn(browser, "gm", { model: "window" });
    try {
      const { page, id } = await withThings(own);
      // The whole graph's reading is held, as on a slow server, until the
      // question is chosen: then let through
      const whole = (url) => new URL(url).pathname.endsWith(`/designs/${id}/graph`) && !new URL(url).search;
      const asked = [];
      page.on("request", (request) => {
        const url = new URL(request.url());
        if (url.pathname.endsWith(`/designs/${id}/graph`) && url.search) {
          asked.push(url.searchParams.toString());
        }
      });
      let release;
      const held = new Promise((resolve) => {
        release = resolve;
      });
      await page.route(whole, async (route) => {
        await held;
        await route.continue();
      });
      await page.locator(".ws-tabs").getByRole("button", { name: "Graph", exact: true }).click();
      const graph = page.locator(".ws-graph");
      await expect(graph.getByRole("status")).toHaveText("Reading the game…");
      await graph.getByLabel("Question").selectOption("around");
      await graph.getByLabel("Block", { exact: true }).fill("definition:mud_charm");
      const read = page.waitForResponse((response) => whole(response.url()));
      release();
      await read;
      // The block names are in, so the reading is done, and it asked nothing
      // of its own: the GM's question stands, and the status is not left
      // saying the game is still being read
      await expect(graph.locator("#graph-blocks option")).not.toHaveCount(0);
      // An empty status is hidden, so it is read as text, not as a status
      await expect(graph.locator(".graph-pane > p.said")).toHaveText("");
      await expect(graph.getByLabel("Question")).toHaveValue("around");
      await expect(graph.getByLabel("Block", { exact: true })).toHaveValue("definition:mud_charm");
      await graph.getByRole("button", { name: "Show", exact: true }).click();
      await expect(graph.locator('.graph-node[data-id="definition:mud_charm"]')).toBeVisible();
      // The page asked no first picture of its own, the design's own one step
      // out, and the last question is the GM's (the reading's own read of the
      // blocks in stacks, `steps=0`, is for their names)
      expect(asked).not.toContain("own=true&steps=1");
      expect(asked.at(-1)).toBe(new URLSearchParams({ focus: "definition:mud_charm", look: "both", steps: "1" }).toString());
      await page.unroute(whole);
      expect((await api(own, "DELETE", `/designs/${id}`)).status).toBe(200);
      expect(own.problems).toEqual([]);
    } finally {
      await own.context.close();
    }
  });

  test("a field's Why? opens the graph at its node, with what reads and changes it around it", async () => {
    const { page, form } = await withCopy();
    const field = form.locator(".ed-field", { has: page.getByRole("button", { name: "Why Throw modifier?" }) });
    await form.getByRole("button", { name: "Why Throw modifier?" }).click();
    await field.getByRole("button", { name: "Show Throw modifier in the graph" }).click();
    const tabs = page.locator(".ws-tabs");
    await expect(tabs.getByRole("button", { name: "Graph", exact: true })).toHaveAttribute("aria-pressed", "true");
    const graph = page.locator(".ws-graph");
    const node = graph.locator('.graph-node[data-id="attribute:item.THROW_MOD"]');
    await expect(node).toBeVisible();
    await expect(node).toHaveClass(/\bchosen\b/);
    await expect(graph.getByLabel("Block", { exact: true })).toHaveValue("attribute:item.THROW_MOD");
    // What reads it is in view, and its pane is the node's
    await expect(graph.locator('.graph-node[data-id="action:throw"]')).toBeVisible();
    await expect(graph.locator(".graph-side").getByRole("heading", { name: /THROW_MOD/ })).toBeVisible();
  });

  test("a form has the graph around it beside it, only when asked, and its nodes open as they do in the Graph", async () => {
    const { page, form, id } = await withThings();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).locator(".ed-yours-entry").getByRole("button", { name: "Mud charm" }).click();
    await asForm(form);
    const around = form.getByRole("button", { name: "Show what is around Mud charm in the graph" });
    // Not worked out until asked for
    await expect(form.locator(".graph-local")).toHaveCount(0);
    await around.click();
    const local = form.locator(".graph-local");
    await expect(local).toBeVisible();
    await expect(local.locator('.graph-node[data-id="definition:mud_charm"]')).toBeVisible();
    // What it gives, a step out
    const mired = local.locator('.graph-node[data-id="status:mired"]');
    await expect(mired).toBeVisible();
    // It is inside the form, where it is made: the Editor is still the tab
    await expect(page.locator(".ws-tabs").getByRole("button", { name: "Editor", exact: true })).toHaveAttribute("aria-pressed", "true");
    const canvas = await local.locator(".graph-canvas").boundingBox();
    const pane = await form.boundingBox();
    expect(canvas?.width).toBeGreaterThan(200);
    expect(canvas?.x).toBeGreaterThanOrEqual((pane?.x ?? 0) - 1);
    expect((canvas?.x ?? 0) + (canvas?.width ?? 0)).toBeLessThanOrEqual((pane?.x ?? 0) + (pane?.width ?? 0) + 1);
    // A step or two each way
    const one = await local.locator(".graph-node").count();
    await local.getByRole("button", { name: "Two steps each way" }).click();
    await expect(local.getByRole("button", { name: "Two steps each way" })).toHaveAttribute("aria-pressed", "true");
    await expect.poll(() => local.locator(".graph-node").count()).toBeGreaterThanOrEqual(one);
    await local.getByRole("button", { name: "A step each way" }).click();

    // A node opens there as it does in the Graph, and its form opens in the Editor
    await mired.focus();
    await page.keyboard.press("Enter");
    await local.locator(".graph-side").getByRole("button", { name: "Open in the Editor" }).click();
    await expect(form.getByRole("heading", { name: "Mired" })).toBeVisible();
    // The graph stays open, around the status now, and the game's own has it too
    await expect(form.locator('.graph-local .graph-node[data-id="status:mired"]')).toBeVisible();
    await form.getByRole("button", { name: "Show what is around Mired in the graph" }).click();
    await expect(form.locator(".graph-local")).toHaveCount(0);
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  });

  test("a block chosen while the graph beside a form is worked out again stays chosen", async ({ browser }) => {
    // The page's own model, so its requests are seen and held (see `signedIn`)
    const own = await signedIn(browser, "gm", { model: "window" });
    try {
      const { page, form, id } = await withThings(own);
      await page.getByRole("button", { name: "Editor" }).click();
      await page.getByRole("navigation", { name: "Kinds" }).locator(".ed-yours-entry").getByRole("button", { name: "Mud charm" }).click();
      await asForm(form);
      await form.getByRole("button", { name: "Show what is around Mud charm in the graph" }).click();
      const local = form.locator(".graph-local");
      const mired = local.locator('.graph-node[data-id="status:mired"]');
      await expect(mired).toBeVisible();
      // Two steps out is held, as on a slow server, while the GM chooses a
      // block of the picture still shown
      const twoSteps = (url) => new URL(url).pathname.endsWith(`/designs/${id}/graph`) && new URL(url).searchParams.get("steps") === "2";
      let release;
      const held = new Promise((resolve) => {
        release = resolve;
      });
      await page.route(twoSteps, async (route) => {
        await held;
        await route.continue();
      });
      await local.getByRole("button", { name: "Two steps each way" }).click();
      await mired.focus();
      await page.keyboard.press("Enter");
      const side = local.locator(".graph-side");
      await expect(side.getByRole("button", { name: "Open in the Editor" })).toBeVisible();
      const read = page.waitForResponse((response) => twoSteps(response.url()));
      release();
      await read;
      await expect(local.getByRole("status")).not.toHaveText("Working it out…");
      // The answer drawn, Mired still chosen, and its pane still there
      await expect(local.locator('.graph-node[data-id="status:mired"]')).toHaveClass(/\bchosen\b/);
      await side.getByRole("button", { name: "Open in the Editor" }).click();
      await expect(form.getByRole("heading", { name: "Mired" })).toBeVisible();
      await page.unroute(twoSteps);
      expect((await api(own, "DELETE", `/designs/${id}`)).status).toBe(200);
      expect(own.problems).toEqual([]);
    } finally {
      await own.context.close();
    }
  });
});
