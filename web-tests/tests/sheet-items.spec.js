const { expect, test } = require("@playwright/test");
const { choose, enter, gmTab, signedIn, table } = require("./helpers");

// An item's row on a sheet opens it (see An item opened from a sheet in
// PAGE.md): its name, its description and what it gives, as the API answers
// it for the player.
test.describe("an item on a sheet", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 1400, height: 900 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("opens from its row, to read what it is and what it gives", async () => {
    const id = await table(gm, "pocket_tour", [player], "pocket");
    // The only seat is taken on joining, so it is entered, not chosen
    await enter(player, id);
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const sheet = page.locator(".sheet");
    await expect(sheet.locator(".sheet-entry")).toHaveCount(2);
    // Nothing is open until it is asked for
    await expect(sheet.locator(".sheet-item")).toHaveCount(0);

    await sheet.getByRole("button", { name: "Wren's charm" }).click();
    const card = sheet.getByRole("region", { name: "Wren's charm" });
    await expect(card.getByRole("heading", { name: "Wren's charm" })).toBeVisible();
    await expect(card).toContainText("A knot of red thread.");
    await expect(card.getByRole("heading", { name: "What it gives" })).toBeVisible();
    await expect(card.locator("ul.sheet-gives li")).toHaveText(["While bound: +30 Stride (gives it now)"]);

    // Another item replaces it, and one which gives nothing says nothing of it
    await sheet.getByRole("button", { name: "Wren's stone" }).click();
    const stone = sheet.getByRole("region", { name: "Wren's stone" });
    await expect(stone).toContainText("Smooth, and good for nothing.");
    await expect(stone.getByRole("heading", { name: "What it gives" })).toHaveCount(0);
    await expect(sheet.locator(".sheet-item")).toHaveCount(1);

    // Pressed again, it closes
    await sheet.getByRole("button", { name: "Wren's stone" }).click();
    await expect(sheet.locator(".sheet-item")).toHaveCount(0);
  });

  test("the GM's page for an item says what it is and what it gives, and offers what suits a thing which is played by no one", async () => {
    const id = await table(gm, "pocket_tour", [player], "pocket");
    await enter(gm, id);
    const { page } = gm;
    // What Wren has is folded under her, in the list
    await gmTab(gm, "The world");
    await page.getByText("What Wren has", { exact: false }).first().click();
    await choose(gm, "Wren's charm");
    await gmTab(gm, "Chosen");
    const detail = page.locator(".detail");
    // What it is, then what it gives
    await expect(detail.locator(".about-it")).toContainText("A knot of red thread.");
    await expect(detail.getByRole("heading", { name: "What it gives" })).toBeVisible();
    await expect(detail.locator("ul.gives li")).toContainText(["While bound: +30 Stride"]);
    const order = await detail.evaluate((n) => {
      const at = (sel) => [...n.querySelectorAll(sel)][0];
      const place = (a, b) => Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
      return place(at(".about-it"), at("ul.gives"));
    });
    expect(order).toBe(true);
    // A thing no one plays is not offered the rules playing it, or acting for it
    await expect(detail.getByRole("button", { name: "Let the rules play them" })).toHaveCount(0);
    await expect(detail.getByRole("heading", { name: "Act for them" })).toHaveCount(0);
    // Moving and renaming it still are
    await expect(detail.getByRole("button", { name: "Move", exact: true })).toBeVisible();
    await expect(detail.getByRole("button", { name: "Rename", exact: true })).toBeVisible();
    // A character is offered all of it, and no text of its own where its sheet says it
    await choose(gm, "Wren");
    await gmTab(gm, "Chosen");
    await expect(detail.getByRole("button", { name: "Let the rules play them" })).toBeVisible();
    await expect(detail.getByRole("heading", { name: "Act for them" })).toBeVisible();
    await expect(detail.locator(".about-it")).toHaveCount(0);
  });

  test("reads on a phone, within the screen", async () => {
    const id = await table(gm, "pocket_tour", [player], "pocket");
    await player.page.setViewportSize({ width: 375, height: 700 });
    await enter(player, id);
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const sheet = page.locator(".sheet");
    await sheet.getByRole("button", { name: "Wren's charm" }).click();
    const card = sheet.getByRole("region", { name: "Wren's charm" });
    await expect(card.locator("ul.sheet-gives li")).toHaveCount(1);
    const box = await card.boundingBox();
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(375);
    await page.setViewportSize({ width: 1400, height: 900 });
  });
});
