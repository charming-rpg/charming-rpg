// A player with no seat is told what became of their offer, and a GM is told of
// an offer as it is made, with no reload (see Offers, live in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, enter, signedIn, table, worldId } = require("./helpers");

test.describe("offers told as they happen", () => {
  let gm, player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    // Left in the library, their cards would change other tests' shelf
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  async function offered() {
    // Not a name with another character's in it ("Offered" has "red"): other tests find a seat by its text
    const id = await table(gm, "duel_night", [player]);
    const name = worldId("Lent");
    const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: { LIF: { kind: "number", value: "9" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    return { id, name, library: made.body.id };
  }

  test("a GM is told of an offer as it is made, and a player of its being accepted and taken back", async () => {
    const { id, name, library } = await offered();
    // The player is in the world with no seat, and the GM has People open
    await enter(player, id);
    await expect(player.page.getByRole("dialog")).toBeVisible();
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const offer = gm.page.locator(".offer").filter({ hasText: name });
    await expect(offer).toHaveCount(0);
    expect((await api(player, "POST", `/worlds/${id}/seats/red`, { library })).status).toBe(200);
    await expect(offer).toBeVisible();

    // Accepted: the player's page changes, with no reload
    await player.page.keyboard.press("Escape");
    await expect(player.page.getByRole("button", { name: /Jab/ })).toHaveCount(0);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${library}/accept`)).status).toBe(200);
    await expect(player.page.getByRole("button", { name: /Jab/ })).toBeVisible();

    // Taken back: it changes again
    expect((await api(player, "POST", `/worlds/${id}/seats/red/take-back`, {})).status).toBe(200);
    await expect(player.page.getByRole("button", { name: /Jab/ })).toHaveCount(0);
  });

  test("an offer sent back is told to its GM's list and its player's page", async () => {
    const { id, name, library } = await offered();
    await enter(player, id);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    expect((await api(player, "POST", `/worlds/${id}/seats/red`, { library })).status).toBe(200);
    const offer = gm.page.locator(".offer").filter({ hasText: name });
    await expect(offer).toBeVisible();
    expect((await api(gm, "POST", `/worlds/${id}/offers/${library}/send-back`, { reason: "Not tonight." })).status).toBe(200);
    await expect(offer).toHaveCount(0);
    // Offers are not on the Timeline, so a player with no seat is told why
    // on their own stream, over the page they have open
    const told = player.page.locator("#told [data-told=offer_sent_back]");
    await expect(told).toContainText(`${name} was sent back from`);
    await expect(told).toContainText("Not tonight.");
    await expect(told.getByRole("button", { name: /^Join/ })).toHaveCount(0);
    // A dialog open over the page, as the seats dialog is for a player with
    // none, hides it until it is closed
    await player.page.keyboard.press("Escape");
    await told.getByRole("button", { name: "Put away" }).click();
    await expect(told).toHaveCount(0);
  });
});
