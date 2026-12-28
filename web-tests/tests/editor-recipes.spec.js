// @ts-check
// The game's recipes in the Editor (see The Editor's first page and its
// kinds in docs/page/gm-screen.md): listed on the first page and in the
// tree, found by name, and run from there with the recipes' own dialog.

const fs = require("node:fs");
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

const LABELS = ["A trap…", "A way on…", "Someone to meet…", "A gate…"];
const SIZES = [
  { width: 1366, height: 768 },
  { width: 1920, height: 1080 },
];

test.describe("recipes in the Editor", () => {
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

  /** A design, made by the API, and its Editor open. */
  const editorOf = async (body) => {
    const name = `Editor recipes ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, ...body });
    expect(made.status).toBe(201);
    await openEditor(name);
    return { name, id: made.body.id };
  };

  const openEditor = async (name) => {
    await firstScreen(gm);
    const page = gm.page;
    await page.locator(".workshop-panel").getByRole("button", { name: `Open ${name}`, exact: true }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await expect(page.getByRole("region", { name: "Form" }).locator(".ed-front h2")).toBeVisible();
  };

  const removed = async (id) => {
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  };

  const parts = () => {
    const page = gm.page;
    const form = page.getByRole("region", { name: "Form" });
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    return { page, form, kinds, front: form.locator(".ed-front-recipes"), tree: kinds.locator(".ed-recipes") };
  };

  test("lists them on the first page and in the tree, finds them, and makes one where it is", async () => {
    const { id } = await editorOf({ system: "duel", from: "duel_traps" });
    const { page, form, kinds, front, tree } = parts();

    await expect(front.getByRole("heading", { name: "Recipes" })).toBeVisible();
    await expect(front.getByRole("button")).toHaveText(LABELS);
    await expect(front.locator("li").nth(3)).toContainText("A gate along a wall, shut.");
    await expect(tree.locator(".ed-branch-toggle")).toHaveText("Recipes (4)");
    await expect(tree.locator(".ed-recipe-entry button")).toHaveText(LABELS);
    await expect(tree.getByRole("button", { name: "A gate…" })).toHaveAttribute("title", "A gate along a wall, shut.");

    for (const size of SIZES) {
      await page.setViewportSize(size);
      // Beside the kinds, not under them, and in sight without scrolling
      const card = await front.boundingBox();
      const status = await form.locator(".ed-front-card", { has: page.getByRole("heading", { name: "Status" }) }).boundingBox();
      expect(card.x).toBeGreaterThan(status.x + status.width - 1);
      expect(card.y).toBeCloseTo(status.y, 0);
      await expect(front.getByRole("button", { name: "A gate…" })).toBeInViewport({ ratio: 1 });
      // Nothing is cut off at either side
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
      for (const button of await front.getByRole("button").all()) {
        expect(await button.evaluate((b) => b.scrollWidth <= b.clientWidth)).toBe(true);
      }
      if (process.env.SHOTS) {
        fs.mkdirSync(process.env.SHOTS, { recursive: true });
        await page.screenshot({ path: `${process.env.SHOTS}/front-${size.width}.png` });
      }
    }

    // Found by name, under what it is
    await kinds.getByLabel("Find a kind").fill("gat");
    await expect(tree.locator(".ed-recipe-entry button")).toHaveText(["A gate…"]);
    await kinds.getByLabel("Find a kind").fill("zzz");
    await expect(tree).toHaveCount(0);
    await kinds.getByLabel("Find a kind").fill("");

    // Made from the first page, the Editor stays, says what was made, and
    // opens it
    await front.getByRole("button", { name: "Someone to meet…" }).click();
    let dialog = page.getByRole("dialog");
    await dialog.getByLabel("Their name").fill("Grub");
    await dialog.getByLabel("Who they are").selectOption({ label: "Goblin" });
    await dialog.getByLabel("Where they stand, typed").fill("3, 4");
    await dialog.getByLabel("What the GM should know of them").fill("Grub knows the way out.");
    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    await expect(dialog).toBeHidden();
    const said = page.locator(".ed > .said");
    await expect(said).toContainText("Someone to meet made: Grub, in Trap Pit, written in scenario.charmrpg.");
    if (process.env.SHOTS) {
      await page.screenshot({ path: `${process.env.SHOTS}/made.png` });
    }
    await expect(form.getByRole("heading", { name: "What will you make?" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    expect((await api(gm, "GET", `/designs/${id}`)).body.files["scenario.charmrpg"]).toContain('entity "grub"');
    await said.getByRole("button", { name: "Open it" }).click();
    await expect(page.locator(".blk-found")).toBeInViewport();

    // And from the tree, with a kind chosen
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await kinds.getByRole("button", { name: "Monster", exact: true }).click();
    await tree.getByRole("button", { name: "A trap…" }).click();
    dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "A trap" })).toBeVisible();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await removed(id);
  });

  test("says what the maker says of a design with no map, and of one with errors", async () => {
    // A new scenario, with no place
    const { name, id } = await editorOf({ system: "duel" });
    const { page, front } = parts();
    await front.getByRole("button", { name: "A trap…" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("A trap is put on a map, and the scenario has no place with a map yet.");
    await dialog.getByRole("button", { name: "Close" }).click();

    const read = (await api(gm, "GET", `/designs/${id}`)).body;
    const broken = `${read.files["scenario.charmrpg"]}\nentity "lost" {\n  definition = definition.nobody\n}\n`;
    expect((await api(gm, "PUT", `/designs/${id}/files/scenario.charmrpg`, { text: broken, revision: read.revision })).status).toBe(200);
    await openEditor(name);
    await front.getByRole("button", { name: "A trap…" }).click();
    await expect(dialog).toContainText("The design has errors, listed under Check.");
    await removed(id);
  });

  test("shows many a few at first, read once", async ({ browser }) => {
    // With the page's requests made by its window, where the test can answer them
    const other = await signedIn(browser, "gm", { model: "window" });
    const shared = gm;
    gm = other;
    const many = Array.from({ length: 12 }, (_, i) => ({ name: `r${i}`, label: `Recipe ${i}`, asks: [] }));
    let asked = 0;
    await gm.page.route("**/designs/*/recipes", (route) => {
      asked += 1;
      return route.fulfill({ json: { loads: true, recipes: many } });
    });
    const { id } = await editorOf({ system: "duel" });
    const { front, tree } = parts();
    await expect(front.locator("li")).toHaveCount(8);
    await front.getByRole("button", { name: "All 12 recipes" }).click();
    await expect(front.locator("li")).toHaveCount(12);
    await expect(tree.locator(".ed-recipe-entry")).toHaveCount(12);
    // Read once, as the workshop opened, not again as the Editor is shown
    const page = gm.page;
    await page.getByRole("button", { name: "Files", exact: true }).click();
    const kindsRead = page.waitForResponse((r) => r.url().endsWith(`/designs/${id}/kinds`));
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await kindsRead;
    await expect(tree.locator(".ed-recipe-entry")).toHaveCount(12);
    expect(asked).toBe(1);
    await removed(id);
    expect(other.problems).toEqual([]);
    await other.context.close();
    gm = shared;
  });

  test("shows nothing of them for a game with none, or for house rules", async () => {
    for (const body of [{ system: "pocket" }, { system: "duel", kind: "layer" }]) {
      const { id } = await editorOf(body);
      const { form, front, tree, kinds } = parts();
      await expect(kinds.getByRole("button", { name: "Statuses" })).toBeVisible();
      await expect(front).toHaveCount(0);
      await expect(tree).toHaveCount(0);
      await expect(form.getByRole("heading", { name: "Recipes" })).toHaveCount(0);
      await removed(id);
    }
  });
});
