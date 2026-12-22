// A character made for a seat is only offered to its GM: the maker says so
// from its first step, Review says where Finish sends it, and the seat's card
// says it waits, with Withdraw, until the GM answers (see Making a character
// for a seat in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, signedIn, table, worldId } = require("./helpers");
const { enter } = require("./helpers");

test.describe("a character offered for a seat", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    const { body } = await api(player, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(player, "DELETE", `/drafts/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  /** Makes a character for Red's seat, to Finish. */
  async function makeForRed(name) {
    const id = await table(gm, "duel_night", [player]);
    await enter(player, id);
    const { page } = player;
    const card = page.getByRole("dialog").getByRole("listitem").filter({ hasText: "Red" });
    await card.getByRole("button", { name: "Make a fighter for Red's seat" }).click();
    // From its first step, the maker says what it is for, and that the GM says yes
    const note = page.locator(".wz-seat-note");
    await expect(note).toContainText("Made for Red's seat");
    await expect(note).toContainText("The GM is asked when you finish");
    await page.getByLabel("Name").fill(name);
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    // Review says where Finish sends it
    await expect(page.locator(".wz-finish-goes")).toContainText("offers it for Red's seat");
    await expect(page.locator(".wz-finish-goes")).toContainText("The GM says yes first");
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.locator(".said", { hasText: "The GM will say." })).toBeVisible();
    return id;
  }

  test("the seat's card says the character waits, and the toast goes when the GM says yes", async () => {
    const name = worldId("Tansy");
    const id = await makeForRed(name);
    const { page } = player;
    // Still choosing who to play: the card says the character waits
    const dialog = page.getByRole("dialog");
    const red = dialog.getByRole("listitem").filter({ hasText: "Red" });
    await expect(red.locator(".seat-waiting")).toHaveText(`${name} waits for the GM.`);
    await expect(red.getByRole("button", { name: `Withdraw ${name} from Red's seat` })).toBeVisible();
    // One library character at a time: nothing else is brought or made meanwhile
    await expect(dialog.getByRole("button", { name: /^Make a fighter/ })).toHaveCount(0);

    expect((await api(gm, "POST", `/worlds/${id}/offers/${(await api(gm, "GET", `/worlds/${id}/offers`)).body[0].id}/accept`)).status).toBe(200);
    await expect(page.locator(".said", { hasText: "The GM will say." })).toHaveCount(0);
    await expect(page.locator(".said")).toContainText(`The GM said yes: ${name} plays in Red's seat.`);
    const library = await api(player, "GET", "/characters?system=duel");
    await api(player, "POST", `/worlds/${id}/seats/red/take-back`, {});
    for (const shelf of library.body.systems) {
      for (const c of shelf.characters.filter((x) => x.name === name)) {
        await api(player, "DELETE", `/characters/${c.id}`);
      }
    }
  });

  test("Withdraw takes the offer back, and the GM's list is empty", async () => {
    const name = worldId("Pip");
    const id = await makeForRed(name);
    const { page } = player;
    const red = page.getByRole("dialog").getByRole("listitem").filter({ hasText: "Red" });
    await red.getByRole("button", { name: `Withdraw ${name} from Red's seat` }).click();
    await expect(page.getByRole("dialog").locator(".seat-waiting")).toHaveCount(0);
    await expect(page.getByRole("dialog").getByRole("button", { name: "Make a fighter for Red's seat" })).toBeVisible();
    expect((await api(gm, "GET", `/worlds/${id}/offers`)).body).toEqual([]);
    const library = await api(player, "GET", "/characters?system=duel");
    for (const shelf of library.body.systems) {
      for (const c of shelf.characters.filter((x) => x.name === name)) {
        expect(c.offered).toBe(false);
        await api(player, "DELETE", `/characters/${c.id}`);
      }
    }
  });

  test("a newcomer's cards say the same, with Withdraw, and only their own seat's", async () => {
    const id = await table(gm, "duel_night");
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect(invited.status).toBe(201);
    const name = worldId("Wren");
    const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: { LIF: { kind: "number", value: "9" } } });
    expect(made.status).toBe(201);
    const { page } = player;
    await firstScreen(player);
    await opened(page, "Join a world");
    const form = page.locator("form").filter({ hasText: "Invitation code" });
    await form.getByLabel("Invitation code").fill(invited.body.code);
    await form.getByRole("button", { name: "Join" }).click();
    const cards = page.getByRole("dialog").locator(".seat-card");
    await expect(cards).toHaveCount(2);
    expect((await api(player, "POST", `/worlds/${id}/seats/red`, { library: made.body.id })).status).toBe(200);
    const red = cards.filter({ has: page.getByRole("heading", { name: "Red" }) });
    const blue = cards.filter({ has: page.getByRole("heading", { name: "Blue" }) });
    await expect(red.locator(".seat-waiting")).toHaveText(`${name} waits for the GM.`);
    // The other card has no Put here or Make: one library character at a time
    await expect(blue.locator(".seat-waiting")).toHaveCount(0);
    await expect(blue.getByRole("button", { name: /^Put / })).toHaveCount(0);
    await expect(blue.getByRole("button", { name: /^Make a fighter/ })).toHaveCount(0);
    await expect(blue.getByRole("button", { name: "Play Blue" })).toBeVisible();
    await red.getByRole("button", { name: `Withdraw ${name} from Red's seat` }).click();
    await expect(page.getByRole("dialog").locator(".seat-waiting")).toHaveCount(0);
    await expect(blue.getByRole("button", { name: `Put ${name} in Blue's seat` })).toBeVisible();
    expect((await api(gm, "GET", `/worlds/${id}/offers`)).body).toEqual([]);
    await api(player, "DELETE", `/characters/${made.body.id}`);
  });
});
