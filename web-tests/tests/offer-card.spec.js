// An offered character is a card the GM chooses by, with its answers in sight,
// not a hundred raw lines (see Offers in People in docs/page/playing.md).
const { expect, test } = require("@playwright/test");
const { api, enter, signedIn, table, worldId } = require("./helpers");

test.describe("an offer in People", () => {
  let gm, player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player");
  });

  test.afterAll(async () => {
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  test("shows its name and line, its answers in sight, and its values folded", async () => {
    const id = await table(gm, "duel_night", [player]);
    const name = worldId("Card");
    const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: { LIF: { kind: "number", value: "9" }, LEVEL: { kind: "number", value: "2" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    expect((await api(player, "POST", `/worlds/${id}/seats/red`, { library: made.body.id })).status).toBe(200);
    await enter(gm, id);

    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    const offer = dialog.locator(".offer").filter({ hasText: name });
    await expect(offer).toBeVisible();
    // Its sheet's line is the server's to give (a Rust test holds it); duel's fighter has none
    // Offers lead People, and Accept is in sight of the screen
    const view = gm.page.viewportSize();
    for (const button of ["Accept", "Refuse"]) {
      const box = await offer.getByRole("button", { name: button }).boundingBox();
      expect(box.y + box.height).toBeLessThan(view.height);
    }
    // Not the raw values, which are folded under Details
    await expect(offer.getByText("LIF: 9")).toBeHidden();
    expect((await offer.boundingBox()).height).toBeLessThan(view.height / 2);
    await offer.getByText("Details", { exact: true }).click();
    await expect(offer.getByText("LIF: 9")).toBeVisible();

    // A character whose game cannot show it on a sheet is told so, and People stays
    await offer.getByRole("button", { name: `Read ${name}'s sheet` }).click();
    await expect(dialog.getByRole("alert")).toContainText("Duel shows its characters in a view");
    await expect(dialog.locator(".offer").filter({ hasText: name })).toBeVisible();
    await dialog.locator(".offer").filter({ hasText: name }).getByRole("button", { name: "Refuse" }).click();
    await expect(dialog.locator(".offer").filter({ hasText: name })).toHaveCount(0);
  });

  test("opens the offered character's sheet, to read, and back to People", async () => {
    const id = await table(gm, "tryout_turns", [player], "tryout");
    const name = worldId("Sheeted");
    const made = await api(player, "POST", "/characters", { system: "tryout", name, attributes: { MIGHT: { kind: "number", value: "3" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    expect((await api(player, "POST", `/worlds/${id}/seats/ash`, { library: made.body.id })).status).toBe(200);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    const offer = dialog.locator(".offer").filter({ hasText: name });
    await offer.getByRole("button", { name: `Read ${name}'s sheet` }).click();
    await expect(dialog.locator(".sheet")).toBeVisible();
    await expect(dialog).toContainText("Might");
    // Read only: nothing on it is the GM's to take or change here
    await expect(dialog.locator(".sheet").getByRole("button", { name: /^(Take|Change|Explain)/ })).toHaveCount(0);
    await dialog.getByRole("button", { name: "Back to People" }).click();
    await expect(dialog.locator(".offer").filter({ hasText: name })).toBeVisible();
    await dialog.locator(".offer").filter({ hasText: name }).getByRole("button", { name: "Refuse" }).click();
    await expect(dialog.locator(".offer").filter({ hasText: name })).toHaveCount(0);
  });
});
