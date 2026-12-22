const { expect, test } = require("@playwright/test");
const { api, play, signedIn, table } = require("./helpers");

test.describe("what a player is not sent", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
    id = await table(gm, "duel_night", [player]);
    await play(player, id, "Blue");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("nothing secret is on their screen, or their sheet", async () => {
    const shown = player.page.locator("#app");
    await expect(shown).toContainText("Ogre");
    await expect(shown).not.toContainText("Hidden Pit");
    await expect(shown).not.toContainText("GM notes");
    await player.page.getByRole("button", { name: "Sheet" }).click();
    await expect(player.page.getByRole("dialog")).not.toContainText("Keep the sword hidden");
    await player.page.getByRole("button", { name: "Close" }).click();
    expect(player.problems).toEqual([]);
  });

  test("not even from the API", async () => {
    const play = await api(player, "GET", `/worlds/${id}/views/play`);
    expect(JSON.stringify(play.body)).not.toContain("Hidden Pit");
    expect(JSON.stringify(play.body)).not.toContain("GM notes");
  });

  test("a creature's sheet is private, but for what it shows", async () => {
    const near = await api(player, "GET", `/worlds/${id}/nearby`);
    const ogre = near.body.entities.find((e) => e.name === "Ogre");
    const look = await api(player, "GET", `/worlds/${id}/look/${ogre.id}`);
    const sent = JSON.stringify(look.body);
    expect(sent).toContain("Huge");
    expect(sent).not.toContain("Life");
  });

  test("another character's diary is theirs alone", async () => {
    const near = await api(player, "GET", `/worlds/${id}/nearby`);
    const red = near.body.entities.find((e) => e.name === "Red");
    const look = await api(player, "GET", `/worlds/${id}/look/${red.id}`);
    expect(JSON.stringify(look.body)).not.toContain("Dear diary");
  });

  test("what only the GM can reach is refused", async () => {
    for (const path of ["entities", "timeline", "time", "members"]) {
      const answer = await api(player, "GET", `/worlds/${id}/${path}`);
      expect(answer.status).toBe(403);
    }
    const missing = await api(player, "GET", `/worlds/${id}/views/gm_plans`);
    expect(missing.status).toBe(404);
  });
});
