// @ts-check
// The Editor's first page and its kinds in groups (see The workshop block
// in docs/dsl/workshop.md, and The editor in PAGE.md): what a GM makes most often, each
// with its sentence and New, the kinds under the game's headings, the rest
// folded, and a field's help when its words are pointed at.

const { expect, test } = require("@playwright/test");
const { asForm, firstScreen, signedIn } = require("./helpers");

test.describe("the Editor's first page", () => {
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

  test("offers what a GM makes most often, groups the kinds, and folds the rest", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Front ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });

    // The first page: the kinds the game marks `often`, each with its
    // sentence and New, and statuses, which every game has
    await expect(form.getByRole("heading", { name: "What will you make?" })).toBeVisible();
    const cards = form.locator(".ed-front-card");
    await expect(cards.locator("h3")).toHaveText(["Monster", "Fighter", "Charm", "Status"]);
    await expect(cards.first()).toContainText("Someone a duellist may fight");
    await expect(form.getByRole("button", { name: "New monster" })).toBeVisible();
    await expect(form.getByRole("button", { name: "The game's own: Monster, 2" })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "What to make" })).toHaveAttribute("aria-current", "true");

    // The kinds as a tree: the game's groups in its order, each a branch
    // open at first, the rest under Everything else, closed
    const toggles = kinds.locator(".ed-group > .ed-branch-toggle");
    await expect(toggles).toHaveText(["Creatures (2)", "Things to carry (2)", "Everything else (3)"]);
    // Nothing of the design's own yet, so no Yours
    await expect(kinds.locator(".ed-yours-group")).toHaveCount(0);
    await expect(kinds.getByRole("button", { name: "Monster", exact: true })).toHaveAttribute("title", /Someone a duellist may fight/);
    await expect(kinds.getByRole("button", { name: "School", exact: true })).toHaveCount(0);
    const rest = kinds.getByRole("button", { name: "Everything else (3)" });
    await expect(rest).toHaveAttribute("aria-expanded", "false");
    await rest.click();
    await expect(kinds.getByRole("button", { name: "School", exact: true })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "Trick", exact: true })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "Stance", exact: true })).toBeVisible();
    await kinds.getByRole("button", { name: "Everything else (3)" }).click();
    await expect(kinds.getByRole("button", { name: "School", exact: true })).toHaveCount(0);
    // A group closes, and opens again
    await kinds.getByRole("button", { name: "Creatures (2)" }).click();
    await expect(kinds.getByRole("button", { name: "Fighter", exact: true })).toHaveCount(0);
    await kinds.getByRole("button", { name: "Creatures (2)" }).click();
    await expect(kinds.getByRole("button", { name: "Fighter", exact: true })).toBeVisible();
    // A kind within a kind is under it, closed at first, with its count
    await expect(kinds.getByRole("button", { name: "Grave foe", exact: true })).toHaveCount(0);
    await kinds.getByRole("button", { name: "Kinds within Monster" }).click();
    await expect(kinds.getByRole("button", { name: "Grave foe", exact: true })).toBeVisible();
    const graveRow = kinds.locator(".ed-kind-row", { has: page.getByRole("button", { name: "Grave foe", exact: true }) });
    await expect(graveRow.locator(".hint")).toHaveText(" 1");
    // Under it too, its own entries, those no kind within it holds: the
    // goblin, not the troll, which is a grave foe
    await expect(kinds.getByRole("button", { name: "Goblin", exact: true })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "Troll", exact: true })).toHaveCount(0);
    // Every kind has its toggle, so the names line up: a kind within a
    // kind with an entry beside it, and the kinds of a group
    const left = async (name) => (await kinds.getByRole("button", { name, exact: true }).boundingBox()).x;
    expect(await left("Goblin")).toBeCloseTo(await left("Grave foe"), 0);
    expect(await left("Fighter")).toBeCloseTo(await left("Monster"), 0);
    await expect(kinds.getByRole("button", { name: "What Fighter holds" })).toBeVisible();
    // A kind within a kind opens to its entries, and one chosen there is
    // shown, with its kind, and marked
    await graveRow.getByRole("button", { name: "What Grave foe holds" }).click();
    await kinds.getByRole("button", { name: "Troll", exact: true }).click();
    await expect(page.locator(".ed-list").getByRole("heading", { name: "Grave foe" })).toBeVisible();
    await expect(form.getByRole("heading", { name: "Troll" })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "Troll", exact: true })).toHaveAttribute("aria-current", "true");
    // Found by name, all of them, the folded ones too, a kind within a
    // kind with its path
    await kinds.getByLabel("Find a kind").fill("sch");
    await expect(kinds.getByRole("button", { name: "School", exact: true })).toBeVisible();
    // And any of the game's own by name, with its kind, chosen from it
    await kinds.getByLabel("Find a kind").fill("trol");
    const found = kinds.locator(".ed-found .ed-yours-entry");
    await expect(found.locator(".hint")).toHaveText(["Monster › Grave foe"]);
    await found.getByRole("button", { name: "Troll", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Troll" })).toBeVisible();
    await kinds.getByLabel("Find a kind").fill("grave");
    await expect(kinds.getByRole("button", { name: "Monster › Grave foe", exact: true })).toBeVisible();
    await kinds.getByLabel("Find a kind").fill("");

    // A kind within a kind holds its parent's with its values, says what
    // it is within, and a new one has its values
    await kinds.getByRole("button", { name: "Grave foe", exact: true }).click();
    const list = page.locator(".ed-list");
    await expect(list.getByRole("heading", { name: "Grave foe" })).toBeVisible();
    await expect(list.locator(".ed-within")).toHaveText("Within Monster");
    // Its entries are chosen in the tree, where it is open as chosen
    const graveEntries = graveRow.locator("xpath=..").locator(".ed-tree-entry");
    await expect(graveEntries.getByRole("button", { name: "Troll", exact: true })).toBeVisible();
    await expect(graveEntries.getByRole("button", { name: "Goblin", exact: true })).toHaveCount(0);
    // Its heading is above the form, not a list of its own beside it
    expect((await list.boundingBox()).y + (await list.boundingBox()).height).toBeLessThanOrEqual((await form.boundingBox()).y);
    await list.getByRole("button", { name: "New grave foe" }).click();
    await page.getByLabel("Name of the new grave foe").fill("Barrow wight");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Barrow wight" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(form.getByLabel("DREAD of definition barrow_wight")).toHaveValue("Grave");
    // Its parent, chosen from the line under the heading, holds it too
    await list.locator(".ed-within").getByRole("button", { name: "Monster" }).click();
    await expect(list.getByRole("heading", { name: "Monster" })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "Kinds within Monster" })).toHaveAttribute("aria-expanded", "true");
    // The tree holds it, under the kind within which it was made
    await expect(graveRow.locator("xpath=..").getByRole("button", { name: "Barrow wight", exact: true })).toBeVisible();
    // And Yours, at the top of the tree and open, with the kind it is in,
    // found without knowing it: chosen there, it is shown with its kind
    const yours = kinds.locator(".ed-yours-group");
    await expect(yours.locator(".ed-branch-toggle")).toHaveText("Yours (1)");
    const wight = yours.locator(".ed-yours-entry");
    await expect(wight.getByRole("button")).toHaveText("Barrow wight");
    await expect(wight.locator(".hint")).toHaveText("Monster › Grave foe");
    await wight.getByRole("button").click();
    await expect(list.getByRole("heading", { name: "Grave foe" })).toBeVisible();
    await expect(form.getByRole("heading", { name: "Barrow wight" })).toBeVisible();
    await expect(wight.getByRole("button")).toHaveAttribute("aria-current", "true");

    // New from the first page opens the kind, its sentence under its
    // heading, and asks the name
    await kinds.getByRole("button", { name: "What to make" }).click();
    await form.getByRole("button", { name: "New charm" }).click();
    await expect(list.getByRole("heading", { name: "Charm" })).toBeVisible();
    await expect(list.locator(".ed-kind-help")).toHaveText("Something a duellist carries for luck, which may give them a status.");
    await page.getByLabel("Name of the new charm").fill("Lucky coin");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Lucky coin" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    // Yours holds both, by kind; closed, it stays so
    await expect(yours.locator(".ed-yours-entry .hint")).toHaveText(["Charm", "Monster › Grave foe"]);
    await yours.getByRole("button", { name: "Yours (2)" }).click();
    await expect(yours.locator(".ed-yours-entry")).toHaveCount(0);
    await yours.getByRole("button", { name: "Yours (2)" }).click();
    await expect(yours.locator(".ed-yours-entry")).toHaveCount(2);

    // A field's words, pointed at, say its help, then its key: a worth
    // given in the form, then seen in the blocks
    await asForm(form);
    await form.locator('input[data-field="WORTH"]').fill("5");
    await form.locator('input[data-field="WORTH"]').press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    await form.getByRole("group", { name: "Show Lucky coin as" }).getByRole("button", { name: "Blocks" }).click();
    const worth = form.locator(".blk-name", { hasText: "Worth (gp)" }).first();
    await expect(worth).toHaveAttribute("title", "What it would sell for, in gold pieces (WORTH)");

    // Back to the first page from above the kind's heading, where the eye
    // is, which says what the design has made
    await list.getByRole("button", { name: "Back to What to make" }).click();
    await expect(form.getByRole("heading", { name: "What will you make?" })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "What to make" })).toHaveAttribute("aria-current", "true");
    // And from Statuses
    await kinds.getByRole("button", { name: "Statuses" }).click();
    await expect(list.getByRole("heading", { name: "Statuses" })).toBeVisible();
    await list.getByRole("button", { name: "Back to What to make" }).click();
    await expect(form.getByRole("heading", { name: "What will you make?" })).toBeVisible();
    await expect(form.locator(".ed-front-made")).toContainText("Charm: 1");
    await form.locator(".ed-front-made").getByRole("button", { name: "Charm: 1" }).click();
    await expect(list.getByRole("heading", { name: "Charm" })).toBeVisible();
  });
});
