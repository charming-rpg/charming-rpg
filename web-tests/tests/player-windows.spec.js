const { expect, test } = require("@playwright/test");
const { play, signedIn, table } = require("./helpers");

// A player's windows (see A player's windows in docs/page/playing.md): the sheet, the log
// and the map each opened in a window of its own, following the world, and
// put back. Outside a fight the turns panel holds the player's own line, so it
// is among them whenever their game draws one.
test.describe("a player's windows", () => {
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

  /** The player's panels a page shows, by name, in order of name. */
  const panels = (page) =>
    page.locator(".play-panel").evaluateAll((list) => list.map((p) => p.dataset.panel).sort());

  /** Opens a window by pressing `opener`, and gives its page. */
  async function opened(opener) {
    const [page] = await Promise.all([player.context.waitForEvent("page"), opener.click()]);
    const problems = [];
    page.on("pageerror", (e) => problems.push(e.message));
    await page.waitForLoadState();
    // A new window starts the page afresh, which a loaded machine takes
    // longer over than a word is waited for
    await page.waitForFunction(() => window.charming?.ready, null, { timeout: 30000 });
    return { page, problems };
  }

  test("the sheet and the log open in windows of their own, and follow the world", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await expect.poll(() => panels(page)).toEqual(["actions", "character", "log", "shown", "turns"]);

    // The sheet, from the Sheet dialog, in a window of its own
    await page.getByRole("button", { name: "Sheet" }).click();
    const sheet = await opened(page.getByRole("dialog").getByRole("button", { name: "Open Sheet in a window" }));
    await expect(page.getByRole("dialog")).toBeHidden();
    expect(new URL(sheet.page.url()).hash).toBe(`#world/${id}/window/sheet`);
    await expect(sheet.page.getByRole("heading", { name: `Sheet · ${id}` })).toBeVisible();
    await expect(sheet.page.locator(".play-sheet .ability")).toHaveText("Feint (1 of 1 left)");
    expect(await panels(sheet.page)).toEqual(["sheet"]);

    // The log, which leaves the first window
    const log = await opened(page.getByRole("button", { name: "Open Log in a window" }));
    await expect(log.page.getByRole("heading", { name: `Log · ${id}` })).toBeVisible();
    expect(await panels(log.page)).toEqual(["log"]);
    await expect.poll(() => panels(page)).toEqual(["actions", "character", "shown", "turns"]);

    // An action taken in the first window is in both of the others
    await page.getByRole("button", { name: /^Feint$/ }).click();
    await expect(log.page.locator(".log")).toContainText("Red feints.");
    await expect(sheet.page.locator(".play-sheet .ability")).toHaveText("Feint (0 of 1 left)");

    // Put back, the log is in the first window again
    // The window closes itself as it is pressed, which can end the press
    // before Playwright has seen it done
    await Promise.all([
      log.page.waitForEvent("close"),
      log.page.getByRole("button", { name: "Put back" }).click().catch((e) => {
        if (!log.page.isClosed()) {
          throw e;
        }
      }),
    ]);
    await expect.poll(() => panels(page)).toEqual(["actions", "character", "log", "shown", "turns"]);
    await expect(page.locator(".log")).toContainText("Red feints.");
    await sheet.page.close();
    expect(sheet.problems).toEqual([]);
    expect(log.problems).toEqual([]);
  });

  test("a sheet in a window keeps its reader's place as the world changes", async () => {
    const id = await table(gm, "vigil_night", [player], "vigil");
    await play(player, id, "Ash");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const window = await opened(page.getByRole("dialog").getByRole("button", { name: "Open Sheet in a window" }));
    await expect(page.getByRole("dialog")).toBeHidden();
    const sheet = window.page.locator(".play-sheet .sheet");
    await expect(sheet.getByRole("region", { name: "In a fight" })).toBeVisible();

    // What its reader is doing in it: a note typed and not saved, a rite
    // opened, and an explanation open
    const notes = sheet.getByRole("textbox", { name: "Notes" });
    await notes.fill("Not saved yet");
    const flare = sheet.locator(".sheet-ability").filter({ hasText: "Flare" });
    await flare.locator("summary").click();
    await expect(flare.getByText("From Lantern")).toBeVisible();
    await sheet.getByRole("button", { name: "Why is Attack +4?" }).click();
    const why = window.page.getByRole("region", { name: "Why Attack is 4" });
    await expect(why).toContainText("4, as it started");
    await notes.focus();

    // The world changes, and the sheet is read again and drawn again
    const tick = await page.locator(".bar .where").textContent();
    await play(gm, id, "Bryn");
    await gm.page.getByRole("button", { name: /Bless the watch/ }).click();
    await expect(page.locator(".bar .where")).not.toHaveText(tick);
    // The sheet is read after the summary, and drawn when it comes
    await window.page.waitForTimeout(500);
    await expect(notes).toBeFocused();
    await expect(notes).toHaveValue("Not saved yet");
    await expect(flare.getByText("From Lantern")).toBeVisible();
    await expect(why).toContainText("4, as it started");
    await window.page.close();
    expect(window.problems).toEqual([]);
  });

  test("the map opens in a window, and the first window is laid out without it", async () => {
    const id = await table(gm, "duel_square", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await expect(page.locator(".map-pane")).toBeVisible();

    const map = await opened(page.getByRole("button", { name: "Open Map in a window" }));
    await expect(map.page.getByRole("heading", { name: `Map · ${id}` })).toBeVisible();
    await expect(map.page.locator('.token[data-name="Red"]')).toBeVisible();
    await expect(map.page.getByRole("button", { name: "Open Map in a window" })).toHaveCount(0);
    // The first window has the rest, and no map
    await expect(page.locator(".map-pane")).toHaveCount(0);
    await expect.poll(() => panels(page)).toEqual(["actions", "character", "log", "shown", "turns"]);

    // Closed, the map comes back
    await map.page.close();
    await expect(page.locator(".map-pane")).toBeVisible();
    expect(map.problems).toEqual([]);
  });
});
