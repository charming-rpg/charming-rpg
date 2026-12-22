// The GM and a player at a table with a map, for the files which test maps.
const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

const KINDS = ["square", "hex", "measured"];

/** Signs in a GM and a player for a file's tests, and gives the two and what
 * the tests do with them. Called in a `describe`, whose tests have them. */
function mapTable() {
  // The same two throughout, filled in as the tests start
  const gm = {};
  const player = {};

  test.beforeAll(async ({ browser }) => {
    // Their requests are watched, and some held back.
    Object.assign(gm, await signedIn(browser, "gm", { model: "window" }));
    Object.assign(player, await signedIn(browser, "player", { model: "window" }));
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** Everything a test needs of its world. */
  async function world(kind) {
    const id = await table(gm, `duel_${kind}`, [player]);
    const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const entity = (name) => list.find((e) => e.name === name).id;
    return { id, map: maps[0].id, entity };
  }

  const read = async (w) => (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}`)).body;

  const position = async (w, name) =>
    (await read(w)).tokens.find((t) => t.name === name)?.at;

  const tokenOn = ({ page }, name) => page.locator(`.token[data-name="${name}"]`);

  /** The middle of something, on the screen. */
  async function middle(locator) {
    const box = await locator.boundingBox();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }

  /** The middle of something once it has stopped moving, as a token slides
   * back to where it was. */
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

  /** A place on the map, as parts of its width and height. */
  async function spot({ page }, across, down) {
    const box = await page.locator(".map-ground").boundingBox();
    return { x: box.x + box.width * across, y: box.y + box.height * down };
  }

  async function drag({ page }, from, to) {
    // The mouse cannot reach past the window: where an end is below it, as
    // the tray's chips can be under a header of two rows, the page is
    // scrolled down so both are in it, and the points with it
    const { height } = page.viewportSize();
    const below = Math.max(from.y, to.y) - (height - 8);
    if (below > 0 && Math.min(from.y, to.y) - below > 8) {
      const moved = await page.evaluate((by) => {
        const was = scrollY;
        scrollBy(0, by);
        return scrollY - was;
      }, below);
      from = { x: from.x, y: from.y - moved };
      to = { x: to.x, y: to.y - moved };
    }
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
    await page.mouse.move(to.x, to.y, { steps: 4 });
    await page.mouse.up();
  }

  async function seated(w) {
    await api(gm, "POST", `/worlds/${w.id}/edits`, {
      kind: "place",
      entity: w.entity("Blue"),
      at: (await read(w)).grid.kind === "measured" ? { x: "47.5", y: "32.5" } : { x: "8", y: "1" },
    });
  }

  /** Red's player and the GM, each looking at the map. */
  async function atTheTable(kind) {
    const w = await world(kind);
    await seated(w);
    await play(player, w.id, "Red");
    await expect(tokenOn(player, "Red")).toBeVisible();
    await enter(gm, w.id);
    await expect(tokenOn(gm, "Red")).toBeVisible();
    return w;
  }

  /** A step's worth of the screen from a token: to the right of it. */
  async function nextTo(who, name, cells = 2) {
    const box = await who.page.locator(".map-ground").boundingBox();
    const across = { square: 12, hex: 10, measured: 12 };
    const width = box.width / across[who.kind ?? "square"];
    const from = await middle(tokenOn(who, name));
    return { from, to: { x: from.x + width * cells, y: from.y } };
  }

  /** Moves the turn on until it is this character's, or until it is not. */
  async function turnOf(w, name, wanted = true) {
    for (let i = 0; i < 12; i++) {
      const summary = (await api(gm, "GET", `/worlds/${w.id}`)).body;
      const up = summary.turns.who.includes(w.entity(name));
      if (up === wanted && summary.turns.who.length > 0) {
        return;
      }
      if (summary.time_request) {
        await api(gm, "POST", `/worlds/${w.id}/time`, { kind: "approve" });
      }
      await api(gm, "POST", `/worlds/${w.id}/turn`, { kind: "end" });
    }
    throw new Error(`the turn never came to where ${name} is wanted`);
  }

  /** The page's own `Tools`. */
  const toolButton = ({ page }, name) => page.locator(".map-toolbar").getByRole("button", { name, exact: true });

  return { gm, player, world, read, position, tokenOn, middle, settled, spot, drag, seated, atTheTable, nextTo, turnOf, toolButton };
}

module.exports = { KINDS, mapTable };
