const { expect, test } = require("@playwright/test");
const { api, gmTab } = require("./helpers");
const { mapTable } = require("./map-table");

// What a fifth edition scenario's table of 2026-12-20 found of the GM's hands (see
// The GM's table on the page in docs/page/gm-screen.md and Select many in
// docs/page/maps.md): Ask and Commands for the four a drag moved were not
// found, Chosen showing one alone; Move to map put creatures in the tray with
// only its count saying so; and one creature chosen after another showed the
// row of actions the last was scrolled to.

test.describe("the GM's group and To hand", () => {
  const { gm, tokenOn, atTheTable } = mapTable();

  test.use({ viewport: { width: 1366, height: 768 } });

  test("Ask and Commands for those chosen are on the map beside Move to map, and in Chosen", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "3" } });
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    await gmTab(gm, "The world");
    for (const name of ["Red", "Blue"]) {
      await page.getByRole("checkbox", { name: `Select ${name}`, exact: true }).first().check();
    }
    await gmTab(gm, "Map");
    await expect(page.locator(".token.is-picked")).toHaveCount(2);
    const asks = page.locator(".map-asks");
    await expect(asks.getByRole("button", { name: "Move to map..." })).toBeVisible();
    await expect(asks.getByRole("button", { name: "Commands..." })).toBeVisible();
    await asks.getByRole("button", { name: "Ask..." }).click();
    const ask = page.getByRole("dialog");
    await expect(ask).toContainText("Red, Blue");
    await page.keyboard.press("Escape");
    await expect(ask).toBeHidden();
    // Chosen shows the one, and says who is ticked with it, with the same two
    await tokenOn(gm, "Red").click();
    await gmTab(gm, "Chosen");
    const together = page.locator(".chosen-together");
    await expect(together).toContainText("Ticked with Red: Blue");
    await expect(together.getByRole("button", { name: "Ask all 2..." })).toBeVisible();
    await expect(together.getByRole("button", { name: "Commands for all 2..." })).toBeVisible();
    await together.getByRole("button", { name: "Clear" }).click();
    await expect(together).toHaveCount(0);
  });

  test("Move to map says they wait in Not placed there", async () => {
    const w = await atTheTable("places");
    const { page } = gm;
    await gmTab(gm, "The world");
    await page.getByRole("checkbox", { name: "Select Red", exact: true }).first().check();
    await gmTab(gm, "Map");
    await page.locator(".map-asks").getByRole("button", { name: "Move to map..." }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Not placed on that map");
    await dialog.getByRole("button", { name: "Move them" }).click();
    await expect(dialog).toBeHidden();
    await expect(page.locator(".said")).toContainText("Red moved to");
    await expect(page.locator(".said")).toContainText("wait in Not placed there");
    const { tokens } = (await api(gm, "GET", `/worlds/${w.id}/maps/${w.map}`)).body;
    expect(tokens.find((t) => t.name === "Red")).toBeUndefined();
  });

  test("one chosen after another starts To hand's actions at their first row", async () => {
    const w = await atTheTable("square");
    const { page } = gm;
    await api(gm, "POST", `/worlds/${w.id}/edits`, { kind: "place", entity: w.entity("Blue"), at: { x: "3", y: "3" } });
    await expect(tokenOn(gm, "Blue")).toBeVisible();
    // The frame is two rows high, and a duelist has few actions: it is made
    // a sliver, so what is out of sight is there to scroll
    await tokenOn(gm, "Red").click();
    const band = page.locator(".to-hand-acts");
    await expect(band).toBeVisible();
    await band.evaluate((n) => {
      n.style.height = "0.8rem";
    });
    const room = await band.evaluate((n) => n.scrollHeight - n.clientHeight);
    expect(room, "a second row is out of sight").toBeGreaterThan(0);
    await band.evaluate((n) => {
      n.scrollTop = n.scrollHeight;
    });
    expect(await band.evaluate((n) => n.scrollTop)).toBeGreaterThan(0);
    await tokenOn(gm, "Blue").click();
    const next = page.getByRole("group", { name: "Act for Blue" });
    await expect(next).toBeVisible();
    expect(await next.evaluate((n) => n.scrollTop), "the first row of the next one's").toBe(0);
  });

  // The user, 2026-12-20: To hand's order is the content's, so a third row hides
  // actions as likely as the first two
  test("To hand's frame of actions is three rows high", async () => {
    await atTheTable("square");
    await tokenOn(gm, "Red").click();
    const band = gm.page.locator(".to-hand-acts");
    await expect(band).toBeVisible();
    const row = await band.locator("button").first().evaluate((n) => n.getBoundingClientRect().height);
    const high = await band.evaluate((n) => n.getBoundingClientRect().height);
    expect(high, "three rows and their gaps").toBeGreaterThanOrEqual(3 * row + 2 * 4 - 1);
  });
});
