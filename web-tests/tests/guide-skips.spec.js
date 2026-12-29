// A step skipped in the guide leaves nothing which fails to load, the
// check's errors say what to do, and Show me goes to the step with the
// field marked (see The scenario guide and The check's words in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, showText, signedIn } = require("./helpers");

test.describe("the guide with steps skipped", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterAll(async () => {
    await gm.context.close();
  });

  let at = "";
  // What the design held when it was checked
  let made = "";
  const make = async (game, skips) => {
    try {
      return await make2(game, skips);
    } catch (e) {
      return [`ERR ${at}: ${String(e.message).split("\n")[0]}`];
    }
  };
  const make2 = async (game, skips) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Skip ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: game });
    await workshop.getByLabel("Guide me, a step at a time").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const steps = page.getByRole("navigation", { name: "Steps" });
    const step = page.getByRole("region", { name: "Step", exact: true });
    const go = (n, label) => steps.getByRole("button", { name: new RegExp(`^Step ${n}: ${label}`) }).click();
    const did = (a) => !skips.includes(a);
    at = "go2x"; await go(2, "The situation");
    if (did("situation")) {
      await step.getByLabel("What is going on").fill("A pit and two fighters.");
      await expect(step.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
    }
    at = "go3x"; await go(3, "The places");
    const maps = (await step.getByLabel("Name").count()) > 0;
    if (did("place") && maps) {
      await step.getByLabel("Name").fill("The Yard");
      await step.getByRole("button", { name: "Add a place" }).click();
      await expect(step.getByRole("row").filter({ hasText: "The Yard" })).toBeVisible();
    }
    if (did("hex") && maps && (await step.getByLabel(/^MapSquare/).count())) {
      await step.getByLabel("Name").fill("The Marsh");
      await step.getByLabel(/^MapSquare/).selectOption("hex");
      await step.getByRole("button", { name: "Add a place" }).click();
      await expect(step.getByRole("row").filter({ hasText: "The Marsh" })).toBeVisible();
    }
    at = "go4x"; await go(4, "The cast");
    if (did("cast") && (await step.getByRole("button", { name: "Add Someone to meet" }).count())) {
      await step.getByRole("button", { name: "Add Someone to meet" }).click();
      const dialog = page.getByRole("dialog");
      // It asks, or says it needs a place with a map first
      await expect(dialog.getByLabel("Their name").or(dialog.getByText("has no place with a map yet"))).toBeVisible();
      if (await dialog.getByLabel("Their name").count()) {
        // The place is read as the dialog opens: typed first, then the rest
        // On the square map if there is one, else a cell of the hex map
        const maps = dialog.locator("label", { hasText: /^Map/ }).locator("select");
        let cell = "0, 0";
        if (await maps.count()) {
          if (await maps.locator("option", { hasText: "The Yard" }).count()) {
            await maps.selectOption({ label: "The Yard" });
            cell = "3, 4";
          }
        } else {
          cell = "3, 4";
        }
        await dialog.getByLabel("Where they stand, typed").fill(cell);
        await expect(dialog.getByLabel("Where they stand, typed")).toHaveValue(cell);
        await dialog.getByLabel("Their name").fill("Grub");
        await dialog.getByLabel("Who they are").selectOption({ label: "Goblin" });
        await dialog.getByLabel("What the GM should know of them").fill("Knows the way.");
        await expect(dialog.getByRole("region", { name: "What it makes" })).toContainText('entity "grub"');
        await dialog.getByRole("button", { name: "Done", exact: true }).click();
      } else {
        await page.keyboard.press("Escape");
      }
      await expect(dialog).toBeHidden({ timeout: 15000 });
    }
    at = "go6x"; await go(6, "The fights");
    await expect(step.getByRole("heading", { name: "6 The fights" })).toBeVisible();
    // A game with nothing to make an encounter of has no form for it
    // The form is drawn once the design's encounters are read: waited for, not
    // counted at once, or the encounter is made on some runs and not on others
    const newEncounter = step.getByLabel("Name of a new encounter", { exact: true });
    await newEncounter.waitFor({ timeout: 4000 }).catch(() => {});
    if (did("encounter") && !NO_PLACES.includes(game) && (await newEncounter.count())) {
      await step.getByLabel("Name of a new encounter", { exact: true }).fill("Pit fight");
      await step.getByRole("button", { name: "Add an empty encounter, to build here" }).click();
      await expect(page.getByRole("region", { name: "Encounter", exact: true })).toBeVisible();
    }
    at = "go7x"; await go(7, "The ending");
    await expect(step.getByRole("heading", { name: "7 The ending" })).toBeVisible();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    if (did("ending")) {
      // Waited for, not counted: on a stack just started the step draws it late
      await list.getByRole("button", { name: "New ending" }).click();
      const form = page.getByRole("region", { name: "Ending", exact: true });
      await form.getByLabel("Name", { exact: true }).fill("Won");
      await form.getByLabel("Read aloud").fill("It is done.");
      await form.getByRole("button", { name: "Done", exact: true }).click();
      // Done says it is written, kept and checked once all of that is so
      await expect(page.getByText(/^Saved and checked: no errors\.|^Saved\. The design has \d+ errors?/)).toBeVisible();
    }
    // Whatever was last changed is kept: the header says so, as it is not
    // "Changed" or "Saving…" while a change waits to be sent
    await expect(page.locator(".ws-header .kept")).toHaveText(/^Saved/);
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    const got = (await api(gm, "GET", `/designs/${id}`)).body;
    const put = await api(gm, "PUT", `/designs/${id}/files/scenario.charmrpg`, { text: got.files["scenario.charmrpg"], revision: got.revision });
    const lis = [...(put.body.check?.errors ?? []).map((e) => `E ${e.message}`), ...(put.body.check?.warnings ?? []).map((e) => `W ${e.message}`)];
    made = Object.values(got.files).join("\n");
    await api(gm, "DELETE", `/designs/${id}`);
    return lis;
  };

  // Games with no place to put an encounter in: one made there says it needs
  // `place`, and the Endings tab then waits for the design to have no errors,
  // so the guide's encounter is left out of them
  const NO_PLACES = ["Tryout"];
  const NO_ONE = /has no characters to play yet/;
  // Each game of the tests, and what it lets the guide make: Duel has maps
  // and recipes, Pocket and Tryout neither
  const GAMES = { Duel: ["situation", "place", "hex", "cast", "encounter", "ending"], Pocket: ["situation", "encounter", "ending"], Tryout: ["situation", "ending"] };
  for (const [game, actions] of Object.entries(GAMES)) {
    const combos = [[], ...actions.map((a) => [a]), actions.slice()];
    for (const skips of combos) {
      test(`${game}: skipping ${skips.join(", ") || "nothing"} leaves a design which loads but for having no one to play it`, async () => {
        const left = await make(game, skips);
        expect(left.filter((m) => !NO_ONE.test(m))).toEqual([]);
        // What was done is there, so the skip is the only difference
        if (game === "Duel" && !skips.length) {
          for (const part of ['map "the_yard"', 'map "the_marsh"', 'entity "grub"', 'encounter "pit_fight"', "ending ", "description"]) {
            expect(made).toContain(part);
          }
        }
      });
    }
  }

  const designFrom = async (from) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Words ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: from });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };
  const removed = async (name) => {
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  };

  test("a hex map without its orientation is said as what to do, and Show me opens the places step with the field marked", async () => {
    const name = await designFrom("A copy of Duel Traps");
    const page = gm.page;
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    const was = await text.inputValue();
    await text.fill(`${was}\nmap "marsh" {\n  type    = place\n  name    = "The Marsh"\n  grid    = "hex"\n  columns = 6\n  rows    = 6\n  scale   = 5\n}\n`);
    await page.getByRole("button", { name: "Check", exact: true }).click();
    const check = page.getByLabel("Check", { exact: true });
    const problem = check.locator("li.error", { hasText: "orientation" });
    await expect(problem.locator(".problem-words")).toHaveText("Your map needs its hexes' orientation: choose flat or pointy in Places.");
    // The loader's words behind Details, as they were
    await problem.locator("details.problem-raw summary").click();
    await expect(problem.locator("details.problem-raw code")).toContainText('a hex map needs `orientation`, "flat" or "pointy"');
    // Show me goes to the step, not the text
    await problem.getByRole("button", { name: "Show me" }).click();
    const step = page.getByRole("region", { name: "Step", exact: true });
    await expect(step.getByRole("heading", { name: "3 The places" })).toBeVisible();
    const field = step.getByLabel("Hexes of The Marsh");
    await expect(field).toBeVisible();
    await expect(field).toBeFocused();
    await expect(field).toBeInViewport({ ratio: 1 });
    await expect(step.locator(".gd-fix.gd-marked")).toHaveCount(1);
    // Choosing it puts it right
    await field.selectOption("pointy");
    await expect(step.getByLabel("Hexes of The Marsh")).toHaveCount(0);
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    await expect.poll(async () => (await api(gm, "GET", `/designs/${id}`)).body.files["scenario.charmrpg"]).toMatch(/orientation\s*= "pointy"/);
    await removed(name);
  });

  test("the commonest errors say what to do, in the page's words, with the loader's behind Details", async () => {
    const name = await designFrom("A copy of Duel Traps");
    const page = gm.page;
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    const was = await text.inputValue();
    await text.fill(`${was}\nentity "ghost" {\n  name = "Ghost"\n}\n`);
    await page.getByRole("button", { name: "Check", exact: true }).click();
    const check = page.getByLabel("Check", { exact: true });
    await expect(check.locator("li.error .problem-words", { hasText: "needs to say what it is" })).toBeVisible();
    for (const li of await check.locator("li.error").all()) {
      expect(await li.locator(".problem-words").textContent()).not.toContain("`");
    }
    await removed(name);
  });

  /** A design with `added` at the end of its scenario, checked, at a
   * laptop's size, and the Check panel's problem which says `words`. */
  const checkedWith = async (added, words, change = (was) => was) => {
    const name = await designFrom("A copy of Duel Traps");
    const page = gm.page;
    await page.setViewportSize({ width: 1366, height: 768 });
    await showText(page);
    const text = page.getByLabel("Text of scenario.charmrpg");
    await text.fill(`${change(await text.inputValue())}\n${added}\n`);
    await page.getByRole("button", { name: "Check", exact: true }).click();
    const problem = page.getByLabel("Check", { exact: true }).locator("li", { has: page.locator(".problem-words", { hasText: words }) });
    return { name, page, problem };
  };
  const done = async (name) => {
    await gm.page.setViewportSize({ width: 1280, height: 720 });
    await removed(name);
  };
  /** Show me pressed marks one field, which is on the screen, and focuses it. */
  const shows = async (page, problem, field) => {
    await problem.getByRole("button", { name: "Show me" }).click();
    const marked = page.locator(".blk-fault");
    await expect(marked).toHaveCount(1);
    await expect(marked).toHaveAttribute("data-field", field);
    await expect(marked).toBeInViewport({ ratio: 1 });
    await expect(marked.locator("input, textarea, select, button").first()).toBeFocused();
    return marked;
  };

  test("Show me marks the field a block lacks, from the Check and from under its block", async () => {
    const { name, page, problem } = await checkedWith('map "marsh" {\n  type    = place\n  name    = "The Marsh"\n  grid    = "square"\n  columns = 6\n  rows    = 6\n  scale   = 5\n\n  trigger "snare" {\n    on = "enter"\n  }\n}', "needs its area");
    const marked = await shows(page, problem, "where");
    // Under its block, Show me comes back to it, as the GM has moved away
    await page.mouse.wheel(0, -5000);
    await shows(page, page.locator(".blk-problems li", { hasText: "needs its area" }), "where");
    // Put right, the mark goes
    await marked.locator("input, textarea").first().fill("cells(point(1, 1))");
    await marked.locator("input, textarea").first().press("Tab");
    await expect(page.locator(".blk-fault")).toHaveCount(0);
    await done(name);
  });

  test("Show me marks an ending's name, and what an entity is made from", async () => {
    const { name, page, problem } = await checkedWith('ending "nameless" {\n  read_aloud = "It is over."\n}', "An ending needs its name");
    await shows(page, problem, "label");
    const text = page.getByLabel("Text of scenario.charmrpg");
    await showText(page);
    await text.fill(`${(await text.inputValue()).replace(/\nending "nameless" \{[^}]*\}/, "")}\nentity "ghost" {\n  name = "Ghost"\n}\n`);
    await page.getByRole("button", { name: "Check", exact: true }).click();
    await shows(page, page.getByLabel("Check", { exact: true }).locator("li", { hasText: "needs to say what it is" }), "definition");
    await done(name);
  });

  test("Show me on an ending nothing reaches opens it in the guide, with the way to reach it marked", async () => {
    // Only a GM who is automatic leaves an ending with no way to it
    const auto = (was) => was.replace(/gm(\s*)= "manual"/, 'gm$1= "auto"');
    const { name, page, problem } = await checkedWith('ending "drowned" {\n  label = "All drowned"\n}', "is never reached", auto);
    await problem.getByRole("button", { name: "Show me" }).click();
    const step = page.getByRole("region", { name: "Step", exact: true });
    await expect(step.getByRole("heading", { name: "7 The ending" })).toBeVisible();
    await expect(step.getByRole("region", { name: "Ending", exact: true }).getByRole("heading", { name: "All drowned" })).toBeVisible();
    const marked = step.locator(".ending-unreached.gd-marked");
    await expect(marked).toBeInViewport({ ratio: 1 });
    await expect(marked.getByRole("button", { name: "Make the trigger" })).toBeFocused();
    await done(name);
  });

  test("the table says each kind of the loader's messages as what to do", async () => {
    await firstScreen(gm);
    const said = await gm.page.evaluate(async () => {
      const { Problems } = await import("./problems.js");
      const names = new Map([["entity.ghost", "Ghost"]]);
      const messages = [
        'a hex map needs `orientation`, "flat" or "pointy"',
        "a map needs `columns`",
        "`entity.ghost` needs a map with positions, and this has `grid = \"none\"`",
        "unknown kind of map, `cave`",
        "entity `ghost` needs one of `type`, `definition` or `choices`",
        "trigger `t` needs `where`",
        "something the table does not know",
      ];
      return messages.map((message) => {
        const found = Problems.explain({ message }, names);
        return found ? [found.words, found.step] : null;
      });
    });
    expect(said[0]).toEqual(["Your map needs its hexes' orientation: choose flat or pointy in Places.", "places"]);
    expect(said[1][0]).toBe("Your map needs its number of columns: say it in Places, or in the map's block.");
    expect(said[2][1]).toBe("places");
    expect(said[3][0]).toContain("choose one it has in Places");
    expect(said[4][0]).toBe("Entity ghost needs to say what it is: give it a definition from the game in its block, or make them from a recipe.");
    expect(said[5][0]).toBe("Trigger t needs its area: add it in its block.");
    expect(said[6]).toBeNull();
    for (const [words] of said.filter(Boolean)) {
      expect(words).not.toContain("`");
    }
  });
});
