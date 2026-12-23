// What a drag moves on a map: the GM's group, said and deliberate, one token
// alone when the GM wants it, a player's own character alone, and a player
// told who moved theirs (see Select many and Actions on the map in
// docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, passOn, play, signedIn, table } = require("./helpers");

test.describe("what a drag moves", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const tokenOn = ({ page }, name) => page.locator(`.token[data-name="${name}"]`);

  async function middle(locator) {
    const box = await locator.boundingBox();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }

  async function settled(locator) {
    let last = null;
    await expect.poll(async () => {
      const now = JSON.stringify(await locator.boundingBox());
      const same = now === last;
      last = now;
      return same;
    }).toBe(true);
    return middle(locator);
  }

  async function drag({ page }, from, to) {
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
    await page.mouse.move(to.x, to.y, { steps: 4 });
    await page.mouse.up();
  }

  /** Two cells to the right of a token, on the screen. */
  async function twoOver({ page }, name) {
    const box = await page.locator(".map-ground").boundingBox();
    const from = await settled(tokenOn({ page }, name));
    return { from, to: { x: from.x + (box.width / 12) * 2, y: from.y } };
  }

  /** Red's player and the GM at Duel's square map, with Blue beside Red. */
  async function atTheTable(blueAt = { x: "8", y: "1" }, kind = "square") {
    const id = await table(gm, `duel_${kind}`, [player]);
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const entity = (name) => list.find((e) => e.name === name).id;
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const w = { id, map: maps[0].id, entity };
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "place", entity: entity("Blue"), at: blueAt });
    await play(player, id, "Red");
    await expect(tokenOn(player, "Red")).toBeVisible();
    await enter(gm, id);
    await expect(tokenOn(gm, "Red")).toBeVisible();
    return w;
  }

  const position = async (w, name) =>
    (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}`)).body.tokens.find((t) => t.name === name)?.at;

  /** Ticks in The world, as the GM does to Ask or rest them, then back to the map. */
  async function tick(names) {
    await gmTab(gm, "The world");
    for (const name of names) {
      await gm.page.getByRole("checkbox", { name: `Select ${name}`, exact: true }).first().check();
    }
    await gmTab(gm, "Map");
  }

  test("those ticked are said on the map, with how many a drag moves, and one is moved alone by the button or by Alt", async () => {
    const w = await atTheTable();
    await tick(["Red", "Blue"]);
    const chip = gm.page.locator(".map-chosen");
    await expect(chip).toHaveText("2 chosen: a drag moves all 2.");
    const red = await position(w, "Red");
    const blue = await position(w, "Blue");

    // Drag one alone
    await gm.page.getByRole("button", { name: "Drag one alone" }).click();
    await expect(chip).toHaveText("2 chosen: a drag moves only the one dragged.");
    let { from, to } = await twoOver(gm, "Red");
    await drag(gm, from, to);
    await expect.poll(() => position(w, "Red")).not.toEqual(red);
    expect(await position(w, "Blue")).toEqual(blue);
    await expect(gm.page.locator(".map-status")).toContainText("Red was placed, not walked");

    // Back to moving them together
    await gm.page.getByRole("button", { name: "Drag them all" }).click();
    await expect(chip).toHaveText("2 chosen: a drag moves all 2.");

    // Alt for one drag
    const again = await position(w, "Red");
    ({ from, to } = await twoOver(gm, "Red"));
    await gm.page.keyboard.down("Alt");
    await drag(gm, from, to);
    await gm.page.keyboard.up("Alt");
    await expect.poll(() => position(w, "Red")).not.toEqual(again);
    expect(await position(w, "Blue")).toEqual(blue);

    // And Clear chooses no one
    await gm.page.locator(".map-asks").getByRole("button", { name: "Clear" }).click();
    await expect(chip).toHaveCount(0);
    await expect(gm.page.locator(".token.is-picked")).toHaveCount(0);
  });

  test("a group chosen with Shift-click still moves together, and says how many", async () => {
    const w = await atTheTable();
    const red = await position(w, "Red");
    const blue = await position(w, "Blue");
    await gm.page.keyboard.down("Shift");
    await tokenOn(gm, "Red").click();
    await tokenOn(gm, "Blue").click();
    await gm.page.keyboard.up("Shift");
    await expect(gm.page.locator(".map-chosen")).toHaveText("2 chosen: a drag moves all 2.");
    const { from, to } = await twoOver(gm, "Red");
    await drag(gm, from, to);
    await expect.poll(() => position(w, "Red")).not.toEqual(red);
    await expect.poll(() => position(w, "Blue")).not.toEqual(blue);
  });

  test("the GM's Come out leaves no one chosen, so the next drag moves one token", async () => {
    const w = await atTheTable({ x: "8", y: "1" }, "traps");
    await gm.page.getByRole("button", { name: "Sites" }).click();
    const box = await gm.page.locator(".map-ground").boundingBox();
    await gm.page.mouse.click(box.x + (box.width * 1.5) / 12, box.y + (box.height * 1.5) / 8);
    const form = gm.page.getByRole("dialog");
    await form.getByLabel("Leads to").selectOption({ label: "The Cellar" });
    await form.getByLabel("Label").fill("Cellar stair");
    await form.getByRole("button", { name: "Save" }).click();
    await expect.poll(async () => (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}`)).body.sites?.[0]?.name).toBe("cellar_stair");
    await gm.page.getByRole("button", { name: "Select", exact: true }).click();
    await player.page.getByRole("button", { name: "Go in: Cellar stair" }).click();
    await expect(player.page.locator(".map-head h2")).toHaveText("The Cellar");
    const cellar = (await api(gm, "GET", `/worlds/${w.id}/maps`)).body.maps.find((m) => m.name === "The Cellar");
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), map: cellar.id, at: { x: "5", y: "5" } });
    await gm.page.locator(".map-head select").first().selectOption({ label: "The Cellar" });
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    await tokenOn(gm, "Red").click();
    await gm.page.evaluate(async (blue) => {
      const { session } = await import("./app.js");
      session.selected.add(blue);
    }, w.entity("Blue"));
    await gm.page.getByRole("button", { name: "Come out to Trap Pit" }).click();
    await expect.poll(async () => (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}`)).body.tokens.map((t) => t.name)).toEqual(expect.arrayContaining(["Blue", "Red"]));
    expect(await gm.page.evaluate(async () => (await import("./app.js")).session.selected.size)).toBe(0);
    await expect(gm.page.locator(".map-chosen")).toHaveCount(0);
  });

  test("a player's drag moves their own character alone, though others share its cell and the GM has them ticked", async () => {
    const w = await atTheTable({ x: "1", y: "1" });
    const red = await position(w, "Red");
    await tick(["Red", "Blue"]);
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "free_move", on: true });
    const blue = await position(w, "Blue");
    expect(blue).toEqual(red);
    const { from, to } = await twoOver(player, "Red");
    await drag(player, from, to);
    // The page may ask how to move, and warn of what the rules would not allow
    const dialog = player.page.getByRole("dialog");
    for (const name of [/Free move/, "Go on"]) {
      const button = dialog.getByRole("button", { name });
      if (await button.waitFor({ timeout: 1500 }).then(() => true, () => false)) {
        await button.click();
      }
    }
    await expect.poll(() => position(w, "Red")).not.toEqual(red);
    expect(await position(w, "Blue")).toEqual(blue);
  });

  test("a player is told by the Log and a notice who set their character down", async () => {
    const w = await atTheTable();
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Red"), at: { x: "3", y: "3" } });
    await expect(player.page.locator("#app .said")).toContainText(/The GM placed Red on /);
    const { lines } = (await api(player, "GET", `/worlds/${w.id}/log`)).body;
    expect(lines.filter((l) => l.startsWith("The GM placed Red"))).toHaveLength(1);
  });

  test("the map and the Log tell of the same, latest placing, though the first reply comes last", async () => {
    const w = await atTheTable();
    let held = false;
    // The first edit's reply is slow, so it comes after the second's
    await gm.page.route("**/worlds/*/edits", async (route) => {
      if (route.request().method() !== "POST" || held) {
        return route.continue();
      }
      held = true;
      const reply = await passOn(route);
      await new Promise((done) => setTimeout(done, 1200));
      return route.fulfill({ response: reply });
    });
    let { from, to } = await twoOver(gm, "Red");
    await drag(gm, from, to);
    ({ from, to } = await twoOver(gm, "Blue"));
    await drag(gm, from, to);
    await expect(gm.page.locator(".map-status")).toContainText("was placed, not walked", { timeout: 15000 });
    await expect.poll(async () => {
      const { lines } = (await api(gm, "GET", `/worlds/${w.id}/log`)).body;
      return lines.filter((l) => l.startsWith("The GM placed")).at(-1);
    }).toMatch(/^The GM placed Blue/);
    await gm.page.waitForTimeout(1800);
    await expect(gm.page.locator(".map-status")).toContainText("Blue was placed, not walked");
    await gm.page.unroute("**/worlds/*/edits");
  });
});
