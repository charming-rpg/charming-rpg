const { expect, test } = require("@playwright/test");
const { api, choose, enter, gmTab, signedIn, table, worldList } = require("./helpers");

// The GM at the table (see The GM in docs/engine/gm.md): who fights, commands on a selection
// and on the one chosen, giving something into a slot, and undo.
test.describe("the GM's tools", () => {
  let gm, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  const summary = async () => (await api(gm, "GET", `/worlds/${id}`)).body;
  const life = async (name) => {
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const row = list.find((e) => e.name === name);
    const state = (await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body;
    return state.attributes.LIF.value;
  };
  // In The world, its tab shown
  const tick = async (name) => (await worldList(gm)).getByRole("checkbox", { name: `Select ${name}` });

  test("starts an Encounter with two of three, and brings in the third", async () => {
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.locator(".difficulty")).toHaveText("Difficulty: 2 against 1");
    await dialog.getByLabel("Ogre").uncheck();
    await expect(dialog.locator(".difficulty")).toHaveText("Difficulty: 2 against 0");
    await dialog.getByRole("button", { name: "Start" }).click();
    await expect(gm.page.locator("ol.order li")).toHaveCount(2);

    await (await tick("Ogre")).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Bring into turns" }).click();
    await gmTab(gm, "Turns");
    await expect(gm.page.locator("ol.order li")).toHaveCount(3);
    expect((await summary()).turns.participants).toHaveLength(3);

    await gm.page.locator("ol.order li").filter({ hasText: "Ogre" }).getByRole("button", { name: "Remove" }).click();
    await expect(gm.page.locator("ol.order li")).toHaveCount(2);
  });

  test("moves the scene's clock, which belongs to no character", async () => {
    const waits = gm.page.locator(".waits");
    await expect(waits).toContainText("The alarm: 0 of 4");
    await gm.page.getByRole("button", { name: "One more of The alarm" }).click();
    await expect(waits).toContainText("The alarm: 1 of 4");
    expect((await summary()).clocks).toEqual([{ name: "alarm", label: "The alarm", filled: "1", segments: "4" }]);
    await gm.page.getByRole("button", { name: "One less of The alarm" }).click();
    await expect(waits).toContainText("The alarm: 0 of 4");
  });

  test("hands Blue to the rules, and switches the GM to automatic", async () => {
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await (await worldList(gm)).getByRole("button", { name: /^Blue/ }).click();
    await gm.page.getByRole("button", { name: "Let the rules play them" }).click();
    await gmTab(gm, "Turns");
    await expect(gm.page.locator("ol.order li").filter({ hasText: "Blue" })).toContainText("(the rules)");
    // Whoever's turn comes is chosen as it passes; Blue is chosen again
    const up = (await gm.page.locator(".turns-panel ol.order > li.now .slot-name").textContent()).trim();
    if (up !== "Blue") {
      await expect(gm.page.locator(".to-hand-chosen")).toContainText(up);
      await (await worldList(gm)).getByRole("button", { name: /^Blue/ }).click();
    }
    await gmTab(gm, "Chosen");
    await expect(gm.page.getByRole("button", { name: "Play them yourself" })).toBeVisible();

    // Blue's turn is taken as it comes: duel's rule on the turn event heals.
    for (let i = 0; i < 4 && !(await gm.page.getByRole("button", { name: "Approve" }).isVisible()); i++) {
      await gm.page.getByRole("button", { name: "End turn" }).click();
      await gm.page.waitForTimeout(250);
    }
    expect(await life("Blue")).toBe("6");

    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    // What the fight's end calls for is offered; this test wants none of it
    await expect(gm.page.getByRole("dialog").getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "GM: manual" }).click();
    await expect(gm.page.getByRole("button", { name: "GM: automatic" })).toBeVisible();
    expect((await summary()).gm).toBe("auto");
  });

  test("a command asking for a definition offers the game's, by name", async () => {
    await (await tick("Red")).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog");
    // Duel has more commands than a drop-down holds, so they are found by name
    await dialog.getByRole("searchbox", { name: "Find command" }).fill("enrol");
    await dialog.getByRole("button", { name: "Enrol", exact: true }).click();
    await dialog.getByLabel("School").selectOption({ label: "The Blade" });
    await dialog.getByRole("button", { name: "Run" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red joins The Blade.");
    await gm.page.getByRole("button", { name: "Undo..." }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Undo Enrol, by the GM" }).click();
    await expect(gm.page.locator(".log")).toContainText("(The GM undid Enrol, by the GM.)");
    await (await tick("Red")).uncheck();
  });

  test("a command refused leaves its dialog open with what was typed, and says why in words", async () => {
    const prizes = await table(gm, "duel_prizes", []);
    await enter(gm, prizes);
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("prize");
    await choose(gm, "The prize purse");
    await gm.page.getByRole("group", { name: "The game's commands" }).getByRole("button", { name: "Pay into the purse…" }).click();
    const dialog = gm.page.getByRole("dialog");
    // Not a number: said in the dialog, by the field's label, and nothing sent
    await dialog.getByLabel("Gold pieces").fill("lots");
    await dialog.getByRole("button", { name: "Pay into the purse", exact: true }).click();
    await expect(dialog.locator(".said")).toHaveText("Gold pieces needs a number.");
    await expect(dialog.locator(".said")).not.toContainText("`");
    // Still open, with what was typed
    await expect(dialog.getByLabel("Gold pieces")).toHaveValue("lots");
    await dialog.getByLabel("Gold pieces").fill("30");
    await dialog.getByRole("button", { name: "Pay into the purse", exact: true }).click();
    await expect(dialog).toBeHidden();
  });

  const entity = async (name) => {
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    return list.find((e) => e.name === name);
  };

  test("a command's long choice of definitions, in a dialog at 1366 by 768, scrolls only its list, the card beside it", async () => {
    // See The GM at the table in docs/page/gm-screen.md: one scroll, not the dialog's with the list's inside it
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await choose(gm, "Red");
    await gm.page.getByRole("group", { name: "The game's commands" }).getByRole("button", { name: "Commands for Red (9)…" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find commands" }).fill("boon");
    await dialog.getByRole("searchbox", { name: "Find commands" }).press("Enter");
    await expect(dialog.getByRole("heading", { name: "Bestow a boon: Red" })).toBeVisible();
    const list = dialog.locator(".picker-list");
    await list.getByRole("button", { name: /^Ember boon/ }).hover();
    const peek = dialog.locator(".picker-peek");
    await expect(peek).toContainText("A boon of ember");
    const measured = await dialog.evaluate((d) => {
      const list = d.querySelector(".picker-list").getBoundingClientRect();
      const peek = d.querySelector(".picker-peek").getBoundingClientRect();
      return { scrolls: d.scrollHeight > d.clientHeight, beside: peek.left >= list.right, listScrolls: d.querySelector(".picker-list").scrollHeight > d.querySelector(".picker-list").clientHeight };
    });
    expect(measured.scrolls).toBe(false);
    expect(measured.beside).toBe(true);
  });

  test("a command's options on a definition are those the game works out, by name, and no other is taken", async () => {
    // See Commands in docs/dsl/commands.md: `options` on a parameter which is a definition,
    // here the bright ones of ten boons, worked out with `definitions(...)`
    const world = await table(gm, "duel_prizes", []);
    await enter(gm, world);
    const made = await api(gm, "POST", `/worlds/${world}/edits`, { kind: "create", name: "Treasure pile", key: "pile", entity_type: "hoard" });
    expect(made.status).toBe(200);
    await gm.page.reload();
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("pile");
    await choose(gm, "Treasure pile");
    const commands = gm.page.getByRole("group", { name: "The game's commands" });
    await commands.getByRole("button", { name: "Bestow a bright boon…" }).click();
    const dialog = gm.page.getByRole("dialog");
    // Three of the ten, called by their names, in order of key: a few, so a choice, not a picker
    const choice = dialog.getByRole("combobox", { name: "Bright boon" });
    await expect(choice.getByRole("option")).toHaveText(["Brass boon", "Ember boon", "Lark boon"]);
    await choice.selectOption({ label: "Lark boon" });
    await dialog.getByRole("button", { name: "Bestow a bright boon", exact: true }).click();
    await expect(dialog).toBeHidden();
    const entities = (await api(gm, "GET", `/worlds/${world}/entities`)).body.entities;
    const pile = entities.find((e) => e.name === "Treasure pile");
    const gold = async () => (await api(gm, "GET", `/worlds/${world}/entities/${pile.id}`)).body.attributes.GOLD.value;
    expect(await gold()).toBe("1");
    // One of the type which is not among them is refused, saying which are
    const offered = (await api(gm, "GET", `/worlds/${world}/commands?for=${pile.id}`)).body.commands.find((c) => c.command === "bestow_a_bright_boon");
    expect(offered.params[0].labels).toEqual(["Brass boon", "Ember boon", "Lark boon"]);
    const iron = { ...offered.params[0].options[0], name: "iron_boon" };
    const refused = await api(gm, "POST", `/worlds/${world}/commands`, { command: "bestow_a_bright_boon", on: [pile.id], values: { boon: iron } });
    expect(JSON.stringify(refused.body)).toContain("Bright boon must be one of Brass boon, Ember boon, Lark boon.");
    expect(await gold()).toBe("1");
  });

  test("what a chosen one holds is listed in its panel, beside its values, as a purse holds a charm", async () => {
    // The prize purse has no sheet: its gold was all its panel said, and
    // the charm in it was in The world, as if it were a place
    const world = await table(gm, "duel_prizes", []);
    await enter(gm, world);
    const made = await api(gm, "POST", `/worlds/${world}/edits`, { kind: "create", name: "Rabbit foot", key: "rabbit_foot", entity_type: "charm", location: "prize" });
    expect(made.status).toBe(200);
    await gm.page.reload();
    // With a charm in it, it is a heading in The world, and opened by Open
    await (await worldList(gm)).getByRole("button", { name: "Open The prize purse" }).click();
    await expect(gm.page.locator(".detail h3").first()).toHaveText("The prize purse");
    const panel = gm.page.locator(".detail");
    await expect(panel.getByRole("heading", { name: "Holds" })).toBeVisible();
    await panel.locator(".held-list").getByRole("button", { name: "Rabbit foot" }).click();
    await expect(panel.locator("h3").first()).toHaveText("Rabbit foot");
    // One which holds nothing says nothing of it
    await expect(panel.getByRole("heading", { name: "Holds" })).toHaveCount(0);
  });

  test("the chosen one's commands are in Chosen, found by name, run on it alone", async () => {
    // A fighter's six, not a purse's, behind one button
    const open = async () => {
      await choose(gm, "Red");
      await gm.page.getByRole("group", { name: "The game's commands" }).getByRole("button", { name: "Commands for Red (9)…" }).click();
      const dialog = gm.page.getByRole("dialog");
      await expect(dialog.getByRole("heading", { name: "Commands for Red" })).toBeVisible();
      return dialog;
    };
    let dialog = await open();
    await expect(dialog.getByRole("button", { name: "Pay into the purse" })).toHaveCount(0);
    await dialog.getByRole("searchbox", { name: "Find commands" }).fill("enrol");
    await dialog.getByRole("searchbox", { name: "Find commands" }).press("Enter");
    await expect(dialog.getByRole("heading", { name: "Enrol: Red" })).toBeVisible();
    await dialog.getByLabel("School").selectOption({ label: "The Blade" });
    await dialog.getByRole("button", { name: "Enrol", exact: true }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red joins The Blade.");

    // A long choice is found by name in a picker; nothing is chosen until
    // one is, and the dialog asks for it
    dialog = await open();
    await dialog.getByRole("button", { name: "Award glory" }).click();
    await dialog.getByRole("button", { name: "Award glory", exact: true }).click();
    await expect(dialog.locator(".said")).toHaveText("Choose glory.");
    await dialog.getByRole("searchbox", { name: "Find glory" }).fill("12");
    await dialog.getByRole("button", { name: "12", exact: true }).click();
    await dialog.getByRole("button", { name: "Award glory", exact: true }).click();
    await expect(dialog).toBeHidden();
    const red = await entity("Red");
    const state = (await api(gm, "GET", `/worlds/${id}/entities/${red.id}`)).body;
    expect(state.attributes.FAME.value).toBe("12");
    // Blue was not given it
    const blue = await entity("Blue");
    expect((await api(gm, "GET", `/worlds/${id}/entities/${blue.id}`)).body.attributes.FAME.value).toBe("0");
  });

  test("a command chosen for one has focus on its first value, where typing goes", async () => {
    await choose(gm, "Red");
    const open = async (name) => {
      await gm.page.getByRole("group", { name: "The game's commands" }).getByRole("button", { name: "Commands for Red (9)…" }).click();
      const dialog = gm.page.getByRole("dialog");
      await dialog.getByRole("searchbox", { name: "Find commands" }).fill(name);
      await dialog.getByRole("searchbox", { name: "Find commands" }).press("Enter");
      return dialog;
    };
    // A choice of a few is its first field
    let dialog = await open("enrol");
    await expect(dialog.getByLabel("School")).toBeFocused();
    await dialog.getByRole("button", { name: "Close" }).click();
    // A long choice is a picker, whose search takes what is typed
    dialog = await open("glory");
    await expect(dialog.getByRole("searchbox", { name: "Find glory" })).toBeFocused();
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toBeHidden();
  });

  test("a chosen one with few commands has a button for each", async () => {
    const prizes = await table(gm, "duel_prizes", []);
    await enter(gm, prizes);
    // In nothing, so under Elsewhere, folded while a map is shown
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("prize");
    await choose(gm, "The prize purse");
    const commands = gm.page.getByRole("group", { name: "The game's commands" });
    await expect(commands.getByRole("button")).toHaveText(["Pay into the purse…"]);
    await commands.getByRole("button", { name: "Pay into the purse…" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Pay into the purse: The prize purse" })).toBeVisible();
    // Its values alone, with no line for whom it is for, not even "null"
    await expect(dialog.locator("form")).not.toContainText("null");
    await dialog.getByLabel("Gold pieces").fill("30");
    await dialog.getByRole("button", { name: "Pay into the purse", exact: true }).click();
    await expect(dialog).toBeHidden();
    const list = (await api(gm, "GET", `/worlds/${prizes}/entities`)).body.entities;
    const purse = list.find((e) => e.name === "The prize purse");
    expect((await api(gm, "GET", `/worlds/${prizes}/entities/${purse.id}`)).body.attributes.GOLD.value).toBe("30");

    // More than it holds is skipped by its requirement, which says why
    await commands.getByRole("button", { name: "Pay into the purse…" }).click();
    await dialog.getByLabel("Gold pieces").fill("-100");
    await dialog.getByRole("button", { name: "Pay into the purse", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(gm.page.locator(".said")).toHaveText("Pay into the purse: The prize purse has 30 gold.");
    expect((await api(gm, "GET", `/worlds/${prizes}/entities/${purse.id}`)).body.attributes.GOLD.value).toBe("30");
  });

  test("Add a map... makes a place and its map in one step, by the guide's form, and shows it", async () => {
    const world = await worldList(gm);
    await world.getByRole("button", { name: "Add a map..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Add a map" })).toBeVisible();
    await expect(dialog.getByLabel("Name")).toBeFocused();
    await dialog.getByLabel("Name").fill("The Mill");
    await dialog.getByLabel("Map").selectOption("hex");
    await dialog.getByLabel("Hexes").selectOption("pointy");
    await dialog.getByLabel("Columns").fill("12");
    await dialog.getByLabel("Rows").fill("9");
    // What is seen there, which `create` takes, kept with the place
    await dialog.getByLabel("What is seen there").fill("A mill by the water, its wheel still.");
    // Duel's creatures see, so it hides what the party cannot, unless told
    await expect(dialog.getByLabel("Hide what the party cannot see")).toBeChecked();
    await dialog.getByRole("button", { name: "Add the map" }).click();
    await expect(dialog).toBeHidden();
    const mill = (await api(gm, "GET", `/worlds/${id}/maps/the_mill`)).body;
    expect(mill.name).toBe("The Mill");
    expect(mill.grid).toEqual({ kind: "hex", columns: 12, rows: 9, scale: "5", orientation: "pointy" });
    expect(mill.fog).toBe("sight");
    const row = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.key === "the_mill");
    expect(JSON.stringify((await api(gm, "GET", `/worlds/${id}/look/${row.id}`)).body)).toContain("A mill by the water, its wheel still.");
    // Shown on the Map tab, to draw on
    await expect(gm.page.getByRole("tab", { name: "Map", exact: true })).toHaveAttribute("aria-selected", "true");
    // A second of the same name is a place of its own
    await (await worldList(gm)).getByRole("button", { name: "Add a map..." }).click();
    await dialog.getByLabel("Name").fill("The Mill");
    await dialog.getByLabel("Map").selectOption("none");
    await expect(dialog.getByLabel("Hexes")).toBeHidden();
    await expect(dialog.getByLabel("Columns")).toBeHidden();
    await dialog.getByRole("button", { name: "Add the map" }).click();
    await expect(dialog).toBeHidden();
    expect((await api(gm, "GET", `/worlds/${id}/maps/the_mill_2`)).body.grid.kind).toBe("none");
  });

  test("the Maps dialog offers Add a map..., and shows the map made", async () => {
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "Maps..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Add a map..." }).click();
    await expect(dialog.getByRole("heading", { name: "Add a map" })).toBeVisible();
    await expect(dialog.getByLabel("Name")).toBeFocused();
    await dialog.getByLabel("Name").fill("The Quay");
    await dialog.getByLabel("Map").selectOption("square");
    await dialog.getByLabel("Columns").fill("7");
    await dialog.getByLabel("Rows").fill("5");
    await dialog.getByRole("button", { name: "Add the map" }).click();
    await expect(dialog).toBeHidden();
    expect((await api(gm, "GET", `/worlds/${id}/maps/the_quay`)).body.grid.columns).toBe(7);
    await expect(gm.page.getByRole("tab", { name: "Map", exact: true })).toHaveAttribute("aria-selected", "true");
  });

  // Several of one are one edit, all or none, with the same place as one has
  test("adds several of one in one edit, each where one would go", async () => {
    await (await worldList(gm)).getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find what it is" }).fill("lucky");
    await dialog.getByRole("button", { name: "Lucky charm" }).click();
    const many = dialog.getByLabel("How many");
    await expect(many).toHaveValue("1");
    await expect(many).toHaveAttribute("max", "50");
    await dialog.getByLabel("Name", { exact: true }).fill("Pebble");
    // The key is made from the name, folded away, and is the GM's to change
    await expect(dialog.getByLabel("Key, to name it by")).toBeHidden();
    await dialog.getByText("Key: pebble", { exact: true }).click();
    await dialog.getByLabel("Key, to name it by").fill("pebble");
    await dialog.getByLabel("Where").selectOption({ label: "Red" });
    await many.fill("0");
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
    await expect(dialog).toBeVisible();
    await many.fill("3");
    const before = (await api(gm, "GET", `/worlds/${id}`)).body.tick;
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(gm.page.locator(".said:not(.error)")).toContainText("Added 3 of Pebble to Red.");
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red");
    const made = list.filter((e) => e.key?.startsWith("pebble"));
    expect(made.map((e) => e.key).sort()).toEqual(["pebble", "pebble_2", "pebble_3"]);
    for (const e of made) {
      expect(e.parent).toBe(red.id);
    }
    // One edit: one tick
    expect((await api(gm, "GET", `/worlds/${id}`)).body.tick).toBe(before + 1);
  });

  // What a GM adding a creature means by "goblin" is the monster, not a charm
  // of that name, and a row shows its key only where two read the same
  test("Add to the world puts a creature first, shows no key but to tell two apart, and offers only where it can go", async () => {
    id = await table(gm, "duel_many", []);
    await enter(gm, id);
    await (await worldList(gm)).getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find what it is" }).fill("goblin");
    const rows = dialog.locator(".picker-option");
    await expect(rows).toHaveCount(2);
    await expect(rows.first().locator(".picker-end")).toHaveText("goblin");
    await expect(rows.last().locator(".picker-end")).toHaveText("a_goblin");
    // No key where the label says it all
    await dialog.getByRole("searchbox", { name: "Find what it is" }).fill("lucky");
    await expect(dialog.locator(".picker-option .picker-end")).toHaveCount(0);
    await dialog.getByRole("button", { name: "Lucky charm" }).click();
    // Where: the arena and those with a slot for a charm, not the pit
    const where = dialog.getByLabel("Where");
    await expect(where.locator("option")).toHaveText(["Nowhere", "Arena", "Red", "Blue", "Ogre"]);
  });

  // A kind is read in words, not by its key, and a key is made from the name
  test("Add to the world lists kinds in words and makes the key from the name, the next free if taken", async () => {
    id = await table(gm, "duel_many", []);
    await enter(gm, id);
    await (await worldList(gm)).getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    const search = dialog.getByRole("searchbox", { name: "Find what it is" });
    // A kind of thing has no label: it is read in words, "Hoard", not its key
    await search.fill("hoard");
    await expect(dialog.getByRole("button", { name: "Hoard", exact: true })).toBeVisible();
    await expect(dialog.getByRole("button", { name: "hoard", exact: true })).toHaveCount(0);
    await search.fill("lucky");
    await dialog.getByRole("button", { name: "Lucky charm" }).click();
    await dialog.getByLabel("Name", { exact: true }).fill("Odd Pebble");
    await expect(dialog.getByText("Key: odd_pebble", { exact: true })).toBeVisible();
    await expect(dialog.getByLabel("Key, to name it by")).toBeHidden();
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
    await expect(dialog).toBeHidden();
    // Again: the name is taken, so the key is the next free
    await (await worldList(gm)).getByRole("button", { name: "Add to the world" }).click();
    await dialog.getByRole("searchbox", { name: "Find what it is" }).fill("lucky");
    await dialog.getByRole("button", { name: "Lucky charm" }).click();
    await dialog.getByLabel("Name", { exact: true }).fill("Odd Pebble");
    await expect(dialog.getByText("Key: odd_pebble_2", { exact: true })).toBeVisible();
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
    await expect(dialog).toBeHidden();
    const keys = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.map((e) => e.key);
    expect(keys).toContain("odd_pebble");
    expect(keys).toContain("odd_pebble_2");
  });

  // The game's commands for a selection are too many for a drop-down
  test("Run a command for a selection finds its command by name, with focus on the search", async () => {
    id = await table(gm, "duel_many", []);
    await enter(gm, id);
    await (await tick("Red")).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("combobox", { name: "Command" })).toHaveCount(0);
    const search = dialog.getByRole("searchbox", { name: "Find command" });
    await expect(search).toBeFocused();
    await gm.page.keyboard.type("glory");
    await dialog.getByRole("button", { name: "Award glory", exact: true }).click();
    await dialog.getByRole("searchbox", { name: "Find glory" }).fill("3");
    await dialog.getByRole("button", { name: "3", exact: true }).click();
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog).toBeHidden();
    const red = await entity("Red");
    const state = (await api(gm, "GET", `/worlds/${id}/entities/${red.id}`)).body;
    expect(state.attributes.FAME.value).toBe("3");
    await (await tick("Red")).uncheck();
  });

  test("a dialog opening on a picker or a choice has focus on it, so typing goes there", async () => {
    await (await worldList(gm)).getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("searchbox", { name: "Find what it is" })).toBeFocused();
    await gm.page.keyboard.type("lucky");
    await expect(dialog.getByRole("searchbox", { name: "Find what it is" })).toHaveValue("lucky");
    await dialog.getByRole("button", { name: "Close" }).first().click();
    await expect(dialog).toBeHidden();

    await choose(gm, "Red");
    await gm.page.getByRole("button", { name: "Move", exact: true }).click();
    await expect(gm.page.getByRole("dialog").getByRole("combobox", { name: "To", exact: true })).toBeFocused();
  });

  test("adds a charm into a fighter's slot, and moves it to another's", async () => {
    await (await worldList(gm)).getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    // The game's definitions by their names
    await dialog.getByRole("searchbox", { name: "Find what it is" }).fill("lucky");
    await dialog.getByRole("button", { name: "Lucky charm" }).click();
    await expect(dialog.getByLabel("Name", { exact: true })).toHaveValue("Lucky charm");
    await dialog.getByLabel("Where").selectOption({ label: "Red" });
    // Only what can take a charm: Red's charm slot, not his schools
    const into = dialog.getByLabel("Slot or container");
    await expect(into.locator("option")).toHaveText(["Directly in it", "Charm"]);
    await into.selectOption({ label: "Charm" });
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(gm.page.locator(".said:not(.error)")).toContainText("Added Lucky charm to Red.");
    const red = await entity("Red");
    let charm = await entity("Lucky charm");
    expect(charm.parent).toBe(red.id);
    expect(charm.holder.name).toBe("charm");

    // Found in the world list, where it is folded under Red
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("Lucky charm");
    await choose(gm, "Lucky charm");
    await gm.page.getByRole("button", { name: "Move", exact: true }).click();
    const move = gm.page.getByRole("dialog");
    await move.getByRole("combobox", { name: "To", exact: true }).selectOption({ label: "Blue" });
    await expect(move.getByLabel("Slot or container").locator("option")).toHaveText(["Directly in it", "Charm"]);
    await move.getByLabel("Slot or container").selectOption({ label: "Charm" });
    await move.getByRole("button", { name: "Move", exact: true }).click();
    await expect(move).toBeHidden();
    await expect(gm.page.locator(".said:not(.error)")).toContainText("Moved Lucky charm to Blue.");
    const blue = await entity("Blue");
    charm = await entity("Lucky charm");
    expect(charm.parent).toBe(blue.id);
    expect(charm.holder.name).toBe("charm");
    await (await worldList(gm)).getByRole("searchbox", { name: "Find in the world" }).fill("");
  });

  test("a search of the world says who has each thing it finds, in a line, each holder opening it", async () => {
    // See The GM's table on the page in docs/page/gm-screen.md: a line above the list
    const make = async (body) => {
      const made = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "create", ...body });
      expect(made.status).toBe(200);
    };
    const red = await entity("Red");
    const blue = await entity("Blue");
    const arena = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.id === red.parent);
    await make({ name: "Moon charm", key: "moon_a", definition: "lucky_charm", location: red.id, holder: "charm" });
    await make({ name: "Moon charm", key: "moon_b", definition: "lucky_charm", location: blue.id, holder: "charm" });
    await make({ name: "Moon charm", key: "moon_c", definition: "lucky_charm", location: arena.id });
    await make({ name: "Strongbox", key: "strongbox", entity_type: "hoard", location: arena.id });
    const box = await entity("Strongbox");
    await make({ name: "Moon charm", key: "moon_d", definition: "lucky_charm", location: box.id });
    await gm.page.reload();
    const list = await worldList(gm);
    const search = list.getByRole("searchbox", { name: "Find in the world" });
    const found = gm.page.locator(".world-found");
    await expect(found).toHaveCount(0);
    await search.fill("moon");
    await expect(found.locator("p")).toHaveCount(1);
    const line = found.locator("p").first();
    await expect(line).toContainText("Moon charm: ");
    // Each holder, in its slot; what lies in a place, and in a box there
    await expect(line.getByRole("button")).toHaveText(["Red (Charm)", "Blue (Charm)", "in Arena", "Strongbox in Arena"]);
    // Opening one shows that thing in Chosen
    await line.getByRole("button", { name: "Blue (Charm)" }).click();
    await expect(gm.page.locator(".detail h3").first()).toContainText("Moon charm");
    await gmTab(gm, "The world");
    // A name which nothing holds has no line, and a short screen is not pushed
    await search.fill("zzzz");
    await expect(found).toHaveCount(0);
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await search.fill("e");
    const box2 = await found.boundingBox();
    expect(box2.height).toBeLessThan(120);
    await search.fill("");
    await expect(found).toHaveCount(0);
  });

  const fame = async (name) => (await api(gm, "GET", `/worlds/${id}/entities/${(await entity(name)).id}`)).body.attributes.FAME.value;

  test("the whole party's commands are on the Party and Time tabs, and run on everyone in a seat", async () => {
    // Those the game marks for the party, a button each, on the Party tab
    await gmTab(gm, "Party");
    const party = gm.page.getByRole("region", { name: "The whole party" });
    await expect(party).toContainText("For everyone in a seat at once: Red, Blue.");
    await expect(party.getByRole("button")).toHaveText(["Breather…", "Award fame…", "More…"]);
    await party.getByRole("button", { name: "Award fame…" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Award fame: Red, Blue" })).toBeVisible();
    await expect(dialog.locator("form")).toContainText("For each of: Red, Blue. Each is given what is below, not a share of it.");
    await dialog.getByLabel("Fame").fill("2");
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    await expect(dialog).toBeHidden();
    expect(await fame("Red")).toBe("2");
    expect(await fame("Blue")).toBe("2");

    // And on the Time tab, where a rest is looked for
    await gmTab(gm, "Time");
    await expect(gm.page.getByRole("region", { name: "The whole party" }).getByRole("button")).toHaveText(["Breather…", "Award fame…", "More…"]);
  });

  test("each party card has the game's party commands for that character alone, and says who plays it", async () => {
    await gmTab(gm, "Party");
    const party = gm.page.getByRole("region", { name: "The party" });
    const red = party.locator(".party-cards > li").filter({ hasText: "Red" });
    const blue = party.locator(".party-cards > li").filter({ hasText: "Blue" });
    // One click from the character, for it alone, as the whole party's are
    await expect(red.getByRole("group", { name: "Commands for Red" }).getByRole("button")).toHaveText(["Breather…", "Award fame…"]);
    await red.getByRole("button", { name: "Award fame, for Red" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Award fame: Red" })).toBeVisible();
    await dialog.getByLabel("Fame").fill("3");
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    await expect(dialog).toBeHidden();
    expect(await fame("Red")).toBe("3");
    expect(await fame("Blue")).toBe("0");
    // Nobody plays either yet
    await expect(red.locator(".party-card-player")).toHaveText("Free to play");
    await expect(blue.locator(".party-card-player")).toHaveText("Free to play");
    await expect(blue.getByRole("button", { name: "Award fame, for Blue" })).toBeVisible();
  });

  test("a command with a when is offered only on those it holds of, on the cards and for the party", async () => {
    await gmTab(gm, "Party");
    const party = gm.page.getByRole("region", { name: "The party" });
    const whole = gm.page.getByRole("region", { name: "The whole party" });
    const red = party.locator(".party-cards > li").filter({ hasText: "Red" });
    const blue = party.locator(".party-cards > li").filter({ hasText: "Blue" });
    // Nobody has the fame Rally asks for, so it is nowhere
    await expect(gm.page.getByRole("button", { name: /^Rally/ })).toHaveCount(0);
    await red.getByRole("button", { name: "Award fame, for Red" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Fame").fill("50");
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    await expect(dialog).toBeHidden();
    // Red's card has it, Blue's has not, and the party's has it while one can
    await expect(red.getByRole("group", { name: "Commands for Red" }).getByRole("button")).toHaveText(["Breather…", "Rally…", "Award fame…"]);
    await expect(blue.getByRole("group", { name: "Commands for Blue" }).getByRole("button")).toHaveText(["Breather…", "Award fame…"]);
    await expect(whole.getByRole("button", { name: "Rally…" })).toBeVisible();
    // And among the commands for Red alone, not Blue
    expect(await fame("Red")).toBe("50");
  });

  test("the whole party's commands are offered as a fight ends", async () => {
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Start" }).click();
    await expect(gm.page.locator("ol.order li")).toHaveCount(3);
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect(dialog.getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    const after = dialog.getByRole("region", { name: "For the party, now the fight is over" });
    await after.getByRole("button", { name: "Award fame…" }).click();
    await expect(dialog.getByRole("heading", { name: "Award fame: Red, Blue" })).toBeVisible();
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    // It comes back, for the next, until it is closed
    await expect(dialog.getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    expect(await fame("Red")).toBe("1");
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toBeHidden();
  });

  test("the whole party's other commands are under More…, found by name", async () => {
    await gmTab(gm, "Party");
    const party = gm.page.getByRole("region", { name: "The whole party" });
    await party.getByRole("button", { name: /^More… commands for the whole party \(\d+\)$/ }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Commands for the whole party" })).toBeVisible();
    await dialog.getByRole("searchbox", { name: "Find commands" }).fill("glory");
    await dialog.getByRole("searchbox", { name: "Find commands" }).press("Enter");
    await expect(dialog.getByRole("heading", { name: "Award glory: Red, Blue" })).toBeVisible();
  });

  test("a sum is shared between those chosen, the odd one to the first", async () => {
    await (await tick("Red")).check();
    await (await tick("Blue")).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find command" }).fill("share");
    await dialog.getByRole("button", { name: "Share glory", exact: true }).click();
    await dialog.getByLabel("Glory to share between those chosen").fill("5");
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog).toBeHidden();
    const fame = async (name) => {
      const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
      const row = list.find((e) => e.name === name);
      return Number((await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body.attributes.FAME.value);
    };
    const parts = [await fame("Red"), await fame("Blue")];
    expect(parts.reduce((a, b) => a + b, 0)).toBe(5);
    expect(parts.slice().sort()).toEqual([2, 3]);
    await (await tick("Red")).uncheck();
    await (await tick("Blue")).uncheck();
  });

  test("a command's choice of definitions can be a different one for each of those chosen, each its own run", async () => {
    // See Giving items in The GM at the table in docs/page/gm-screen.md
    await (await tick("Red")).check();
    await (await tick("Blue")).check();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find command" }).fill("boon");
    await dialog.getByRole("button", { name: "Bestow a boon", exact: true }).click();
    // One choice for both, until the switch is ticked
    await expect(dialog.getByRole("group", { name: "Boon", exact: true })).toBeVisible();
    await expect(dialog.getByRole("group", { name: "Boon for Red" })).toBeHidden();
    await dialog.getByRole("checkbox", { name: "A different boon for each" }).check();
    await expect(dialog.getByRole("group", { name: "Boon", exact: true })).toBeHidden();
    // Nothing chosen for one is asked for, by name
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog.locator(".said")).toContainText("Choose boon for red.");
    await dialog.getByRole("group", { name: "Boon for Red" }).getByRole("button", { name: /^Brass boon/ }).click();
    await dialog.getByRole("group", { name: "Boon for Blue" }).getByRole("button", { name: /^Ember boon/ }).click();
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog).toBeHidden();
    // One run for each, each with its own boon: each a tick of its own, so each can be undone alone
    await gmTab(gm, "Log");
    await gm.page.getByRole("button", { name: "Undo..." }).click();
    const undo = gm.page.getByRole("dialog").getByRole("button", { name: "Undo Bestow a boon, by the GM", exact: true });
    await expect(undo).toHaveCount(1);
    await expect(gm.page.getByRole("dialog")).toContainText("and the 1 after it");
    await gm.page.keyboard.press("Escape");
    await gmTab(gm, "The world");
    for (const name of ["Red", "Blue"]) {
      const row = await entity(name);
      expect((await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body.attributes.FAME.value).toBe("1");
    }
    await (await tick("Red")).uncheck();
    await (await tick("Blue")).uncheck();
  });

  test("runs a command on two, and undoes it", async () => {
    await (await tick("Red")).check();
    await (await tick("Blue")).check();
    await (await tick("Hidden Pit")).check();
    await gmTab(gm, "The world");
    await expect(gm.page.locator(".selection")).toContainText("3 selected");
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("How much").selectOption({ label: "2" });
    await dialog.getByRole("button", { name: "Run" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red is wounded.");
    await expect(gm.page.locator(".log")).toContainText("Blue is wounded.");
    await expect(gm.page.locator(".said")).toContainText("left out Hidden Pit");
    // Each it ran on is said, not the last alone
    await expect(gm.page.locator(".said")).toContainText("Red is wounded. Blue is wounded.");
    expect(await life("Red")).toBe("3");

    await gm.page.getByRole("button", { name: "Undo..." }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Undo Wound, by the GM" }).click();
    await expect(gm.page.locator(".log")).toContainText("(The GM undid Wound, by the GM.)");
    expect(await life("Red")).toBe("5");
    expect(await life("Blue")).toBe("5");
  });
});
