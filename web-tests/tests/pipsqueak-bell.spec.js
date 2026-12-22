// Pipsqueak's table on the page (see PLAN.md, stage 5, in content/systems/pipsqueak): The Dinner
// Bell opened as its GM and as a player, the mouse's sheet in Pipsqueak's own theme with its
// paws and body on a figure and its pack as a grid of slots, and the workshop's recipes.
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, gmTab, play, settled, signedIn, table } = require("./helpers");

test.describe("Pipsqueak: The Dinner Bell", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1920, height: 1080 } });
    player = await signedIn(browser, "player", { viewport: { width: 1400, height: 900 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const shot = (who, name) =>
    who.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/pipsqueak-${name}.png` });

  /** Everything a test needs of its world. */
  async function world() {
    const id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const entity = (name) => list.find((e) => e.name === name).id;
    const map = (name) => maps.find((m) => m.name === name).id;
    return { id, entity, map };
  }

  /** The three mice go down the drain, and a rat and the spider are in the light. */
  async function downTheDrain(w) {
    const cells = { "Nettle Whitlow": [2, 21], "Bramble Hale": [3, 21], "Tuck Pennywhistle": [2, 22], "Old Weft": [9, 21] };
    const edits = [];
    for (const [name, [x, y]] of Object.entries(cells)) {
      edits.push({ kind: "place", entity: w.entity(name), map: w.map("The toolshed cellar"), at: { x: String(x), y: String(y) } });
    }
    const made = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "batch", reason: "Down the drain", edits });
    expect(made.status).toBe(200);
  }

  test("a player sees the hamlet's map, and a sheet of paws, body and a pack of slots", async () => {
    const w = await world();
    await play(player, w.id, "Nettle Whitlow");
    const { page } = player;
    await expect(page.locator(".map-ground")).toBeVisible();
    await shot(player, "1-play");
    await page.getByRole("button", { name: "Sheet" }).click();
    // The sheet itself: the player's own line beside the map (a `sheet-form`) has an HP and an STR too
    const sheet = page.locator(".sheet:not(.sheet-form)");
    await expect(sheet.locator(".sheet-stat").filter({ hasText: "STR" })).toContainText("6");
    await expect(sheet.locator(".sheet-track").filter({ hasText: "HP" })).toContainText("2 of 2");
    // The paws on the figure, on the first page beside the scores, where Magic Missile and the needle are
    await expect(sheet.locator(".sheet-slot").filter({ hasText: "Main paw" })).toContainText("Magic Missile");
    await expect(sheet.locator(".sheet-slot").filter({ hasText: "Off paw" })).toContainText("Needle");
    await shot(player, "2-sheet-mouse");
    // A pack of six slots on Gear
    await sheet.getByRole("tab", { name: "Gear" }).click();
    await expect(sheet.getByRole("region", { name: "Pack" }).locator(".sheet-row")).toHaveCount(7);
    await shot(player, "3-sheet-gear");
  });

  test("a friend's attack is not what the Actions open on, and is in the fold with the rest", async () => {
    const w = await world();
    // Bramble stands beside Nettle on the green, where there is no foe
    const green = w.map("Thimble Green");
    const tokens = (await api(gm, "GET", `/worlds/${w.id}/maps/${green}`)).body.tokens;
    const at = tokens.find((t) => t.name === "Nettle Whitlow").at;
    const beside = { x: String(Number(at.x) + 1), y: String(at.y) };
    const put = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Bramble Hale"), map: green, at: beside });
    expect(put.status).toBe(200);
    await play(player, w.id, "Nettle Whitlow");
    const { page } = player;
    const actions = page.locator(".actions");
    await expect(actions.getByRole("button").first()).toBeVisible();
    // Neither an attack nor a gambit on a friend is among what is open
    const open = actions.locator("button:visible");
    const names = await open.allInnerTexts();
    expect(names.filter((n) => /^(Attack|Gambit)/.test(n)), names.join(" | ")).toEqual([]);
    // They are in the Other fold, after what a player does, and are still there to take
    const other = actions.locator("details.cost-group.other");
    await expect(other.locator("button", { hasText: "Attack Bramble Hale" })).toHaveCount(1);
    await expect(other.locator("button", { hasText: "Gambit against Bramble Hale" })).toHaveCount(1);
    await shot(player, "friend-attacks");
    // Move is kept in sight (`in_sight`): listed above the fold, though a spell makes an Actions heading
    await expect(actions.locator("section.cost-group h4").first()).toBeVisible();
    const move = actions.locator("button", { hasText: /^Move/ });
    await expect(move).toHaveCount(1);
    await expect(move).toBeVisible();
    await expect(other.locator("button", { hasText: /^Move/ })).toHaveCount(0);
  });

  test("a friend's fall is told to a player, and learnt by looking at him", async () => {
    const w = await world();
    const green = w.map("Thimble Green");
    const tokens = (await api(gm, "GET", `/worlds/${w.id}/maps/${green}`)).body.tokens;
    const at = tokens.find((t) => t.name === "Nettle Whitlow").at;
    const beside = { x: String(Number(at.x) + 1), y: String(at.y) };
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Bramble Hale"), map: green, at: beside })).status).toBe(200);
    await play(player, w.id, "Nettle Whitlow");
    const { page } = player;
    await expect(page.locator(".map-ground")).toBeVisible();
    const bramble = w.entity("Bramble Hale");
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "set", entity: bramble, attribute: "HP", value: { kind: "number", value: "0" } })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "start_status", entity: bramble, status: "incapacitated" })).status).toBe(200);
    // Told in the page's words, not left to "more in the Log" (a fall in a fight says "is down", by the game's own on_start: pipsqueak_core.rs)
    await expect(page.locator("#app .said")).toContainText("The GM put Incapacitated on Bramble Hale");
    // And learnt by looking at him: how he stands, not his name alone
    await page.getByRole("button", { name: "Look" }).click();
    await page.locator("#dialog-body .choices").getByRole("button", { name: /^Bramble Hale/ }).click();
    const box = page.locator("#dialog-body");
    await expect(box).toContainText("HP 0 of");
    await expect(box).toContainText("Incapacitated");
    await shot(player, "friend-fall-look");
  });

  test("with free move off, a mouse's drag walks it by the rules", async () => {
    test.setTimeout(90000);
    const w = await world();
    // The hamlet is lit, and Nettle stands in it; nobody has a free move to fall back on
    expect((await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "free_move", on: false })).status).toBe(200);
    await play(player, w.id, "Nettle Whitlow");
    const { page } = player;
    const where = async () => {
      const { maps } = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body;
      const map = (await api(gm, "GET", `/worlds/${w.id}/maps/${maps.find((m) => m.name === "Thimble Green").id}`)).body;
      return map.tokens.find((t) => t.name === "Nettle Whitlow").at;
    };
    const before = await where();
    const token = page.locator('.token[data-name="Nettle Whitlow"]');
    await expect(token).toBeVisible();
    const box = await token.boundingBox();
    const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + box.width * 1.5, from.y, { steps: 4 });
    await page.mouse.move(from.x + box.width * 3, from.y, { steps: 4 });
    await page.mouse.up();
    await expect.poll(where).not.toEqual(before);
    await expect(page.locator(".said.error")).toHaveCount(0);
    await expect(page.locator(".view-panel.log")).toContainText("Nettle Whitlow moves.");
    await shot(player, "8-walked");
  });

  test("the GM has the site map, a sheet and the party's state", async () => {
    test.setTimeout(90000);
    const w = await world();
    await downTheDrain(w);
    await enter(gm, w.id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await gm.page.locator("select").filter({ hasText: "The toolshed cellar" }).first().selectOption({ label: "The toolshed cellar" });
    await expect(gm.page.locator(".map-head")).toContainText("The toolshed cellar");
    await expect(gm.page.getByText("Hex, 63360 inches")).toHaveCount(0);
    await settled(gm.page);
    await shot(gm, "4-gm-site");
    await gmTab(gm, "Party");
    await shot(gm, "5-gm-party");
  });

  test("a player is told of a Condition given to their mouse, and of one cleared, in the game's words", async () => {
    const w = await world();
    await play(player, w.id, "Nettle Whitlow");
    await enter(gm, w.id);
    const nettle = w.entity("Nettle Whitlow");
    const said = player.page.locator("#app .said");
    const gaveCondition = await api(gm, "POST", `/worlds/${w.id}/commands`, { command: "give_condition", on: [nettle], values: { condition: { kind: "string", value: "hungry" } } });
    expect(gaveCondition.status).toBe(200);
    await expect(said).toContainText("Nettle Whitlow gains Hungry: it takes a pack slot, and a meal or a full rest clears it.");
    // Cleared, it says which, and by what
    const cleared = await api(gm, "POST", `/worlds/${w.id}/commands`, { command: "clear_conditions", on: [nettle], values: { by: { kind: "string", value: "meal" } } });
    expect(cleared.status).toBe(200);
    await expect(said).toContainText("Nettle Whitlow is rid of Hungry, by a meal.");
    // An item put in the pack by hand sets nothing off, and the engine says it
    const given = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "create", name: "Torches", definition: "torches", location: nettle, holder: "pack" });
    expect(given.status).toBe(200);
    await expect(said).toContainText("The GM gave Nettle Whitlow Torches.");
  });

  // The save after damage to STR must be made (SRD l.441): its Prompt has a Go on, and no No for
  // the player, and no Cancel for the GM
  test("the save after damage to a score is asked of its player, who cannot say no", async () => {
    const w = await world();
    await play(player, w.id, "Nettle Whitlow");
    await enter(gm, w.id);
    const nettle = w.entity("Nettle Whitlow");
    const hurt = await api(gm, "POST", `/worlds/${w.id}/commands`, { command: "deal_damage", on: [nettle], values: { amount: { kind: "number", value: "4" } } });
    expect(hurt.status).toBe(200);
    const asked = await api(gm, "GET", `/worlds/${w.id}/prompt`);
    expect(asked.body.prompt.required).toBe(true);
    for (const who of [player, gm]) {
      const banner = who.page.locator("#app").getByText("roll the STR save").first();
      await expect(banner).toBeVisible();
      await expect(who.page.getByRole("button", { name: "Go on" }).first()).toBeVisible();
      await expect(who.page.getByRole("button", { name: "No", exact: true })).toHaveCount(0);
      await expect(who.page.getByRole("button", { name: "Cancel", exact: true })).toHaveCount(0);
    }
    await shot(player, "6-save-asked");
    await player.page.getByRole("button", { name: "Go on" }).first().click();
    await expect(player.page.getByRole("button", { name: "Go on" })).toHaveCount(0);
    const logged = (await api(gm, "GET", `/worlds/${w.id}/log`)).body.lines.join("\n");
    expect(logged).toContain("Nettle Whitlow rolls 1d20");
  });

  // A mouse at WIL 0 is insensible (SRD l.449): it cannot act, and says so where it is read, not
  // only in the Timeline, and it ends when WIL is above zero (the GM's edit is seen at the next Pass)
  test("a mouse which cannot act is told which status stops it, on its actions, its card and its sheet", async () => {
    const w = await world();
    await play(player, w.id, "Nettle Whitlow");
    await enter(gm, w.id);
    const { page } = player;
    const nettle = w.entity("Nettle Whitlow");
    const burnt = await api(gm, "POST", `/worlds/${w.id}/commands`, { command: "deal_damage", on: [nettle], values: { amount: { kind: "number", value: "20" }, attribute: { kind: "string", value: "WIL" } } });
    expect(burnt.status).toBe(200);
    // Told when it begins, in the Log (a notice says three lines and "more in the Log", the
    // burn's own coming first), and the card shows it at once
    const logged = async () => (await api(gm, "GET", `/worlds/${w.id}/log`)).body.lines.join("\n");
    expect(await logged()).toContain("Nettle Whitlow is insensible: WIL is zero");
    // The actions say once which status stops her, and how it ends
    const fold = page.locator(".actions details.cannot-act");
    await expect(fold).toHaveCount(1);
    await expect(fold.locator("summary")).toContainText("Nettle Whitlow cannot act now: Insensible. WIL is zero");
    await expect(fold.locator("summary")).toContainText("It ends when WIL is above zero.");
    // Her card shows it as it shows a Condition, though it takes no pack slot
    await expect(page.locator(".own-strip")).toContainText("Insensible");
    await page.getByRole("button", { name: "Sheet" }).click();
    await expect(page.locator(".sheet .sheet-chip").filter({ hasText: "Insensible" }).first()).toBeVisible();
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/pipsqueak-insensible.png` });
    // The GM's Party cards show it too
    await gmTab(gm, "Party");
    await expect(gm.page.locator("body")).toContainText("Insensible");
    // WIL above zero again ends it, at the next Pass, and she is told
    const set = await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "set", entity: nettle, attribute: "WIL", value: { kind: "number", value: "4" } });
    expect(set.status).toBe(200);
    const next = await api(gm, "POST", `/worlds/${w.id}/commands`, { command: "give_condition", on: [nettle], values: { condition: { kind: "string", value: "hungry" } } });
    expect(next.status).toBe(200);
    expect(await logged()).toContain("Nettle Whitlow comes to: WIL is above zero.");
    await expect(page.locator(".actions details.cannot-act")).toHaveCount(0);
  });

  test("the workshop offers a settlement, a faction, a room and a person to meet", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Pipsqueak ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Pipsqueak" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    // The recipes come by a request of their own, and the list is drawn
    // again with them
    const kind = page.getByLabel("Kind of a new block");
    await expect(kind).toContainText("A settlement…");
    const kinds = await kind.locator("option").allTextContents();
    for (const recipe of ["A settlement…", "A faction…", "A room of an adventure site…", "A non-player mouse…"]) {
      expect(kinds, recipe).toContain(recipe);
    }
    await shot(gm, "7-workshop");
    const found = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    expect((await api(gm, "DELETE", `/designs/${found.id}`)).status).toBe(200);
  });
});
