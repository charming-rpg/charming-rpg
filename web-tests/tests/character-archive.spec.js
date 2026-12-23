// A library character out as an archive, and back in through Import, checked
// again by the game's rules (see Archives in docs/server/api-server.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, passOn, signedIn } = require("./helpers");

test.describe("a character as an archive", () => {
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
    for (const who of [gm, player]) {
      const { body } = await api(who, "GET", "/characters");
      for (const shelf of body.systems) {
        for (const c of shelf.characters) {
          await api(who, "DELETE", `/characters/${c.id}`);
        }
      }
      await who.context.close();
    }
  });

  test("a card's Download comes back in through Import, and one written by hand is not checked", async () => {
    const name = `Archive Tester ${Date.now().toString(36)}`;
    await api(player, "POST", "/characters", { system: "duel", name, attributes: {} });
    const { page } = player;
    await firstScreen(player);
    await expect(page.getByRole("button", { name: `Download ${name}` })).toBeVisible();
    const downloading = page.waitForEvent("download");
    await page.getByRole("button", { name: `Download ${name}` }).click();
    const downloaded = await downloading;
    expect(downloaded.suggestedFilename()).toMatch(/^archive_tester_[a-z0-9]+\.charm$/);
    const archive = await downloaded.path();

    // A player, who is no GM, takes it in from their own screen
    await page.getByRole("button", { name: "Import a character" }).click();
    const importing = page.locator("form.import-archive");
    await importing.getByLabel("Archive").setInputFiles(archive);
    await expect(importing.locator(".import-what")).toContainText(`${name}, a character`);
    await expect(importing).toContainText(/Plays with .*: this server has it/);
    // One choice, and nothing is taken until it is made
    await expect(importing.locator(".buttons button")).toHaveText(["Into your library", "Cancel"]);
    await expect(page.locator(".shelf .who").filter({ hasText: name })).toHaveCount(1);
    await importing.getByRole("button", { name: "Into your library" }).click();
    await expect(importing).toContainText(`${name} is in your library`);
    await expect(importing.locator(".error")).toContainText("Not checked: it was written by hand");
    // A second card of the same name, which is a new character
    await expect(page.locator(".shelf .who").filter({ hasText: name })).toHaveCount(2);

    // A GM takes the same archive in at Import, beside New world
    await firstScreen(gm);
    await gm.page.getByRole("button", { name: "Import…" }).click();
    const taking = gm.page.locator("form.import-archive");
    await taking.getByLabel("Archive").setInputFiles(archive);
    await taking.getByRole("button", { name: "Into your library" }).click();
    await expect(taking).toContainText(`${name} is in your library`);
    await expect(gm.page.locator(".shelf .who").filter({ hasText: name })).toHaveCount(1);
  });

  test("what an archive needs is said once, by the list of what this server has, not again in its words", async ({ browser }) => {
    // A window keeping its own model, so the test sees and changes its
    // requests (see signedIn in helpers.js)
    const watched = await signedIn(browser, "player", { model: "window" });
    const { page } = watched;
    try {
      const name = `Needs Tester ${Date.now().toString(36)}`;
      await api(watched, "POST", "/characters", { system: "duel", name, attributes: {} });
      await firstScreen(watched);
      const downloading = page.waitForEvent("download");
      await page.getByRole("button", { name: `Download ${name}` }).click();
      const archive = await (await downloading).path();
      // The manifest's words name the shared tile sets and themes it needs,
      // as a packed scenario's or game system's do; the needs list says them
      // already, so the words' own line is not shown
      await page.route(
        (url) => url.pathname.endsWith("/archives/look"),
        async (route) => {
          const response = await passOn(route);
          const body = await response.json();
          body.words.splice(1, 0, "Needs the tile set plains and the theme parchment", "Carries the scenarios probe");
          await route.fulfill({ response, json: body });
        },
      );
      await page.getByRole("button", { name: "Import a character" }).click();
      const importing = page.locator("form.import-archive");
      await importing.getByLabel("Archive").setInputFiles(archive);
      await expect(importing.locator(".import-what")).toContainText(`${name}, a character`);
      // The words were read from the answer changed here, and shown
      await expect(importing).toContainText("Carries the scenarios probe");
      await expect(importing).not.toContainText("Needs the tile set");
      expect(watched.problems).toEqual([]);
    } finally {
      await watched.context.close();
    }
  });
});
