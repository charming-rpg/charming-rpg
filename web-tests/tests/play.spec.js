const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

test.describe("a seat playing something else", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  const edit = (body) => api(gm, "POST", `/worlds/${id}/edits`, body);

  test("a player whose seat plays nothing watches, and is told", async () => {
    await expect(player.page.locator(".actions button").first()).toBeVisible();
    await edit({ kind: "play", seat: "red", entity: null });
    await expect(player.page.locator(".watching")).toContainText("You can only watch");
    await expect(player.page.locator(".actions button")).toHaveCount(0);
    await edit({ kind: "end_play", seat: "red" });
    await expect(player.page.locator(".watching")).toHaveCount(0);
    await expect(player.page.locator(".actions button").first()).toBeVisible();
  });

  test("a player takes the actions of what their seat commands, under its name", async () => {
    const red = (await api(gm, "GET", `/worlds/${id}/entities/red`)).body.id;
    await edit({ kind: "create", name: "Rex", key: "rex", entity_type: "hound", location: "arena", values: { MASTER: { kind: "entity", value: red } } });
    const bark = player.page.locator(".actions button", { hasText: "Rex: Bark" });
    await expect(bark).toBeVisible();
    await bark.click();
    await expect(player.page.locator(".log")).toContainText("Rex barks.");
    // What the game says to the GM alone, with `for_gm`, is the GM's, on the page and in the API
    await expect(player.page.locator(".log")).not.toContainText("low growl");
    const told = await api(player, "GET", `/worlds/${id}/log?after=0`);
    expect(JSON.stringify(told.body)).toContain("Rex barks.");
    expect(JSON.stringify(told.body)).not.toContain("low growl");
    const gms = await api(gm, "GET", `/worlds/${id}/log?after=0`);
    expect(JSON.stringify(gms.body)).toContain("Rex barks. The GM hears a low growl too.");
    // The summary says what the seat commands.
    const summary = await api(player, "GET", `/worlds/${id}`);
    const rex = (await api(gm, "GET", `/worlds/${id}/entities/rex`)).body.id;
    expect(summary.body.commands).toEqual([rex]);
  });

  test("a player plays what their seat plays", async () => {
    const seats = await api(player, "GET", `/worlds/${id}/seats`);
    expect(seats.body.find((s) => s.character === "red").playing).toBe("Red");
    await edit({ kind: "play", seat: "red", entity: "ogre" });
    await expect.poll(async () => {
      const now = await api(player, "GET", `/worlds/${id}/seats`);
      return now.body.find((s) => s.character === "red").playing;
    }).toBe("Ogre");
    const summary = await api(player, "GET", `/worlds/${id}`);
    const ogre = await api(gm, "GET", `/worlds/${id}/entities/ogre`);
    expect(summary.body.player).toBe(ogre.body.id);
  });
});
