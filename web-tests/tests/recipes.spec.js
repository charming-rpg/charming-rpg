// Recipes (see Recipes in the workshop in docs/page/gm-screen.md): a feature of the game's, such as a
// trap, a way on or someone to meet, made from the blocks' new block line by
// answering its questions, its area, point or line picked on a place's map,
// with what it makes shown before Done writes it.
const { expect, test } = require("@playwright/test");
const { api, contrast, firstScreen, showText, signedIn } = require("./helpers");

test.describe("recipes", () => {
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

  /** A design copied from Duel Traps, its scenario open as blocks. */
  const design = async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Recipes ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Traps" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    return name;
  };

  const kept = (page) => expect(page.locator(".workshop .kept")).toHaveText(/^Saved/);
  const found = async (name) => (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
  const filesOf = async (name) => (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.files;
  const removed = async (name) => {
    expect((await api(gm, "DELETE", `/designs/${(await found(name)).id}`)).status).toBe(200);
  };

  /** Where on a drawn map, `columns` cells wide, a cell's middle is. */
  const cellAt = async (map, columns, column, row) => {
    const [left, top, width, height] = (await map.getAttribute("viewBox")).split(" ").map(Number);
    const box = await map.boundingBox();
    const cell = (width + 2 * left) / columns;
    return {
      x: (((column + 0.5) * cell - left) / width) * box.width,
      y: (((row + 0.5) * cell - top) / height) * box.height,
    };
  };

  /** Chooses a recipe on the new block line, with a name. */
  const recipe = async (page, label, typed = "") => {
    await page.getByLabel("Kind of a new block").selectOption({ label: `${label}…` });
    await page.getByLabel("Name of a new block").fill(typed);
    await page.getByRole("button", { name: "Add the block" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: label })).toBeVisible();
    return dialog;
  };

  test("a trap is made on an area painted on the map, shown before it is written, and undone as one", async () => {
    const name = await design();
    const page = gm.page;
    // The blocks' words keep AA on their colour (a review found the Text
    // chip 3.1 to 1, and a trigger's who 1.2 to 1)
    const who = page.getByLabel(/^who of trigger tripwire/);
    await expect(who).toBeVisible();
    expect(await contrast(who)).toBeGreaterThanOrEqual(4.5);
    expect(await contrast(page.locator(".blk-text-link").first())).toBeGreaterThanOrEqual(4.5);
    // So do the ways to add to a block in its mouth, on the canvas (a
    // review found "+ wall" white on cream, 1.1 to 1)
    const adders = page.locator(".blk-mouth .blk-slot.in-block");
    expect(await adders.count()).toBeGreaterThan(0);
    for (const adder of await adders.all()) {
      expect(await contrast(adder)).toBeGreaterThanOrEqual(4.5);
    }
    // And the placeholders, the blocks' and the page's (a review found
    // the blocks' "name" 3.45 to 1, and New file's 4.16)
    const names = page.locator('.blk-socket[placeholder="name"]');
    expect(await names.count()).toBeGreaterThan(0);
    expect(await contrast(names.first(), "::placeholder")).toBeGreaterThanOrEqual(4.5);
    expect(await contrast(page.getByLabel("Path of a new file"), "::placeholder")).toBeGreaterThanOrEqual(4.5);
    // The game's recipes come first on the line, before the language's kinds
    const kinds = page.getByLabel("Kind of a new block");
    await expect(kinds.locator("option").first()).toHaveText("A trap…");
    await expect(kinds).toHaveValue("recipe:trap");

    const dialog = await recipe(page, "A trap", "Spiked pit");
    // Done and Cancel are outside what scrolls, always at the dialog's foot,
    // and cover no question
    const scroll = dialog.locator(".rc-scroll");
    const done = dialog.getByRole("button", { name: "Done" });
    await expect(scroll.getByRole("button", { name: "Done" })).toHaveCount(0);
    const foot = await done.boundingBox();
    const shell = await dialog.boundingBox();
    const questions = await scroll.boundingBox();
    expect(foot.y).toBeGreaterThanOrEqual(questions.y + questions.height - 1);
    expect(shell.y + shell.height - (foot.y + foot.height)).toBeLessThan(40);
    await expect(dialog.getByLabel("What it is")).toHaveValue("Spiked pit");
    // Nothing is shown until the area is given
    const shown = dialog.getByRole("region", { name: "What it makes" });
    await expect(shown).toContainText("Answer Where it is to see what it makes.");

    // Two cells, one clicked and one dragged to from it, on the pit's map
    const map = dialog.getByRole("img", { name: "Map of Trap Pit, for Where it is" });
    const from = await cellAt(map, 12, 6, 3);
    const to = await cellAt(map, 12, 6, 4);
    const box = await map.boundingBox();
    await page.mouse.move(box.x + from.x, box.y + from.y);
    await page.mouse.down();
    await page.mouse.move(box.x + to.x, box.y + to.y, { steps: 4 });
    await page.mouse.up();
    await expect(dialog.getByLabel("Where it is, typed")).toHaveValue("6, 3; 6, 4");
    await dialog.getByLabel("Harm").selectOption("2");

    // What it makes in words first, each answer as given and what it
    // writes where; the blocks folded under it
    await expect(shown).toContainText("Where it is: 2 cells of Trap Pit");
    await expect(shown).toContainText("Harm: 2");
    await expect(shown).toContainText("It writes a region in Trap Pit, a trigger in Trap Pit, in scenario.charmrpg.");
    await expect(shown.locator("details pre").first()).toBeHidden();
    await shown.getByText("The blocks, as they will be written").click();
    // What it makes, as it will be written: its region, and its trigger
    await expect(shown).toContainText('region "spiked_pit"');
    await expect(shown).toContainText("visible = false");
    await expect(shown).toContainText('trigger "spiked_pit"');
    await expect(shown).toContainText("harm = 2");
    await expect(shown).toContainText("in Trap Pit");
    expect((await filesOf(name))["scenario.charmrpg"]).not.toContain("spiked_pit");

    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.getByRole("dialog")).toBeHidden();
    // Said by its name and where it is, in the file it is written in
    await expect(page.locator(".workshop > .said")).toHaveText("A trap made: Spiked pit, in Trap Pit, written in scenario.charmrpg.");
    // Said over the work, at the foot of the screen, never moving it
    expect(await page.locator(".workshop > .said").evaluate((n) => getComputedStyle(n).position)).toBe("fixed");
    await kept(page);
    const written = (await filesOf(name))["scenario.charmrpg"];
    expect(written).toContain('trigger "spiked_pit" {');
    expect(written).toContain("cells   = [point(6, 3), point(6, 4)]");
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    // One undo takes the whole of it back
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await expect(page.getByLabel("Text of scenario.charmrpg", { exact: true })).not.toHaveValue(/spiked_pit/);
    await kept(page);
    expect((await filesOf(name))["scenario.charmrpg"]).not.toContain("spiked_pit");

    await removed(name);
  });

  test("a gate's two ends are the corners clicked, however far apart, and the gates already placed are shown", async () => {
    const name = await design();
    const page = gm.page;
    // Tall enough that the dialog does not fill the screen, where it was
    // centred, and moved as it grew
    await page.setViewportSize({ width: 1280, height: 1800 });
    await page.getByLabel("View").selectOption("blocks");
    const dialog = await recipe(page, "A gate", "Old gate");
    const map = dialog.getByRole("img", { name: "Map of Trap Pit, for Where it runs" });
    const cornerAt = async (column, row) => {
      const [left, top, width, height] = (await map.getAttribute("viewBox")).split(" ").map(Number);
      const box = await map.boundingBox();
      const cell = (width + 2 * left) / 12;
      return {
        x: box.x + (((column * cell) - left) / width) * box.width,
        y: box.y + (((row * cell) - top) / height) * box.height,
      };
    };
    const typed = dialog.getByLabel("Where it runs, typed");
    // Named first, so that the first corner clicked makes the summary
    // beside the map grow, and with it the dialog, which was centred on the
    // screen: the map moved up, and the second corner was a cell too low
    await expect(dialog.getByLabel("What it is")).toHaveValue("Old gate");
    const before = await map.boundingBox();
    // Two corners one cell apart, which came out two cells long
    const made = dialog.getByRole("region", { name: "What it makes" });
    const first = await cornerAt(2, 7);
    await page.mouse.click(first.x, first.y);
    // One corner is no line, which the server says under the map
    await expect(made).toContainText("Nothing yet");
    expect((await map.boundingBox()).y).toBe(before.y);
    const second = await cornerAt(2, 8);
    await page.mouse.click(second.x, second.y);
    await expect(made).toContainText("Where it runs: a line of 2 corners");
    await expect(typed).toHaveValue("2, 7; 2, 8");
    // The nearest corner, for a click a little off it, either way
    await typed.fill("");
    await dialog.getByRole("button", { name: "Clear" }).click();
    for (const [x, y, dx, dy] of [[9, 6, 3, -3], [9, 7, -3, 3]]) {
      const at = await cornerAt(x, y);
      await page.mouse.click(at.x + dx, at.y + dy);
    }
    await expect(typed).toHaveValue("9, 6; 9, 7");
    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    await kept(page);
    expect((await filesOf(name))["scenario.charmrpg"]).toContain("at       = [point(9, 6), point(9, 7)]");

    // The next dialog shows that gate, a line on the map
    const next = await recipe(page, "A gate", "New gate");
    await expect(next.getByRole("img", { name: "Map of Trap Pit, for Where it runs" }).locator(".rc-placed")).toHaveCount(1);
    await page.setViewportSize({ width: 1280, height: 860 });
    await removed(name);
  });

  test("someone to meet is made at a point typed, and a way on leads to a place chosen", async () => {
    const name = await design();
    const page = gm.page;

    // From the Blocks alone, which Done keeps (a review found it switched
    // to Text and blocks, and into the text)
    await page.getByLabel("View").selectOption("blocks");
    let dialog = await recipe(page, "Someone to meet");
    // Done says why it waits, beside it, while answers are missing
    await expect(dialog.getByRole("button", { name: "Done", exact: true })).toBeDisabled();
    await expect(dialog.locator(".rc-waiting")).toContainText("Answer Their name");
    await dialog.getByLabel("Their name").fill("Grub");
    await dialog.getByLabel("Who they are").selectOption({ label: "Goblin" });
    await dialog.getByLabel("Where they stand, typed").fill("3, 4");
    await dialog.getByLabel("What the GM should know of them").fill("Grub knows the way out.");
    const shown = dialog.getByRole("region", { name: "What it makes" });
    await expect(shown).toContainText('entity "grub"');
    await expect(shown).toContainText(/definition\s+= definition\.goblin/);
    await expect(shown).toContainText(/remind\s+= "Grub knows the way out."/);
    await expect(dialog.locator(".rc-waiting")).toBeEmpty();
    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".blk-found")).toBeInViewport();
    await expect(page.locator(".ws-panes")).toHaveAttribute("data-view", "blocks");
    await kept(page);

    // A way on: an area clicked cell by cell, to the cellar
    dialog = await recipe(page, "A way on", "Trapdoor");
    const map = dialog.getByRole("img", { name: "Map of Trap Pit, for Where someone stops" });
    const box = await map.boundingBox();
    for (const [x, y] of [[2, 6], [3, 6]]) {
      const at = await cellAt(map, 12, x, y);
      await page.mouse.click(box.x + at.x, box.y + at.y);
    }
    await expect(dialog.getByLabel("Where someone stops, typed")).toHaveValue("2, 6; 3, 6");
    await dialog.getByLabel("Where it leads").selectOption({ label: "The Cellar" });
    await expect(dialog.getByRole("region", { name: "What it makes" })).toContainText(/to\s+= entity\.cellar/);
    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    await kept(page);

    const written = (await filesOf(name))["scenario.charmrpg"];
    expect(written).toContain('entity "grub" {');
    expect(written).toContain('trigger "trapdoor" {');
    // Seen by the players, as the recipe says, so written with no `visible`
    expect(written).toContain('region "trapdoor" {\n    label = "Trapdoor"\n    cells = [point(2, 6), point(3, 6)]\n  }');
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    await removed(name);
  });

  test("a long choice is found by typing, and the areas' names on the map are as large as the page's small text", async () => {
    const name = await design();
    const page = gm.page;
    // A game with many monsters, as a fifth edition game has, more than a select is for
    const made = await found(name);
    const text = Array.from({ length: 14 }, (_, i) => `definition "beast_${i}" {\n  type   = monster\n  name   = "Beast ${i}"\n  BOUNTY = 5\n}\n`).join("\n");
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/beasts.charmrpg`, {
      text,
      revision: (await api(gm, "GET", `/designs/${made.id}`)).body.revision,
    });
    expect(saved.status).toBe(200);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");

    const dialog = await recipe(page, "Someone to meet");
    // Not a select of a score: a search, as Add... and Give an item have
    await expect(dialog.locator("select").filter({ has: page.locator("option", { hasText: "Beast 3" }) })).toHaveCount(0);
    await dialog.getByLabel("Their name").fill("Grub");
    await dialog.getByLabel("Find who they are", { exact: true }).fill("beast 11");
    await dialog.getByRole("button", { name: "Beast 11", exact: true }).click();
    await dialog.getByLabel("Where they stand, typed").fill("3, 4");
    await dialog.getByLabel("What the GM should know of them").fill("A beast.");
    await expect(dialog.getByRole("region", { name: "What it makes" })).toContainText(/definition\s+= definition\.beast_11/);

    // The map's areas are named in the page's small text or larger, at
    // either size of screen
    for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await page.setViewportSize(size);
      const label = dialog.locator(".rc-map .en-region-label").first();
      await expect(label).toBeVisible();
      const shown = await label.evaluate((el) => {
        const user = el.getBoundingClientRect().height;
        const svg = el.ownerSVGElement;
        return { user, scale: svg.getBoundingClientRect().width / svg.viewBox.baseVal.width, font: parseFloat(getComputedStyle(el).fontSize) };
      });
      // The font is in the map's units: on the screen it is that times the
      // map's scale
      expect(shown.font * shown.scale).toBeGreaterThanOrEqual(12);
      // And none is cut off by the map's edge
      const map = await dialog.locator(".rc-map").boundingBox();
      for (const each of await dialog.locator(".rc-map .en-region-label").all()) {
        const box = await each.boundingBox();
        expect(box.x + box.width).toBeLessThanOrEqual(map.x + map.width + 1);
      }
      // The numbers x, y are typed as run along the top and down the side,
      // in the same small text, inside the map's picture, and the first is 0
      const across = await dialog.locator(".rc-map .rc-axis[text-anchor=middle]").all();
      const down = await dialog.locator(".rc-map .rc-axis[text-anchor=end]").all();
      expect(across.length).toBeGreaterThan(1);
      expect(down.length).toBeGreaterThan(1);
      await expect(across[0]).toHaveText("0");
      await expect(down[0]).toHaveText("0");
      const first = await across[0].boundingBox();
      const side = await down[0].boundingBox();
      expect(first.x).toBeGreaterThanOrEqual(map.x - 1);
      expect(side.x).toBeGreaterThanOrEqual(map.x - 1);
      expect(first.y).toBeGreaterThanOrEqual(map.y - 1);
      expect(first.y + first.height).toBeLessThanOrEqual(side.y + side.height);
      const scaled = await across[0].evaluate((el) => {
        const svg = el.ownerSVGElement;
        return parseFloat(getComputedStyle(el).fontSize) * (svg.getBoundingClientRect().width / svg.viewBox.baseVal.width);
      });
      expect(scaled).toBeGreaterThanOrEqual(12);
      // None runs into the next
      const boxes = await Promise.all(across.map((n) => n.boundingBox()));
      for (let i = 1; i < boxes.length; i++) {
        expect(boxes[i].x).toBeGreaterThanOrEqual(boxes[i - 1].x + boxes[i - 1].width - 0.5);
      }
    }
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await removed(name);
  });

  test("an answer typed keeps its field, its focus and its caret as what it makes is read again", async () => {
    const name = await design();
    const page = gm.page;
    const dialog = await recipe(page, "Someone to meet");
    const field = dialog.getByLabel("Their name");
    await field.fill("Gru");
    await field.press("End");
    const shown = dialog.getByRole("region", { name: "What it makes" });
    await dialog.getByLabel("Who they are").selectOption({ label: "Goblin" });
    await dialog.getByLabel("Where they stand, typed").fill("3, 4");
    await dialog.getByLabel("What the GM should know of them").fill("Grub knows the way out.");
    await field.focus();
    await page.keyboard.type("b");
    // What it makes is asked for after the last answer, and drawn when it
    // comes; the field is the same one, in focus, with what was typed
    await expect(shown).toContainText('entity "grub"');
    await page.keyboard.type("!");
    await expect(field).toBeFocused();
    await expect(field).toHaveValue("Grub!");
    await expect(shown).toContainText('entity "grub');
    await expect(dialog.getByRole("button", { name: "Done", exact: true })).toBeEnabled();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await removed(name);
  });

  test("a recipe is written in the file it was made from, and shows that file and its map", async () => {
    const name = await design();
    const page = gm.page;
    // A map in a file of its own, as the guide's Add a place makes
    await page.getByLabel("Path of a new file").fill("yard.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    await showText(page);
    await page
      .getByLabel("Text of yard.charmrpg")
      .fill('map "yard" {\n  type    = place\n  name    = "The Yard"\n  grid    = "square"\n  columns = 8\n  rows    = 6\n  scale   = 5\n}\n');
    await page.getByLabel("View").selectOption("blocks-maps");
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    const dialog = await recipe(page, "Someone to meet");
    await dialog.getByLabel("Their name").fill("Tam");
    await dialog.getByLabel("Who they are").selectOption({ label: "Goblin" });
    await dialog.getByLabel("Where they stand, typed").fill("3, 2");
    await dialog.getByLabel("What the GM should know of them").fill("Tam keeps the gate.");
    await expect(dialog.getByRole("region", { name: "What it makes" })).toContainText("in yard.charmrpg");
    await dialog.getByRole("button", { name: "Done", exact: true }).click();
    await kept(page);

    // Written in the map's file, and the scenario's left as it was
    const files = await filesOf(name);
    expect(files["yard.charmrpg"]).toContain('entity "tam" {');
    expect(files["yard.charmrpg"]).toContain('trigger "tam" {');
    expect(files["scenario.charmrpg"]).not.toContain('"tam"');
    // And the workshop is on that file, at what was made, and on the map it was made on
    await expect(page.getByRole("region", { name: "entity tam" })).toBeVisible();
    await expect(page.locator(".blk-found")).toBeInViewport();
    await expect(page.getByRole("region", { name: "Maps in this file" }).getByRole("img", { name: /The Yard/ })).toBeVisible();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");

    // A file with no map says which files have them, each a link which opens it
    await page.getByLabel("Path of a new file").fill("notes.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    const none = page.getByRole("region", { name: "Maps in this file" }).locator(".ws-maps-none");
    await expect(none).toContainText("No map is written in this file");
    await expect(none.getByRole("link")).toHaveText(["scenario.charmrpg", "yard.charmrpg"]);
    await none.getByRole("link", { name: "yard.charmrpg" }).click();
    await expect(page.getByRole("region", { name: "Maps in this file" }).getByRole("img", { name: /The Yard/ })).toBeVisible();

    await removed(name);
  });

  test("each recipe's dialog scrolls above a foot which covers none of its questions, at either size of screen", async () => {
    const name = await design();
    const page = gm.page;
    for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await page.setViewportSize(size);
      for (const label of ["A trap", "A way on", "Someone to meet", "A gate"]) {
        const dialog = await recipe(page, label);
        const scroll = dialog.locator(".rc-scroll");
        await scroll.evaluate((el) => {
          el.scrollTop = el.scrollHeight;
        });
        const foot = await dialog.getByRole("button", { name: "Done" }).boundingBox();
        const shell = await dialog.boundingBox();
        // The dialog is within the screen, and its foot below its questions
        expect(shell.y + shell.height).toBeLessThanOrEqual(size.height);
        const room = await scroll.boundingBox();
        expect(foot.y).toBeGreaterThanOrEqual(room.y + room.height - 1);
        // The last question, scrolled to, ends above the foot
        const last = await scroll.locator(".rc-ask").last().boundingBox();
        expect(last.y + last.height).toBeLessThanOrEqual(foot.y + 1);
        // And no question is hidden under it, whatever its height
        for (const ask of await scroll.locator(".rc-ask").all()) {
          await ask.scrollIntoViewIfNeeded();
          const at = await ask.boundingBox();
          expect(at.y + at.height).toBeLessThanOrEqual(foot.y + 1);
        }
        await dialog.getByRole("button", { name: "Cancel" }).click();
      }
    }
    await removed(name);
  });
});
