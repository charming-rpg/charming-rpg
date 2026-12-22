// The encounter wizard (see The encounter wizard in docs/page/gm-screen.md): a new
// encounter made a step at a time from the builder's own parts, from the
// Encounters tab and from the blocks' new block line, written, with its
// trigger, only when it is done.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, gmTab, showText, signedIn } = require("./helpers");

test.describe("the encounter wizard", () => {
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

  /** A design copied from Duel Square, with a region on the pit's map for
   * an encounter to start on, open in the workshop. */
  const design = async (blueOffMap = false) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Wizard ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Square" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg", { exact: true });
    let written = (await text.inputValue()).replace(
      "  wall {\n    points = [point(6, 0), point(6, 3)]",
      '  region "far_side" {\n    label = "The far side"\n    cells = [point(10, 4), point(11, 4)]\n  }\n\n  wall {\n    points = [point(6, 0), point(6, 3)]',
    );
    if (blueOffMap) {
      // Blue waits Off Map, as a design's party does until it is put down
      written = written.replace('  type     = fighter\n  name     = "Blue"\n  location = pit\n', '  type = fighter\n  name = "Blue"\n');
    }
    await text.fill(written);
    await kept(page);
    return name;
  };

  const kept = (page) => expect(page.locator(".workshop .kept")).toHaveText(/^Saved/);

  const found = async (name) => (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
  const filesOf = async (name) => (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.files;

  /** Leaves nothing for the tests after: the design, and its worlds. */
  const removed = async (name) => {
    const made = await found(name);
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

  const next = (build) => build.getByRole("button", { name: "Next", exact: true }).click();

  test("an encounter is made a step at a time, started on entering an area, and played", async () => {
    const name = await design(true);
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Pit ambush");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });

    // What it is: its name, and the key made from it
    await expect(build.getByRole("heading", { name: "Pit ambush" })).toBeVisible();
    await expect(build.getByLabel("What it is", { exact: true })).toHaveValue("Pit ambush");
    await expect(build).toContainText("It is written as encounter `pit_ambush`.");
    // Typed key by key, the field is kept in hand, and the key follows it
    const named = build.getByLabel("What it is", { exact: true });
    await named.fill("");
    await named.pressSequentially("Pit ambush two");
    await expect(named).toBeFocused();
    await expect(named).toHaveValue("Pit ambush two");
    await expect(build).toContainText("It is written as encounter `pit_ambush_two`.");
    await named.fill("Pit ambush");
    await next(build);

    // Where: its place, from the scenario's
    await expect(build.getByLabel("Place", { exact: true })).toHaveValue("pit");
    await next(build);

    // Who: two kinds of creature, with the difficulty as they are added;
    // with none, no difficulty is claimed
    await expect(build.locator(".en-difficulty")).toContainText("Add creatures to see how hard it is.");
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByLabel("How many", { exact: true }).fill("2");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await build.getByLabel("Find a creature", { exact: true }).fill("troll");
    await build.getByLabel("How many", { exact: true }).fill("1");
    await build.getByRole("button", { name: "Add Troll" }).click();
    const creatures = build.locator(".en-creatures > li");
    await expect(creatures).toHaveCount(2);
    await expect(creatures.first()).toContainText("Goblin × 2");
    // A tick box as wide as itself, beside its words (a review found "One
    // roll" stretched across the row, 400 pixels from them)
    const roll = await creatures.first().getByRole("checkbox").boundingBox();
    const words = await creatures.first().locator(".en-group").boundingBox();
    expect(roll.width).toBeLessThan(30);
    expect(words.width).toBeLessThan(200);
    await expect(build.locator(".en-difficulty")).toContainText("Difficulty: 2 against 3");
    await expect(build.locator(".en-difficulty")).toContainText("Against Red, Blue.");
    // Nothing is in the design yet
    expect(Object.values(await filesOf(name)).join("\n")).not.toContain("encounter");
    await next(build);

    // Where they stand: free cells to begin with, and the troll by a click
    const map = build.getByRole("img", { name: "Map of Square Pit" });
    await expect(map).toBeVisible();
    await expect(map.locator(".en-point")).toHaveCount(3);
    // The troll, added after the goblins, stands beside them, not at the
    // first free cell of the map (a new GM's play-test found them all on
    // the party's squares)
    const at = async (who) => (await build.getByRole("button", { name: new RegExp(`^Remove the ${who} at `) }).allTextContents())
      .map((text) => text.match(/(\d+), (\d+)/).slice(1).map(Number));
    const goblins = await at("Goblin");
    const [troll] = await at("Troll");
    expect(goblins.length).toBe(2);
    expect(Math.min(...goblins.map(([x, y]) => Math.max(Math.abs(x - troll[0]), Math.abs(y - troll[1]))))).toBeLessThanOrEqual(2);
    await build.getByRole("button", { name: "Add one Troll on the map" }).click();
    await map.click({ position: await cellAt(map, 9, 6) });
    await expect(map.locator(".en-point")).toHaveCount(4);
    await expect(build.getByRole("button", { name: "Remove the Troll at 9, 6" })).toBeVisible();
    // Facing west, whole degrees clockwise from north (see `facing` in DSL.md)
    await build.getByLabel("Facing of Troll", { exact: true }).selectOption({ label: "West" });
    await next(build);

    // What the GM has
    await build.getByLabel("Read aloud", { exact: true }).fill("The sand shivers.");
    await build.getByLabel("Treasure", { exact: true }).fill("A cracked horn.");
    await next(build);

    // How it starts: on entering the far side
    await build.getByRole("radio", { name: "When someone enters an area" }).check();
    await expect(build.getByLabel("Area", { exact: true }).locator("option:checked")).toHaveText("The far side");
    await next(build);

    // Done: said in words, then shown as it will be written, folded, and
    // still not written (a review found this step the text alone)
    await expect(build.locator(".en-words")).toHaveText("Pit ambush, at Square Pit, with Goblin × 2, Troll × 2. It starts when someone enters The far side. The GM has words to read aloud and treasure for it.");
    await expect(build.locator(".en-text")).not.toHaveAttribute("open");
    const preview = build.locator(".en-preview");
    await expect(preview.first()).toContainText('encounter "pit_ambush" {');
    await expect(preview.first()).toContainText('label      = "Pit ambush"');
    await expect(preview.first()).toContainText("place      = entity.pit");
    await expect(preview.first()).toContainText('read_aloud = "The sand shivers."');
    await expect(preview.first()).toContainText('treasure   = "A cracked horn."');
    await expect(preview.last()).toContainText('trigger "pit_ambush_starts" {');
    expect(Object.values(await filesOf(name)).join("\n")).not.toContain("pit_ambush");
    await build.getByRole("button", { name: "Done", exact: true }).click();

    // Said in a GM's words, not the files' and the trigger's key
    await expect(page.getByText("Pit ambush is made, with a trigger on its place's map which starts it.")).toBeVisible();
    await expect(page.getByText(/is written in .*charmrpg/)).toHaveCount(0);
    // The builder opens on it, started as the trigger says
    await expect(build.getByRole("heading", { name: "Pit ambush" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Build Pit ambush" })).toBeVisible();
    await expect(build.locator(".en-started")).toContainText("When someone enters The far side (Pit ambush starts, on Square Pit).");
    await expect(build.getByLabel("Read aloud", { exact: true })).toHaveValue("The sand shivers.");
    await expect(build.locator(".en-creatures > li")).toHaveCount(2);
    await kept(page);
    // On a wide screen, its map and how hard it is beside what it is and
    // who, not 2,000 pixels further down
    const was = page.viewportSize();
    await page.setViewportSize({ width: 1920, height: 1080 });
    const fields = await build.locator(".en-fields").boundingBox();
    const drawn = await build.locator(".en-figure").boundingBox();
    expect(drawn.x).toBeGreaterThan(fields.x + fields.width);
    expect(drawn.y).toBeLessThan(fields.y + 400);
    // Each creature's row stays in its own column, at the widths a GM uses:
    // its Facing, One roll and Remove were under the map's caption at 1920
    for (const size of [{ width: 1366, height: 768 }, { width: 1500, height: 900 }, { width: 1700, height: 900 }, { width: 1920, height: 1080 }, { width: 2560, height: 1440 }]) {
      await page.setViewportSize(size);
      const figure = await build.locator(".en-figure").boundingBox();
      const columns = await build.locator(".en-columns").boundingBox();
      const apart = figure.x > fields.x + fields.width - 1;
      const limit = size.width >= 1500 ? figure.x : columns.x + columns.width;
      for (const cell of await build.locator(".en-creatures > li > *").all()) {
        const box = await cell.boundingBox();
        if (box && box.width > 0) {
          expect(box.x + box.width, `${size.width} wide: ${await cell.innerText()}`).toBeLessThanOrEqual(limit + 1);
        }
      }
      expect(apart || size.width < 1500).toBeTruthy();
      if (process.env.CHARMING_WEB_RESULTS) {
        await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/encounter-rows-${size.width}.png` });
      }
    }
    await page.setViewportSize(was);

    // The block, as a person would have written it, and its trigger on the map
    const files = await filesOf(name);
    expect(files["encounters.charmrpg"]).toContain('encounter "pit_ambush" {');
    expect(files["encounters.charmrpg"]).toMatch(/label\s*= "Pit ambush"\n\s*place\s*= entity\.pit\n\s*read_aloud\s*= "The sand shivers\."\n\s*treasure\s*= "A cracked horn\."/);
    expect(files["encounters.charmrpg"]).toMatch(/creature "goblin" \{\n    definition = definition\.goblin\n    at         = \[point\(\d+, \d+\), point\(\d+, \d+\)\]\n  \}/);
    expect(files["encounters.charmrpg"]).toMatch(/creature "troll" \{\n    definition = definition\.troll\n    at         = \[point\(\d+, \d+\), point\(9, 6\)\]\n    facing     = 270\n  \}/);
    expect(files["scenario.charmrpg"]).toMatch(/trigger "pit_ambush_starts" \{\n    label = "Pit ambush starts"\n    where = region\.far_side\n    on    = "enter"\n\n    effect "start_encounter" \{\n      encounter = encounter\.pit_ambush\n    \}\n  \}/);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await page.getByRole("button", { name: "Encounters", exact: true }).click();

    // Play it starts it: the goblins and the troll are in the order
    await build.getByRole("button", { name: "Play Pit ambush" }).click();
    await expect(page.getByRole("heading", { name: /^Charming · .+-test-1$/ })).toBeVisible();
    await gmTab(gm, "Turns");
    const order = page.locator(".turns-panel ol.order");
    await expect(order).toContainText("Goblin");
    await expect(order).toContainText("Troll");
    // The party is in the fight, Blue, who was Off Map, brought to the map,
    // not left out of it (see Test worlds in PAGE.md)
    await expect(order).toContainText("Red");
    await expect(order).toContainText("Blue");

    // What the map's line says belongs to its world: with the Ruler's hint on
    // it, Play again makes another, and the line is empty in it, not left
    // from the first (as "Temple guards, 5 feet from Brannoc" was)
    await gmTab(gm, "Map");
    await page.getByRole("button", { name: "Ruler", exact: true }).click();
    await expect(page.locator(".map-status")).not.toHaveText("");
    await page.getByRole("button", { name: "Back to the design" }).click();
    await page.getByRole("button", { name: /^Play again/ }).click();
    await expect(page.getByRole("heading", { name: /^Charming · .+-test-\d+$/ })).toBeVisible();
    await expect(page.locator(".map-status")).toHaveText("");

    await removed(name);
  });

  test("an encounter is made from the blocks' new block line, and left to the GM", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");
    await page.getByLabel("Kind of a new block").selectOption("encounter");
    await page.getByLabel("Name of a new block").fill("night_watch");
    await page.getByRole("button", { name: "Add the block" }).click();

    // The wizard opens in the Encounters tab, with the name, and writes nothing
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await expect(build.getByRole("heading", { name: "Night watch" })).toBeVisible();
    await expect(build.getByLabel("What it is", { exact: true })).toHaveValue("Night watch");
    expect(Object.values(await filesOf(name)).join("\n")).not.toContain("night_watch");

    // Any step by its button: a goblin, then straight to Done
    await build.getByRole("button", { name: "Step 3: Who" }).click();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(build.locator(".en-creatures > li")).toHaveCount(1);
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await expect(build.locator(".en-preview")).toHaveCount(1);
    await build.getByRole("button", { name: "Done", exact: true }).click();

    await expect(build.locator(".en-started")).toContainText("By the GM alone");
    await kept(page);
    const files = await filesOf(name);
    expect(files["encounters.charmrpg"]).toContain('encounter "night_watch" {');
    expect(files["encounters.charmrpg"]).toContain("place = entity.pit");
    expect(files["scenario.charmrpg"]).not.toContain("night_watch");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    await removed(name);
  });

  test("an area to start on is marked on the wizard's own map, and written with the encounter", async () => {
    // A play-test's GM found only the area the trap had, left for Draw the
    // maps, and the half-made encounter was thrown away
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Gate fight");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await next(build);
    await next(build);
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await next(build);
    await next(build);
    await next(build);
    await build.getByRole("radio", { name: "When someone enters an area" }).check();
    await build.getByLabel("Area", { exact: true }).selectOption({ label: "A new area, marked on the map" });
    await build.getByLabel("Name of the area", { exact: true }).fill("The gate yard");
    // Without cells, Done says to mark them, and writes nothing
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".en-view .said")).toContainText("Mark the area's cells");
    expect((await filesOf(name))["encounters.charmrpg"]).toBeUndefined();
    await build.getByRole("button", { name: "Step 6: How it starts" }).click();

    // Three cells clicked, the middle one again off
    const map = build.getByRole("img", { name: "Map of Square Pit, to mark the area on" });
    const box = await map.boundingBox();
    const click = async (column, row) => {
      const at = await cellAt(map, column, row);
      await page.mouse.click(box.x + at.x, box.y + at.y);
    };
    await click(2, 2);
    await click(3, 2);
    await click(4, 2);
    await click(3, 2);
    await expect(build.locator(".en-figure .rc-picked")).toHaveCount(2);
    await expect(build).toContainText("2 marked");
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await expect(build.locator(".en-words")).toContainText("It starts when someone enters The gate yard.");
    expect(Object.values(await filesOf(name)).join("\n")).not.toContain("gate_yard");
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await expect(build.locator(".en-started")).toContainText("When someone enters The gate yard");
    await kept(page);

    const files = await filesOf(name);
    expect(files["scenario.charmrpg"]).toMatch(/region "the_gate_yard" \{\n\s*label\s*= "The gate yard"\n\s*cells\s*= \[point\(2, 2\), point\(4, 2\)\]\n\s*visible = false\n\s*\}/);
    expect(files["scenario.charmrpg"]).toMatch(/trigger "gate_fight_starts" \{\n\s*label\s*= "Gate fight starts"\n\s*where = region\.the_gate_yard/);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    await removed(name);
  });

  test("a creature is named as it is added, and its block is keyed from the name", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");
    await page.getByLabel("Kind of a new block").selectOption("encounter");
    await page.getByLabel("Name of a new block").fill("night_post");
    await page.getByRole("button", { name: "Add the block" }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await build.getByRole("button", { name: "Step 3: Who" }).click();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByLabel("Name them", { exact: true }).fill("The Lookouts");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    // The name is used once: the next creature has the key of what it is
    await expect(build.getByLabel("Name them", { exact: true })).toHaveValue("");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await build.getByLabel("Name them", { exact: true }).fill("Nell");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(build.locator(".en-creatures > li")).toHaveCount(3);
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await kept(page);
    const text = (await filesOf(name))["encounters.charmrpg"];
    expect(text).toContain('creature "the_lookouts" {');
    expect(text).toContain('creature "goblin" {');
    expect(text).toContain('creature "nell" {');
    expect(text).not.toContain("goblin_2");
    // The name is the creature's in play too: a `label`, and none where none was typed
    expect(text).toMatch(/creature "the_lookouts" \{\n\s*label\s*= "The Lookouts"\n\s*definition/);
    expect(text).toMatch(/creature "nell" \{\n\s*label\s*= "Nell"\n\s*definition/);
    expect(text).toMatch(/creature "goblin" \{\n\s*definition/);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await removed(name);
  });

  test("Back, Next and Done stay in sight as a long step scrolls, and a step's name goes to it before it is reached", async () => {
    const name = await design();
    const page = gm.page;
    // A short screen, so the Who step is longer than it
    await page.setViewportSize({ width: 1366, height: 500 });
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Long step");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    // A step not yet reached is gone to by its name
    await build.getByRole("button", { name: "Step 3: Who" }).click();
    await expect(build.getByRole("button", { name: "Step 3: Who" })).toHaveAttribute("aria-current", "step");
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(build.locator(".en-creatures > li")).toHaveCount(1);
    expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBeGreaterThan(500);
    await page.evaluate(() => window.scrollTo(0, 0));
    await expect(build.getByRole("button", { name: "Next", exact: true })).toBeInViewport();
    await expect(build.getByRole("button", { name: "Back", exact: true })).toBeInViewport();
    await build.getByRole("button", { name: "Next", exact: true }).click();
    await expect(build.getByRole("button", { name: "Step 4: Where they stand" })).toHaveAttribute("aria-current", "step");
    await removed(name);
  });

  test("a trigger with no label, made before the page labelled them, is named by its encounter, not its key", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Ovin's sermon");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await build.getByRole("button", { name: "Step 3: Who" }).click();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await build.getByRole("button", { name: "Step 6: How it starts" }).click();
    await build.getByRole("radio", { name: "When someone enters an area" }).check();
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await expect(build.locator(".en-started")).toContainText("(Ovin's sermon starts, on Square Pit)");
    // The trigger as it was written then: its key from the name's apostrophe, no label
    const made = await found(name);
    const got = (await api(gm, "GET", `/designs/${made.id}`)).body;
    const text = got.files["scenario.charmrpg"];
    expect(text).toContain('label = "Ovin\'s sermon starts"');
    const old = text.replace(/ *label = "Ovin's sermon starts"\n/, "");
    expect(old).not.toContain("Ovin's sermon starts");
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/scenario.charmrpg`, { text: old, revision: got.revision });
    expect(saved.status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByRole("button", { name: "Build Ovin's sermon" }).click();
    await expect(build.locator(".en-started")).toContainText("(Ovin's sermon starts, on Square Pit)");
    await expect(build.locator(".en-started")).not.toContainText("Ovin s sermon");
    await removed(name);
  });

  test("a wizard left part way writes nothing", async () => {
    const name = await design();
    const page = gm.page;
    const before = (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Abandoned");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await next(build);
    await next(build);
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(build.locator(".en-creatures > li")).toHaveCount(1);

    // Cancel leaves it
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await build.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(build).toContainText("Choose an encounter to build, or make a new one.");
    await expect(page.getByRole("region", { name: "Encounters" })).toContainText("None yet.");

    // A second left by going to the files: the design is as it was
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Also abandoned");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    await next(build);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    // Held for a while: nothing is saved by going to Files
    await page.waitForTimeout(1000);
    const after = (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body;
    expect(after.files).toEqual(before.files);
    expect(after.revision).toBe(before.revision);

    // Done with no creature is refused, and writes nothing
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".en-view .said")).toContainText("Add at least one creature");
    expect((await filesOf(name))["encounters.charmrpg"]).toBeUndefined();

    await removed(name);
  });

  test("an encounter is started when someone sees one of its creatures, where the place has fog of sight", async () => {
    // A new GM's play-test of a fifth edition scenario found no "when the party is seen";
    // the language's `on = "sees"` needs fog of sight and a creature
    // already in the scenario to be seen
    await firstScreen(gm);
    const page = gm.page;
    const name = `Seen ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Dark Hex" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Lookout");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await build.getByRole("button", { name: "Step 3: Who" }).click();
    await build.getByRole("button", { name: "Add Ogre" }).click();
    await build.getByRole("button", { name: "Step 6: How it starts" }).click();
    // The GM alone says that, started in a fight, they join it
    await expect(build).toContainText("Started in a fight, they join it");
    await build.getByRole("radio", { name: "When someone sees them" }).check();
    await expect(build.getByLabel("Who is seen", { exact: true }).locator("option:checked")).toHaveText("Ogre");
    await build.getByRole("button", { name: "Step 7: Done" }).click();
    await expect(build.locator(".en-words")).toContainText("It starts when someone sees Ogre.");
    await expect(build.locator(".en-preview").last()).toContainText('on     = "sees"');
    await expect(build.locator(".en-preview").last()).toContainText("target = entity.ogre");
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await expect(build.getByRole("heading", { name: "Lookout" })).toBeVisible();
    await kept(page);
    // The trigger is a second file's change, kept after the encounter's
    await expect.poll(async () => (await filesOf(name))["scenario.charmrpg"]).toContain("lookout_starts");
    const files = await filesOf(name);
    expect(files["scenario.charmrpg"]).toMatch(/trigger "lookout_starts" \{\n\s*label\s*= "Lookout starts"\n\s*on\s*= "sees"\n\s*target\s*= entity\.ogre/);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await removed(name);
  });
  // Add an empty one writes a bare block, which the design holds with no
  // error (an encounter with nobody starts nothing, and `charming-rpg check`
  // warns of it), so the builder reads it, and Add creatures offers the
  // scenario's monsters (see The Encounters tab in PAGE.md)
  test("an empty encounter leaves the design valid, and creatures are added to it", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Bare hall");
    await page.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await expect(build.getByRole("heading", { name: "Bare hall" })).toBeVisible();
    await kept(page);
    await expect.poll(async () => Object.values(await filesOf(name)).join("\n")).toContain('encounter "bare_hall"');
    // The builder reads it: Add creatures offers the scenario's monsters
    await build.getByRole("button", { name: "Builder", exact: true }).click();
    await expect(build.getByRole("heading", { name: "Add creatures" })).toBeVisible();
    await expect(build.getByRole("button", { name: "Add Goblin" })).toBeVisible();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(build.locator(".en-creatures > li")).toHaveCount(1);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await removed(name);
  });
});
