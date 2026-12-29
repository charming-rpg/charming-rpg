// Blocks, in the workshop: a file's rules drawn as blocks from the shapes
// the language declares, each change made to the text, and the text
// followed (see docs/STUDY_BLOCK_EDITOR.md).
const { expect, test } = require("@playwright/test");
const { answered, answerWith, asked, firstScreen, passOn, showText, signedIn } = require("./helpers");

test.describe("blocks", () => {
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

  /** Leaves nothing for the tests after, whose first screen lists designs. */
  const removed = async (page, name) => {
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
    await expect(page.locator(".workshop-panel")).not.toContainText(name);
  };

  test("a GM changes a rule as blocks, and the text follows", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Bonk blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");

    // A rule as a block, from its shape: what it hears, its condition, and
    // its effects, each a block of its own
    const rule = page.getByRole("region", { name: "rule rabbit_bonked" });
    await expect(rule.getByLabel("on of rule rabbit_bonked")).toHaveValue("bonked");
    await expect(rule.getByLabel("when of rule rabbit_bonked")).toHaveValue("trigger.target == entity.rabbit");
    const ending = rule.getByRole("group", { name: "effect end_scenario of rule rabbit_bonked" });
    // Text is shown without its quotes
    await expect(ending.getByLabel("message of effect end_scenario of rule rabbit_bonked")).toHaveValue("Uugh eat tonight!");
    // What it touches, from the design's graph
    await expect(rule.locator(".blk-touch", { hasText: "hears bonked" })).toBeVisible();
    // Every kind of block is drawn by its shape: an entity, with its own
    // attributes by name, and a way to add another
    const rabbit = page.getByRole("region", { name: "entity rabbit" });
    await expect(rabbit.getByLabel("type of entity rabbit")).toHaveValue("creature");
    await expect(rabbit.getByLabel("LIF of entity rabbit")).toHaveValue("2");
    // Its name first, then what it is and its id; its attributes by the
    // game's labels; and in its sort's colour, a creature not a character
    await expect(rabbit.locator(".blk-title")).toContainText(":rabbit");
    await expect(rabbit.getByLabel("name of entity rabbit")).toHaveValue("Rabbit");
    await expect(rabbit.locator(".blk-name", { hasText: "Life" })).toBeVisible();
    const look = (block) => block.evaluate((n) => [...n.classList].find((c) => c.startsWith("k-look-")) ?? null);
    const uugh = page.getByRole("region", { name: "entity uugh" });
    expect(await look(rabbit)).not.toBeNull();
    expect(await look(rabbit)).not.toBe(await look(uugh));
    await rabbit.getByLabel("Name of a new attribute of entity rabbit").fill("WARY");
    await rabbit.getByLabel("Value of a new attribute of entity rabbit").fill("1");
    await rabbit.getByRole("button", { name: "Add the attribute to entity rabbit" }).click();
    await expect(text).toHaveValue(/WARY\s*=\s*1/);

    // A new block, from the foot of the canvas, in words: its kind a choice
    // which looks like one, and its name as long as it is typed
    const newLine = page.locator(".blk-new-block");
    await expect(newLine).toContainText(/^New .* called /);
    const newKind = page.getByLabel("Kind of a new block");
    await expect(newKind).not.toHaveClass(/blk-more/);
    expect(await newKind.evaluate((n) => getComputedStyle(n).appearance)).not.toBe("none");
    await newKind.selectOption("entity");
    const newName = page.getByLabel("Name of a new block");
    const long = "the_warden_wakes_when_the_bell_rings_out";
    await newName.fill(long);
    // Its size, which every browser reads, and all of it in sight
    expect(Number(await newName.getAttribute("size"))).toBeGreaterThanOrEqual(long.length);
    expect(await newName.evaluate((n) => n.scrollWidth <= n.clientWidth)).toBe(true);
    await newName.fill("pebble");
    await page.getByRole("button", { name: "Add the block" }).click();
    await expect(text).toHaveValue(/entity "pebble" \{\s*\}/);
    // With no name, it is titled by its id, with a socket to give it one
    const pebble = page.getByRole("region", { name: "entity pebble" });
    await expect(pebble.locator(".blk-title-id")).toHaveText("pebble");
    await expect(pebble.locator(".blk-title .blk-name-tag")).toHaveCount(0);
    const pebbleName = pebble.getByLabel("name of entity pebble");
    await expect(pebbleName).toHaveValue("");
    await pebbleName.fill("Pebble");
    await pebbleName.press("Enter");
    await expect(text).toHaveValue(/entity "pebble" \{\s*name\s*=\s*"Pebble"/);
    // Named, it is titled by its name, then its id
    await expect(pebble.locator(".blk-title-id")).toHaveCount(0);
    await expect(pebble.locator(".blk-title")).toContainText(":pebble");

    // An effect added from its shape: what it needs is asked for
    await rule.getByLabel("Add an effect to rule rabbit_bonked").selectOption("emit");
    await expect(text).toHaveValue(/effect "emit" \{\s*\}/);
    const emit = rule.getByRole("group", { name: "effect emit of rule rabbit_bonked" });
    const event = emit.getByLabel("event of effect emit of rule rabbit_bonked");
    await expect(emit.locator(".sock.needed")).toBeVisible();
    await event.fill("event.calm_down");
    await event.press("Enter");
    await expect(text).toHaveValue(/effect "emit" \{\s*event\s*=\s*event\.calm_down\s*\}/);

    // A socket says at once when what is written cannot be what it takes
    await emit.getByLabel("Add to effect emit of rule rabbit_bonked").selectOption("when");
    const when = emit.getByLabel("when of effect emit of rule rabbit_bonked");
    await when.fill("3");
    await expect(emit.getByText("A condition goes here")).toBeVisible();
    await expect(when).toHaveClass(/misfit/);
    await when.fill("true");
    await expect(emit.getByText("A condition goes here")).toBeHidden();

    // Quotes in a socket for a condition are shown, and do not fit; kept,
    // the server's check says why at the block, and what the rule touches
    // is still said, though the design does not load
    await when.fill('"soon"');
    await when.press("Enter");
    await expect(text).toHaveValue(/when\s*=\s*"soon"/);
    await expect(emit.getByLabel("when of effect emit of rule rabbit_bonked")).toHaveValue('"soon"');
    await expect(emit.getByText("A condition goes here")).toBeVisible();
    // The page's requests go through its worker, so the view says when what it
    // has fetched is of the design which does not load. Not how many times it
    // has fetched: a change made just before may be kept only now
    await expect(page.locator(".blk-view")).toHaveAttribute("data-loads", "false");
    await expect(emit.locator(".blk-problems")).toContainText("must be true or false");
    await expect(rule.locator(".blk-touch", { hasText: "hears bonked" })).toBeVisible();
    await emit.getByLabel("when of effect emit of rule rabbit_bonked").fill("true");
    await emit.getByLabel("when of effect emit of rule rabbit_bonked").press("Enter");
    await expect(text).toHaveValue(/when\s*=\s*true/);
    // Emptied, an optional socket takes its field out of the text
    await emit.getByLabel("when of effect emit of rule rabbit_bonked").fill("");
    await emit.getByLabel("when of effect emit of rule rabbit_bonked").press("Enter");
    await expect(text).toHaveValue(/effect "emit" \{\s*event\s*=\s*event\.calm_down\s*\}/);

    // A block moved by the keyboard, and the text with it
    await emit.locator(".blk-head").focus();
    await emit.locator(".blk-head").press("Alt+ArrowUp");
    await expect(text).toHaveValue(/effect "emit" \{[^}]*\}\s*effect "end_scenario"/);
    // The focus kept with it, where it went
    await expect(emit.locator(".blk-head")).toBeFocused();

    // The blocks follow the text
    await page.getByLabel("View").selectOption("text-blocks");
    const before = await text.inputValue();
    await text.fill(before.replace("when = trigger.target == entity.rabbit\n\n  effect \"emit\"", "when = trigger.target != entity.rabbit\n\n  effect \"emit\""));
    await expect(rule.getByLabel("when of rule rabbit_bonked")).toHaveValue("trigger.target != entity.rabbit");

    // And a block taken out, out of the text, asked in the page's dialog
    await emit.getByRole("button", { name: "Remove effect emit of rule rabbit_bonked" }).click();
    await answered(page, "Take it out");
    await expect(text).not.toHaveValue(/effect "emit"/);
    await removed(page, name);
  });

  test("a change kept while the blocks are being fetched is in what they say", async ({ browser }) => {
    // In the page's window, so the test sees its requests, and holds one
    const own = await signedIn(browser, "gm", { model: "window" });
    const { page } = own;
    try {
      const name = `Late blocks ${Date.now().toString(36)}`;
      const workshop = page.locator(".workshop-panel");
      await workshop.getByRole("button", { name: "New design", exact: true }).click();
      await workshop.getByLabel("Name").first().fill(name);
      await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
      await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
      await workshop.getByLabel("Show me everything").check();
      await workshop.getByRole("button", { name: "Make it" }).click();
      await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
      await page.getByLabel("View").selectOption("blocks");
      const rule = page.getByRole("region", { name: "rule rabbit_bonked" });
      await expect(rule.locator(".blk-touch", { hasText: "hears bonked" })).toBeVisible();
      const kept = page.locator(".workshop .kept");
      await expect(kept).toHaveText("Saved");

      // The next fetch has its answer, of the design as first kept, and is
      // held before the page has it
      let release;
      const held = new Promise((done) => { release = done; });
      let answers = 0;
      await page.route(/\/designs\/[^/]+\/blocks$/, async (route) => {
        const response = await passOn(route);
        answers += 1;
        if (answers === 1) await held;
        await route.fulfill({ response });
      });
      await rule.getByLabel("on of rule rabbit_bonked").fill("event.calm_down");
      await rule.getByLabel("on of rule rabbit_bonked").press("Enter");
      await expect.poll(() => answers).toBe(1);
      await expect(kept).toHaveText(/^Saved/);

      // Kept again meanwhile
      await rule.getByLabel("on of rule rabbit_bonked").fill("event.bonked");
      await rule.getByLabel("on of rule rabbit_bonked").press("Enter");
      await expect(kept).toHaveText("Changed");
      await expect(kept).toHaveText(/^Saved/);
      release();
      await expect(rule.locator(".blk-touch", { hasText: "hears bonked" })).toBeVisible();
      await expect(rule.locator(".blk-touch", { hasText: "hears calm_down" })).toHaveCount(0);
      expect(answers).toBe(2);
      await removed(page, name);
      expect(own.problems).toEqual([]);
    } finally {
      await own.context.close();
    }
  });

  test("a top-level block has a × always shown, which asks, takes it out with its comment, and Undo brings back", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Top blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");
    const before = await text.inputValue();
    expect(before).toContain("# Where a frightened Rabbit goes");

    // Shown with the pointer elsewhere, not only over the block
    const x = page.getByRole("button", { name: "Remove entity burrow" });
    await expect(x).toBeVisible();
    expect(Number(await x.evaluate((b) => getComputedStyle(b).opacity))).toBeGreaterThan(0.5);
    // Drawn as the Text link beside it, white on a darkened ground: a
    // play-test saw a white × on the page's near-white button, a blank box
    const looks = await x.evaluate((b) => {
      const link = b.parentElement.querySelector(".blk-text-link");
      const style = (n) => ({ bg: getComputedStyle(n).backgroundColor, color: getComputedStyle(n).color });
      return { x: style(b), link: link ? style(link) : null };
    });
    expect(looks.link).not.toBeNull();
    expect(looks.x).toEqual(looks.link);
    // Cancel keeps it
    await answerWith(page, "no");
    await x.click();
    await expect.poll(async () => (await asked(page)).at(-1)?.title).toBe("Take Burrow out?");
    expect((await asked(page)).at(-1).text).toContain("Undo brings it back");
    await expect(page.locator("#ask-dialog")).toBeHidden();
    await expect(text).toHaveValue(before);
    // Taken out with its comment, and nothing else moved
    await answerWith(page, "yes");
    await x.click();
    await expect(text).not.toHaveValue(/entity "burrow"/);
    const after = await text.inputValue();
    expect(after).not.toContain("# Where a frightened Rabbit goes");
    expect(after).toBe(before.replace(/# Where a frightened Rabbit goes[^\n]*\nentity "burrow" \{[\s\S]*?\n\}\n\n?/, ""));
    // Undo brings it back as it was
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await expect(text).toHaveValue(before);

    // Check says a warning beside "no errors", as a play-test read "no
    // errors" alone and missed a trap doubled: an ending no rule reaches,
    // with an automatic GM, is one
    await text.fill(`${before}\nending "unreached" {\n  label = "Never reached"\n}\n`);
    await expect(page.locator(".kept")).toContainText("Saved");
    await page.getByRole("button", { name: "Check", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toHaveText("Checked: no errors, and 1 warning worth a look, listed under Check.");

    await removed(page, name);
  });

  test("what is typed in a socket stays, with the focus, as the blocks are drawn again", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Typed blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");
    const rule = page.getByRole("region", { name: "rule rabbit_bonked" });
    const view = page.locator(".blk-view");
    // Once it has fetched, as the design was opened, and nothing is unkept
    await expect(view).toHaveAttribute("data-fetched", "1");

    // An edit made in one socket is kept soon, and the blocks are drawn
    // again with what the design's graph says, whichever socket the
    // designer has gone to by then
    const message = rule.getByLabel("message of effect end_scenario of rule rabbit_bonked");
    await message.fill("Uugh eat tonight!!");
    await message.press("Enter");
    await expect(text).toHaveValue(/Uugh eat tonight!!/);
    const when = rule.getByLabel("when of rule rabbit_bonked");
    await when.fill("3");
    await expect(rule.getByText("A condition goes here")).toBeVisible();
    await expect(view).toHaveAttribute("data-fetched", "2");
    // It is still in it, said not to fit, and the focus is in it
    await expect(when).toBeFocused();
    await expect(when).toHaveValue("3");
    await expect(rule.getByText("A condition goes here")).toBeVisible();
    // Typing on goes on from there
    await page.keyboard.type("0");
    await expect(when).toHaveValue("30");
    await when.fill("trigger.target == entity.rabbit");
    await when.press("Enter");
    await removed(page, name);
  });

  test("a GM changes a prepared encounter and its creatures as blocks", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Rush blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Night" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open encounters.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    const text = page.getByLabel("Text of encounters.charmrpg");

    // The encounter by its shape, with each creature a block of its own
    const rush = page.getByRole("region", { name: "encounter goblin_rush" });
    await expect(rush.getByLabel("place of encounter goblin_rush")).toHaveValue("entity.arena");
    await expect(rush.getByLabel("read_aloud of encounter goblin_rush")).toHaveValue("A horn sounds. Shapes drop from the top of the wall.");
    const troll = rush.getByRole("group", { name: "creature troll of encounter goblin_rush" });
    await expect(troll.getByLabel("definition of creature troll of encounter goblin_rush")).toHaveValue("definition.troll");
    // A creature in a colour of its own, apart from the encounter
    await expect(rush).toHaveClass(/k-encounter/);
    await expect(troll).toHaveClass(/k-creature/);
    // What it makes, from the graph, at the creature which makes it
    await expect(troll.locator(".blk-touch", { hasText: "makes troll" })).toBeVisible();

    // A slot for a named block says what it adds, with one + to press
    const slot = rush.locator(".blk-slot-named").filter({ has: page.getByLabel("Name of a new creature in encounter goblin_rush") });
    await expect(slot.locator(".blk-words")).toHaveText("creature ");
    // A creature added by its name: it needs a definition or an entity
    await rush.getByLabel("Name of a new creature in encounter goblin_rush").fill("scout");
    await rush.getByRole("button", { name: "Add the creature to encounter goblin_rush" }).click();
    await expect(text).toHaveValue(/creature "scout" \{\s*\}/);
    const scout = rush.getByRole("group", { name: "creature scout of encounter goblin_rush" });
    await expect(scout.locator(".blk-choice")).toContainText("It needs `definition` or `entity`");
    await scout.getByLabel("Add to creature scout of encounter goblin_rush").selectOption("definition");
    const made = scout.getByLabel("definition of creature scout of encounter goblin_rush");
    await made.fill("definition.goblin");
    await made.press("Enter");
    await expect(text).toHaveValue(/creature "scout" \{\s*definition\s*=\s*definition\.goblin\s*\}/);
    await expect(scout.locator(".blk-choice")).toBeHidden();

    // Moved by the keyboard, above the troll
    await scout.locator(".blk-head").focus();
    await scout.locator(".blk-head").press("Alt+ArrowUp");
    await expect(text).toHaveValue(/creature "scout"[^}]*\}\s*creature "troll"/);

    // The blocks follow the text
    await text.fill((await text.inputValue()).replace("place      = entity.arena", "place      = entity.pit"));
    await expect(rush.getByLabel("place of encounter goblin_rush")).toHaveValue("entity.pit");

    // Prose, read out: kept whole, in a box which grows, Enter a new line
    const readAloud = rush.getByLabel("read_aloud of encounter goblin_rush");
    expect(await readAloud.evaluate((n) => n.tagName)).toBe("TEXTAREA");
    await readAloud.press("End");
    await readAloud.press("Enter");
    await readAloud.pressSequentially("Run!");
    await readAloud.blur();
    await expect(text).toHaveValue(/read_aloud\s*=\s*"A horn sounds\. Shapes drop from the top of the wall\.\\nRun!"/);
    // Opened wide in a window of its own, and written as one edit by Done
    await rush.getByRole("button", { name: "Open read_aloud in a window, for encounter goblin_rush" }).click();
    const dialog = page.getByRole("dialog");
    const wide = dialog.getByLabel("read_aloud of encounter goblin_rush, in its window");
    await expect(wide).toHaveValue("A horn sounds. Shapes drop from the top of the wall.\nRun!");
    const long = Array(20).fill("The wall shakes.").join(" ");
    await wide.fill(long);
    await dialog.getByRole("button", { name: "Done" }).click();
    await expect(text).toHaveValue(new RegExp(`read_aloud\\s*=\\s*"${long.replaceAll(".", "\\.")}"`));
    // Long, it is its first words and how much more, to open
    const summary = rush.getByRole("button", { name: "read_aloud of encounter goblin_rush", exact: true });
    await expect(summary).toContainText(`(${long.length} characters)`);
    // Escape leaves it as it was
    await summary.click();
    await dialog.getByLabel("read_aloud of encounter goblin_rush, in its window").fill("Nothing at all");
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(text).toHaveValue(new RegExp(`read_aloud\\s*=\\s*"${long.replaceAll(".", "\\.")}"`));

    // A new block of any kind with a shape, from the foot of the canvas:
    // it asks for what it needs
    const kind = page.getByLabel("Kind of a new block");
    // Every kind a file may have at its top, each with its shape
    const kinds = await kind.locator("option").allTextContents();
    for (const k of ["rule", "encounter", "entity", "status", "action", "map"]) {
      expect(kinds).toContain(k);
    }
    // An encounter is made by its wizard, which writes nothing until it is
    // done (see The encounter wizard in docs/page/gm-screen.md, tested in encounter-wizard.spec.js)
    await kind.selectOption("encounter");
    await page.getByLabel("Name of a new block").fill("night_watch");
    await page.getByRole("button", { name: "Add the block" }).click();
    await expect(page.getByRole("region", { name: "Encounter", exact: true }).getByLabel("What it is", { exact: true })).toHaveValue("Night watch");
    await page.getByRole("button", { name: "Cancel", exact: true }).click();
    await removed(page, name);
  });

  test("a list is a row of sockets: each taken out, added and moved", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Rivals blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Kinetic Campus" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Campus Rivals" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");
    // The copy's own id, from its name (see Test worlds and publishing in docs/page/gm-screen.md)
    const id = name.toLowerCase().replace(/[^a-z0-9]+/g, "_");
    const scenario = page.getByRole("region", { name: `scenario ${id}` });

    // `players = [ren, sam]`, a socket for each, with no brackets to type
    const first = scenario.getByLabel(`players 1 of scenario ${id}`, { exact: true });
    await expect(first).toHaveValue("ren");
    await expect(scenario.getByLabel(`players 2 of scenario ${id}`, { exact: true })).toHaveValue("sam");
    // Moved by the keyboard, the focus going with it
    await first.focus();
    await first.press("Alt+ArrowRight");
    await expect(text).toHaveValue(/players\s*=\s*\[sam, ren\]/);
    await expect(scenario.getByLabel(`players 2 of scenario ${id}`, { exact: true })).toBeFocused();
    // Taken out by its ×
    await scenario.getByRole("button", { name: `Take sam out of players of scenario ${id}` }).click();
    await expect(text).toHaveValue(/players\s*=\s*\[ren\]/);
    // And another added by +, picked from the file's entities
    await scenario.getByRole("button", { name: `Add to players of scenario ${id}` }).click();
    const added = scenario.getByLabel(`players 2 of scenario ${id}`, { exact: true });
    await expect(added).toBeFocused();
    await added.fill("sam");
    await added.press("Enter");
    await expect(text).toHaveValue(/players\s*=\s*\[ren, sam\]/);

    // A list worked out is shown as written, in a socket of its own
    await text.fill((await text.inputValue()).replace("[ren, sam]", "[for e in [ren, sam] : e]"));
    await expect(scenario.getByLabel(`players of scenario ${id}`, { exact: true })).toHaveValue("[for e in [ren, sam] : e]");
    await removed(page, name);
  });

  test("the blocks write what the language takes, and say whose each misfit is", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Pit blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Square" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");

    // One of a few names the language reads as text: offered from its
    // list, shown without its quotes, and written with them
    const pit = page.getByRole("region", { name: "map pit" });
    const grid = pit.getByLabel("grid of map pit");
    await expect(grid).toHaveValue("square");
    await expect(grid).toHaveAttribute("list", /square-hex-measured-none/);
    await grid.fill("hex");
    await grid.press("Enter");
    await expect(text).toHaveValue(/grid\s*=\s*"hex"/);
    await expect(pit.locator(".blk-misfit:not(:empty)")).toHaveCount(0);

    // A trigger's moment, the same
    await pit.getByLabel("Name of a new trigger in map pit").fill("pit_trap");
    await pit.getByRole("button", { name: "Add the trigger to map pit" }).click();
    await expect(text).toHaveValue(/trigger "pit_trap" \{\s*\}/);
    const trap = pit.getByRole("group", { name: "trigger pit_trap of map pit" });
    const on = trap.getByLabel("on of trigger pit_trap of map pit");
    await on.fill("enter");
    await on.press("Enter");
    await expect(text).toHaveValue(/trigger "pit_trap" \{\s*on\s*=\s*"enter"\s*\}/);

    // Each misfit says which field of which block it is about
    await trap.getByLabel("Add an effect to trigger pit_trap of map pit").selectOption("emit");
    await expect(text).toHaveValue(/effect "emit" \{\s*\}/);
    const emit = trap.getByRole("group", { name: "effect emit of trigger pit_trap of map pit" });
    await emit.getByLabel("Add to effect emit of trigger pit_trap of map pit").selectOption("target");
    // Each written as it is left, which draws the blocks again
    await emit.getByLabel("event of effect emit of trigger pit_trap of map pit").fill('"bonk"');
    await emit.getByLabel("event of effect emit of trigger pit_trap of map pit").press("Enter");
    await expect(text).toHaveValue(/event\s*=\s*"bonk"/);
    await emit.getByLabel("target of effect emit of trigger pit_trap of map pit").fill('"red"');
    await emit.getByLabel("target of effect emit of trigger pit_trap of map pit").press("Enter");
    await expect(text).toHaveValue(/target\s*=\s*"red"/);
    await expect(emit.locator(".blk-misfit:not(:empty)")).toHaveText([
      /^event of effect emit of trigger pit_trap of map pit: An event, by its name/,
      /^target of effect emit of trigger pit_trap of map pit: An entity/,
    ]);
    const event = emit.getByLabel("event of effect emit of trigger pit_trap of map pit");
    await event.fill("event.bonk");
    await event.press("Enter");
    await expect(text).toHaveValue(/event\s*=\s*event\.bonk/);

    // Plain words where a value goes are told to go in quotes, as text,
    // by the socket at once, and by the edit if it is made
    await emit.getByRole("button", { name: "Add args to effect emit of trigger pit_trap of map pit" }).click();
    await expect(text).toHaveValue(/args \{\s*\}/);
    const args = "args of effect emit of trigger pit_trap of map pit";
    await emit.getByLabel(`Name of a new value in ${args}`, { exact: true }).fill("text");
    await emit.getByLabel(`New value in ${args}`, { exact: true }).fill("A pit opens");
    await emit.getByRole("button", { name: `Add the value to ${args}` }).click();
    await expect(page.locator(".said.error", { hasText: "goes in quotes" })).toContainText('if it is text, it goes in quotes, e.g. `"A pit opens"`');
    await expect(text).toHaveValue(/args \{\s*\}/);
    await emit.getByLabel(`New value in ${args}`, { exact: true }).fill('"A pit opens"');
    await emit.getByRole("button", { name: `Add the value to ${args}` }).click();
    await expect(text).toHaveValue(/text\s*=\s*"A pit opens"/);
    await emit.getByLabel(`Name of a new value in ${args}`, { exact: true }).fill("depth");
    await emit.getByLabel(`New value in ${args}`, { exact: true }).fill("2");
    await emit.getByRole("button", { name: `Add the value to ${args}` }).click();
    await expect(text).toHaveValue(/depth\s*=\s*2/);
    await emit.getByLabel(`depth of ${args}`).fill("ten feet");
    await expect(emit.getByText(`depth of ${args}: Text goes in quotes, e.g. "ten feet"`)).toBeVisible();
    // As it was, so leaving it writes nothing
    await emit.getByLabel(`depth of ${args}`).fill("2");
    await removed(page, name);
  });

  test("a map's walls are added in the blocks as often as the GM likes", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Wall blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Square" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    const text = page.getByLabel("Text of scenario.charmrpg");
    const pit = page.getByRole("region", { name: "map pit" });
    const walls = async () => ((await text.inputValue()).match(/\n\s*wall \{/g) ?? []).length;
    const had = await walls();
    expect(had).toBeGreaterThan(0);
    // The map already has walls, and may have another, and another
    await pit.getByRole("button", { name: "Add wall to map pit" }).click();
    await expect.poll(walls).toBe(had + 1);
    await pit.getByRole("button", { name: "Add wall to map pit" }).click();
    await expect.poll(walls).toBe(had + 2);
  });

  test("a long file's blocks are drawn folded, and opened one at a time", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Long blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByLabel("Path of a new file").fill("stones.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    await showText(page);
    const text = page.getByLabel("Text of stones.charmrpg");
    const stones = Array.from({ length: 14 }, (_, i) => `entity "stone_${i}" {\n  type = item\n}\n`).join("\n");
    await text.fill(stones);
    await page.getByLabel("View").selectOption("text-blocks");

    // Each folded to one line, opened by its button and folded again
    await expect(page.locator(".blk-folded")).toHaveCount(14);
    await expect(page.locator(".blk-folded").first()).toHaveText(/^entity stone_0 line 1/);
    await page.getByRole("button", { name: "Open entity stone_3" }).click();
    const stone = page.getByRole("region", { name: "entity stone_3" });
    await expect(stone.getByLabel("type of entity stone_3")).toHaveValue("item");
    await expect(page.locator(".blk-folded")).toHaveCount(13);
    // Opened, it stays open as the text changes
    await text.fill(`${stones}\nentity "stone_14" {\n  type = item\n}\n`);
    await expect(page.locator(".blk-folded")).toHaveCount(14);
    await expect(stone).toBeVisible();
    await page.getByRole("button", { name: "Fold entity stone_3" }).click();
    await expect(page.locator(".blk-folded")).toHaveCount(15);
    await expect(page.getByRole("button", { name: "Open entity stone_3" })).toBeFocused();

    // In tabs, by what each block is, with how many: the kind's name as it is, never made plural (a machine plural says "Mouses" and "Carrieds")
    const rules = '\nrule "a" {\n  on = engine.turn_started\n}\n\nrule "b" {\n  on = engine.turn_ended\n}\n';
    await text.fill(`${await text.inputValue()}${rules}`);
    const tabs = page.getByRole("tablist", { name: "Blocks of stones.charmrpg" });
    await expect(tabs.getByRole("tab")).toHaveText(["All 17", "Item 15", "Rule 2"]);
    await tabs.getByRole("tab", { name: "Rule 2" }).click();
    await expect(tabs.getByRole("tab", { name: "Rule 2" })).toHaveAttribute("aria-selected", "true");
    // Few enough to be drawn open, and none of the other tabs'
    await expect(page.getByRole("region", { name: "rule a" })).toBeVisible();
    await expect(page.locator(".blk-folded")).toHaveCount(0);
    await expect(page.getByRole("region", { name: "entity stone_3" })).toBeHidden();
    // The arrow keys go from tab to tab
    await tabs.getByRole("tab", { name: "Rule 2" }).press("ArrowLeft");
    await expect(tabs.getByRole("tab", { name: "Item 15" })).toBeFocused();
    await expect(tabs.getByRole("tab", { name: "Item 15" })).toHaveAttribute("aria-selected", "true");
    // Found by name, among the tab's
    await page.getByLabel("Find blocks of stones.charmrpg by name").fill("stone_1");
    await expect(page.locator(".blk-folded")).toHaveCount(0);
    await expect(page.getByRole("region", { name: /^entity stone_1/ })).toHaveCount(6);
    await page.getByLabel("Find blocks of stones.charmrpg by name").fill("nowhere");
    await expect(page.getByText('Nothing here is called "nowhere".')).toBeVisible();
    await removed(page, name);
  });

  test("Undo and Redo keep the GM's place: the block undone into view, not the top of the file", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Undo blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByLabel("Path of a new file").fill("stones.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    await showText(page);
    const text = page.getByLabel("Text of stones.charmrpg");
    const stones = Array.from({ length: 14 }, (_, i) => `entity "stone_${i}" {\n  type = item\n  name = "Stone ${i}"\n}\n`).join("\n");
    await text.fill(stones);
    await page.getByLabel("View").selectOption("blocks");
    for (let i = 0; i < 14; i += 1) {
      await page.getByRole("button", { name: `Open entity stone_${i}`, exact: true }).click();
    }
    const stone = page.getByRole("region", { name: "entity stone_12" });
    const inView = () =>
      stone.evaluate((n) => {
        const r = n.getBoundingClientRect();
        return r.top >= 0 && r.bottom <= window.innerHeight;
      });
    await stone.scrollIntoViewIfNeeded();
    await answerWith(page, "yes");
    await page.getByRole("button", { name: "Remove entity stone_12" }).click();
    await expect(stone).toHaveCount(0);
    // The Undo is at the top of the file, as the GM goes up to it
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await expect(stone).toHaveCount(1);
    await expect.poll(inView).toBe(true);
    // Redo takes it out again, and the GM is at the blocks about it
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.getByRole("button", { name: "Redo", exact: true }).click();
    await expect(stone).toHaveCount(0);
    await expect
      .poll(() => page.getByRole("region", { name: "entity stone_13" }).evaluate((n) => n.getBoundingClientRect().top >= 0 && n.getBoundingClientRect().bottom <= window.innerHeight))
      .toBe(true);
    await removed(page, name);
  });

  test("what an entity holds is drawn inside it, by where it is held", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Held blocks ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByLabel("Path of a new file").fill("cave.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    await showText(page);
    const text = page.getByLabel("Text of cave.charmrpg");
    await text.fill(
      [
        'entity "cave" {\n  type = place\n  name = "The Cave"\n}\n',
        'entity "uugh" {\n  type     = character\n  name     = "Uugh"\n  location = cave\n}\n',
        'entity "club" {\n  type     = item\n  name     = "Club"\n  location = uugh\n  holder   = "hands"\n}\n',
        'entity "rock" {\n  type     = item\n  location = uugh\n}\n',
      ].join("\n"),
    );
    await page.getByLabel("View").selectOption("text-blocks");

    // Uugh in the cave, and his club in his hands, each block in its holder's
    const cave = page.getByRole("region", { name: "entity cave" });
    const inCave = cave.getByRole("group", { name: "What The Cave holds" });
    await expect(inCave.getByRole("region", { name: "entity uugh" })).toBeVisible();
    const withUugh = inCave.getByRole("group", { name: "What Uugh holds" });
    await expect(withUugh.locator(".blk-holds-slot")).toHaveText(["Hands", "Held"]);
    await expect(withUugh.getByRole("region", { name: "entity club" })).toBeVisible();
    await expect(withUugh.getByRole("region", { name: "entity rock" })).toBeVisible();
    await expect(page.locator(".blk-view > .blk-script")).toHaveCount(1);

    // Moved by its location: the club put down in the cave
    const where = withUugh.getByLabel("location of entity club");
    await where.fill("cave");
    await where.press("Enter");
    await expect(text).toHaveValue(/entity "club" \{[^}]*location = cave/);
    await expect(inCave.getByRole("region", { name: "entity club" })).toBeVisible();
    await expect(page.getByRole("group", { name: "What Uugh holds" }).getByRole("region", { name: "entity club" })).toHaveCount(0);

    // Found alone, it is drawn at the top, saying whose it is
    await text.fill(`${await text.inputValue()}\n${Array.from({ length: 12 }, (_, i) => `entity "pebble_${i}" {\n  type     = item\n  location = uugh\n}\n`).join("\n")}`);
    await page.getByLabel("Find blocks of cave.charmrpg by name").fill("rock");
    await expect(page.locator(".blk-view > .blk-script")).toHaveCount(1);
    await expect(page.locator(".blk-held-by")).toHaveText("In Uugh");
    await removed(page, name);
  });
});
