// The workshop: a GM makes a design, and changes its files as text and as
// structure, each following the other (see The workshop and The text and
// the structure in MVP44.md).
const { expect, test } = require("@playwright/test");
const { answered, answerWith, api, asForm, asked, firstScreen, inTree, opened, showText, signedIn } = require("./helpers");

test.describe("the workshop", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("a design opens on its blocks, not the text alone for a moment first", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Opening ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const file = Object.keys((await api(gm, "GET", `/designs/${made.id}`)).body.files).find((f) => f.endsWith(".charmrpg"));
    await page.getByRole("button", { name: `Open ${file}` }).click();
    await expect(page.locator(".ws-pane-blocks .blk").first()).toBeVisible();
    // Opened again cold, with the module and the game's recipes slow, as the
    // blocks wait for them: at each frame drawn, is the text shown while the
    // blocks are not
    const cold = await gm.context.newPage();
    await cold.addInitScript(() => {
      window.flashed = false;
      const fetched = window.fetch;
      window.fetch = async (url, ...rest) => {
        if (String(url).endsWith("/recipes") || String(url).includes("workshop.wasm") || String(url).includes("workshop-")) {
          await new Promise((resolve) => setTimeout(resolve, 1500));
        }
        return fetched(url, ...rest);
      };
      const look = () => {
        const text = document.querySelector(".ws-pane-text .ws-text");
        const blocks = document.querySelector(".ws-pane-blocks .blk");
        if (text && text.offsetParent !== null && !blocks) {
          window.flashed = true;
        }
        requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    await cold.goto(page.url());
    await expect(cold.locator(".ws-pane-blocks .blk").first()).toBeVisible({ timeout: 20000 });
    // With the text beside them, it is not shown before them either
    await cold.getByLabel("View").selectOption("text-blocks");
    await expect(cold.getByLabel(`Text of ${file}`)).toBeVisible();
    expect(await cold.evaluate(() => window.flashed)).toBe(false);
    await cold.close();
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("test worlds are newest first, each name whole, and the one Play again replaces is marked; Import has one name", async () => {
    const name = `Tests listed ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    const design = made.body.id;
    try {
      const first = (await api(gm, "POST", `/designs/${design}/play`, {})).body.id;
      const second = (await api(gm, "POST", `/designs/${design}/play`, {})).body.id;
      await gm.page.goto(`/#design/${encodeURIComponent(design)}/files`);
      await gm.page.reload();
      const tests = gm.page.getByRole("region", { name: "Test worlds" });
      await expect(tests.locator("li .ws-test-name")).toHaveText([second, first]);
      // The newest, which Play again replaces, says so; the older does not
      await expect(tests.locator("li").first()).toContainText("Play again replaces this");
      await expect(tests.locator("li").nth(1)).not.toContainText("Play again replaces this");
      await expect(gm.page.getByRole("button", { name: `Play again (replaces ${second})` })).toBeVisible();
      // A name is on a line of its own, whole, not broken within the word
      const fits = await tests.locator("li .ws-test-name").first().evaluate((n) => ({
        block: getComputedStyle(n).display === "block",
        within: n.scrollWidth <= n.clientWidth,
      }));
      expect(fits).toEqual({ block: true, within: true });

      // Published, it is a state, not a button
      await gm.page.getByRole("button", { name: "Publish", exact: true }).click();
      const state = gm.page.locator(".ws-published");
      await expect(state).toContainText("Published: New world offers this design");
      await expect(state).toHaveAttribute("role", "status");
    } finally {
      await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
    }
    // One word for the way in, in the Workshop as above it
    await firstScreen(gm);
    await expect(gm.page.getByRole("button", { name: "Upload a design" })).toHaveCount(0);
    await expect(gm.page.getByRole("button", { name: "Import a folder", exact: true })).toBeVisible();
    await expect(gm.page.getByRole("button", { name: "Import…", exact: true })).toBeVisible();
  });

  test("a link to a design, opened signed out in a new browser, lands on the design after signing in", async ({ browser }) => {
    const name = `Linked ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    let other;
    try {
      other = await signedIn(browser, "gm", { at: `/#design/${encodeURIComponent(made.body.id)}/files` });
      await expect(other.page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
      expect(other.page.url()).toContain(`#design/${made.body.id}/files`);
    } finally {
      await other?.context.close();
      await api(gm, "DELETE", `/designs/${made.body.id}`);
    }
  });

  test("a GM makes a design, and its text and structure follow each other", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `The Old Mill ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    // Each game system said in its own words as it is chosen, and the
    // scenario started from (a review found the system chosen blind)
    await expect(workshop.getByLabel("Game system").first()).toHaveAccessibleDescription(/^A small example game: cave people with clubs/);
    await expect(workshop.getByLabel("Game system").first()).toHaveAccessibleName("Game system");
    await expect(workshop.getByLabel("Start from")).toHaveAccessibleDescription(/^An empty scenario/);
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await expect(workshop.getByLabel("Start from")).toHaveAccessibleDescription(/^Uugh wakes in a cave/);
    await workshop.getByLabel("Start from").selectOption({ label: "A blank scenario" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();

    // A new design is its scenario, which needs its characters
    const text = page.getByLabel("Text of scenario.charmrpg");
    await expect(text).toHaveValue(/system = uugh/);
    const check = page.getByLabel("Check");
    await expect(check).toContainText("player");

    // It opens on the blocks, the GM's words, with the file's maps beside
    // them, not on the text or the structure (a review found two panes of
    // code a GM new to it met first); the text is a choice away
    await expect(page.getByLabel("View")).toHaveValue("blocks-maps");
    // The header's way out says where it goes, apart from the steps' Back
    // (a review found two Backs on one screen)
    await expect(page.locator(".ws-header").getByRole("button", { name: "Leave the workshop" })).toBeVisible();
    await expect(page.getByLabel("View").locator("option").first()).toHaveText("Blocks and maps");
    // A file with no map says where maps are drawn
    await expect(page.getByRole("region", { name: "Maps in this file" })).toContainText("No map is written in this file.");
    // Each view shows its panes, a one-pane view as wide as both (a
    // review found Text and Structure blank, their panes hidden)
    const panes = { text: [".ws-pane-text"], structure: [".ws-pane-structure"], blocks: [".ws-pane-blocks"], "text-blocks": [".ws-pane-text", ".ws-pane-blocks"], both: [".ws-pane-text", ".ws-pane-structure"], "blocks-maps": [".ws-pane-blocks", ".ws-pane-maps"] };
    for (const [view, shown] of Object.entries(panes)) {
      await page.getByLabel("View").selectOption(view);
      const all = (await page.locator(".ws-panes").boundingBox()).width;
      for (const pane of shown) {
        const box = await page.locator(pane).boundingBox();
        expect(box?.width ?? 0, `${pane} in ${view}`).toBeGreaterThan(shown.length === 1 ? all * 0.9 : all * 0.3);
      }
    }
    await page.getByLabel("View").selectOption("both");

    // The structure follows the text as it is typed
    const structure = page.getByRole("region", { name: "Structure of scenario.charmrpg" });
    await expect(structure.getByText("scenario", { exact: true })).toBeVisible();
    const before = await text.inputValue();
    await text.fill(before.replace("system = uugh", "system = uugh\n  player = grok"));
    await expect(structure.getByRole("textbox", { name: "player", exact: true })).toHaveValue("grok");

    // And the text follows the structure, only where it was changed
    await structure.getByRole("textbox", { name: "player", exact: true }).fill("ugg");
    await structure.getByRole("textbox", { name: "player", exact: true }).press("Enter");
    await expect(text).toHaveValue(/player = ugg\n/);
    await expect(text).toHaveValue(/^# /);

    // The place is kept as the structure is drawn again: the field the
    // designer is in stays the same element, with the focus, and what is
    // typed in another field of it, not yet added, stays too
    const player = structure.getByRole("textbox", { name: "player", exact: true });
    const addName = structure.getByLabel(/^Name of a new attribute in scenario/);
    await addName.fill("extra");
    await player.evaluate((input) => {
      input.dataset.same = "yes";
    });
    await player.fill("ugh");
    await player.press("Enter");
    await expect(text).toHaveValue(/player = ugh\n/);
    await expect(player).toBeFocused();
    await expect(player).toHaveAttribute("data-same", "yes");
    await expect(addName).toHaveValue("extra");
    await addName.fill("");
    await player.fill("ugg");
    await player.press("Enter");
    await expect(text).toHaveValue(/player = ugg\n/);

    // Text is shown without its quotes, and written back in them
    const title = structure.getByRole("textbox", { name: "name", exact: true });
    await expect(title).toHaveValue(name);
    await title.fill(`${name}, "again"`);
    await title.press("Enter");
    await expect(text).toHaveValue(new RegExp(`name   = "${name}, \\\\"again\\\\""\n`));
    // Each element has Go to text at hand, and the rest in a menu
    await expect(structure.getByRole("button", { name: "Remove `player`" })).toBeHidden();
    await structure.getByLabel("More for `player`").click();
    await expect(structure.getByRole("button", { name: "Remove `player`" })).toBeVisible();

    // Text which cannot be read leaves the structure as it was, greyed
    const broken = (await text.inputValue()).replace(/\}\n$/, "");
    await text.fill(broken);
    await expect(page.locator(".ws-unreadable")).toContainText("Line");
    await expect(structure).toHaveClass(/stale/);
    // Undo goes back through either view's changes
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(page.locator(".ws-unreadable")).toBeHidden();
    await expect(text).toHaveValue(/player = ugg\n  gm     = "manual"\n\}\n$/);

    // A file of the characters, made in the structure alone
    await page.getByLabel("Path of a new file").fill("people.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    const people = page.getByRole("region", { name: "Structure of people.charmrpg" });
    await expect(people).toContainText("This file has no blocks yet.");
    for (const [type, label] of [["entity", "cave"], ["entity", "ugg"]]) {
      await people.getByLabel("Type of a new block", { exact: true }).fill(type);
      await people.getByLabel("Label of a new block", { exact: true }).fill(label);
      await people.locator(".ws-add-top").getByRole("button", { name: "Add block" }).click();
    }
    const add = async (block, key, value) => {
      await people.getByLabel(`Name of a new attribute in ${block}`).fill(key);
      await people.getByLabel(`Value of a new attribute in ${block}`).fill(value);
      await people.getByLabel(`Value of a new attribute in ${block}`).press("Enter");
    };
    await add('entity "cave"', "type", "place");
    for (const [key, value] of [["type", "character"], ["location", "cave"], ["STR", "3"], ["INT", "1"], ["BNK", "2"], ["LIF", "5"]]) {
      await add('entity "ugg"', key, value);
    }
    const peopleText = page.getByLabel("Text of people.charmrpg");
    await expect(peopleText).toHaveValue(/entity "ugg" \{\n  type     = character\n  location = cave\n/);
    // Kept, and checked: it passes
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(check).toContainText("No errors.");
    // Check, asked, says what it found, even when the panel looks the same
    await page.getByRole("button", { name: "Check", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toHaveText("Checked: no errors.");

    // A reload comes back to the design, at its tab and file, which the
    // address keeps (a review found it went to the first screen)
    await expect(page).toHaveURL(/#design\/[^/]+\/files\/people\.charmrpg$/);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByLabel("Text of people.charmrpg")).toHaveValue(/entity "ugg"/);
    await page.getByRole("button", { name: "Party", exact: true }).click();
    await expect(page).toHaveURL(/#design\/[^/]+\/party$/);
    await page.reload();
    await expect(page.getByRole("button", { name: "Party", exact: true })).toHaveAttribute("aria-pressed", "true");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.locator(".ws-file-bar")).toContainText("scenario.charmrpg");
    await expect(page.locator(".ws-pane-blocks .blk").first()).toBeVisible();

    // Each change is a version, and one can be gone back to
    await page.getByRole("button", { name: "Versions" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByText(/^Revision 1,/)).toBeVisible();
    // Each says what it changed: by name, and the first, with nothing before
    // it, by its files' lines
    const rows = dialog.locator(".ws-versions > li");
    await expect(rows.last()).toContainText(/scenario\.charmrpg \+\d+/);
    await expect(rows.first()).toContainText(/ugg/);
    // The files and lines are under its Details, with every change
    await rows.first().getByRole("button", { name: /^Details of revision/ }).click();
    await expect(rows.first()).toContainText(/Files and lines: people\.charmrpg \+\d+/);
    // One is named, and kept so
    await dialog.getByRole("button", { name: "Name revision 1" }).click();
    await dialog.getByLabel("Name of revision 1").fill("Blank start");
    await dialog.getByRole("button", { name: "Keep" }).click();
    await expect(dialog.getByRole("listitem").last()).toContainText("Blank start · Revision 1,");
    await expect(dialog.getByRole("button", { name: "Take the name off revision 1" })).toBeVisible();
    await dialog.getByRole("button", { name: "Go back to revision 1" }).click();
    await expect(page.locator("main.workshop > .said")).toContainText("Back to revision 1");
    await expect(page.getByRole("button", { name: "Open people.charmrpg" })).toHaveCount(0);

    // Taken away as an archive, saying who made it and on what terms, and
    // brought back in by Import, as the next version of itself
    await page.getByRole("button", { name: "Download", exact: true }).click();
    const downloadBox = page.getByRole("dialog");
    await downloadBox.getByLabel("Licence (optional)").fill("CC-BY-4.0");
    const downloading = page.waitForEvent("download");
    await downloadBox.getByRole("button", { name: "Download", exact: true }).click();
    const downloaded = await downloading;
    expect(downloaded.suggestedFilename()).toMatch(/^the_old_mill_[a-z0-9_]+\.charm$/);
    const archive = await downloaded.path();
    await firstScreen(gm);
    await page.getByRole("button", { name: "Import…" }).click();
    const importing = page.locator("form.import-archive");
    await importing.getByLabel("Archive").setInputFiles(archive);
    await expect(importing.locator(".import-what")).toHaveText(/, a scenario( by .+)?, CC-BY-4\.0$/);
    await expect(importing).toContainText(/Plays with Uugh![^:]*: this server has it/);
    await importing.getByRole("button", { name: /^As the next version of / }).click();
    await expect(importing).toContainText("Imported as the next version of");
    // As a new design too, it is listed in the Workshop at once, with no
    // reload (a play-test, 2026-11-30)
    const designsCalled = (who) => page.locator(".workshop-panel .designs li").filter({ hasText: who });
    const named = (await importing.locator(".import-shown p").first().textContent()).replace(/^Imported as the next version of /, "").replace(/\.$/, "");
    await expect(designsCalled(named)).toHaveCount(1);
    await importing.getByLabel("Archive").setInputFiles(archive);
    await importing.getByRole("button", { name: "As a new design" }).click();
    await expect(importing).toContainText("Imported as a new design");
    await expect(designsCalled(named)).toHaveCount(2);
    // The copy, made after the original was last saved; the list has no
    // `created`, and sorting by it left the original first half the time
    const copy = (await api(gm, "GET", "/designs")).body.designs.filter((d) => d.name === named).sort((a, b) => b.updated - a.updated)[0];
    expect((await api(gm, "DELETE", `/designs/${copy.id}`)).status).toBe(200);
    await importing.getByLabel("Archive").setInputFiles(archive);
    await importing.getByRole("button", { name: /^As the next version of / }).click();
    await expect(importing).toContainText("Imported as the next version of");
    await importing.getByRole("button", { name: /^Open / }).click();
    await expect(page.getByRole("heading", { name: /^Workshop · / })).toBeVisible();

    await answerWith(page, "hold");
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    // The More menu is closed as its question opens, in the page's own
    // dialog, and the button which removes for good is drawn as the
    // destructive buttons are
    await expect(page.locator(".ws-more")).not.toHaveAttribute("open", "");
    const question = page.locator("#ask-dialog");
    await expect(question.getByRole("heading", { name: `Remove ${name}?` })).toBeVisible();
    const forGood = question.getByRole("button", { name: "Remove for good" });
    await expect(forGood).toHaveClass(/danger/);
    await forGood.click();
    await answerWith(page, "yes");
    await expect(page.getByText("Your characters")).toBeVisible();
    // Left, the address no longer names it
    expect(new URL(page.url()).hash).toBe("");
    await expect(page.locator(".workshop-panel")).not.toContainText(name);
  });

  test("the workshop is drawn again as it changes, and keeps the field a GM is in and what is typed", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Kept in place ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const kept = page.locator(".workshop .kept");
    await expect(kept).toHaveText(/^Saved/);

    // The path of a new file, typed and not added, stays as the workshop
    // says a check, and its field is the same one, in focus
    const path = page.getByLabel("Path of a new file");
    await path.fill("notes.cha");
    await page.evaluate(() => document.querySelector("[aria-label='Path of a new file']").dataset.same = "yes");
    await page.getByRole("button", { name: "Check", exact: true }).click();
    await expect(page.getByRole("status").filter({ hasText: "Checked" })).toBeVisible();
    await expect(path).toHaveValue("notes.cha");
    await expect(path).toHaveAttribute("data-same", "yes");

    // Typing in the text goes on across the keeping of what was typed,
    // which draws the header again: the caret stays where it is
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    await text.click();
    await page.keyboard.press("Control+End");
    await page.keyboard.type("# one");
    await expect(kept).toHaveText(/^Saved/);
    await expect(text).toBeFocused();
    await page.keyboard.type(" two");
    await expect(kept).toHaveText(/^Saved/);
    await expect(text).toBeFocused();
    await expect(text).toHaveValue(/# one two$/);
    expect(await text.evaluate((t) => t.selectionStart === t.value.length)).toBe(true);

    // The tab chosen and the file shown follow what is chosen
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    await expect(page.getByRole("button", { name: "Editor", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "false");
    await expect(page.locator(".ws-layout")).toBeHidden();
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.locator(".ws-layout")).toBeVisible();
    await expect(page.getByRole("button", { name: "Open scenario.charmrpg" })).toHaveAttribute("aria-current", "true");

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a long CSV file shows its first rows, and Show all keeps them all as a cell is changed", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Long list ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A blank scenario" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByLabel("View").selectOption("both");
    await page.getByLabel("Path of a new file").fill("many.csv");
    await page.getByRole("button", { name: "Add file" }).click();
    const rows = Array.from({ length: 120 }, (_, i) => `r${i + 1},Row ${i + 1}`).join("\n");
    await page.getByLabel("Text of many.csv").fill(`id,name\n${rows}\n`);
    const structure = page.getByRole("region", { name: "Structure of many.csv" });
    await expect(structure.locator("tbody tr")).toHaveCount(100);
    await structure.getByRole("button", { name: "Show all 120 rows" }).click();
    await expect(structure.locator("tbody tr")).toHaveCount(120);
    // Changed in the structure, it goes on showing them all, the cell still
    // the one the designer is in
    const cell = structure.getByLabel("name of r110", { exact: true });
    await cell.fill("Changed");
    await cell.press("Enter");
    await expect(page.getByLabel("Text of many.csv")).toHaveValue(/\nr110,Changed\n/);
    await expect(structure.locator("tbody tr")).toHaveCount(120);
    await expect(cell).toBeFocused();
    await expect(cell).toHaveValue("Changed");

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a GM copies one of the game's own, changes it in its form, and sees a mistake at its field", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Bonk again ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByLabel("Check")).toContainText("No errors.");

    // The kinds the game lets a scenario add, and the game's own of one
    // The tab says what it is for, in words, not only a tooltip
    await expect(page.locator(".ws-tab-about")).toContainText("The text of your scenario");
    await page.getByRole("button", { name: "Editor" }).click();
    await expect(page.locator(".ws-tab-about")).toContainText("Your monsters, items and more");
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    await kinds.getByRole("button", { name: "Item", exact: true }).click();
    // Its heading, and its entries in the tree, opened as it is chosen
    await expect(page.locator(".ed-list").getByRole("heading", { name: "Item" })).toBeVisible();
    await expect(kinds.getByRole("button", { name: "What Item holds" })).toHaveAttribute("aria-expanded", "true");
    await inTree(page, "Stone");
    const form = page.getByRole("region", { name: "Form" });
    await expect(form).toContainText("Part of Uugh!");
    await asForm(form);
    // Read as text, not in boxes: nothing in it to type in
    await expect(form.locator('[data-field="BONK"]')).toHaveCount(0);
    await expect(form.locator(".ed-read").last()).toContainText("1");
    // Uugh!'s items have no sheet with a card: one is made from their sections
    await expect(page.getByRole("complementary", { name: "Preview" })).toContainText("Stone");

    // Copied, named as it is made, it is the design's own, in a table
    // which adds to the game's
    await form.getByRole("button", { name: "Copy Stone" }).click();
    await form.getByLabel("Name of the copy of Stone").fill("Big stone");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Big stone" })).toBeVisible();
    await expect(form.getByRole("group", { name: "Basics" })).toBeVisible();
    await expect(form.locator('[data-field="name"]')).toHaveValue("Big stone");
    await expect(form.locator('[data-field="id"]')).toHaveValue("big_stone");
    await form.locator('[data-field="BONK"]').fill("3");
    await form.locator('[data-field="BONK"]').press("Tab");
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await expect(kinds.locator(".ed-tree-entry.own")).toContainText("Big stone");
    // Found by name or key, with the kind it is in
    await kinds.getByLabel("Find a kind, or one by name").fill("big_st");
    const found = kinds.locator(".ed-found .ed-yours-entry");
    await expect(found.getByRole("button")).toHaveText(["Big stone"]);
    await expect(found.locator(".hint")).toHaveText(["yours, Item"]);
    await kinds.getByLabel("Find a kind, or one by name").fill("");

    // Why? says how the game uses a field, in words, and where
    // A plain sentence first, and what reads it for designers, folded
    await form.getByRole("button", { name: "Why Throw modifier?" }).click();
    const throwField = form.locator(".ed-field", { has: page.getByRole("button", { name: "Why Throw modifier?" }) });
    await throwField.getByText("For designers").click();
    await expect(form.getByText(/^The action Throw \([^)]*\.charmrpg:\d+\) reads it\.$/)).toBeVisible();

    // A mistake is shown at its field
    await form.locator('[data-field="BONK"]').fill("five");
    await form.locator('[data-field="BONK"]').press("Tab");
    await expect(form.locator(".ed-field.wrong")).toContainText("BONK");
    await expect(form.locator(".ed-field.wrong .said")).toBeVisible();
    await form.locator('[data-field="BONK"]').fill("4");
    await form.locator('[data-field="BONK"]').press("Tab");
    await expect(form.locator(".ed-field.wrong")).toHaveCount(0);

    // The place is kept as the form is drawn again, as the check comes
    // back: the field being typed in stays the same element, with the
    // focus and what is typed, and a Why left open stays open
    const throwing = form.locator('[data-field="THROW_MOD"]');
    const kept = page.locator(".kept");
    await form.locator('[data-field="BONK"]').fill("6");
    await throwing.click();
    await expect(kept).toHaveText("Changed");
    await throwing.evaluate((input) => {
      input.dataset.same = "yes";
    });
    await throwing.fill("7");
    await expect(kept).toHaveText("Saved");
    await expect(throwing).toBeFocused();
    await expect(throwing).toHaveValue("7");
    await expect(throwing).toHaveAttribute("data-same", "yes");
    await expect(form.locator('[data-field="BONK"]')).toHaveValue("6");
    await throwing.fill("10");
    await form.locator('[data-field="BONK"]').fill("4");
    await form.locator('[data-field="BONK"]').press("Tab");
    await expect(kept).toHaveText("Saved");

    // As text, the row is in the design's own file, which adds to the game's table
    await form.getByRole("button", { name: "Go to text" }).click();
    await expect(page.getByLabel("Text of items.csv")).toHaveValue(/\nbig_stone,Big stone,[^\n]*,4,10\n/);
    await page.getByRole("button", { name: "Open added.charmrpg" }).click();
    await expect(page.getByLabel("Text of added.charmrpg")).toHaveValue(/adds_to = table\.items/);

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a GM makes one of a kind written as blocks, in its form", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Cheese again ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Whiskers" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of The Cheese Run" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Food", exact: true }).click();
    const form = page.getByRole("region", { name: "Form" });

    // Copied, as a block of the design's own
    await inTree(page, "Cheese");
    await asForm(form);
    await form.getByRole("button", { name: "Copy Cheese" }).click();
    await form.getByLabel("Name of the copy of Cheese").fill("Old cheese");
    await form.getByLabel("Name of the copy of Cheese").press("Enter");
    await expect(form.getByRole("heading", { name: "Old cheese" })).toBeVisible();
    await expect(form.locator('[data-field="name"]')).toHaveValue("Old cheese");
    await form.locator('[data-field="BULK"]').fill("3");
    await form.locator('[data-field="BULK"]').press("Tab");

    // The preview: its card, by a sheet made from its sections, as kept,
    // and why each value is what it is
    const preview = page.getByRole("complementary", { name: "Preview" });
    await expect(preview).toContainText("Drawn from its sections, as the game gives no sheet of its own for a food.");
    await preview.getByRole("button", { name: "Card" }).click();
    await expect(preview.getByRole("button", { name: "Why is Bulk 3?" })).toBeVisible();
    await expect(preview).toContainText("Drawn from its sections, as the game gives no card of its own for a food.");
    await expect(preview).not.toContainText("charming");
    await preview.getByRole("button", { name: "Why is Bulk 3?" }).click();
    await expect(preview.getByRole("region", { name: "Why Bulk is 3" })).toBeVisible();

    // New, with its type, and a name given in its form
    await page.getByRole("button", { name: "New food" }).click();
    await page.getByLabel("Name of the new food").fill("Seed");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Seed" })).toBeVisible();
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.getByLabel("Check")).toContainText("No errors.");

    await page.getByRole("button", { name: "Files" }).click();
    await page.getByRole("button", { name: "Open definitions.charmrpg" }).click();
    const text = page.getByLabel("Text of definitions.charmrpg");
    await expect(text).toHaveValue(/definition "old_cheese" \{\n  type        = food\n  name        = "Old cheese"\n[^}]*  BULK        = 3\n\}/);
    await expect(text).toHaveValue(/definition "seed" \{\n  type = food\n  name = "Seed"\n\}\n$/);

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a form says where a value is beyond its limits, and offers the definitions a field names", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Fury ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Night" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Monster", exact: true }).click();
    await expect(page.locator(".ed-list").getByRole("heading", { name: "Monster" })).toBeVisible();
    const form = page.getByRole("region", { name: "Form" });
    await inTree(page, "Goblin");
    await asForm(form);
    await form.getByRole("button", { name: "Copy Goblin" }).click();
    await form.getByLabel("Name of the copy of Goblin").fill("Cave goblin");
    await form.getByRole("button", { name: "Make the copy" }).click();
    await expect(form.getByRole("heading", { name: "Cave goblin" })).toBeVisible();

    // Fury is held to 0 to 3: beyond it, the form says so, as play would
    // hold it there; it is a warning, not an error
    await form.locator('[data-field="FURY"]').fill("5");
    await form.locator('[data-field="FURY"]').press("Tab");
    await expect(form.getByText("More than its most, 3: play holds it to that.")).toBeVisible();
    await form.locator('[data-field="FURY"]').fill("-1");
    await form.locator('[data-field="FURY"]').press("Tab");
    await expect(form.getByText("Less than its least, 0: play holds it to that.")).toBeVisible();
    await form.locator('[data-field="FURY"]').fill("2");
    await form.locator('[data-field="FURY"]').press("Tab");
    await expect(form.locator(".said.warning")).toHaveCount(0);

    // A field naming a monster offers the game's monsters, and the design's
    const kin = form.locator('[data-field="KIN"]');
    const choices = form.locator(`datalist#${await kin.getAttribute("list")} option`);
    await expect(choices.filter({ hasText: "Troll" })).toHaveCount(1);
    await expect(choices.filter({ hasText: "Cave goblin (yours)" })).toHaveCount(1);
    await expect(page.locator(".kept")).toContainText("Saved");

    // A list of tricks is chips: one added by its name, and taken out by
    // its ×, each in the text
    const tricks = form.getByLabel("Add to Tricks");
    await tricks.fill("Feint");
    await tricks.press("Enter");
    await expect(form.locator(".ed-chip", { hasText: "Feint" })).toBeVisible();
    await tricks.fill("riposte");
    await tricks.press("Enter");
    await expect(form.locator(".ed-chip", { hasText: "Riposte" })).toBeVisible();
    await form.getByRole("button", { name: "Take Feint out of Tricks" }).click();
    await expect(form.locator(".ed-chip")).toHaveText([/Riposte/]);
    // One the game does not have is refused
    await tricks.fill("Cartwheel");
    await tricks.press("Enter");
    await expect(page.locator(".ed > .said")).toContainText("there is no trick `Cartwheel`");
    await page.getByRole("button", { name: "Files" }).click();
    await page.getByRole("button", { name: "Open definitions.charmrpg" }).click();
    await expect(page.getByLabel("Text of definitions.charmrpg")).toHaveValue(/definition "cave_goblin" \{[^}]*TRICKS\s*= \[definition\.riposte\]/);
    await page.getByRole("button", { name: "Editor" }).click();

    // The preview, as its whole sheet first, the card a click away, kept
    // as chosen
    const preview = page.getByRole("complementary", { name: "Preview" });
    await expect(preview.getByRole("button", { name: "Whole sheet" })).toHaveAttribute("aria-pressed", "true");
    await expect(preview.locator(".sheet .sheet-title")).toHaveText("Cave goblin");
    await preview.getByRole("button", { name: "Card" }).click();
    await expect(preview.locator(".sheet-form")).toBeVisible();
    await expect(preview.locator(".sheet-title")).toHaveCount(0);

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a design's character is made with the character maker, and changed by it again", async () => {
    // See For a design in docs/page/making-a-character.md
    await firstScreen(gm);
    const page = gm.page;
    const name = `Party ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Night" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    await expect(party.locator(".ws-party-member").first()).toContainText("Written by hand");

    // Made in the character maker, for the design
    await party.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Vale");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Trick");
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    await expect(page.locator(".wz-step")).toContainText("Finishing puts this character in the design.");
    await page.getByRole("button", { name: "Put in the design" }).click();

    // Back in the design: in its party, and in its text as its choices
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    const vale = party.locator(".ws-party-member").filter({ hasText: "Vale" });
    await expect(vale).toContainText("Made with the character maker");
    // In the blocks, as its button says, and in its file's text
    await vale.getByRole("button", { name: "Open Vale in the blocks" }).click();
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("vale");
    const text = page.getByLabel("Text of party.charmrpg");
    await expect(text).toHaveValue(/entity "vale" \{[\s\S]*step "trick" \{ chosen = \[riposte\] \}/);
    // Not the library's
    const drafts = (await api(gm, "GET", "/drafts")).body.drafts;
    expect(drafts.filter((d) => !d.design).map((d) => d.name)).not.toContain("Vale");

    // Changed by the character maker again: only its choices change
    await page.getByRole("button", { name: "Party", exact: true }).click();
    await vale.getByRole("button", { name: "Edit Vale in the character maker" }).click();
    await page.locator(".wz-steps").getByRole("button", { name: /Trick/ }).click();
    await page.locator(".wz-pick").filter({ has: page.locator("strong", { hasText: /^Feint$/ }) }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.locator(".wz-steps").getByRole("button", { name: /Review/ }).click();
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open party.charmrpg" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).toHaveValue(/step "trick" \{ chosen = \[feint\] \}/);

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a design's character is given a value and an item beside its choices, and they are taken out again", async () => {
    // See Given by the GM, in For a design in docs/page/making-a-character.md
    await firstScreen(gm);
    const page = gm.page;
    const name = `Given ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Night" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    await party.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Vale");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Vale is in the design.")).toBeVisible();
    const vale = party.locator(".ws-party-member").filter({ hasText: "Vale" });
    const given = vale.locator(".ws-party-given");
    await expect(given).toContainText("Nothing yet.");
    // One written by hand has nothing to give
    await expect(party.locator(".ws-party-member").first().locator(".ws-party-given")).toHaveCount(0);

    // A value, which wins over what the choices give
    await given.getByRole("button", { name: "Set a value of Vale" }).click();
    await expect(given.getByRole("combobox", { name: "Set", exact: true })).toBeFocused();
    await given.getByRole("combobox", { name: "Set", exact: true }).selectOption({ label: "Stride" });
    await given.getByRole("spinbutton", { name: "To", exact: true }).fill("75");
    await given.getByRole("button", { name: "Set", exact: true }).click();
    await expect(party.getByText("Vale's Stride is 75.")).toBeVisible();
    await expect(given).toContainText("Stride 75 (60 from the choices)");

    // An item, found by typing its name, and held where it can be
    await given.getByRole("button", { name: "Give Vale an item" }).click();
    await expect(given.getByRole("searchbox", { name: "Find an item" })).toBeFocused();
    // What it carries comes first, what it was made by after, under its own
    // heading, and both are given (Duel's schools are marked `record`)
    const headings = given.locator(".picker-group h4");
    await expect(headings).toHaveText([/^What a character carries \(\d+\)$/, /^What a character was made by, such as a background, class or skill \(\d+\)$/]);
    const rows = await given.locator(".picker-group").evaluateAll((groups) => groups.map((g) => g.querySelector("h4").textContent.split(" (")[0] + ": " + [...g.querySelectorAll(".picker-rows li")].map((li) => li.textContent).join("|")));
    expect(rows[0]).toContain("Lucky charm");
    expect(rows[0]).not.toContain("The Blade");
    expect(rows[1]).toContain("The Blade");
    await given.getByRole("searchbox", { name: "Find an item" }).fill("blade");
    await given.getByRole("group", { name: "Items" }).getByRole("button", { name: "The Blade", exact: true }).hover();
    // Its card is drawn below the list, as the maker draws an option's
    await expect(given.locator(".picker-peek .wz-card .sheet-form")).toHaveAttribute("data-place", "option");
    await expect(given.locator(".picker-peek")).toContainText("Where fighters learn their tricks.");
    await given.getByRole("group", { name: "Items" }).getByRole("button", { name: "The Blade", exact: true }).click();
    await expect(given.getByRole("combobox", { name: "Held in", exact: true })).toHaveValue("schools");
    await given.getByRole("button", { name: "Give", exact: true }).click();
    await expect(party.getByText("Vale holds The Blade, in Schools.")).toBeVisible();
    await expect(given).toContainText("The Blade, in Schools");

    // Both in the text: the value in Vale's block, the item after it
    await vale.getByRole("button", { name: "Open Vale in the blocks" }).click();
    const text = page.getByLabel("Text of party.charmrpg");
    await expect(text).toHaveValue(/entity "vale" \{[^}]*STRIDE += 75\n/);
    await expect(text).toHaveValue(/entity "vale_blade_school" \{\n  definition = blade_school\n  location += vale\n  holder += "schools"\n\}/);

    // Taken out again
    await page.getByRole("button", { name: "Party", exact: true }).click();
    await given.getByRole("button", { name: "Take back The Blade from Vale" }).click();
    await expect(party.getByText("The Blade is taken back from Vale.")).toBeVisible();
    await given.getByRole("button", { name: "Take out Vale's Stride" }).click();
    await expect(party.getByText("Vale's Stride is from the choices again.")).toBeVisible();
    await expect(given).toContainText("Nothing yet.");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Open party.charmrpg" }).click();
    await expect(page.getByLabel("Text of party.charmrpg")).not.toHaveValue(/STRIDE|blade_school/);

    // In the blocks, her choices are folded to what she is, open to their
    // steps, and open the character maker
    await page.getByLabel("View").selectOption("blocks");
    const fold = page.locator(".blk-choices-fold");
    await expect(fold.locator("summary")).toContainText("Made by the character maker: ");
    // read on the paper it sits on, in the light and the dark
    for (const scheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme: scheme });
      const ratio = await fold.locator("summary").evaluate((el) => {
        const rgb = (c) => c.match(/[\d.]+/g).map(Number);
        let back = el;
        while (back && rgb(getComputedStyle(back).backgroundColor)[3] === 0) back = back.parentElement;
        const lum = (c) => {
          const [r, g, b] = rgb(c).slice(0, 3).map((v) => {
            const x = v / 255;
            return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
          });
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const [a, b] = [lum(getComputedStyle(el).color), lum(getComputedStyle(back ?? document.body).backgroundColor)];
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      });
      expect(ratio, `the character maker's line, ${scheme}`).toBeGreaterThanOrEqual(4.5);
    }
    await page.emulateMedia({ colorScheme: "light" });
    const steps = fold.getByRole("group", { name: "choices of entity vale", exact: true });
    await expect(steps).toBeHidden();
    await fold.locator("summary").click();
    await expect(steps).toBeVisible();
    await fold.getByRole("button", { name: "Edit Vale in the character maker" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    await page.getByRole("button", { name: "Leave", exact: true }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a design's character is edited at Review, with its levels, and what is thrown away is said", async () => {
    // What a fifth edition scenario's play-test in the workshop found (see For a design in
    // docs/page/making-a-character.md)
    await firstScreen(gm);
    const page = gm.page;
    const name = `Levels ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Tryout" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Tryout Turns" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    const next = () => page.getByRole("button", { name: "Next", exact: true });
    const onTo = async (step) => {
      await next().click();
      await expect(page.locator(".wz-step h2")).toHaveText(step);
    };

    // A draft left half made says how far it got, and is thrown away saying so
    await party.getByRole("button", { name: "Make a character" }).click();
    // Levels are added at Review, said before the first step
    await expect(page.locator(".wz-bar h1")).toContainText("Made at the first level: add levels at Review");
    await page.locator(".wz-step").getByLabel("Name", { exact: true }).fill("Novice");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo("Roll");
    await page.getByRole("button", { name: "Leave", exact: true }).click();
    const novice = party.locator(".ws-party-member").filter({ hasText: "Novice" });
    await expect(novice).toContainText("At Roll, step 2 of 7");
    await novice.getByRole("button", { name: "Throw Novice away" }).click();
    await answered(page, "Throw away");
    await expect(party.getByText("Novice is thrown away.")).toBeVisible();
    await expect(novice).toHaveCount(0);

    // Pip, made and put in
    await party.getByRole("button", { name: "Make a character" }).click();
    await page.locator(".wz-step").getByLabel("Name", { exact: true }).fill("Pip");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo("Roll");
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    await expect(page.locator(".wz-throw")).toHaveCount(3);
    await onTo("Scores");
    // Each a roll of its own: not one which would swap another's
    for (const id of ["MIGHT", "GRACE", "WITS"]) {
      const pick = page.locator(`#wz-pick-${id}`);
      const value = await pick.locator("option:not([disabled])").evaluateAll((os) => os.find((o) => !o.textContent.includes("swap"))?.value);
      await pick.selectOption(value);
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    await onTo("Wares");
    await onTo("Portrait");
    await onTo("Story");
    await onTo("Review");
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Pip is in the design.")).toBeVisible();

    // Edit opens at Review, and a level added there is put in by the
    // character's name
    const pip = party.locator(".ws-party-member").filter({ hasText: "Pip" });
    await pip.getByRole("button", { name: "Edit Pip in the character maker" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    await page.getByRole("button", { name: "Add a level", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Where");
    await page.locator(".wz-pick").filter({ hasText: "The drill yard" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo("Review");
    const level = page.locator(".wz-wide .sheet-group").filter({ hasText: "Level" });
    await expect(level).toContainText("2");
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Pip is in the design.")).toBeVisible();

    // Opened again, Review's sheet has the level
    await pip.getByRole("button", { name: "Edit Pip in the character maker" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    await expect(level).toContainText("2");

    // Throwing the changes away says the character stays as it was
    await page.locator(".wz-bar").getByRole("button", { name: "Throw away changes" }).click();
    await expect(page.locator(".wz-bar")).toContainText("Throw these changes away? Pip stays in the design as it was.");
    await page.getByRole("button", { name: "Yes, throw the changes away" }).click();
    await expect(page.getByText("The changes are thrown away. Pip is in the design as it was.")).toBeVisible();
    await expect(pip.getByRole("button", { name: "Edit Pip in the character maker" })).toBeVisible();

    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("a test world already gone is Removed, and its row goes", async () => {
    const name = `Gone world ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    const design = made.body.id;
    try {
      const played = await api(gm, "POST", `/designs/${design}/play`, {});
      expect(played.status).toBe(201);
      await gm.page.goto(`/#design/${encodeURIComponent(design)}/files`);
      await gm.page.reload();
      const tests = gm.page.getByRole("region", { name: "Test worlds" });
      await expect(tests).toContainText(played.body.id);
      // Removed in another window, which this one hears nothing of
      expect((await api(gm, "DELETE", `/worlds/${played.body.id}`)).status).toBe(200);
      await tests.getByRole("button", { name: `Remove ${played.body.id}` }).click();
      await answered(gm.page, "Remove for good");
      await expect(tests).toContainText("None yet");
      await expect(tests).not.toContainText(played.body.id);
    } finally {
      await api(gm, "DELETE", `/designs/${design}?worlds=remove`);
    }
  });

  test("the first screen's designs load as waiting, the latest first, each with when, and Remove asks first", async ({ browser }) => {
    // Its own window model, as its requests are held back (see signedIn)
    const view = await signedIn(browser, "gm", { model: "window" });
    const stamp = Date.now().toString(36);
    const older = `Older ${stamp}`;
    const newer = `Newer ${stamp}`;
    const first = await api(gm, "POST", "/designs", { name: older, system: "duel", from: "duel_night" });
    expect(first.status).toBe(201);
    await view.page.waitForTimeout(1100);
    const second = await api(gm, "POST", "/designs", { name: newer, system: "duel", from: "duel_night" });
    expect(second.status).toBe(201);
    try {
      // Held while loading, the list is waiting, and says so to a screen reader
      let release;
      const released = new Promise((done) => (release = done));
      await view.page.route("**/api/v1/designs", async (route) => {
        await released;
        await route.continue();
      });
      await view.page.goto("/");
      const list = view.page.locator(".workshop-panel .designs");
      const loading = list.locator("li.loading");
      await expect(loading).toHaveText("Loading designs…");
      await expect(loading).toHaveAttribute("aria-busy", "true");
      await expect(loading).toHaveAttribute("role", "status");
      release();
      await expect(list.locator("li.loading")).toHaveCount(0);
      await view.page.unroute("**/api/v1/designs");
      const names = await list.locator(".design-name").allTextContents();
      expect(names.indexOf(newer)).toBeGreaterThanOrEqual(0);
      expect(names.indexOf(newer)).toBeLessThan(names.indexOf(older));
      const row = list.locator("li").filter({ hasText: newer });
      await expect(row).toContainText(/changed \d+ \w+ \d{4}/);
      await view.page.locator(".workshop-panel").screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-designs-list.png` });

      // Remove asks first, in the dialog: Cancel keeps the design
      await answerWith(view.page, "hold");
      await row.getByRole("button", { name: `Remove ${newer}` }).click();
      const dialog = view.page.locator("#ask-dialog");
      await expect(dialog).toContainText(`Remove ${newer}?`);
      await dialog.getByRole("button", { name: "Cancel" }).click();
      await expect(row).toBeVisible();
      expect((await api(gm, "GET", `/designs/${second.body.id}`)).status).toBe(200);
      // Removing it says so, and its row goes
      await row.getByRole("button", { name: `Remove ${newer}` }).click();
      await dialog.getByRole("button", { name: "Remove for good" }).click();
      await expect(view.page.getByRole("status").filter({ hasText: `${newer} is removed.` })).toBeVisible();
      await expect(list.locator("li").filter({ hasText: newer })).toHaveCount(0);
      await expect(list.locator("li").filter({ hasText: older })).toBeVisible();
      expect((await api(gm, "GET", `/designs/${second.body.id}`)).status).toBe(404);
      await view.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-design-removed.png` });
    } finally {
      await view.context.close();
      await api(gm, "DELETE", `/designs/${first.body.id}?worlds=remove`);
      await api(gm, "DELETE", `/designs/${second.body.id}?worlds=remove`);
    }
  });

  test("removing a design from inside it says it is removed on the first screen", async () => {
    const name = `Said removed ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    await gm.page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
    await gm.page.reload();
    await expect(gm.page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await gm.page.locator(".ws-more summary").click();
    await gm.page.getByRole("button", { name: "Remove design" }).click();
    await answered(gm.page, "Remove for good");
    await expect(gm.page.getByRole("status").filter({ hasText: `${name} is removed.` })).toBeVisible();
  });

  test("a GM plays a design, and plays it again", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Bonk tried ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const tests = page.getByRole("region", { name: "Test worlds" });
    await expect(tests).toContainText("None yet.");

    // Play makes a world from it, with the designer as its GM, and opens it
    await page.getByRole("button", { name: "Play", exact: true }).click();
    const heading = page.getByRole("heading", { level: 1 });
    await expect(heading).toHaveText(/^Charming · .+-test-1$/);
    const first = (await heading.textContent()).replace("Charming · ", "");
    await expect(page.getByRole("button", { name: "Timeline" })).toBeVisible();

    // Opened again after the page is reloaded, it still goes back there
    await page.reload();
    await expect(page.getByRole("button", { name: "Timeline" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Leave", exact: true })).toHaveCount(0);

    // Left, it goes back to the design it was made from
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(tests.getByRole("listitem")).toHaveText([new RegExp(`^${first} `)]);

    // Listed with its design, among the designer's worlds and in the workshop
    await firstScreen(gm);
    await expect(page.getByRole("button", { name: `${first} (GM, testing ${name})` })).toBeVisible();
    await workshop.getByRole("button", { name: `Open ${name}` }).click();
    await expect(tests.getByRole("listitem")).toHaveText([new RegExp(`^${first} `)]);

    // Played again, it says what it replaces, and does, asking nothing
    const again = page.getByRole("button", { name: `Play again (replaces ${first})` });
    await expect(again).toBeVisible();
    const asked = [];
    page.removeAllListeners("dialog");
    page.on("dialog", (d) => {
      asked.push(d.message());
      d.dismiss();
    });
    await again.click();
    await expect(heading).toHaveText(/^Charming · .+-test-2$/);
    const second = (await heading.textContent()).replace("Charming · ", "");
    expect(asked).toEqual([]);
    page.removeAllListeners("dialog");
    page.on("dialog", (d) => d.accept());
    await firstScreen(gm);
    await expect(page.getByRole("button", { name: new RegExp(`testing ${name}`) })).toHaveCount(1);
    await expect(page.getByRole("button", { name: new RegExp(`^${first} `) })).toHaveCount(0);

    // Play in a new world keeps the last too
    await workshop.getByRole("button", { name: `Open ${name}` }).click();
    await page.getByRole("button", { name: "Play in a new world" }).click();
    await expect(heading).not.toHaveText(`Charming · ${second}`);
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(tests.getByRole("listitem")).toHaveCount(2);
    // The newest first, so the one kept from before is last
    await expect(tests.getByRole("listitem").last()).toHaveText(new RegExp(`^${second} `));

    // Leaving nothing for the tests after: the design, and its world
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    const tried = (await api(gm, "GET", `/designs/${made.id}`)).body.worlds;
    for (const w of tried) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a design published is offered in New world, to its GM, and played for real", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Bonk shown ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await expect(page.getByRole("region", { name: "Test worlds" })).toContainText("To play it with a group, publish it.");

    // Published, it says so, and Publish becomes Publish again
    await page.getByRole("button", { name: "Publish", exact: true }).click();
    await expect(page.locator(".said", { hasText: "New world offers it" })).toContainText(`New world offers it as ${name} (yours, from the Workshop)`);
    await expect(page.locator(".ws-published")).toHaveText(/^Published: New world offers this design \(revision \d+\)$/);
    await expect(page.getByRole("button", { name: "Publish again" })).toBeVisible();
    // Changed after, it says since which revision, as a change kept
    const published = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const revision = (await api(gm, "GET", `/designs/${published.id}`)).body.revision;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    await text.press("ControlOrMeta+End");
    await text.pressSequentially("\n# Played on a Tuesday\n");
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(page.locator(".ws-published")).toHaveText(`Changed since revision ${revision} was published`);

    // Offered in New world, as theirs, and a world made from it
    await firstScreen(gm);
    await opened(page, "New world");
    const form = page.locator("form").filter({ hasText: "New world" });
    const offered = `${name} (yours, from the Workshop) · Uugh!`;
    await form.getByLabel("Scenario").selectOption({ label: offered });
    const id = `shown-${Date.now().toString(36)}`;
    await form.getByLabel("World id").fill(id);
    await form.getByLabel("World name").fill(id);
    await form.getByRole("button", { name: "Create" }).click();
    await page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(page.getByRole("heading", { name: `Charming · ${id}` })).toBeVisible();
    await expect(page.getByRole("button", { name: "Back to the design" })).toHaveCount(0);

    // Unpublished, New world no longer offers it, and the world goes on
    await firstScreen(gm);
    await workshop.getByRole("button", { name: `Open ${name}` }).click();
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Unpublish" }).click();
    await expect(page.locator(".said", { hasText: "Unpublished" })).toContainText("New world no longer offers it");
    await expect(page.getByRole("button", { name: "Publish", exact: true })).toBeVisible();
    await firstScreen(gm);
    await opened(page, "New world");
    await expect(form.getByLabel("Scenario").locator("option", { hasText: name })).toHaveCount(0);
    expect((await api(gm, "GET", `/worlds/${id}`)).status).toBe(200);

    expect((await api(gm, "DELETE", `/worlds/${id}`)).status).toBe(200);
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a change refused as stale is not kept, stops Leave, Play and Publish, and offers a way forward", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Bonk stale ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    await expect(text).toHaveValue(/scenario/);
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);

    // Another tab saves a newer revision
    const newer = (await api(gm, "GET", `/designs/${made.id}`)).body;
    const saved = await api(gm, "PUT", `/designs/${made.id}/files/scenario.charmrpg`, {
      text: `${newer.files["scenario.charmrpg"]}\n# Saved in another tab\n`,
      revision: newer.revision,
    });
    expect(saved.status).toBe(200);

    // A change here is refused, and says so, with the two ways forward
    await text.press("ControlOrMeta+End");
    await text.pressSequentially("\n# Mine\n");
    await expect(page.locator(".kept")).toHaveText("Not saved");
    const said = page.locator(".said", { hasText: "has changed since you read it" });
    await expect(said).toBeVisible();
    await expect(said.getByRole("button", { name: "Take the newer version" })).toBeVisible();
    await expect(said.getByRole("button", { name: "Keep mine as a copy" })).toBeVisible();

    // The tab warns of leaving with it
    const warns = () =>
      page.evaluate(() => {
        const event = new Event("beforeunload", { cancelable: true });
        window.dispatchEvent(event);
        return event.defaultPrevented;
      });
    expect(await warns()).toBe(true);

    // Leave, Play and Publish stop, and the message stands
    await page.locator(".ws-header").getByRole("button", { name: "Leave the workshop" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(text).toHaveValue(/# Mine/);
    await expect(said).toBeVisible();
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(said).toBeVisible();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Publish", exact: true }).click();
    await expect(said).toBeVisible();
    await expect(text).toHaveValue(/# Mine/);
    const read = (await api(gm, "GET", `/designs/${made.id}`)).body;
    expect(read.published).toBeUndefined();
    expect(read.worlds ?? []).toEqual([]);
    expect(read.files["scenario.charmrpg"]).not.toContain("# Mine");

    // Mine kept as a copy, so nothing is lost
    const downloading = page.waitForEvent("download");
    await said.getByRole("button", { name: "Keep mine as a copy" }).click();
    const download = await downloading;
    expect(download.suggestedFilename()).toMatch(/not kept\.txt$/);
    expect(require("fs").readFileSync(await download.path(), "utf8")).toContain("# Mine");

    // The newer version taken, after asking, drops this tab's change
    await said.getByRole("button", { name: "Take the newer version" }).click();
    await answered(page, "Take the newer version");
    await expect(text).toHaveValue(/# Saved in another tab/);
    await expect(text).not.toHaveValue(/# Mine/);
    await expect(page.locator(".kept")).toHaveText("Saved");
    expect(await warns()).toBe(false);

    // And Leave goes
    await page.locator(".ws-header").getByRole("button", { name: "Leave the workshop" }).click();
    await expect(workshop.getByRole("button", { name: "New design", exact: true })).toBeVisible();
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("removing a design removes its test worlds too, unless unticked", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const workshop = page.locator(".workshop-panel");
    const made = async (name) => {
      await firstScreen(gm);
      await workshop.getByRole("button", { name: "New design", exact: true }).click();
      await workshop.getByLabel("Name").first().fill(name);
      await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
      await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
      await workshop.getByLabel("Show me everything").check();
      await workshop.getByRole("button", { name: "Make it" }).click();
      await expect(page.getByLabel("Check")).toContainText("No errors.");
      await page.getByRole("button", { name: "Play", exact: true }).click();
      const heading = page.getByRole("heading", { level: 1 });
      await expect(heading).toHaveText(/-test-\d+$/);
      const world = (await heading.textContent()).replace("Charming · ", "");
      await page.getByRole("button", { name: "Back to the design" }).click();
      await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
      return world;
    };
    const removing = async (name, tick) => {
      await page.locator(".ws-more summary").click();
      await answerWith(page, "hold");
      await page.getByRole("button", { name: "Remove design" }).click();
      const dialog = page.locator("#ask-dialog");
      const choice = dialog.getByRole("checkbox", { name: /Remove its test worlds too/ });
      await expect(choice).toBeChecked();
      if (!tick) {
        await choice.uncheck();
      }
      await dialog.getByRole("button", { name: "Remove for good" }).click();
      await answerWith(page, "yes");
      await expect(page.getByText("Your characters")).toBeVisible();
    };

    const gone = await made(`Bonk gone ${Date.now().toString(36)}`);
    await removing("gone", true);
    expect((await api(gm, "GET", `/worlds/${gone}`)).status).toBe(404);

    const kept = await made(`Bonk kept ${Date.now().toString(36)}`);
    await removing("kept", false);
    expect((await api(gm, "GET", `/worlds/${kept}`)).status).toBe(200);
    expect((await api(gm, "DELETE", `/worlds/${kept}`)).status).toBe(200);
  });

  test("a wall drawn in a test world is taken back into the design", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Field drawn ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Play", exact: true }).click();
    const heading = page.getByRole("heading", { level: 1 });
    await expect(heading).toHaveText(/^Charming · .+-test-1$/);
    const world = (await heading.textContent()).replace("Charming · ", "");

    // The GM draws a wall in the world, as the Walls tool does
    const maps = (await api(gm, "GET", `/worlds/${world}/maps`)).body.maps;
    const wall = { kind: "wall", map: maps[0].id, add: { points: [{ x: "9", y: "1" }, { x: "9", y: "6" }], stops: ["move"] } };
    expect((await api(gm, "POST", `/worlds/${world}/edits`, wall)).status).toBe(200);

    // Back in the design, its maps are taken back
    await page.getByRole("button", { name: "Back to the design" }).click();
    await page.getByRole("button", { name: `Take the maps of ${world}` }).click();
    await answered(page, "Take the maps");
    await expect(page.locator(".said", { hasText: "Took field" })).toContainText(`Took Field from ${world} into the design.`);
    await expect(page.locator(".said", { hasText: "Took Field" })).not.toContainText("revision");
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    const files = (await api(gm, "GET", `/designs/${made.id}`)).body.files;
    expect(Object.values(files).join("\n")).toContain("points = [point(9, 1), point(9, 6)]");

    expect((await api(gm, "DELETE", `/worlds/${world}`)).status).toBe(200);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a GM draws a design's map with the map's tools, and it is taken into the design", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Field walled ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    const walls = async () => (Object.values((await api(gm, "GET", `/designs/${made.id}`)).body.files).join("\n").match(/\n  wall \{/g) ?? []).length;
    const before = await walls();

    // A world to draw in, which says how
    await page.getByRole("button", { name: "Draw the maps" }).click();
    await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
    const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");
    await page.locator(".map-toolbar").getByRole("button", { name: "Walls", exact: true }).click();
    const box = await page.locator(".map-ground").boundingBox();
    await page.mouse.click(box.x + box.width * 0.6, box.y + box.height * 0.2);
    await page.mouse.click(box.x + box.width * 0.6, box.y + box.height * 0.7);
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await api(gm, "GET", `/worlds/${world}/maps/${(await api(gm, "GET", `/worlds/${world}/maps`)).body.maps[0].id}`)).body.walls.length).toBeGreaterThan(before);

    // Back in the design, taking the maps is said yes to, and the
    // world made to draw in goes
    await page.getByRole("button", { name: "Back to the design" }).click();
    await answered(page, /^Take them, remove /);
    await expect(page.locator(".said", { hasText: "Took field" })).toBeVisible();
    expect(await walls()).toBe(before + 1);
    await expect(page.getByRole("region", { name: "Test worlds" })).toContainText("None yet.");
    expect((await api(gm, "GET", `/worlds/${world}`)).status).toBe(404);

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  /** A copy of Bonk Field, and a world made from it to draw in, opened. */
  async function drawing(prefix) {
    await firstScreen(gm);
    const page = gm.page;
    const name = `${prefix} ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    await page.getByRole("button", { name: "Draw the maps" }).click();
    await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
    const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");
    const map = (await api(gm, "GET", `/worlds/${world}/maps`)).body.maps[0].id;
    const text = async () => Object.values((await api(gm, "GET", `/designs/${made.id}`)).body.files).join("\n");
    return { page, made, world, map, text };
  }

  test("Back from drawing the maps, declined, says nothing was taken, and keeps the world", async () => {
    const { page, made, world } = await drawing("Field kept");
    const before = (await api(gm, "GET", `/designs/${made.id}`)).body.revision;
    // Asked in the page's own dialog; Leave them takes nothing
    await answerWith(page, "no");
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect.poll(async () => (await asked(page)).at(-1)?.no).toBe("Leave them");
    await answerWith(page, "yes");
    await expect(page.locator(".said", { hasText: "were not taken" })).toContainText(`The maps drawn in ${world} were not taken: the design is as it was.`);
    const tests = page.getByRole("region", { name: "Test worlds" });
    await expect(tests).toContainText(world);
    expect((await api(gm, "GET", `/designs/${made.id}`)).body.revision).toBe(before);
    // Left, it is offered back, as the design opens again too, marked as drawn in
    const left = tests.getByRole("group", { name: `Maps drawn in ${world}` });
    await expect(left).toContainText(`Maps drawn in ${world} were not taken.`);
    await page.reload();
    await expect(left).toBeVisible();
    await expect(tests.getByRole("listitem")).toHaveText([new RegExp(`^${world} drawing`)]);

    // Taken with nothing drawn, it says so, and saves no version
    await page.getByRole("button", { name: `Take the maps of ${world}` }).click();
    await answered(page, "Take the maps");
    await expect(page.locator(".said", { hasText: "Nothing was drawn" })).toContainText(`Nothing was drawn in ${world}`);
    expect((await api(gm, "GET", `/designs/${made.id}`)).body.revision).toBe(before);

    expect((await api(gm, "DELETE", `/worlds/${world}`)).status).toBe(200);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a door taken up with the Doors tool is taken out of the design with the maps", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Gate taken up ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_square" });
    expect(made.status).toBe(201);
    const text = async () => Object.values((await api(gm, "GET", `/designs/${made.body.id}`)).body.files).join("\n");
    expect(await text()).toContain('entity "gate" {');
    try {
      await page.goto(`/#design/${encodeURIComponent(made.body.id)}/files`);
      await page.reload();
      await page.getByRole("button", { name: "Draw the maps" }).click();
      await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
      const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");
      await page.locator(".map-toolbar").getByRole("button", { name: "Doors", exact: true }).click();
      await page.getByRole("button", { name: "Take up Gate" }).click();
      await expect.poll(async () => {
        const map = (await api(gm, "GET", `/worlds/${world}/maps`)).body.maps[0].id;
        return (await api(gm, "GET", `/worlds/${world}/maps/${map}`)).body.barriers.length;
      }).toBe(0);
      await page.getByRole("button", { name: "Back to the design" }).click();
      await answered(page, /^Take them, remove /);
      await expect(page.locator(".said", { hasText: "Took " })).toBeVisible();
      // Its block is gone, and the rest of the scenario stands
      const after = await text();
      expect(after).not.toContain('entity "gate" {');
      expect(after).toContain('entity "red" {');
      expect((await api(gm, "GET", `/designs/${made.body.id}`)).body.check?.ok ?? true).toBe(true);
    } finally {
      await api(gm, "DELETE", `/designs/${made.body.id}?worlds=remove`);
    }
  });

  test("a reminder drawn on an area or on cells is taken with the maps", async () => {
    const { page, made, world, map, text } = await drawing("Field reminded");
    const edit = async (body) => expect((await api(gm, "POST", `/worlds/${world}/edits`, body)).status).toBe(200);
    await edit({ kind: "region", map, name: "burrow", label: "The burrow", visible: true, cells: [{ x: "2", y: "2" }] });
    // As the Triggers tool's Add a trigger makes them
    await edit({ kind: "trigger", map, add: { on: "enter", region: "burrow", label: "The burrow", who: { kind: "seats" }, remind: "The rabbit bolts.", stop: false } });
    await edit({ kind: "trigger", map, add: { on: "enter", cells: [{ x: "5", y: "5" }], label: "the spot at 5, 5", who: { kind: "seats" }, remind: "A stone.", stop: false } });

    await page.getByRole("button", { name: "Back to the design" }).click();
    await answered(page, /^Take them, remove /);
    const said = page.locator(".said", { hasText: "Took field" });
    await expect(said).not.toContainText("Not taken");
    const written = await text();
    expect(written).toContain("where  = region.burrow");
    expect(written).toContain('remind = "The rabbit bolts."');
    // The one on cells is on an area made of them, hidden as a trap is
    expect(written).toContain('region "the_spot_at_5_5" {');
    expect(written).toContain("where  = region.the_spot_at_5_5");
    await expect(page.getByRole("region", { name: "Test worlds" })).not.toContainText(world);

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("Back from drawing the maps returns to the tab it was left from, and says where the party stands is kept", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Field returned ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    await page.getByRole("button", { name: "Guide me" }).click();
    await page.getByRole("button", { name: "Draw the maps" }).first().click();
    await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
    const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");
    // A character moved where the design does not say
    const maps = (await api(gm, "GET", `/worlds/${world}/maps`)).body;
    const tokens = (await api(gm, "GET", `/worlds/${world}/maps/${maps.maps[0].id}`)).body.tokens;
    const who = tokens.find((t) => t.name === "Uugh");
    const to = who.at.x === "3" ? "4" : "3";
    const moved = { kind: "place", entity: who.id, at: { x: to, y: "3" } };
    expect((await api(gm, "POST", `/worlds/${world}/edits`, moved)).status).toBe(200);

    await page.getByRole("button", { name: "Back to the design" }).click();
    await answered(page, /^Take them, remove /);
    await expect(page.locator(".said", { hasText: "Took" })).toContainText("is kept too, as where they start");
    await expect(page.getByRole("button", { name: "Guide me" })).toHaveAttribute("aria-pressed", "true");

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a file opens on its blocks beside pictures of its maps, and a picture opens its map in the map tools", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Field pictured ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    // A second map, in a file of its own
    const glade = 'map "glade" {\n  type    = place\n  name    = "Glade"\n  grid    = "square"\n  columns = 6\n  rows    = 4\n  scale   = 1\n\n  region "pond" {\n    label = "The pond"\n    cells = [point(1, 1), point(2, 1)]\n  }\n\n  site "field" {\n    at    = point(4, 2)\n    to    = entity.field\n    icon  = "town"\n    label = "Field"\n    found = true\n  }\n}\n';
    const revision = (await api(gm, "GET", `/designs/${made.id}`)).body.revision;
    expect((await api(gm, "PUT", `/designs/${made.id}/files/glade.charmrpg`, { text: glade, revision })).status).toBe(200);
    // The tile pictures the pictures of the maps fetch
    const fetched = [];
    const seen = (request) => {
      if (/\/tilesets\/.+\.webp/.test(request.url())) {
        fetched.push(request.url());
      }
    };
    page.on("request", seen);
    await page.reload();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();

    // The blocks first, the map's picture beside them, and no text
    await expect(page.getByLabel("View")).toHaveValue("blocks-maps");
    await expect(page.getByLabel("View").locator("option").first()).toHaveText("Blocks and maps");
    await expect(page.locator(".ws-pane-blocks .blk").first()).toBeVisible();
    await expect(page.getByLabel("Text of scenario.charmrpg")).toBeHidden();
    const maps = page.getByRole("region", { name: "Maps in this file" });
    const field = maps.getByRole("img", { name: /^Map of Field/ });
    await expect(field).toBeVisible();
    // Only this file's map
    await expect(maps.getByRole("img")).toHaveCount(1);
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-blocks-maps.png` });
    }
    // Drawn small, so each picture's small copy, by its stamp, and never
    // the whole picture
    page.off("request", seen);
    expect(fetched.length, "pictures fetched").toBeGreaterThan(0);
    for (const url of fetched) {
      expect(url, "a small copy, by its stamp").toMatch(/\/tilesets\/[a-z_]+\/small\/[a-z0-9_-]+\.webp\?v=[0-9a-f]{16}$/);
    }

    // Drawn with its grounds' pictures, the cave's floor and the grass:
    // within a cell the colours vary, as a picture's do and a colour's do
    // not, and the two grounds differ
    const block = (x, y) => field.evaluate((canvas, [x, y]) => {
      const side = canvas.width / 16;
      const size = Math.max(4, Math.floor(side / 2));
      const data = canvas.getContext("2d").getImageData(Math.floor((x + 0.5) * side - size / 2), Math.floor((y + 0.5) * side - size / 2), size, size).data;
      const mean = [0, 1, 2].map((c) => {
        let sum = 0;
        for (let i = c; i < data.length; i += 4) sum += data[i];
        return sum / (data.length / 4);
      });
      let spread = 0;
      for (let i = 0; i < data.length; i += 4) {
        spread += [0, 1, 2].reduce((d, c) => d + (data[i + c] - mean[c]) ** 2, 0);
      }
      return { mean, spread: Math.sqrt(spread / (data.length / 4) / 3) };
    }, [x, y]);
    await expect.poll(async () => (await block(3, 1)).spread, { message: "the cave's floor is a picture" }).toBeGreaterThan(3);
    const [cave, grass] = [await block(3, 1), await block(10, 1)];
    expect(grass.spread, "the grass is a picture").toBeGreaterThan(3);
    expect(cave.mean.some((v, i) => Math.abs(v - grass.mean[i]) > 20), `cave ${cave.mean}, grass ${grass.mean}`).toBe(true);

    // The other file has the other map, its area named
    await page.getByRole("button", { name: "Open glade.charmrpg" }).click();
    const pond = maps.getByRole("img", { name: "Map of Glade; areas: The pond; places: Field" });
    await expect(pond).toBeVisible();
    await expect(maps.getByRole("img")).toHaveCount(1);
    // Its site drawn as the map draws one: a pale ring at the top of its
    // cell, paler than anything else on a map with no grounds
    const ring = await pond.evaluate((canvas) => {
      const side = canvas.width / 6;
      const [x, y] = [4.5 * side, (2.5 - 0.3) * side];
      const size = Math.max(4, Math.floor(side * 0.36));
      const data = canvas.getContext("2d").getImageData(Math.floor(x - size / 2), Math.floor(y - size / 2), size, size).data;
      let pale = 0;
      for (let i = 0; i < data.length; i += 4) {
        pale += data[i] > 245 && data[i + 1] > 245 && data[i + 2] > 240 ? 1 : 0;
      }
      return pale;
    });
    expect(ring, "the site's ring").toBeGreaterThan(0);
    const ratio = () => pond.evaluate((canvas) => canvas.width / canvas.height);
    expect(await ratio()).toBeCloseTo(6 / 4, 1);

    // Changed in the text, the picture follows once it is saved
    await page.getByLabel("View").selectOption("text-blocks");
    const text = page.getByLabel("Text of glade.charmrpg");
    await text.fill(glade.replace("columns = 6", "columns = 12"));
    await expect(page.locator(".ws-header .kept")).toHaveText("Saved");
    await page.getByLabel("View").selectOption("blocks-maps");
    await expect.poll(ratio).toBeCloseTo(12 / 4, 1);

    // A picture opens its own map in the map tools
    await maps.getByRole("button", { name: "Open in the map tools" }).click();
    await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
    const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");
    const opened = (await api(gm, "GET", `/worlds/${world}/maps`)).body.maps.find((m) => m.name === "Glade");
    await expect(page.getByRole("combobox", { name: "Map", exact: true })).toHaveValue(String(opened.id));
    await expect(page.locator(".map-ground")).toBeVisible();
    // The hint says what the Overlay shows, and Regions is on while drawing,
    // each area's name in a layer over the walls and doors
    await expect(page.getByText("Overlay switches on what only you see").first()).toBeVisible();
    const pondName = page.locator(".map-names .map-overlay-name", { hasText: "The pond" });
    await expect(pondName).toBeVisible();
    // At the middle of the pond, not its first cell, and sized from its width
    // (cells 1 and 2 of 12 columns: 2 cells in, where its first cell's
    // middle is 1.5)
    const spots = await page.evaluate(() => {
      const ground = document.querySelector(".map-ground").getBoundingClientRect();
      const name = document.querySelector(".map-names .map-overlay-name").getBoundingClientRect();
      return { at: (name.x + name.width / 2 - ground.x) / (ground.width / 12), high: name.height / (ground.width / 12) };
    });
    expect(Math.abs(spots.at - 2), "at the pond's middle").toBeLessThan(0.2);
    expect(spots.high, "a name a third of a cell high or more").toBeGreaterThan(0.3);
    const over = await page.locator(".map-world").evaluate((world) => {
      const at = (name) => [...world.children].indexOf(world.querySelector(name));
      return at(".map-names") > at(".map-edges") && at(".map-edges") >= 0;
    });
    expect(over, "names over the walls").toBe(true);

    expect((await api(gm, "DELETE", `/worlds/${world}`)).status).toBe(200);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a map's cells are said by how many in the blocks, picked on the map, and written as rectangles", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Cells picked ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const glade = 'map "glade" {\n  type    = place\n  name    = "Glade"\n  grid    = "square"\n  columns = 6\n  rows    = 4\n  scale   = 1\n\n  region "pond" {\n    label = "The pond"\n    cells = [point(1, 1), point(2, 1)]\n  }\n}\n';
    const revision = (await api(gm, "GET", `/designs/${made.id}`)).body.revision;
    expect((await api(gm, "PUT", `/designs/${made.id}/files/glade.charmrpg`, { text: glade, revision })).status).toBe(200);
    const written = async () => (await api(gm, "GET", `/designs/${made.id}`)).body.files["glade.charmrpg"];
    await page.reload();
    await page.getByRole("button", { name: "Open glade.charmrpg" }).click();

    // Said by how many, not as a line of points, in the map's regions,
    // folded as the pond says only where it is
    await page.locator(".ws-pane-blocks details.blk-areas summary", { hasText: "Regions (1): The pond" }).click();
    const cells = page.locator(".ws-pane-blocks .sock.s-cells");
    await expect(cells).toHaveCount(1);
    await expect(cells).toContainText("2 cells");
    await expect(cells).not.toContainText("point(");

    // Picked on the map: dragged over two rows, then a cell taken out
    await cells.getByRole("button", { name: /^Pick cells of region pond of map glade on the map: 2 cells$/ }).click();
    const dialog = page.locator("#dialog");
    await expect(dialog.getByRole("img", { name: "The map, 2 cells of region pond of map glade marked" })).toBeVisible();
    const map = dialog.locator(".blk-cells-map");
    await expect(dialog.getByRole("status")).toHaveText("2 cells chosen");
    const box = await map.boundingBox();
    const side = box.width / 6;
    expect(box.height / side).toBeCloseTo(4, 1);
    const centre = (x, y) => [box.x + (x + 0.5) * side, box.y + (y + 0.5) * side];
    await page.mouse.move(...centre(1, 2));
    await page.mouse.down();
    await page.mouse.move(...centre(3, 2), { steps: 8 });
    await page.mouse.move(...centre(3, 3), { steps: 4 });
    await page.mouse.move(...centre(1, 3), { steps: 8 });
    await page.mouse.up();
    await expect(dialog.getByRole("status")).toHaveText("8 cells chosen");
    await page.mouse.click(...centre(1, 1));
    await expect(dialog.getByRole("status")).toHaveText("7 cells chosen");
    // The cells chosen are marked, those not chosen are not
    const at = (x, y) => map.evaluate((canvas, [x, y]) => {
      const side = canvas.width / 6;
      return [...canvas.getContext("2d").getImageData(Math.floor((x + 0.5) * side), Math.floor((y + 0.5) * side), 1, 1).data].slice(0, 3).join(",");
    }, [x, y]);
    expect(await at(2, 3)).toBe(await at(3, 2));
    expect(await at(4, 2)).not.toBe(await at(3, 2));
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-cells-picked.png` });
    }
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(dialog).toBeHidden();

    // Written as one rectangle and a point, and said again by how many
    await expect(cells).toContainText("7 cells");
    await expect(page.locator(".ws-header .kept")).toHaveText("Saved");
    await expect.poll(written).toContain("cells = [point(2, 1), rect(point(1, 2), point(3, 3))]");

    // As text, to change there, then said by how many again
    await cells.getByRole("button", { name: "cells of region pond of map glade as text" }).click();
    const text = page.getByLabel("cells of region pond of map glade", { exact: true });
    await expect(text).toBeFocused();
    await expect(text).toHaveValue("[point(2, 1), rect(point(1, 2), point(3, 3))]");
    await text.fill("[rect(point(0, 0), point(5, 3))]");
    await text.press("Tab");
    await expect(cells).toContainText("24 cells, 0, 0 to 5, 3");
    await expect.poll(written).toContain("cells = [rect(point(0, 0), point(5, 3))]");

    // A list worked out is shown as written
    const revised = (await api(gm, "GET", `/designs/${made.id}`)).body.revision;
    const worked = glade.replace("cells = [point(1, 1), point(2, 1)]", "cells = concat([point(1, 1)], [point(2, 1)])");
    expect((await api(gm, "PUT", `/designs/${made.id}/files/glade.charmrpg`, { text: worked, revision: revised })).status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Open glade.charmrpg" }).click();
    await expect(page.locator(".ws-pane-blocks .blk").first()).toBeVisible();
    await expect(page.locator(".ws-pane-blocks .sock.s-cells input")).toHaveValue("concat([point(1, 1)], [point(2, 1)])");

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a map's blocks which say where things are are folded by kind in the blocks, opened by a click, an add or a problem gone to", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Areas folded ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();

    // The field's three grounds, one line, closed, and its two walls,
    // which have no names
    const blocks = page.locator(".ws-pane-blocks");
    const grounds = blocks.locator("details.blk-areas", { hasText: "Grounds" });
    await expect(grounds.locator("summary")).toHaveText("Grounds (3): cave, earth, tall grass");
    await expect(grounds).not.toHaveAttribute("open", "");
    await expect(grounds.locator(".sock.s-cells").first()).toBeHidden();
    const walls = blocks.locator("details.blk-areas", { hasText: "Walls" });
    await expect(walls.locator("summary")).toHaveText("Walls (2)");
    await expect(walls.getByRole("group", { name: /^wall/ }).first()).toBeHidden();

    // A click opens it to its blocks
    await grounds.locator("summary").click();
    await expect(grounds.locator(".sock.s-cells")).toHaveCount(3);
    await expect(grounds.locator(".sock.s-cells").first()).toBeVisible();
    await grounds.locator("summary").click();
    await expect(grounds.locator(".sock.s-cells").first()).toBeHidden();

    // Terrain added is in sight, in a fold of its own, opened
    await blocks.getByLabel("Name of a new terrain in map field").fill("bog");
    await blocks.getByRole("button", { name: "Add the terrain to map field" }).click();
    const terrain = blocks.locator("details.blk-areas", { hasText: "Terrain" });
    await expect(terrain.locator("summary")).toHaveText("Terrain (1): bog");
    await expect(terrain).toHaveAttribute("open", "");
    await expect(terrain.getByRole("group", { name: /^terrain bog/ })).toBeVisible();
    // and the grounds stay as they were left
    await expect(grounds).not.toHaveAttribute("open", "");
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-areas-folded.png` });
    }

    // A problem in a closed fold is counted on its line, and gone to from
    // the Check, opens it (the bog, with no cells yet, is one too)
    await expect(page.locator(".ws-header .kept")).toHaveText("Saved, with errors");
    const design = (await api(gm, "GET", `/designs/${made.id}`)).body;
    // with two regions: one which says only where it is, folded, and one
    // which says who sees it, not; a wall which stops only moving, not
    // folded; two entries, folded; and a way on, folded, and a reminder,
    // not
    const regions = [
      '  region "den" {\n    label = "The den"\n    cells = [point(1, 1)]\n  }\n',
      '  region "stash" {\n    cells   = [point(2, 2)]\n    visible = false\n  }\n',
      '  wall {\n    points = [point(10, 0), point(10, 2)]\n    stops  = ["move"]\n  }\n',
      "  entry {\n    at = point(9, 4)\n  }\n",
      "  entry {\n    from = entity.field\n    at   = point(15, 4)\n  }\n",
      '  trigger "hole" {\n    label  = "The hole"\n    where  = region.den\n    on     = "stop"\n    repeat = "each"\n\n    effect "move" {\n      entity = trigger.entity\n      to     = entity.field\n    }\n  }\n',
      '  trigger "smell" {\n    where  = region.den\n    on     = "enter"\n    remind = "It smells of bear."\n  }\n',
    ].join("\n") + "\n";
    const text = design.files["scenario.charmrpg"].replace("point(6, 3), point(6, 4)", "point(6, 3), point(96, 4)").replace("  # The rock of the cave", `${regions}  # The rock of the cave`);
    expect(text).toContain('region "stash"');
    expect((await api(gm, "PUT", `/designs/${made.id}/files/scenario.charmrpg`, { text, revision: design.revision })).status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await expect(grounds.locator(".blk-areas-trouble")).toHaveText(/1 problem/);
    const kept = blocks.locator("details.blk-areas", { hasText: "Regions" });
    await expect(kept.locator("summary")).toHaveText("Regions (1): The den");
    await expect(kept).not.toHaveAttribute("open", "");
    await expect(blocks.getByRole("group", { name: /^region stash/ })).toBeVisible();
    await expect(walls.locator("summary")).toHaveText("Walls (2)");
    await expect(blocks.getByRole("group", { name: /^wall/, includeHidden: true })).toHaveCount(3);
    await expect(blocks.getByRole("group", { name: /^wall/ })).toHaveCount(1);
    await expect(blocks.getByRole("group", { name: /^wall/ }).filter({ hasText: "stopping" })).toBeVisible();
    await expect(blocks.locator("details.blk-areas", { hasText: "Entries" }).locator("summary")).toHaveText("Entries (2): at 9, 4, from field");
    await expect(blocks.locator("details.blk-areas", { hasText: "Ways on" }).locator("summary")).toHaveText("Ways on (1): The hole");
    await expect(blocks.getByRole("group", { name: /^trigger smell/ })).toBeVisible();
    await expect(grounds).not.toHaveAttribute("open", "");
    const line = text.split("\n").findIndex((l) => l.includes("point(96, 4)")) + 1;
    await page.getByLabel("Check").getByRole("button", { name: `in scenario.charmrpg, line ${line}` }).first().click();
    await expect(grounds).toHaveAttribute("open", "");
    await expect(grounds.locator(".sock.s-cells").nth(1)).toBeVisible();

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a wall's corners are said as where it goes in the blocks, and picked on the map, corner by corner or edge by edge", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Walls picked ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Bonk Field" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    const files = async () => (await api(gm, "GET", `/designs/${made.id}`)).body.files;
    const hexes = 'map "marsh" {\n  type        = place\n  name        = "Marsh"\n  grid        = "hex"\n  columns     = 6\n  rows        = 4\n  scale       = 1\n  orientation = "flat"\n\n  wall {\n    points = [[1, 1, 0]]\n  }\n}\n';
    const revision = (await api(gm, "GET", `/designs/${made.id}`)).body.revision;
    expect((await api(gm, "PUT", `/designs/${made.id}/files/marsh.charmrpg`, { text: hexes, revision })).status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();

    // The cave's wall said as where it goes, not as points
    const blocks = page.locator(".ws-pane-blocks");
    await blocks.locator("details.blk-areas summary", { hasText: "Walls (2)" }).click();
    const wall = blocks.locator(".sock.s-corners").first();
    await expect(wall).toContainText("6, 0 to 6, 3");
    await expect(wall).not.toContainText("point(");

    // Picked again, corner by corner, one taken back
    await wall.getByRole("button", { name: "Pick points of wall of map field on the map: 6, 0 to 6, 3" }).click();
    const dialog = page.locator("#dialog");
    const status = dialog.getByRole("status");
    await expect(status).toHaveText("6, 0 to 6, 3");
    await dialog.getByRole("button", { name: "Clear" }).click();
    await expect(status).toHaveText("no corners");
    const map = dialog.locator(".blk-cells-map");
    const box = await map.boundingBox();
    const side = box.width / 16;
    expect(box.height / side).toBeCloseTo(8, 1);
    // Near each corner, not on it, as a click finds the nearest
    const corner = (x, y) => map.click({ position: { x: x * side + side * 0.2, y: y * side - side * 0.15 } });
    await corner(2, 2);
    await expect(status).toHaveText("1 corner, 2, 2");
    await corner(4, 2);
    await corner(4, 4);
    await expect(status).toHaveText("2 sides, 2, 2 to 4, 4");
    await dialog.getByRole("button", { name: "Take back the last corner" }).click();
    await expect(status).toHaveText("2, 2 to 4, 2");
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/workshop-wall-picked.png` });
    }
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(wall).toContainText("2, 2 to 4, 2");
    await expect.poll(async () => (await files())["scenario.charmrpg"]).toContain("points = [point(2, 2), point(4, 2)]");

    // On a hex map, edge by edge: the one there taken off, another put on
    await page.getByRole("button", { name: "Open marsh.charmrpg" }).click();
    await blocks.locator("details.blk-areas summary", { hasText: "Walls (1)" }).click();
    const edges = blocks.locator(".sock.s-corners");
    await expect(edges).toContainText("1 edge");
    await edges.getByRole("button", { name: /^Pick points of wall of map marsh on the map/ }).click();
    const middle = (edge) =>
      map.evaluate(async (canvas, edge) => {
        const { shapeOf } = await import(new URL("mapgeometry.js", document.baseURI).href);
        const shape = shapeOf({ kind: "hex", columns: 6, rows: 4, orientation: "flat" });
        const [a, b] = shape.edge(edge);
        const scale = canvas.getBoundingClientRect().width / shape.width;
        // A little into the cell it is written from, so it is that cell's
        const c = shape.centre(edge);
        const [x, y] = [(a.x + b.x) / 2, (a.y + b.y) / 2];
        return { x: (x + (c.x - x) * 0.2) * scale, y: (y + (c.y - y) * 0.2) * scale };
      }, edge);
    await map.click({ position: await middle([1, 1, 0]) });
    await expect(status).toHaveText("no edges");
    await map.click({ position: await middle([1, 1, 1]) });
    await expect(status).toHaveText("1 edge");
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect.poll(async () => (await files())["marsh.charmrpg"]).toContain("points = [[1, 1, 1]]");

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a trap made with Add a trigger is taken as its block, and the blocks show its values as slots", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Traps drawn ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Traps" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    await page.getByRole("button", { name: "Draw the maps" }).click();
    await expect(page.getByText("Draw the maps with the map's tools").first()).toBeVisible();
    const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");

    // A trap on the door's area, chosen: its name is all that is typed
    const ground = await page.locator(".map-ground").boundingBox();
    await page.mouse.click(ground.x + ground.width * (4.5 / 12), ground.y + ground.height * (1.5 / 8), { button: "right" });
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
    await dialog.getByLabel("Where").selectOption({ label: "The door" });
    await dialog.getByLabel("Who").selectOption({ label: "Any fighter" });
    await dialog.getByRole("radio", { name: "A trap" }).check();
    await dialog.getByLabel("What it is").fill("A pit opens");
    await dialog.getByLabel("Harm").selectOption({ label: "3" });
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
    // Said where the GM is looking
    await expect(page.getByText(/^Added a trap at .+\.$/)).toBeVisible();

    await page.getByRole("button", { name: "Back to the design" }).click();
    await answered(page, /^Take them, remove /);
    await expect(page.locator(".said", { hasText: "Took" })).toBeVisible();
    const files = (await api(gm, "GET", `/designs/${made.id}`)).body.files;
    const written = Object.values(files).join("\n");
    expect(written).toMatch(/where\s*=\s*region\.door/);
    expect(written).toMatch(/who\s*=\s*is_a\(each, entity_type\.fighter\)/);
    expect(written).toMatch(/event\s*=\s*trap_sprung/);
    expect(written).toMatch(/name\s*=\s*"A pit opens"/);
    expect(written).toMatch(/harm\s*=\s*3/);
    // A value left at its default is not written
    expect(written).not.toMatch(/dc\s*=\s*15/);
    expect(written).not.toMatch(/hidden\s*=\s*false/);
    expect((await api(gm, "GET", `/worlds/${world}`)).status).toBe(404);

    // In the blocks: a slot for each value, by its label, with its
    // options and its default shown
    const file = Object.keys(files).find((k) => files[k].includes("A pit opens"));
    await page.getByRole("button", { name: `Open ${file}` }).click();
    await page.getByLabel("View").selectOption("blocks");
    const text = page.getByLabel(`Text of ${file}`);
    const slot = (key) => page.locator(`input[aria-label^="${key} of args of effect emit of trigger"]:not([aria-label*="tripwire"])`);
    await expect(slot("name")).toHaveValue("A pit opens");
    await expect(slot("harm")).toHaveValue("3");
    await expect(page.locator(".blk-name", { hasText: "What it is" }).last()).toBeVisible();
    await expect(page.locator(".blk-name", { hasText: "DC" }).last()).toBeVisible();
    await expect(slot("dc")).toHaveValue("");
    await expect(slot("dc")).toHaveAttribute("placeholder", "default 15");
    const options = await slot("harm").getAttribute("list");
    await expect(page.locator(`datalist[id="${options}"] option`)).toHaveCount(3);
    await slot("dc").fill("12");
    await slot("dc").press("Enter");
    await expect(text).toHaveValue(/dc\s*=\s*12/);

    // Who, as a choice: the kind it was made with, and the others
    const who = page.locator('select[aria-label^="who of trigger"]:not([aria-label*="tripwire"])');
    await expect(who).toHaveValue("type:fighter");
    await who.selectOption({ label: "Any monster" });
    await expect(text).toHaveValue(/who\s*=\s*is_a\(each, entity_type\.monster\)/);
    await who.selectOption({ label: "Any character" });
    await expect(text).not.toHaveValue(/who\s*=\s*is_a\(each, entity_type\.monster\)/);
    await expect(page.locator('select[aria-label^="who of trigger"]:not([aria-label*="tripwire"])')).toHaveValue("seats");

    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("Draw the maps on a design with errors says why in a GM's words, and on one with no map how to make one", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const workshop = page.locator(".workshop-panel");
    // A new design has no party yet, which is its one error
    const name = `Crypt start ${Date.now().toString(36)}`;
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("player");
    // The header says how many errors, and leads to what puts it right, not
    // "Saved, with errors" alone (a play-test found it grey and unclickable)
    const errors = page.locator(".ws-header").getByRole("button", { name: "1 error: no characters yet" });
    await expect(errors).toBeVisible();
    await errors.click();
    await expect(page.getByRole("region", { name: "Step", exact: true }).getByRole("heading", { name: "1 The table" })).toBeVisible();
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Draw the maps" }).click();
    const said = page.locator(".said.error", { hasText: "Draw the maps" });
    await expect(said).toContainText(/Draw the maps makes a world from the design, so the design must have no errors first\. It has \d+, listed under Check\./);
    await expect(said).toContainText("A world needs its party first");
    await expect(said).not.toContainText("^");
    // In a GM's words, not the language's (a play-test found `players = [hero]`
    // and "each an `entity`"), with the way to the guide's step which makes them
    await expect(said).not.toContainText("players");
    await expect(said).not.toContainText("`");
    await said.getByRole("button", { name: "Make a character" }).click();
    await expect(page.getByRole("region", { name: "Step", exact: true }).getByRole("heading", { name: "1 The table" })).toBeVisible();
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByRole("region", { name: "Test worlds" })).toContainText("None yet.");
    let made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);

    // Morning Bonk has no map with a grid, so the world says how to make one
    await firstScreen(gm);
    const plain = `Bonk unmapped ${Date.now().toString(36)}`;
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(plain);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByLabel("Check")).toContainText("No errors.");
    await page.getByRole("button", { name: "Draw the maps" }).click();
    // It offers Add a place… before making a test world, which still can be
    const offer = page.getByRole("dialog");
    await expect(offer).toContainText("The design has no place with a map yet");
    await offer.getByRole("button", { name: "Add a place…" }).click();
    await expect(offer).toBeHidden();
    await expect(page.locator(".pl-view").getByRole("heading", { name: "Places and maps" })).toBeVisible();
    await page.getByRole("button", { name: "Files" }).click();
    await page.getByRole("button", { name: "Draw the maps" }).click();
    await offer.getByRole("button", { name: "Make a test world anyway" }).click();
    await expect(page.getByText("The design has no map with a grid yet").first()).toContainText("Add a map..., under The world, makes a place with its grid");
    const world = (await page.getByRole("heading", { level: 1 }).textContent()).replace("Charming · ", "");
    made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === plain);
    expect((await api(gm, "DELETE", `/worlds/${world}`)).status).toBe(200);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });

  test("a player is not offered the workshop, and the server refuses it", async () => {
    await firstScreen(player);
    await expect(player.page.locator(".workshop-panel")).toHaveCount(0);
    const said = await api(player, "GET", "/designs");
    expect(said.status).toBe(403);
  });
});
