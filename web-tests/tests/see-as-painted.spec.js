const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

// See as on a map painted with grounds and tile art, as a fifth edition scenario's
// are (see See as in PAGE.md): it draws what the player's own map draws, the
// grounds only where the character knows, and the fog tells what is in view,
// remembered and unknown by three clear degrees of black. The page tests'
// other maps are plain, so a ground drawn from the base or from the grounds
// uncut by the fog went unseen. This is Duel's dark cellar, 12 by 8, painted:
// grass for a base, cobbles by Red and cobbles in the far corner, and a
// stone look for the walls.

test.describe("See as on a map painted with grounds", () => {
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

  const point = (x, y) => ({ x: String(x), y: String(y) });

  /** What a canvas holds at the middle of a cell of a map 12 by 8: its
   * colour and how clear it is. */
  const at = (canvas, x, y) => canvas.evaluate((c, [column, row]) => {
    const k = c.width / 12;
    const { data } = c.getContext("2d").getImageData(Math.floor((column + 0.5) * k), Math.floor((row + 0.5) * k), 1, 1);
    return [...data];
  }, [x, y]);

  test("the grounds and the fog are the player's own, and in view, remembered and unknown differ", async () => {
    const id = await table(gm, "duel_dark_square", [player]);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const map = maps[0].id;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const entity = (name) => list.find((e) => e.name === name).id;
    const edit = async (body) => expect((await api(gm, "POST", `/worlds/${id}/edits`, { map, ...body })).status).toBeLessThan(300);
    await edit({ kind: "map", set: { tilesets: ["plains", "buildings"], base: "grass", wall_look: "stone" } });
    // By Red, and in the far corner, which Red cannot see
    const near = [point(1, 1), point(2, 2), point(1, 3)];
    const far = [point(10, 6), point(11, 6), point(10, 7)];
    await edit({ kind: "ground", ground: "cobbles", cells: [...near, ...far], on: true });
    // Blue is out of the way, as the cellar's other tests have them
    await edit({ kind: "place", entity: entity("Blue"), at: point(8, 1) });
    await play(player, id, "Red");
    await expect(player.page.locator('.token[data-name="Red"]')).toBeVisible();
    await enter(gm, id);
    await expect(gm.page.locator('.token[data-name="Red"]')).toBeVisible();

    // What the server sends is the same to the player and to See as, and
    // holds no ground Red has not seen
    const sent = async (who, as = "") => (await api(who, "GET", `/worlds/${id}/maps/${map}${as}`)).body;
    const theirs = await sent(player);
    const looked = await sent(gm, `?as=${entity("Red")}`);
    expect(looked.grounds).toEqual(theirs.grounds);
    expect(looked.sight).toEqual(theirs.sight);
    expect(looked.base).toBe("grass");
    const cells = theirs.grounds.flatMap((g) => g.cells.map((c) => `${c.x},${c.y}`));
    expect(cells).toContain("2,2");
    expect(cells).not.toContain("10,6");
    expect(cells).not.toContain("11,6");
    // The GM's own map does hold them
    expect((await sent(gm)).grounds.flatMap((g) => g.cells.map((c) => `${c.x},${c.y}`))).toContain("10,6");

    // Red walks to the other end, so the cells by their start are remembered
    await edit({ kind: "place", entity: entity("Red"), at: point(1, 7) });
    await expect.poll(async () => (await sent(player)).sight.remembered).not.toEqual({});

    await gm.page.getByLabel("See as").selectOption({ label: "See as: Red" });
    await expect(gm.page.getByLabel("See as")).toHaveValue(String(entity("Red")));
    const canvases = (who) => ({ ground: who.page.locator(".map-ground"), fog: who.page.locator(".map-fog") });
    const mine = canvases(player);
    const seen = canvases(gm);
    const data = (canvas) => canvas.evaluate((c) => c.toDataURL());
    // Each page has drawn the same: the ground and the fog, pixel for pixel
    await expect.poll(async () => (await data(seen.fog)) === (await data(mine.fog))).toBe(true);
    await expect.poll(async () => (await data(seen.ground)) === (await data(mine.ground))).toBe(true);

    // In view is clear, remembered is dim, and unknown is black: three
    // degrees, each told from the others
    const view = await at(mine.fog, 1, 6);
    const remembered = await at(mine.fog, 1, 2);
    const unknown = await at(mine.fog, 10, 6);
    expect(view[3], "in view").toBe(0);
    expect(remembered[3], "remembered").toBeGreaterThan(80);
    expect(remembered[3], "remembered").toBeLessThan(220);
    expect(unknown[3], "unknown").toBe(255);
    // And so under See as
    expect(await at(seen.fog, 1, 6)).toEqual(view);
    expect(await at(seen.fog, 1, 2)).toEqual(remembered);
    expect(await at(seen.fog, 10, 6)).toEqual(unknown);
  });
});
