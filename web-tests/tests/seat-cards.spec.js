// A player who has joined a world chooses a character, not a seat: its free
// seats as cards, with the scenario's words on each, and the character
// chosen made theirs by its name (see Choosing who to play in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, opened, signedIn, table } = require("./helpers");

test.describe("choosing who to play", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("shows the free seats as cards, and the one chosen is renamed by its player", async () => {
    const id = await table(gm, "tryout_turns", [], "tryout");
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect(invited.status).toBe(201);
    // Joined by the invitation, as a newcomer does
    const { page } = player;
    await firstScreen(player);
    await opened(page, "Join a world");
    const form = page.locator("form").filter({ hasText: "Invitation code" });
    await form.getByLabel("Invitation code").fill(invited.body.code);
    await form.getByRole("button", { name: "Join" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Characters" })).toBeVisible();
    await expect(dialog.locator(".seat-cards-ask")).toHaveText(`Who will you play in ${id}?`);
    const cards = dialog.locator(".seat-card");
    await expect(cards).toHaveCount(3);
    // Each by its name, the scenario's words on it as prose, where it has any
    const ash = cards.filter({ has: page.getByRole("heading", { name: "Ash" }) });
    await expect(ash.locator(".seat-pitch em")).toHaveText("scout");
    const cal = cards.filter({ has: page.getByRole("heading", { name: "Cal" }) });
    await expect(cal.locator(".seat-pitch")).toHaveCount(0);
    // Its picture's place is kept, so names line up, with a letter for none
    await expect(cal.locator(".seat-portrait.none")).toHaveText("C");
    // Side by side on a desk, not a list down the dialog
    const boxes = await Promise.all((await cards.all()).map((c) => c.boundingBox()));
    expect(boxes[1].y).toBeCloseTo(boxes[0].y, 0);
    await ash.getByRole("button", { name: "Play Ash" }).click();
    await expect(dialog).toBeHidden();

    // Theirs to rename, on its sheet
    await page.getByRole("button", { name: "Sheet" }).click();
    await page.getByRole("button", { name: "Rename Ash" }).click();
    const name = page.getByRole("dialog").getByLabel("Name");
    await name.fill("<b>Ash</b>");
    await page.getByRole("button", { name: "Rename", exact: true }).click();
    await expect(page.getByRole("dialog").getByRole("alert")).toContainText("A name is plain text");
    await name.fill("Ashby Vale");
    await page.getByRole("button", { name: "Rename", exact: true }).click();
    // Back on its sheet, by its new name
    await expect(page.getByRole("button", { name: "Rename Ashby Vale" })).toBeVisible();

    // The GM's lists say the new name, and the Timeline says who renamed it
    const seats = await api(gm, "GET", `/worlds/${id}/seats`);
    expect(seats.body.find((s) => s.character === "ash").name).toBe("Ashby Vale");
    const timeline = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const renamed = timeline.body.entries.find((e) => e.kind === "renamed");
    expect(renamed.actor).toBe("Ash");
    expect(renamed.words).toBe("Ashby Vale: Renamed: Ash is now Ashby Vale");
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await expect(gm.page.getByRole("dialog").locator(".seat-line").filter({ hasText: "Ashby Vale" })).toBeVisible();
  });
});
