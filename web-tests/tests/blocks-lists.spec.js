// A list in the blocks, as a row of sockets: dragged by the pointer, kept in the
// layout the formatter gives it, and picked from the entities of every file of
// the design (see Lists in the blocks in docs/page/gm-screen.md).
const { expect, test } = require("@playwright/test");
const { answered, firstScreen, showText, signedIn } = require("./helpers");

test.describe("lists in the blocks", () => {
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

  const removed = async (page, name) => {
    await page.locator(".ws-more summary").click();
    await page.getByRole("button", { name: "Remove design" }).click();
    await answered(page, "Remove for good");
    await expect(page.getByText("Your characters")).toBeVisible();
    await expect(page.locator(".workshop-panel")).not.toContainText(name);
  };

  /** A copy of Campus Rivals, its scenario open as text and blocks. */
  const rivals = async (label) => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `${label} ${Date.now().toString(36)}`;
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
    const id = name.toLowerCase().replace(/[^a-z0-9]+/g, "_");
    return { page, name, id, text: page.getByLabel("Text of scenario.charmrpg"), scenario: page.getByRole("region", { name: `scenario ${id}` }) };
  };

  /** Drags the grip of a list's item to the middle of another's socket, by the pointer. */
  const drag = async (page, grip, to, side = "after") => {
    const from = await grip.boundingBox();
    // The whole item, with its grip and its ×, not only its socket
    const at = await to.locator("xpath=..").boundingBox();
    await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
    await page.mouse.down();
    await page.mouse.move(side === "after" ? at.x + at.width - 2 : at.x + 2, at.y + at.height / 2, { steps: 6 });
    await page.mouse.up();
  };

  test("an item is dragged to a new place by the pointer, the focus going with it", async () => {
    const { page, name, id, text, scenario } = await rivals("Dragged list");
    await text.fill((await text.inputValue()).replace("[ren, sam]", "[ren, sam, kim]"));
    const item = (n) => scenario.getByLabel(`players ${n} of scenario ${id}`, { exact: true });
    await expect(item(3)).toHaveValue("kim");
    // Said by names until it is clicked, which shows its sockets
    await scenario.locator(".blk-list-said").click();
    // The first dragged past the last, to the end
    await drag(page, scenario.getByRole("button", { name: `Drag ren in players of scenario ${id}` }), item(3));
    await expect(text).toHaveValue(/players\s*=\s*\[sam, kim, ren\]/);
    await expect(item(3)).toHaveValue("ren");
    await expect(item(3)).toBeFocused();
    // The last dragged to the front, as Alt with the arrow keys would put it, a step at a time
    await drag(page, scenario.getByRole("button", { name: `Drag ren in players of scenario ${id}` }), item(1), "before");
    await expect(text).toHaveValue(/players\s*=\s*\[ren, sam, kim\]/);
    await expect(item(1)).toBeFocused();
    // One let go where it was changes nothing, and the keyboard still moves it
    const before = await text.inputValue();
    await drag(page, scenario.getByRole("button", { name: `Drag ren in players of scenario ${id}` }), item(1), "after");
    await expect(text).toHaveValue(before);
    await item(1).focus();
    await item(1).press("Alt+ArrowRight");
    await expect(text).toHaveValue(/players\s*=\s*\[sam, ren, kim\]/);
    await expect(item(2)).toBeFocused();
    await removed(page, name);
  });

  test("a list over several lines keeps its layout as it is changed", async () => {
    const { page, name, id, text, scenario } = await rivals("Lines list");
    await text.fill((await text.inputValue()).replace(/players\s*=\s*\[ren, sam\]/, "players = [\n    ren,\n    sam,\n  ]"));
    await expect(scenario.getByLabel(`players 2 of scenario ${id}`, { exact: true })).toHaveValue("sam");
    await expect(page.locator(".kept")).toContainText("Saved");
    // Taken out, and added, in the lines the formatter keeps
    await scenario.locator(".blk-list-said").click();
    await scenario.getByRole("button", { name: `Take ren out of players of scenario ${id}` }).click();
    await expect(text).toHaveValue(/players\s*=\s*\[\n    sam,\n  \]/);
    await scenario.getByRole("button", { name: `Add to players of scenario ${id}` }).click();
    const added = scenario.getByLabel(`players 2 of scenario ${id}`, { exact: true });
    await added.fill("kim");
    await added.press("Enter");
    await expect(text).toHaveValue(/players\s*=\s*\[\n    sam,\n    kim,\n  \]/);
    await removed(page, name);
  });

  test("a list's entities are picked from every file of the design", async () => {
    const { page, name, id, scenario } = await rivals("Files list");
    await page.getByLabel("Path of a new file").fill("others.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    await showText(page);
    await page.getByLabel("Text of others.charmrpg").fill('entity "kim" {\n  type = character\n}\n');
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    await scenario.locator(".blk-list-said").click();
    await scenario.getByRole("button", { name: `Add to players of scenario ${id}` }).click();
    const added = scenario.getByLabel(`players 3 of scenario ${id}`, { exact: true });
    const list = await added.getAttribute("list");
    await expect(page.locator(`datalist[id="${list}"] option[value="kim"]`)).toHaveCount(1);
    await expect(page.locator(`datalist[id="${list}"] option[value="ren"]`)).toHaveCount(1);
    await removed(page, name);
  });

  test("a list is said by names in its sentence, its sockets shown on focus", async () => {
    const { page, name, id, text, scenario } = await rivals("Said list");
    // One entity of another file, named there, and one of none
    await page.getByLabel("Path of a new file").fill("others.charmrpg");
    await page.getByRole("button", { name: "Add file" }).click();
    await showText(page);
    await page.getByLabel("Text of others.charmrpg").fill('entity "kim" {\n  type = character\n  name = "Kimberly"\n}\n');
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("text-blocks");
    await text.fill((await text.inputValue()).replace("[ren, sam]", "[ren, sam, kim, nobody]"));
    const item = (n) => scenario.getByLabel(`players ${n} of scenario ${id}`, { exact: true });
    const said = scenario.locator(".blk-list-said");
    // By each entity's name where it has one, from any file, joined as the page joins words
    await expect(said).toHaveText("Ren, Sam, Kimberly and nobody");
    await expect(said).toBeVisible();
    await expect(item(1)).not.toBeInViewport();
    // The keyboard still reaches every socket, and focus shows them
    await item(1).focus();
    await expect(item(1)).toBeInViewport();
    await expect(said).toBeHidden();
    await expect(scenario.getByRole("button", { name: `Take ren out of players of scenario ${id}` })).toBeVisible();
    await item(1).press("Alt+ArrowRight");
    await expect(text).toHaveValue(/players\s*=\s*\[sam, ren, kim, nobody\]/);
    await removed(page, name);
  });
});
