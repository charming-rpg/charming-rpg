// The scenario guide (see The scenario guide in docs/page/gm-screen.md): offered on New
// design, it takes a design a step at a time, from where its files say it
// is, each step with the workshop's own parts: the Party, the game's
// recipes, a place added with its map, the Encounters and the Endings.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, showText, signedIn } = require("./helpers");

test.describe("the scenario guide", () => {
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

  /** A new design on Duel, from `from` if given, with `then` chosen. */
  const design = async (from, then = "Guide me, a step at a time") => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Guided ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    if (from) {
      await workshop.getByLabel("Start from").selectOption({ label: from });
    }
    await expect(workshop.getByLabel("Guide me, a step at a time")).toBeChecked();
    // Each radio beside its words, as wide as itself (a UI review found
    // them stretched to the label's width, the circle above the words)
    for (const label of ["Guide me, a step at a time", "Show me everything"]) {
      const radio = await workshop.getByLabel(label).boundingBox();
      const words = await workshop.locator("label", { hasText: label }).boundingBox();
      expect(radio.width).toBeLessThan(30);
      expect(Math.abs(radio.y + radio.height / 2 - (words.y + words.height / 2))).toBeLessThan(6);
    }
    await workshop.getByLabel(then).check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  const kept = (page) => expect(page.locator(".workshop .kept")).toHaveText(/^Saved/);
  const found = async (name) => (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
  const filesOf = async (name) => (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.files;
  const removed = async (name) => {
    expect((await api(gm, "DELETE", `/designs/${(await found(name)).id}`)).status).toBe(200);
  };

  test("Places and maps is a tab of the workshop, listing the design's places, with Add a place in it", async () => {
    const name = await design(null, "Show me everything");
    const page = gm.page;
    // Among the design's parts, not the header's buttons, named for how a map is added
    await expect(page.locator(".ws-header").getByRole("button", { name: "Add a place…" })).toHaveCount(0);
    const tabs = page.locator(".ws-tabs");
    await expect(tabs.getByRole("button", { name: "Places and maps" })).toBeVisible();
    await tabs.getByRole("button", { name: "Places and maps" }).click();
    const view = page.locator(".pl-view");
    await expect(view.getByRole("heading", { name: "Places and maps" })).toBeVisible();
    await expect(view).toContainText("It has no place yet");
    // Where a map's triggers are made is said, beside the way there
    await expect(view.locator(".pl-triggers")).toContainText("triggers");
    await expect(view.locator(".pl-triggers")).toContainText("Triggers tool");
    await expect(view.getByRole("button", { name: "Draw the maps" })).toBeVisible();
    await view.getByLabel("Name").fill("The Cellar");
    await view.getByLabel("What is seen there").fill("Damp, and dark.");
    await view.getByRole("button", { name: "Add a place" }).click();
    const item = view.getByRole("listitem").filter({ hasText: "The Cellar" });
    await expect(item).toContainText("Square, 20 by 15, 5 to a cell");
    await expect(item).toContainText("Damp, and dark.");
    // Its map's picture beside it, as wide as the map is to its height,
    // which opens it in the map tools
    const picture = item.getByRole("img", { name: /^Map of The Cellar/ });
    await expect(picture).toBeVisible();
    const ratio = await picture.evaluate((canvas) => canvas.width / canvas.height);
    expect(ratio).toBeCloseTo(20 / 15, 1);
    await expect(item.getByRole("button", { name: "Open in the map tools" })).toBeVisible();
    const words = await item.locator(".pl-place").boundingBox();
    const drawn = await picture.boundingBox();
    expect(drawn.x).toBeGreaterThan(words.x + words.width - 1);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/places-pictured.png` });
    await kept(page);
    expect((await filesOf(name))["scenario.charmrpg"]).toContain('map "the_cellar" {');
    // The guide's own step still adds one, by the same form
    await page.getByRole("button", { name: "Guide me" }).click();
    await page.getByRole("navigation", { name: "Steps" }).getByRole("button", { name: /The places/ }).click();
    const step = page.getByRole("region", { name: "Step", exact: true });
    await expect(step.getByRole("row").filter({ hasText: "The Cellar" })).toBeVisible();
    // Each place made is a row of a table: its picture, name and what is
    // seen there, the picture the tab's, one for each place with a map
    const row = step.getByRole("row").filter({ hasText: "The Cellar" });
    await expect(step.getByRole("columnheader")).toHaveText(["Map", "Place", "Seen there"]);
    await expect(row.getByRole("img", { name: /^Map of The Cellar/ })).toBeVisible();
    await expect(row.getByRole("button", { name: "Open The Cellar in the blocks" })).toBeVisible();
    await expect(row).toContainText("Damp, and dark.");
    // On a phone each row is a block, and the step does not scroll sideways
    await page.setViewportSize({ width: 390, height: 800 });
    await expect(row.getByRole("img", { name: /^Map of The Cellar/ })).toBeVisible();
    expect(await page.evaluate(() => [...document.querySelectorAll(".gd-table, .gd-table *")].filter((e) => e.getBoundingClientRect().right > window.innerWidth + 1 && e.offsetParent).slice(0, 5).map((e) => `${e.tagName}.${e.className}`))).toEqual([]);
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/guide-places-table-phone.png` });
    await page.setViewportSize({ width: 1440, height: 900 });
    // What the design has comes above the ways to add more
    const soFar = await step.locator(".gd-items").boundingBox();
    const adding = await step.locator(".gd-part").boundingBox();
    expect(soFar.y).toBeLessThan(adding.y);
    // What it has so far are links to the text, so they look so, not like
    // buttons which seem to do nothing, and the scale says what it counts in
    const link = step.getByRole("button", { name: "Open The Cellar in the blocks" });
    expect(await link.evaluate((b) => getComputedStyle(b).textDecorationLine)).toBe("underline");
    expect(await link.evaluate((b) => getComputedStyle(b).borderTopWidth)).toBe("0px");
    await expect(step.getByLabel("Scale, feet per cell")).toBeVisible();
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/guide-places-so-far.png` });
    // Each opens in the blocks, as it says, though the Files tab showed the text
    await page.getByRole("navigation", { name: "Steps" }).getByRole("button", { name: "Show me everything" }).click();
    await page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true }).click();
    await page.getByLabel("View").selectOption("text");
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    await view.getByRole("button", { name: "Open The Cellar in the blocks" }).click();
    await expect(page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByLabel("View")).toHaveValue("blocks-maps");
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("the_cellar");
    await removed(name);
  });

  test("Add a place puts it on another map, as a site there leading to it, and one undo takes both back", async () => {
    const name = await design("A copy of Duel Traps", "Show me everything");
    const page = gm.page;
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    const view = page.locator(".pl-view");
    await view.getByLabel("Name").fill("Old well");
    await view.getByLabel("On the map of").selectOption({ label: "Trap Pit" });
    await expect(view.getByRole("img", { name: /^Map of Trap Pit, for Where on it/ })).toBeVisible();
    // Not without where it is
    await view.getByRole("button", { name: "Add a place" }).click();
    await expect(view.locator(".said.error")).toContainText("Say where on Trap Pit it is");
    await view.getByLabel("Where on it, typed").fill("3, 6");
    await view.getByRole("button", { name: "Add a place" }).click();
    // Listed under the pit, leading to the well
    const pit = view.getByRole("listitem").filter({ hasText: "Trap Pit" }).first();
    await expect(pit.getByRole("list", { name: "Sites on Trap Pit" })).toContainText("Old well, at 3, 6");
    await kept(page);
    const written = (await filesOf(name))["scenario.charmrpg"];
    expect(written).toContain('map "old_well" {');
    expect(written).toMatch(/site "old_well" \{\s+at = point\(3, 6\)\s+to = entity\.old_well\s+\}/);
    await page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    // One undo takes the place and its site back together
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await kept(page);
    const undone = (await filesOf(name))["scenario.charmrpg"];
    expect(undone).not.toContain("old_well");
    await removed(name);
  });

  test("the guide says what it is opening while it loads, and why if it cannot", async ({ browser }) => {
    const name = await design(null, "Show me everything");
    const id = (await found(name)).id;
    // Its own window model, as its requests are held back (see signedIn)
    const view = await signedIn(browser, "gm", { model: "window" });
    const page = view.page;
    await page.goto(`/#design/${encodeURIComponent(id)}/files`);
    await page.reload();
    await page.route(`**/api/v1/designs/${id}/guide`, async (route) => {
      await new Promise((done) => setTimeout(done, 1500));
      await route.continue();
    });
    await page.getByRole("button", { name: "Guide me" }).click();
    const opening = page.locator(".gd-opening");
    await expect(opening).toContainText(`Opening the guide for ${name}`);
    await expect(opening).toHaveAttribute("aria-busy", "true");
    await expect(page.getByRole("region", { name: "Step", exact: true })).toBeVisible();
    await expect(opening).toHaveCount(0);
    await page.unroute(`**/api/v1/designs/${id}/guide`);
    // Reloaded, and the guide refused
    await page.route(`**/api/v1/designs/${id}/guide`, (route) => route.fulfill({ status: 500, contentType: "application/json", body: JSON.stringify({ error: "the guide is not to be had" }) }));
    await page.goto(`/#design/${encodeURIComponent(id)}/files`);
    await page.reload();
    await page.getByRole("button", { name: "Guide me" }).click();
    await expect(page.locator(".gd-opening")).toContainText(`The guide for ${name} could not be opened`);
    await expect(page.locator(".gd-opening")).not.toHaveAttribute("aria-busy", "true");
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/guide-cannot-open.png` });
    await view.context.close();
    await removed(name);
  });

  test("a design made by hand is taken up where its files say, and finished a step at a time", async () => {
    const name = await design("A copy of Duel Traps");
    const page = gm.page;
    const steps = page.getByRole("navigation", { name: "Steps" });
    const step = page.getByRole("region", { name: "Step", exact: true });

    // Duel Traps has its party, cast, places, challenges and fights; it
    // says nothing of what is going on, nor how it ends
    await expect(step.getByRole("heading", { name: "2 The situation" })).toBeVisible();
    await expect(steps.getByRole("button", { name: "Step 1: The table, done" })).toBeVisible();
    await expect(steps.getByRole("button", { name: "Step 2: The situation", exact: true })).toHaveAttribute("aria-current", "step");
    await expect(steps.getByRole("button", { name: "Step 7: The ending", exact: true })).toBeVisible();
    await expect(step.getByRole("button", { name: "Skip" })).toBeVisible();

    // What is going on, kept as the scenario's description
    await step.getByLabel("What is going on").fill("Two fighters, a pit, and a trap nobody has found.");
    await expect(step.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
    await expect(steps.getByRole("button", { name: "Step 2: The situation, done" })).toBeVisible();
    await kept(page);
    expect((await filesOf(name))["scenario.charmrpg"]).toContain('description        = "Two fighters, a pit, and a trap nobody has found."');
    // Kept, Keep it is plain and Next the one filled button (a review
    // found both filled)
    await expect(step.getByRole("button", { name: "Save it" })).toHaveCount(0);
    await expect(step.getByRole("button", { name: "Next" })).toHaveClass(/main/);

    // The places: one added, with its map. They come before the cast, as
    // whoever is met stands somewhere (a review found the cast's recipe
    // asking for a place the guide had not come to yet). Next pressed from
    // the keyboard leaves focus on the step, not the page (a review found
    // it dropped)
    await step.getByRole("button", { name: "Next" }).focus();
    await page.keyboard.press("Enter");
    await expect(step.getByRole("heading", { name: "3 The places" })).toBeFocused();
    await expect(step.getByRole("row").filter({ hasText: "Trap Pit" })).toBeVisible();
    await step.getByLabel("Name").fill("The Yard");
    await step.getByLabel("What is seen there").fill("Mud, and a gate.");
    await step.getByLabel("Columns").fill("10");
    await step.getByLabel("Rows").fill("8");
    // Duel's creatures have senses, so the place hides what they cannot
    // see unless the GM says otherwise (a play-test found every room, and
    // the hostage in one, shown before a step was taken)
    const fog = step.getByLabel("Hide what the party cannot see");
    await expect(fog).toBeChecked();
    await step.getByRole("button", { name: "Add a place" }).click();
    await expect(step.getByRole("row").filter({ hasText: "The Yard" })).toBeVisible();
    // Said by its name, in the toast, which does not move the step (a
    // review found "Added ." above it, the name read once it was cleared)
    await expect(page.locator(".workshop > .said")).toHaveText("Added The Yard.");
    await expect(page.locator(".gd-view > .said")).toBeEmpty();
    await kept(page);
    const files = await filesOf(name);
    expect(files["scenario.charmrpg"]).toContain('map "the_yard" {\n  type        = place\n  name        = "The Yard"\n  description = "Mud, and a gate."\n  grid        = "square"\n  columns     = 10\n  rows        = 8\n  scale       = 5\n  fog         = "sight"\n}');
    // Not hiding it is a choice, and writes no fog; no map has none to hide
    await step.getByLabel("Name").fill("The Shed");
    await step.getByLabel("Hide what the party cannot see").uncheck();
    await step.getByRole("button", { name: "Add a place" }).click();
    await expect(step.getByRole("row").filter({ hasText: "The Shed" })).toBeVisible();
    await kept(page);
    const shed = (await filesOf(name))["scenario.charmrpg"].match(/map "the_shed" \{[^}]*\}/)[0];
    expect(shed).not.toContain("fog");
    // A hex map asks which way its hexes lie, so it loads (a play-tester
    // skipping a step met "a hex map needs `orientation`")
    await expect(step.getByLabel("Hexes")).toBeHidden();
    await step.getByLabel("Name").fill("The Marsh");
    await step.getByLabel(/^MapSquare/).selectOption("hex");
    await expect(step.getByLabel("Hexes")).toHaveValue("flat");
    await step.getByLabel("Hexes").selectOption("pointy");
    await step.getByRole("button", { name: "Add a place" }).click();
    await expect(step.getByRole("row").filter({ hasText: "The Marsh" })).toBeVisible();
    await kept(page);
    const marsh = (await filesOf(name))["scenario.charmrpg"].match(/map "the_marsh" \{[^}]*\}/)[0];
    expect(marsh).toMatch(/grid\s+= "hex"/);
    expect(marsh).toMatch(/orientation\s+= "pointy"/);
    await step.getByLabel(/^MapSquare/).selectOption("none");
    await expect(step.getByLabel("Hide what the party cannot see")).toBeHidden();

    // The cast: the game's recipe for someone to meet
    await step.getByRole("button", { name: "Next" }).click();
    await expect(step.getByRole("heading", { name: "4 The cast" })).toBeVisible();
    await step.getByRole("button", { name: "Add Someone to meet" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Their name").fill("Grub");
    await dialog.getByLabel("Who they are").selectOption({ label: "Goblin" });
    await dialog.getByLabel("Where they stand, typed").fill("3, 4");
    await dialog.getByLabel("What the GM should know of them").fill("Grub knows the way out.");
    await expect(dialog.getByRole("region", { name: "What it makes" })).toContainText('entity "grub"');
    // In words, "an entity" (a review found "a entity")
    await expect(dialog.getByRole("region", { name: "What it makes" })).toContainText("It writes an entity, a trigger");
    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    // The cast made so far is a table: each one's name, kind and what they
    // are there for, the GM's note the recipe wrote
    await expect(step.getByRole("columnheader")).toHaveText(["Name", "Kind", "There for"]);
    const grub = step.getByRole("row").filter({ hasText: "Grub" });
    await expect(grub.getByRole("button", { name: "Open Grub in the blocks" })).toBeVisible();
    await expect(grub).toContainText("Goblin");
    await expect(grub).toContainText("Grub knows the way out.");
    // Said in a GM's words, not the program's
    await expect(step.locator(".gd-items")).toContainText("(press one to see it and change it)");
    await expect(step.locator(".gd-items")).not.toContainText("blocks)");

    // The challenges offer the game's recipes; the fights, the Encounters
    await step.getByRole("button", { name: "Next" }).click();
    await expect(step.getByRole("button", { name: "Add A trap" })).toBeVisible();
    await expect(step.getByRole("button", { name: "Add A way on" })).toBeVisible();
    await step.getByRole("button", { name: "Next" }).click();
    await expect(step.getByRole("heading", { name: "6 The fights" })).toBeVisible();
    await expect(step.getByLabel("Name of a new encounter", { exact: true })).toBeVisible();
    // The encounter wizard's steps alone while it is open, the guide's put
    // away (a review found two lists of steps and two Backs)
    await step.getByLabel("Name of a new encounter", { exact: true }).fill("Pit fight");
    await step.getByRole("button", { name: "New encounter" }).click();
    await expect(step.getByRole("button", { name: "Step 1: What it is" })).toBeVisible();
    await expect(steps).toBeHidden();
    await expect(step.locator(".gd-moves")).toBeHidden();
    await expect(step).toContainText("The guide goes on once the new encounter is Done, or cancelled.");
    await step.getByRole("button", { name: "Cancel" }).click();
    await expect(steps).toBeVisible();
    await expect(step.locator(".gd-moves")).toBeVisible();

    // The ending, with the Endings tab's own list
    await step.getByRole("button", { name: "Next" }).click();
    await expect(step.getByRole("heading", { name: "7 The ending" })).toBeVisible();
    await expect(step.getByRole("region", { name: "Endings", exact: true })).toBeVisible();

    // Test it is not ticked before it is reached, though the check is clean
    // and everything before it done
    await expect(steps.getByRole("button", { name: "Step 8: Test it", exact: true })).toBeVisible();
    await expect(steps.getByRole("button", { name: "Step 8: Test it, done" })).toHaveCount(0);
    // Test it: the check, in words, with Play it
    await steps.getByRole("button", { name: "Step 8: Test it", exact: true }).click();
    await expect(step.getByText("It has no errors: it can be played.")).toBeVisible();
    // Reached, it is ticked, and stays so
    await expect(steps.getByRole("button", { name: "Step 8: Test it, done" })).toBeVisible();
    // The tick of a step done is the colour "Saved" is, and the step's words
    // are not
    const tick = steps.locator(".gd-tick", { hasText: "✓" }).first();
    await expect(tick).toBeVisible();
    const info = await page.evaluate(() => {
      const probe = document.body.appendChild(document.createElement("span"));
      probe.style.color = "var(--info)";
      const c = getComputedStyle(probe).color;
      probe.remove();
      return c;
    });
    await expect(tick).toHaveCSS("color", info);
    await expect(tick.locator("xpath=ancestor::button")).not.toHaveCSS("color", info);
    await expect(step.getByText("It has no errors: it can be played.")).toBeVisible();
    await expect(step.getByRole("button", { name: "Play it" })).toBeVisible();
    await expect(step).toContainText("Wind the clock");

    // Show me everything leaves the guide for the workshop, whose tabs
    // have what the guide borrowed; Guide me takes it up again where the
    // files say, at its ending
    await steps.getByRole("button", { name: "Show me everything" }).click();
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    await expect(page.getByRole("region", { name: "Endings", exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Guide me", exact: true }).click();
    await expect(step.getByRole("heading", { name: "7 The ending" })).toBeVisible();

    await removed(name);
  });

  test("a blank design starts at the table, and Show me everything opens the workshop as it is", async () => {
    let name = await design(null);
    const page = gm.page;
    const step = page.getByRole("region", { name: "Step", exact: true });
    await expect(step.getByRole("heading", { name: "1 The table" })).toBeVisible();
    await expect(step.getByText("Who will play?")).toBeVisible();
    // A design just made has no one to play it: said in words, Make a
    // character the filled button, Skip plain (a review found Skip filled,
    // and only "the design has errors" said)
    await expect(step).toContainText("No characters yet. Make a character, and they are the design's first player");
    await expect(step.getByRole("button", { name: "Make a character" })).toHaveClass(/main/);
    await expect(step.getByRole("button", { name: "Skip" })).not.toHaveClass(/main/);
    // A step passed by is marked skipped till it is done (a review found
    // nothing to tell it from one not come to)
    const steps = page.getByRole("navigation", { name: "Steps" });
    await step.getByRole("button", { name: "Skip" }).click();
    await step.getByRole("button", { name: "Skip" }).click();
    await step.getByRole("button", { name: "Skip" }).click();
    await expect(steps.getByRole("button", { name: "Step 1: The table, skipped" })).toBeVisible();
    await expect(steps.getByRole("button", { name: "Step 3: The places, skipped" })).toBeVisible();
    await expect(steps.getByRole("button", { name: "Step 5: The challenges", exact: true })).toBeVisible();
    // Its recipes work before its party; one put on a map says, before it
    // asks anything, that it needs a place with a map first, so nothing
    // typed is lost
    await expect(step.getByRole("heading", { name: "4 The cast" })).toBeVisible();
    await step.getByRole("button", { name: "Add Someone to meet" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Someone to meet is put on a map, and the scenario has no place with a map yet.");
    await expect(dialog.getByLabel("Their name")).toHaveCount(0);
    // And offers the way to one, the guide's own form, not words alone
    await dialog.getByRole("button", { name: "Add a place…" }).click();
    await expect(dialog).toBeHidden();
    await expect(page.locator(".pl-view").getByRole("heading", { name: "Places and maps" })).toBeVisible();
    await expect(page.locator(".pl-view").getByLabel("Name")).toBeFocused();
    await page.getByRole("button", { name: "Guide me" }).click();
    // Test it: no one to play it said as Check says it, not in the
    // loader's words, with the step which puts it right (a review found
    // "needs `player` or `players`", and only Show me, to the text); Play
    // it not to be pressed
    await steps.getByRole("button", { name: "Step 8: Test it", exact: true }).click();
    await expect(step).toContainText("No characters yet: it can be played once the design has someone to play.");
    await expect(step).not.toContainText("`player`");
    await expect(step.getByRole("button", { name: "Play it" })).toBeDisabled();
    await expect(step.locator(".gd-why")).toHaveCount(0);
    await step.getByRole("button", { name: "Make a character" }).click();
    await expect(step.getByRole("heading", { name: "1 The table" })).toBeVisible();

    // An encounter's errors elsewhere are a button to them (a review
    // found "see Files" no link)
    await steps.getByRole("button", { name: "Step 6: The fights", exact: true }).click();
    await step.getByLabel("Name of a new encounter", { exact: true }).fill("The Pit");
    await step.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
    await expect(step).toContainText(/errors? elsewhere/);
    await step.getByRole("button", { name: "See them in Files" }).click();
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    // The check says it in words, with its help
    const check = page.getByLabel("Check", { exact: true });
    await expect(check).toContainText("has no characters to play yet");
    await expect(check.getByRole("button", { name: "Make a character in the Party tab" })).toBeVisible();

    // Any other error is listed at Test it, in the error colour, as
    // Check's are (a review found them in the body's)
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    await text.fill((await text.inputValue()).replace(/(system\s*=\s*duel)/, "$1\n  nonsense = 1"));
    await page.getByRole("button", { name: "Check", exact: true }).click();
    await expect(check).toContainText("nonsense");
    await page.getByRole("button", { name: "Guide me", exact: true }).click();
    await steps.getByRole("button", { name: "Step 8: Test it", exact: true }).click();
    const colour = (n) => n.evaluate((e) => getComputedStyle(e).color);
    const error = await page.evaluate(() => {
      const probe = document.body.appendChild(document.createElement("span"));
      probe.style.color = "var(--error)";
      const c = getComputedStyle(probe).color;
      probe.remove();
      return c;
    });
    await expect(step.locator(".gd-problems li").first()).toBeVisible();
    expect(await colour(step.locator(".gd-problems li").first())).toBe(error);
    await removed(name);

    name = await design(null, "Show me everything");
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByRole("region", { name: "Step", exact: true })).toHaveCount(0);
    await removed(name);
  });

  test("a character made from step 1 comes back to the guide's step 1, naming the character", async () => {
    const name = await design(null);
    const page = gm.page;
    const step = page.getByRole("region", { name: "Step", exact: true });
    await step.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Vale");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Trick");
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.getByRole("button", { name: "Put in the design" }).click();
    // Not the Party tab: the guide, at its first step, and the character by name
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(step.getByRole("heading", { name: "1 The table" })).toBeVisible();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    await expect(page.getByText("as `vale`")).toHaveCount(0);
    await removed(name);
  });

  test("what is going on is kept as they stop typing, and by leaving the step, with nothing pressed", async () => {
    const name = await design(null);
    const page = gm.page;
    const steps = page.getByRole("navigation", { name: "Steps" });
    const step = page.getByRole("region", { name: "Step", exact: true });
    await steps.getByRole("button", { name: "Step 2: The situation", exact: true }).click();
    await expect(step.getByRole("button", { name: "Save it" })).toHaveCount(0);
    // Left at once by Next, without a pause or a press
    await step.getByLabel("What is going on").fill("A mill, and a miller who is not what he seems.");
    // While it is kept the way on says Next, never Skip, for a step which has
    // an answer, and the step is not marked skipped
    await expect(step.getByRole("button", { name: "Next" })).toBeVisible();
    await expect(step.getByRole("button", { name: "Skip" })).toHaveCount(0);
    await step.getByRole("button", { name: "Next" }).click();
    await expect(step.getByRole("heading", { name: "3 The places" })).toBeVisible();
    await expect(steps.getByRole("button", { name: /^Step 2: The situation, skipped/ })).toHaveCount(0);
    await expect.poll(async () => (await filesOf(name))["scenario.charmrpg"]).toContain('"A mill, and a miller who is not what he seems."');
    // Come back to it, and after a reload
    await steps.getByRole("button", { name: /^Step 2: The situation/ }).click();
    await expect(step.getByLabel("What is going on")).toHaveValue("A mill, and a miller who is not what he seems.");
    await page.reload();
    await steps.getByRole("button", { name: /^Step 2: The situation/ }).click();
    await expect(step.getByLabel("What is going on")).toHaveValue("A mill, and a miller who is not what he seems.");
    // Left by another step in the same way, a change kept as well
    await step.getByLabel("What is going on").fill("A mill, and a miller who is not what he seems. A flood is due.");
    await steps.getByRole("button", { name: "Step 7: The ending", exact: true }).click();
    await expect.poll(async () => (await filesOf(name))["scenario.charmrpg"]).toContain("A flood is due.");
    await removed(name);
  });

  /** Records, as the page loads and draws, whether the Files tab's blocks
   * are ever shown, in session storage (a reload keeps it). */
  const watchBlocks = async (page) => {
    await page.context().addInitScript(() => {
      const look = () => {
        if (sessionStorage.getItem("watch-blocks") !== "1") {
          return;
        }
        const layout = document.querySelector(".ws-layout");
        if (layout && !layout.hidden && layout.getClientRects().length > 0) {
          sessionStorage.setItem("blocks-seen", "1");
        }
      };
      new MutationObserver(look).observe(document, { subtree: true, childList: true, attributes: true });
      document.addEventListener("DOMContentLoaded", look);
    });
  };
  const watching = (page, on) => page.evaluate((on) => {
    sessionStorage.setItem("watch-blocks", on ? "1" : "0");
    sessionStorage.removeItem("blocks-seen");
  }, on);
  const seen = (page) => page.evaluate(() => sessionStorage.getItem("blocks-seen") === "1");

  test("the files' blocks are never drawn on the way back from the character maker, nor behind the guide as it opens", async () => {
    const name = await design(null);
    const page = gm.page;
    await watchBlocks(page);
    const step = page.getByRole("region", { name: "Step", exact: true });
    await page.reload();
    await expect(step.getByRole("heading", { name: "1 The table" })).toBeVisible();
    // Opened on the guide, from the address
    await watching(page, true);
    await page.reload();
    await expect(step.getByRole("heading", { name: "1 The table" })).toBeVisible();
    await expect(page.locator(".ws-layout")).toBeHidden();
    expect(await seen(page)).toBe(false);
    // And back from the maker
    await step.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Vale");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Trick");
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await watching(page, true);
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    await expect(step.getByRole("heading", { name: "1 The table" })).toBeVisible();
    expect(await seen(page)).toBe(false);
    await watching(page, false);
    await removed(name);
  });

  test("Test it shows the check's warnings, as warnings, and the design can still be played", async () => {
    // A door on a wall which runs under it: the wall blocks it open or shut
    const name = await design("A copy of Duel Dark Square", "Show me everything");
    const page = gm.page;
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    await expect(text).toBeVisible();
    const was = await text.inputValue();
    expect(was).toContain("points = [point(6, 0), point(6, 3)]");
    await text.fill(was.replace("points = [point(6, 0), point(6, 3)]", "points = [point(6, 0), point(6, 8)]"));
    await page.getByRole("button", { name: "Check", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("barrier lies on a wall");
    // Said apart from "No errors.", not under it as if it were part of it
    await expect(page.getByLabel("Check", { exact: true }).locator(".ws-warnings")).toHaveText("1 warning: it can still be played, but it may be worth a look.");
    await page.getByRole("button", { name: "Guide me", exact: true }).click();
    const steps = page.getByRole("navigation", { name: "Steps" });
    const step = page.getByRole("region", { name: "Step", exact: true });
    await steps.getByRole("button", { name: /^Step 8: Test it/ }).click();
    // No errors, and the warning said once, in plain words
    await expect(step.getByText("It has no errors: it can be played.")).toBeVisible();
    await expect(step).toContainText("It has 1 warning: it can still be played, but it may be worth a look.");
    const warning = step.locator(".gd-problems li.warning");
    await expect(warning).toHaveCount(1);
    await expect(warning).toContainText("`entity.gate`'s barrier lies on a wall of `map.cellar` from (6, 3) to (6, 5)");
    await expect(warning).toContainText("Leave a gap in the wall where it stands");
    // Said as a sentence a GM reads: no backticks, the place in words and a
    // link, a key as the name the design gives it, the loader's words behind Details
    const words = warning.locator(".problem-words");
    await expect(words).toContainText("Gate's barrier lies on a wall of");
    expect(await words.textContent()).not.toContain("`");
    await expect(warning.locator(".problem-place")).toHaveText(/^in [^,]+\.charmrpg, line \d+$/);
    await expect(warning.locator("details.problem-raw")).not.toHaveAttribute("open", "");
    await warning.locator("details.problem-raw summary").click();
    await expect(warning.locator("details.problem-raw code")).toContainText("`entity.gate`'s barrier lies on a wall of `map.cellar`");
    // The same warning in the Check panel
    const listed = page.getByLabel("Check", { exact: true }).locator("li.warning");
    await expect(listed.locator(".problem-words")).toContainText("Gate's barrier lies on a wall of");
    expect(await listed.locator(".problem-words").textContent()).not.toContain("`");
    await expect(listed.locator(".problem-place")).toHaveText(/^in [^,]+\.charmrpg, line \d+$/);
    await expect(step.getByRole("button", { name: "Play it" })).toBeEnabled();
    // Not in the error colour
    const colour = (n) => n.evaluate((e) => getComputedStyle(e).color);
    const error = await page.evaluate(() => {
      const probe = document.body.appendChild(document.createElement("span"));
      probe.style.color = "var(--error)";
      const c = getComputedStyle(probe).color;
      probe.remove();
      return c;
    });
    expect(await colour(warning)).not.toBe(error);
    await removed(name);
  });

  test("going to a step puts the focus on its heading, and what is typed in the situation stays as the guide is drawn again", async () => {
    const name = await design(null, "Guide me, a step at a time");
    const page = gm.page;
    const steps = page.getByRole("navigation", { name: "Steps" });
    await steps.getByRole("button", { name: "Step 2: The situation", exact: true }).click();
    const heading = page.locator(".gd-step h2");
    await expect(heading).toBeFocused();
    const words = page.getByLabel("What is going on");
    await words.fill("A mill, and a miller who is not what he seems.");
    await words.press("End");
    // The guide is drawn again when the design is kept, as they stop typing
    await expect(page.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
    await kept(page);
    await expect(words).toHaveValue("A mill, and a miller who is not what he seems.");
    await removed(name);
  });
  test("Test it names the cookbook's recipes as links which open the cookbook at each recipe's heading", async () => {
    const name = await design(null, "Guide me, a step at a time");
    const page = gm.page;
    const steps = page.getByRole("navigation", { name: "Steps" });
    const step = page.getByRole("region", { name: "Step", exact: true });
    await steps.getByRole("button", { name: /^Step 8: Test it/ }).click();
    const recipes = step.locator(".gd-later a");
    await expect(recipes).toHaveText([
      "React to an event",
      "Spring a trap with a trigger",
      "Make something happen when a value crosses a line",
      "Make a creature act each round",
      "Give the GM commands",
      "Leave yourself a reminder",
    ]);
    // Each opens the cookbook in a tab of its own, at its recipe, which the
    // served guide has (a heading renamed would be a link to nothing)
    for (const recipe of await recipes.allTextContents()) {
      const link = step.locator(".gd-later a", { hasText: new RegExp(`^${recipe}$`) });
      await expect(link).toHaveAttribute("target", "_blank");
      const href = await link.getAttribute("href");
      expect(href).toMatch(/^help\/cookbook#[a-z0-9-]+$/);
      const [tab] = await Promise.all([page.waitForEvent("popup"), link.click()]);
      await expect(tab.getByRole("heading", { level: 1, name: "Charming Cookbook" })).toBeVisible();
      await expect(tab.getByRole("heading", { level: 2, name: recipe, exact: true })).toBeVisible();
      expect(tab.url()).toContain(`#${href.split("#")[1]}`);
      await expect(tab.locator(`[id="${href.split("#")[1]}"]`)).toHaveText(recipe);
      await tab.close();
    }
    await removed(name);
  });

});
