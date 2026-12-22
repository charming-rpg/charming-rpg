// What the GM reads at a glance on The Dinner Bell (Pipsqueak): a creature's numbers on To hand,
// in Turns and in Chosen, the dead marked, its attack beside its numbers; the map's zoom kept
// when the GM comes back to it; and the small words of the Time and Dice tabs and the map's key
// (see The GM's screen in docs/page/gm-screen.md).
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, play, settled, signedIn, table } = require("./helpers");

const SIZES = [[1920, 1080], [1366, 768]];

/** The party in the cellar's drain room, three rats beside them, one of them hurt and one dead,
 * and a fight begun. */
async function inTheCellar(gm, { fight = true, players = [] } = {}) {
  const id = await table(gm, "pipsqueak_bell", players, "pipsqueak");
  const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
  const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
  const entity = (name) => list.find((e) => e.name === name).id;
  const cellar = maps.find((m) => m.name === "The toolshed cellar").id;
  const cells = { "Nettle Whitlow": [2, 21], "Bramble Hale": [3, 21], "Tuck Pennywhistle": [2, 22] };
  const edits = Object.entries(cells).map(([name, [x, y]]) => ({ kind: "place", entity: entity(name), map: cellar, at: { x: String(x), y: String(y) } }));
  const rats = list.filter((e) => e.name.startsWith("Gnawgang"));
  rats.forEach((r, i) => edits.push({ kind: "place", entity: r.id, map: cellar, at: { x: String(4 + i), y: "21" } }));
  expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "batch", reason: "The cellar", edits })).status).toBe(200);
  const damage = (rat, amount) =>
    api(gm, "POST", `/worlds/${id}/commands`, { command: "deal_damage", on: [rat.id], values: { amount: { kind: "number", value: String(amount) }, attribute: { kind: "string", value: "STR" } } });
  expect((await damage(rats[1], 3)).status).toBe(200);
  expect((await damage(rats[2], 20)).status).toBe(200);
  if (fight) {
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true, with: [...Object.keys(cells).map(entity), ...rats.map((r) => r.id)] });
    expect(started.status).toBe(200);
  }
  await enter(gm, id);
  await gm.page.locator("select").filter({ hasText: "The toolshed cellar" }).first().selectOption({ label: "The toolshed cellar" });
  await expect(gm.page.locator(".token").first()).toBeVisible();
  return { id, rats, cellar, entity };
}

for (const [width, height] of SIZES) {
  test.describe(`The GM's glance at ${width} by ${height}`, () => {
    let gm;

    test.beforeAll(async ({ browser }) => {
      gm = await signedIn(browser, "gm", { viewport: { width, height } });
    });

    test.afterEach(() => {
      expect(gm.problems).toEqual([]);
    });

    test.afterAll(async () => {
      await gm.context.close();
    });

    test("a creature's HP and main values are on To hand, in Turns and in Chosen, the dead marked, and its attack beside them", async () => {
      test.setTimeout(120000);
      const { rats } = await inTheCellar(gm);
      const { page } = gm;
      await page.locator(`.token[data-name="${rats[0].name}"]`).click();
      const hand = page.locator(".to-hand");
      // Its HP, its scores and its armour, and its Attack and Damage, with the map in view
      await expect(hand).toContainText("3 of 3");
      for (const word of ["STR", "DEX", "WIL", "Armour"]) {
        await expect(hand).toContainText(word);
      }
      await expect(hand.getByRole("button", { name: /^Attack/ }).first()).toBeVisible();
      // The bar is a traffic light, with the numbers as words beside it
      await expect(hand.locator(".sheet-meter")).toHaveAttribute("low", /\d/);
      await expect(hand.locator(".sheet-meter")).toHaveAttribute("title", "over half left");
      // And To hand is no taller for it: 170px, its three rows of actions
      // (150px with two, before the user's decision of 2026-12-20)
      const box = await hand.boundingBox();
      expect(box.height).toBeLessThanOrEqual(170);
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/glance-${width}-hand.png` });
      // Its attack opens from there: which attack, and at whom
      await hand.getByRole("button", { name: /^Attack/ }).first().click();
      await expect(page.locator("dialog[open]")).toContainText("Target");
      await page.keyboard.press("Escape");
      // Turns: each creature's HP, the hurt one's bar low, and the dead one marked, in words
      await gmTab(gm, "Turns");
      const rows = page.locator(".turns-panel .order li");
      await expect(rows.filter({ hasText: `${rats[1].name}` }).first()).toContainText("0 of 3");
      const dead = rows.filter({ hasText: rats[2].name });
      await expect(dead).toHaveClass(/is-down/);
      await expect(dead).toContainText("Down");
      await expect(dead).toContainText("Dead");
      await expect(rows.filter({ hasText: "Nettle Whitlow" })).not.toHaveClass(/is-down/);
      // At nothing the bar is red, not an empty grey track; and Down is plain
      const zero = rows.filter({ hasText: rats[1].name }).first().locator(".sheet-meter");
      await expect(zero).toHaveClass(/empty/);
      expect(await zero.evaluate((n) => getComputedStyle(n).backgroundColor), "the empty bar's track").not.toBe("rgba(0, 0, 0, 0)");
      const mark = dead.locator(".slot-mark.down");
      expect(await mark.evaluate((n) => getComputedStyle(n).fontWeight), "Down's weight").toBe("700");
      // Chosen to the dead rat, To hand says Down too
      await dead.locator("button.slot-name").click();
      await gmTab(gm, "Map");
      await expect(hand.locator(".to-hand-chosen .slot-mark.down")).toHaveText("Down");
      await page.locator(`.token[data-name="${rats[0].name}"]`).click();
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/glance-${width}-turns.png` });
      // Chosen reads as a card, not a table: its scores, its Hit Protection, what it wants, and the table of values folded
      await gmTab(gm, "Chosen");
      const sheet = page.locator(".view-panel.detail div.sheet:not(.sheet-form)");
      await expect(sheet).toContainText("Hit Protection");
      // Its big bar is the traffic light the strip's is: one number, one colour
      await expect(sheet.locator(".sheet-meter")).toHaveAttribute("title", "over half left");
      await expect(sheet.locator(".sheet-meter")).toHaveAttribute("low", /\d/);
      await expect(sheet).toContainText("Critical damage");
      await expect(sheet).toContainText("Wants");
      await expect(page.locator("details.edit-values")).not.toHaveAttribute("open", "");
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/glance-${width}-chosen.png` });
    });

    test("a creature has one Attack, its own, and Strike says who is struck", async () => {
      test.setTimeout(120000);
      const { rats } = await inTheCellar(gm);
      const { page } = gm;
      await gmTab(gm, "Turns");
      const row = page.locator(".turns-panel .order li").filter({ hasText: rats[0].name }).first();
      // Its row has the one Attack, beside its name; the strip does not offer another
      await expect(row.getByRole("button", { name: /^Attack/ })).toHaveCount(1);
      await row.getByRole("button", { name: /^Attack/ }).click();
      const dialog = page.locator("dialog[open]");
      // Its own attacks, by name, and whom it reaches: no free-text Which, no map as a target
      await expect(dialog.locator("input:not([type=checkbox])")).toHaveCount(0);
      await expect(dialog).toContainText("Target");
      await expect(dialog).not.toContainText("The Long Meadow");
      await page.keyboard.press("Escape");
      // Strike says who strikes whom
      await row.getByRole("button", { name: /^Strike/ }).click();
      await expect(dialog).toContainText("Target");
      await expect(dialog).not.toContainText("(l.");
      await page.keyboard.press("Escape");
      // To hand's strip, which has no Attack beside the name, still offers the creature's own
      await gmTab(gm, "Map");
      await page.locator(`.token[data-name="${rats[0].name}"]`).click();
      const hand = page.locator(".to-hand");
      await hand.getByRole("button", { name: /^Attack/ }).first().click();
      await expect(dialog.locator("input:not([type=checkbox])")).toHaveCount(0);
      await expect(dialog).not.toContainText("The Long Meadow");
      await expect(dialog).not.toContainText("(l.");
    });

    test("a player is shown none of a creature's numbers", async ({ browser }) => {
      test.setTimeout(120000);
      const player = await signedIn(browser, "player", { viewport: { width: 1400, height: 900 } });
      try {
        const { id } = await inTheCellar(gm, { players: [player] });
        await play(player, id, "Nettle Whitlow");
        await player.page.waitForTimeout(1500);
        const said = await player.page.locator("body").innerText();
        expect(said).not.toContain("Armour");
        expect(said).not.toMatch(/\bDead\b/);
      } finally {
        await player.context.close();
      }
    });

    test("coming back to the map keeps the zoom the GM left", async () => {
      test.setTimeout(120000);
      const { id, entity } = await inTheCellar(gm, { fight: false });
      const { page } = gm;
      await settled(page);
      const zoom = () => page.locator(".map-view-buttons").innerText();
      const before = await zoom();
      await gmTab(gm, "Turns");
      // What the party knows grows while the GM is elsewhere: a torch is lit
      const torches = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Torches" && e.location === entity("Nettle Whitlow"))
        ?? (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Torches");
      const lit = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: torches.id, attribute: "LIT", value: { kind: "bool", value: true } });
      expect(lit.status).toBe(200);
      await page.waitForTimeout(1200);
      await gmTab(gm, "Map");
      await page.waitForTimeout(1200);
      expect(await zoom()).toEqual(before);
    });

    test("the Time tab's box says its hint in the game's units, and the dice ask's names choose one alone", async () => {
      test.setTimeout(120000);
      await inTheCellar(gm, { fight: false });
      const { page } = gm;
      await gmTab(gm, "Time");
      await expect(page.locator("input.advance")).toHaveAttribute("placeholder", "3 rounds, 1 turn, 1 watch");
      // The Dice tab's ask: a click on a name chooses that one, and no other
      await gmTab(gm, "Dice");
      await page.getByRole("button", { name: /Ask a player to roll on/ }).first().click();
      const dialog = page.locator("dialog[open]");
      const boxes = dialog.locator(".ask-for-who input[type=checkbox]");
      await expect(boxes).toHaveCount(3);
      // Each box keeps its character's name, for a screen reader
      await expect(dialog.getByRole("checkbox", { name: "Bramble Hale", exact: true })).toBeVisible();
      await dialog.getByRole("button", { name: "Only Nettle Whitlow", exact: true }).click();
      await expect(boxes.nth(0)).toBeChecked();
      await expect(boxes.nth(1)).not.toBeChecked();
      await expect(boxes.nth(2)).not.toBeChecked();
      await dialog.getByRole("button", { name: "Everyone", exact: true }).click();
      await expect(boxes.nth(2)).toBeChecked();
    });
  });
}

// A bar is a traffic light only where its sheet says `bands = true` (see Tracks in docs/dsl/sheets.md):
// the duel's Life track does not say, so a fighter at a quarter is not drawn red
test.describe("A bar which does not ask for bands", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("is plain for the GM, as it is for a player", async () => {
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(gm.page.getByRole("button", { name: "End encounter" })).toBeVisible();
    const meter = gm.page.locator("ol.order > li .sheet-form.form-line .sheet-meter").first();
    await expect(meter).toBeVisible();
    await expect(meter).not.toHaveAttribute("low", /.*/);
    await expect(meter).not.toHaveAttribute("title", /left$/);
  });
});

// A map whose distances pass time says `free_move = false` (see Free move in docs/engine/maps.md):
// on The Dinner Bell the scenario is on free move, and its overland map, a mile a hex, is not
test.describe("A map which says free move is off for itself", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("walks a player's drag by the rules there, and not on the other maps, unless the GM turns it on", async () => {
    const id = await table(gm, "pipsqueak_bell", [player], "pipsqueak");
    await play(player, id, "Nettle");
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const meadow = maps.find((m) => m.name === "The Long Meadow").id;
    const cellar = maps.find((m) => m.name === "The toolshed cellar").id;
    const nettle = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Nettle Whitlow").id;
    const place = (map, x, y) => api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: nettle, map, at: { x: String(x), y: String(y) } });
    const drag = (map, x, y) => api(player, "POST", `/worlds/${id}/maps/${map}/free-move`, { entity: nettle, at: { x: String(x), y: String(y) } });
    const summary = async () => (await api(gm, "GET", `/worlds/${id}`)).body.free_move;
    // The scenario is on, and the meadow says otherwise for itself
    expect(await summary()).toMatchObject({ on: true, set_by: "scenario", maps: { [meadow]: false } });
    expect((await place(meadow, 5, 1)).status).toBe(200);
    expect((await drag(meadow, 4, 1)).status).toBe(409);
    expect((await place(cellar, 2, 21)).status).toBe(200);
    expect((await drag(cellar, 3, 21)).status).toBe(200);
    // The GM's switch is the world's, and holds on every map
    expect((await place(meadow, 5, 1)).status).toBe(200);
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "free_move", on: true });
    expect((await drag(meadow, 4, 1)).status).toBe(200);
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "free_move", on: null });
    expect((await drag(meadow, 5, 1)).status).toBe(409);
    // The GM's map says so, to everyone, as free move off does
    await enter(gm, id);
    await gm.page.locator("select").filter({ hasText: "The Long Meadow" }).first().selectOption({ label: "The Long Meadow" });
    await expect(gm.page.locator(".map-head")).toContainText("free move is off");
    await expect(gm.page.getByRole("button", { name: "Turn free move on" })).toBeVisible();
    await expect(gm.page.locator('select[aria-label="Free move"] option').first()).toHaveText("Free move: as this map says");
    await gm.page.locator("select").filter({ hasText: "The Long Meadow" }).first().selectOption({ label: "The toolshed cellar" });
    await expect(gm.page.locator(".map-head")).not.toContainText("free move is off");
    expect(gm.problems).toEqual([]);
  });
});
