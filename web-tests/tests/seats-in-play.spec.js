const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

// A world's own seats (see Seats in docs/engine/seats.md): the GM sets a seat aside
// and brings it back, and adds a seat in play, in People.
test.describe("seats in play", () => {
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
    await gm.context.close();
    await player.context.close();
  });

  test("the GM sets a seat aside, its player watches and keeps it, and it comes back", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await expect(player.page.getByRole("button", { name: /Jab/ })).toBeVisible();
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    const red = dialog.locator("li.seat-line").filter({ hasText: "Red" });
    await red.getByRole("button", { name: "Set aside" }).click();
    await expect(red).toContainText("set aside");
    // Its player keeps the seat, and is told why they can only watch
    await expect(player.page.locator(".watching")).toHaveText("The GM has set your character aside for now. You can only watch.");
    await expect(player.page.getByRole("button", { name: /Jab/ })).toHaveCount(0);
    const seats = (await api(player, "GET", `/worlds/${id}/seats`)).body;
    expect(seats.find((s) => s.character === "red")).toMatchObject({ yours: true, aside: true });

    await red.getByRole("button", { name: "Bring back" }).click();
    await expect(red).not.toContainText("set aside");
    await expect(player.page.getByRole("button", { name: /Jab/ })).toBeVisible();
    await expect(player.page.locator(".watching")).toHaveCount(0);
  });

  test("the GM adds a seat in play, which a player takes", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("A new seat, for someone joining part way").fill("Green");
    await dialog.getByRole("button", { name: "Add a seat" }).click();
    await expect(dialog.locator("li.seat-line").filter({ hasText: "Green" })).toContainText("Green (free to play)");
    // A seat of the world from then on, which a player takes as any other
    await play(player, id, "Green");
    const seats = (await api(player, "GET", `/worlds/${id}/seats`)).body;
    expect(seats.map((s) => s.character)).toEqual(["red", "blue", "green"]);
    expect(seats.find((s) => s.character === "green")).toMatchObject({ yours: true });
  });

  test("who is here is said as a session starts, changed by the GM, and kept as a record", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await expect(player.page.getByRole("button", { name: /Jab/ })).toBeVisible();
    await enter(gm, id);
    await gm.page.locator(".bar .buttons").getByRole("button", { name: "Start session 1" }).click();
    await expect(gm.page.locator(".bar .where")).toContainText("session 1");
    // Red's player had the world open, so is here
    const record = (await api(gm, "GET", `/worlds/${id}/attendance`)).body;
    expect(record).toHaveLength(1);
    expect(record[0]).toMatchObject({ characters: ["Red"], came: 1, missed_in_a_row: 0 });

    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    await expect(people.locator("li.attend-line")).toContainText("(Red): came to 1 of 1");
    await people.getByRole("button", { name: "Who is here at session 1..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: /^Session 1, .+ \d{4}$/ })).toBeVisible();
    const member = dialog.locator("fieldset.attend-member");
    await expect(member.getByRole("radio", { name: "Here" })).toBeChecked();
    await member.getByRole("radio", { name: "Away" }).check();
    await member.getByRole("combobox").selectOption({ label: "sits out, set aside" });
    await dialog.getByRole("button", { name: "Save who is here" }).click();
    await expect(dialog).toBeHidden();
    // Red sits the session out, set aside, and the record says so
    await expect(player.page.locator(".watching")).toHaveText("The GM has set your character aside for now. You can only watch.");
    const again = (await api(gm, "GET", `/worlds/${id}/attendance`)).body;
    expect(again[0]).toMatchObject({ came: 0, missed_in_a_row: 1 });
    // A player reads their own record
    const mine = (await api(player, "GET", `/worlds/${id}/attendance`)).body;
    expect(mine).toHaveLength(1);
    expect(mine[0].sessions[0].here).toBe("away");
  });
});
