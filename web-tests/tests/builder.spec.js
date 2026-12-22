// The encounter builder (see The builder in MVP44.md): a design's
// encounters built as the structure of their blocks, each change in the
// text, with how hard each is against a party, its creatures placed on its
// map, a trigger which starts it, and Play it.
const { expect, test } = require("@playwright/test");
const { answered, api, firstScreen, gmTab, inBuilder, showText, signedIn } = require("./helpers");

test.describe("the encounter builder", () => {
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

  /** A design copied from one of Duel's scenarios, open in the workshop. */
  const design = async (from) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Built ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: `A copy of ${from}` });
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

  /** Where on the drawing of the pit, 12 cells wide, a cell's middle is. */
  const cellAt = async (map, column, row) => {
    const [left, top, width, height] = (await map.getAttribute("viewBox")).split(" ").map(Number);
    const box = await map.boundingBox();
    const cell = (width + 2 * left) / 12;
    return {
      x: (((column + 0.5) * cell - left) / width) * box.width,
      y: (((row + 0.5) * cell - top) / height) * box.height,
    };
  };

  const kept = (page) => expect(page.locator(".workshop .kept")).toHaveText(/^Saved/);

  test("an encounter opens on its blocks, changed there, with the builder a click away, and Open in the blocks goes to it in Files", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await expect(build.getByRole("heading", { name: "Goblin rush" })).toBeVisible();

    // Its own block alone, first, with no new block line or tabs
    const shownAs = build.getByRole("group", { name: "Show the encounter as" });
    await expect(shownAs.getByRole("button", { name: "Blocks" })).toHaveAttribute("aria-pressed", "true");
    const block = build.getByRole("region", { name: "encounter goblin_rush" });
    await expect(block).toBeVisible();
    await expect(build.locator("[data-top]")).toHaveCount(1);
    await expect(build.locator(".blk-new-block")).toHaveCount(0);
    await expect(build.getByRole("button", { name: "Play Goblin rush" })).toBeVisible();

    // Changed in its blocks, the file and the list follow
    await block.getByLabel("label of encounter goblin_rush", { exact: true }).fill("Goblin ambush");
    await block.getByLabel("label of encounter goblin_rush", { exact: true }).press("Tab");
    await expect(page.getByRole("button", { name: "Build Goblin ambush" })).toBeVisible();
    await expect(build.getByRole("heading", { name: "Goblin ambush" })).toBeVisible();
    await kept(page);
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    expect((await api(gm, "GET", `/designs/${made.id}`)).body.files["encounters.charmrpg"]).toContain('"Goblin ambush"');

    // The builder a click away, and back
    await shownAs.getByRole("button", { name: "Builder" }).click();
    await expect(build.getByLabel("Label", { exact: true })).toHaveValue("Goblin ambush");
    await expect(build.getByLabel("Place", { exact: true })).toHaveValue("arena");
    await shownAs.getByRole("button", { name: "Blocks" }).click();
    await expect(block).toBeVisible();
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/encounters-blocks.png` });
    }

    // Open in the blocks: the Files tab, on its block, marked
    await build.getByRole("button", { name: "Open goblin_rush in the blocks" }).click();
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByLabel("View")).toHaveValue("blocks-maps");
    await expect(page.locator(".ws-pane-blocks .blk-found")).toBeVisible();
    await expect(page.locator(".ws-pane-blocks").getByRole("region", { name: "encounter goblin_rush" })).toBeInViewport();
    await removed(name);
  });

  test("coming back to an encounter from a test world keeps the view it was left in", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    const shownAs = build.getByRole("group", { name: "Show the encounter as" });
    // Blocks first, a design never left
    await expect(shownAs.getByRole("button", { name: "Blocks" })).toHaveAttribute("aria-pressed", "true");
    // Left in the Builder, played, and come back to: still in the Builder
    await shownAs.getByRole("button", { name: "Builder" }).click();
    await build.getByRole("button", { name: "Play Goblin rush" }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(/-test-\d+$/);
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(page.getByRole("button", { name: "Encounters", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(shownAs.getByRole("button", { name: "Builder" })).toHaveAttribute("aria-pressed", "true");
    await expect(build.getByLabel("Place", { exact: true })).toHaveValue("arena");
    await removed(name);
  });

  test("the triggers which start an encounter are beside its blocks, added there, and opened in Files", async () => {
    const name = await design("Duel Square");
    const page = gm.page;
    // A region of the pit, in the text, for a trigger to watch
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg", { exact: true });
    await text.fill((await text.inputValue()).replace(
      "  wall {\n    points = [point(6, 0), point(6, 3)]",
      '  region "far_side" {\n    label = "The far side"\n    cells = [point(10, 4), point(11, 4)]\n  }\n\n  wall {\n    points = [point(6, 0), point(6, 3)]',
    ));
    await kept(page);

    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit fight");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await inBuilder(page);
    await build.getByLabel("Place", { exact: true }).selectOption("pit");
    await kept(page);
    await build.getByRole("group", { name: "Show the encounter as" }).getByRole("button", { name: "Blocks" }).click();

    // None starts it yet: the GM alone, and Add a trigger beside its block
    const starts = build.locator(".en-starts");
    await expect(starts).toContainText("By the GM alone");
    await expect(starts.locator("[data-top]")).toHaveCount(0);
    await starts.getByLabel("Region", { exact: true }).selectOption("far_side");
    await starts.getByRole("button", { name: "Add a trigger" }).click();
    await kept(page);

    // The trigger, drawn alone from the pit's map
    const trigger = starts.locator(".blk-script");
    await expect(trigger).toHaveCount(1);
    await expect(trigger).toContainText("pit_fight_starts");
    await expect(starts).not.toContainText("By the GM alone");
    await expect(build.locator(".en-as-blocks .blk-script")).toHaveCount(2);
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/encounters-trigger.png`, fullPage: true });
    }

    // Open in the blocks: the Files tab, on the trigger in the pit's map
    await starts.getByRole("button", { name: "Open trigger pit_fight_starts in the blocks" }).click();
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    // Its map marked, and the trigger in sight
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("pit_fight_starts");
    await expect(page.locator(".ws-pane-blocks").getByRole("group", { name: "trigger pit_fight_starts of map pit" }).first()).toBeInViewport();
    await removed(name);
  });

  test("an encounter is built, weighed against a party, and played", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await inBuilder(page);

    // The goblin rush, written by hand, opens in it
    await expect(page.getByRole("button", { name: "Build Goblin rush" })).toBeVisible();
    await expect(build.getByRole("heading", { name: "Goblin rush" })).toBeVisible();
    await expect(build.getByLabel("Place", { exact: true })).toHaveValue("arena");
    // Its text to read aloud and its treasure, changed here, in the text
    await expect(build.getByLabel("Read aloud", { exact: true })).toHaveValue("A horn sounds. Shapes drop from the top of the wall.");
    await build.getByLabel("Treasure", { exact: true }).fill("A goblin's purse: 20 silver.");
    await build.getByLabel("Treasure", { exact: true }).press("Tab");
    await kept(page);
    await expect(async () => {
      const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
      const files = (await api(gm, "GET", `/designs/${made.id}`)).body.files;
      expect(files["encounters.charmrpg"]).toMatch(/treasure\s*= "A goblin's purse: 20 silver\."/);
    }).toPass();
    const creatures = build.locator(".en-creatures > li");
    await expect(creatures).toHaveCount(2);
    await expect(creatures.first()).toContainText("Goblin");
    // Against the design's characters, Red and Blue
    const difficulty = build.locator(".en-difficulty");
    await expect(difficulty).toContainText("Difficulty: 2 against 2");
    await expect(difficulty).toContainText("Against Red, Blue.");
    // What they are worth, a goblin 10 and the troll 50, against Red's and
    // Blue's budget (see What a creature is worth in MVP44.md), and each
    // creature's beside it
    await expect(difficulty).toContainText("Bounty 60, of a budget of Fair 40, Hard 80");
    await expect(creatures.nth(1)).toContainText("Dread Grave · Bounty 50");
    // The catalogue says each one's, and sorts by it
    const catalogue = build.locator(".en-catalogue .picker-row");
    await expect(catalogue.filter({ hasText: "Goblin" })).toContainText("Dread Minor · Bounty 10");
    await build.getByLabel("Sort", { exact: true }).selectOption({ label: "Most Bounty first" });
    await expect(catalogue.first()).toContainText("Troll");
    await build.getByLabel("Sort", { exact: true }).selectOption({ label: "Least Bounty first" });
    await expect(catalogue.first()).not.toContainText("Troll");
    await build.getByLabel("Sort", { exact: true }).selectOption({ label: "Yours first" });

    // Two more goblins, from the catalogue: two blocks, as the arena has
    // no map, each in the text
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByLabel("How many", { exact: true }).fill("2");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(creatures).toHaveCount(4);
    await expect(difficulty).toContainText("Difficulty: 2 against 4");
    // The ogre of the scenario, as itself
    await build.getByLabel("Find a creature", { exact: true }).fill("");
    // Under Yours first, the scenario's own creatures come first, not after the game's
    await expect(build.locator(".en-catalogue .picker-row").first()).toHaveClass(/en-entity/);
    await build.getByRole("button", { name: "Add Ogre" }).click();
    await expect(creatures).toHaveCount(5);
    await expect(difficulty).toContainText("Difficulty: 2 against 5");
    // Its card, beside it
    await build.getByRole("button", { name: "Card of Goblin" }).first().click();
    const card = page.getByRole("complementary", { name: "Card" });
    await expect(card).toContainText("Goblin");
    // The whole sheet first, a stat block and not only the card, with a
    // switch to the card (a new GM's play-test found only hit points and AC)
    await expect(card.getByRole("button", { name: "Whole sheet" })).toHaveAttribute("aria-pressed", "true");
    // in a column wide enough for a sheet, not the card's 18rem
    await expect(page.locator(".en-layout")).toHaveClass(/en-wide/);
    expect((await card.boundingBox()).width).toBeGreaterThan(384);
    await card.getByRole("button", { name: "Card", exact: true }).click();
    await expect(card.getByRole("button", { name: "Card", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".en-layout")).not.toHaveClass(/en-wide/);
    await expect(card).toContainText("Goblin");
    // One taken out again
    await build.getByRole("button", { name: "Remove Troll" }).click();
    await expect(creatures).toHaveCount(4);
    await expect(difficulty).toContainText("Difficulty: 2 against 4");
    await expect(difficulty).toContainText("Bounty 30, of a budget of Fair 40, Hard 80");
    await kept(page);

    // Against nobody, it is not rated
    await build.getByLabel("Measured against", { exact: true }).selectOption("library");
    await expect(difficulty).toContainText("The party is empty, so there is nobody to measure it against.");
    // but what they are worth is still said
    await expect(difficulty.locator(".en-worth")).toHaveText("Bounty 30");
    // Against four stood in for, then a table across what they vary; the
    // party is kept with the design
    await build.getByLabel("Measured against", { exact: true }).selectOption("stand_in");
    await expect(difficulty).toContainText("Difficulty: 4 against 4");
    await expect(difficulty).toContainText("Bounty 30, of a budget of Fair 80, Hard 160");
    await build.getByLabel("Table", { exact: true }).selectOption("BULK");
    await build.getByLabel("To", { exact: true }).fill("3");
    await build.getByLabel("To", { exact: true }).press("Tab");
    await expect(difficulty).toContainText("Difficulty: 4 against 4 at BULK 1 to 3");
    await expect(difficulty.locator(".en-worth")).toHaveText("Bounty 30");

    // The text has it all, as written by hand
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open encounters.charmrpg" }).click();
    await showText(page);
    const text = page.getByLabel("Text of encounters.charmrpg", { exact: true });
    await expect(text).toHaveValue(/creature "goblin_2" \{\n    definition = definition\.goblin\n  \}/);
    await expect(text).toHaveValue(/creature "ogre" \{\n    entity = entity\.ogre\n  \}/);
    await expect(text).not.toHaveValue(/definition\.troll/);
    await expect(text).toHaveValue(/^# A prepared encounter/);
    // And a change to the text is in the builder
    await text.fill((await text.inputValue()).replace(/label(\s*)= "Goblin rush"/, 'label$1= "Goblin raid"'));
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await expect(build.getByRole("heading", { name: "Goblin raid" })).toBeVisible();

    // Started by the GM alone; Play it starts it in a test world
    await expect(build.locator(".en-started")).toContainText("By the GM alone");
    await kept(page);
    await build.getByRole("button", { name: "Play Goblin raid" }).click();
    await expect(page.getByRole("heading", { name: /^Charming · .+-test-1$/ })).toBeVisible();
    await gmTab(gm, "Turns");
    const order = page.locator(".turns-panel ol.order");
    await expect(order).toContainText("Goblin");
    await expect(order).toContainText("Ogre");

    await removed(name);
  });

  test("an encounter is removed, and a game without Encounters offers none", async () => {
    const name = await design("Duel Night");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await expect(page.getByRole("button", { name: "Build Goblin rush" })).toBeVisible();
    // A copy, beside it, labelled as one, and chosen
    await page.getByRole("button", { name: "Copy Goblin rush" }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await expect(build.getByRole("heading", { name: "Goblin rush (copy)" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Build Goblin rush (copy)" })).toBeVisible();
    await page.getByRole("button", { name: "Remove Goblin rush (copy)" }).click();
    await answered(page, "Remove encounter");
    await page.getByRole("button", { name: "Build Goblin rush" }).click();
    await page.getByRole("button", { name: "Remove Goblin rush" }).click();
    await answered(page, "Remove encounter");
    await page.getByRole("button", { name: "Build Goblin pair" }).click();
    await page.getByRole("button", { name: "Remove Goblin pair" }).click();
    await answered(page, "Remove encounter");
    await page.getByRole("button", { name: "Build Goblin band" }).click();
    await page.getByRole("button", { name: "Remove Goblin band" }).click();
    await answered(page, "Remove encounter");
    await expect(page.getByRole("region", { name: "Encounters" })).toContainText("None yet.");
    await removed(name);

    // Uugh! has no Encounters: it says so, and offers no new one
    await firstScreen(gm);
    const workshop = page.locator(".workshop-panel");
    const uugh = `Unbuilt ${Date.now().toString(36)}`;
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(uugh);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${uugh}` })).toBeVisible();
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await expect(page.getByRole("region", { name: "Encounter", exact: true })).toContainText("has no Encounters");
    await expect(page.getByRole("button", { name: "New encounter" })).toHaveCount(0);
    await removed(uugh);
  });

  test("a creature moved by the arrow keys keeps its focus, is saved once the keys stop, and each mark has a name of its own", async () => {
    const name = await design("Duel Square");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Key pit");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    await inBuilder(page);
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await build.getByLabel("Place", { exact: true }).selectOption("pit");
    const map = build.getByRole("img", { name: "Map of Square Pit" });
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByLabel("How many", { exact: true }).fill("2");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    const points = map.locator(".en-point");
    await expect(points).toHaveCount(2);
    await kept(page);
    // Told apart, as a screen reader says them, though one stands on another's cell
    const names = async () => points.evaluateAll((marks) => marks.map((m) => m.getAttribute("aria-label")));
    const first = (await names())[0];
    const at = /at (\d+), (\d+)$/.exec(first);
    expect(first).toMatch(/^Goblin 1\.1 at /);
    expect(new Set(await names()).size).toBe(2);

    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    const revision = async () => (await api(gm, "GET", `/designs/${id}`)).body.revision;
    const before = await revision();
    // Three presses at once: the mark moves each time and keeps its focus, and one revision is saved
    const mark = points.first();
    await mark.focus();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await expect(mark).toBeFocused();
    await expect(mark).toHaveAttribute("aria-label", `Goblin 1.1 at ${at[1]}, ${Number(at[2]) + 3}`);
    await expect.poll(revision).toBe(before + 1);
    await expect(points.first()).toBeFocused();
    await expect(points.first()).toHaveAttribute("aria-label", `Goblin 1.1 at ${at[1]}, ${Number(at[2]) + 3}`);
    await page.waitForTimeout(800);
    expect(await revision()).toBe(before + 1);
    await removed(name);
  });

  test("on a large map the builder's marks are never drawn smaller than a cell of 24 pixels, and the drawing scrolls", async () => {
    const name = await design("Duel Square");
    const page = gm.page;
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    // The pit made as large as the fen of a fifth edition scenario's rebuilding, 44 by 36
    const body = (await api(gm, "GET", `/designs/${id}`)).body;
    const text = body.files["scenario.charmrpg"].replace("columns     = 12", "columns     = 44").replace("rows        = 8", "rows        = 36");
    expect((await api(gm, "PUT", `/designs/${id}/files/scenario.charmrpg`, { text, revision: body.revision })).status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Fen");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    await inBuilder(page);
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await build.getByLabel("Place", { exact: true }).selectOption("pit");
    const map = build.getByRole("img", { name: "Map of Square Pit" });
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    const mark = map.locator(".en-point").first();
    await expect(mark).toBeVisible();
    // A mark, and the number in it, read as large as on a small map: 24 pixels a cell
    const circle = await mark.locator("circle").boundingBox();
    expect(circle.width).toBeGreaterThanOrEqual(17);
    const text_ = await mark.locator("text").evaluate((t) => parseFloat(getComputedStyle(t).fontSize) * (t.getBoundingClientRect().height / t.getBBox().height));
    expect(text_).toBeGreaterThanOrEqual(9);
    // The drawing is wider than its box, which scrolls, and the page does not
    const box = await map.boundingBox();
    expect(box.width).toBeGreaterThanOrEqual(44 * 24);
    expect(await page.locator(".en-scroll").evaluate((n) => n.scrollWidth > n.clientWidth)).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    await removed(name);
  });

  test("creatures are placed on a map, and a trigger starts it", async () => {
    const name = await design("Duel Square");
    const page = gm.page;
    // A region of the pit, in the text, for a trigger to watch
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg", { exact: true });
    await text.fill((await text.inputValue()).replace(
      "  wall {\n    points = [point(6, 0), point(6, 3)]",
      '  region "far_side" {\n    label = "The far side"\n    cells = [point(10, 4), point(11, 4)]\n  }\n\n  wall {\n    points = [point(6, 0), point(6, 3)]',
    ));
    await kept(page);

    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await expect(page.getByRole("region", { name: "Encounters" })).toContainText("None yet.");
    // Named as a GM would, and written as the language's name
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit fight");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await expect(build.getByRole("heading", { name: "Pit fight" })).toBeVisible();
    await inBuilder(page);
    // With no creatures it is no error, only a warning of the check that it
    // starts nothing, and the builder says what to do
    await expect(build).toContainText("Add creatures to see how hard it is.");
    await expect(build.locator(".en-errors")).toHaveCount(0);
    await expect(page.getByLabel("Check", { exact: true })).not.toContainText("null");
    await build.getByLabel("Place", { exact: true }).selectOption("pit");
    const map = build.getByRole("img", { name: "Map of Square Pit" });
    await expect(map).toBeVisible();

    // Two goblins, each at a free cell of their own
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByLabel("How many", { exact: true }).fill("2");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    const points = map.locator(".en-point");
    await expect(points).toHaveCount(2);
    await expect(build.locator(".en-creatures")).toContainText("Goblin × 2");

    // A third placed by a click on the map, at the cell clicked
    await build.getByRole("button", { name: "Add one Goblin on the map" }).click();
    await map.click({ position: await cellAt(map, 2, 6) });
    await expect(points).toHaveCount(3);
    await expect(build.locator(".en-creatures")).toContainText("Goblin × 3");
    await expect(build.getByRole("button", { name: "Remove the Goblin at 2, 6" })).toBeVisible();
    // Each of a kind is numbered apart on the map, not all "1"
    await expect(points.locator("text")).toHaveText(["1.1", "1.2", "1.3"]);
    // One click adds one: another adds none
    await map.click({ position: await cellAt(map, 3, 6) });
    await expect(points).toHaveCount(3);
    // Escape leaves off adding
    await build.getByRole("button", { name: "Add one Goblin on the map" }).click();
    await page.keyboard.press("Escape");
    await expect(build.getByRole("button", { name: "Add one Goblin on the map" })).toHaveText("Add one on the map");
    // One where Red stands is said at once
    await build.getByRole("button", { name: "Add one Goblin on the map" }).click();
    await map.click({ position: await cellAt(map, 1, 1) });
    await expect(build.locator(".en-placed")).toContainText("Goblin at 1, 1: something stands there");
    await build.getByRole("button", { name: "Remove the Goblin at 1, 1" }).click();
    await expect(build.locator(".en-placed")).toHaveCount(0);

    // By the keyboard: a point typed, then moved by the arrow keys, and
    // removed by Delete
    await build.getByRole("button", { name: "Add one Goblin on the map" }).click();
    const typed = build.getByLabel("Point for Goblin, as x, y");
    await expect(typed).toBeFocused();
    await typed.fill("4, 6");
    await typed.press("Enter");
    await expect(build.getByRole("button", { name: "Remove the Goblin at 4, 6" })).toBeVisible();
    await map.locator('.en-point[aria-label$=" at 4, 6"]').focus();
    await page.keyboard.press("ArrowRight");
    await expect(build.getByRole("button", { name: "Remove the Goblin at 5, 6" })).toBeVisible();
    await expect(map.locator('.en-point[aria-label$=" at 5, 6"]')).toBeFocused();
    await page.keyboard.press("Delete");
    await expect(points).toHaveCount(3);

    // A trigger on the pit's map starts it when someone enters the far side
    await build.getByLabel("Region", { exact: true }).selectOption("far_side");
    await build.getByRole("button", { name: "Add a trigger" }).click();
    await kept(page);
    await expect(build.locator(".en-started")).toContainText("When someone enters The far side (Pit fight starts, on Square Pit).");
    // Its key a hover away, not in the sentence
    await expect(build.locator(".en-started")).not.toContainText("pit_fight_starts");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await expect(text).toHaveValue(/trigger "pit_fight_starts" \{\n    label = "Pit fight starts"\n    where = region\.far_side\n    on    = "enter"\n\n    effect "start_encounter" \{\n      encounter = encounter\.pit_fight\n    \}\n  \}/);
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    await removed(name);
  });
});
