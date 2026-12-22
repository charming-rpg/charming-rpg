// World tokens, where the server takes them (see Tokens on the server in
// docs/server/api-server.md): the sign-in page's form, People's tokens, and what removing a
// member offers. The page's server takes none unless started so, so these
// skip, and run with `CHARMING_WEB_TEST_WORLD_TOKENS=on scripts/test-web.sh
// tests/world-tokens.spec.js`; the other specs run against it with none.
const { expect, test } = require("@playwright/test");
const { api, asked, enter, signedIn, table } = require("./helpers");

test.describe("world tokens, where the server takes them", () => {
  test.skip(process.env.CHARMING_WEB_TEST_WORLD_TOKENS !== "on", "the server takes no world tokens");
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

  test("a world token says what it is, and the whole line opens it, on a phone", async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: 390, height: 800 } });
    const page = await context.newPage();
    await page.goto("/");
    const summary = page.locator(".start details.panel > summary").first();
    await expect(summary).toContainText("Have a world token?");
    await expect(summary).toContainText("opens one world without an account");
    expect((await summary.boundingBox()).height).toBeGreaterThanOrEqual(44);
    await summary.click();
    await expect(page.getByLabel("Token")).toBeVisible();
    await context.close();
  });

  test("removing a member offers to replace the tokens, which the creator may", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    // Tokens said for what they are, folded where people sign in
    const tokens = people.locator("details.tokens");
    await expect(tokens.locator("summary")).toHaveText("World tokens");
    await tokens.locator("summary").click();
    await expect(tokens).toContainText("A world token opens this world without signing in.");

    // The question says what a world token still does, and offers to replace them
    await people.locator("li").filter({ hasText: "(player)" }).getByRole("button", { name: "Remove" }).click();
    await expect.poll(async () => (await asked(gm.page)).at(-1)?.text).toContain("A world token they had still opens it");
    // The helpers answered yes with the box ticked: the tokens are shown, once
    await expect(gm.page.getByRole("dialog").getByRole("heading", { name: "New tokens" })).toBeVisible();
    await gm.page.getByRole("button", { name: "Close" }).click();
    expect((await api(gm, "GET", `/worlds/${id}/members`)).body.some((m) => m.email === "player@example.org")).toBe(false);
  });

  test("a GM who did not make the world is told who may replace its tokens", async () => {
    const id = await table(gm, "duel_night", [player]);
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "gm" });
    expect((await api(player, "POST", `/worlds/${id}/join`, { code: invited.body.code })).status).toBe(200);
    await enter(player, id);
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    const tokens = player.page.getByRole("dialog").locator("details.tokens");
    await tokens.locator("summary").click();
    await expect(tokens).toContainText("can replace them.");
    await expect(tokens.getByRole("button")).toHaveCount(0);
  });

  test("a world token holder chooses who to play, and the GM's People says it", async ({ browser }) => {
    const id = await table(gm, "tryout_turns", [], "tryout");
    const tokens = await api(gm, "POST", `/worlds/${id}/tokens?keep_members=true`, {});
    expect(tokens.status).toBe(200);
    const context = await browser.newContext({ viewport: { width: 1366, height: 768 } });
    const page = await context.newPage();
    await page.goto("/");
    await page.locator(".start details.panel > summary").first().click();
    await page.getByLabel("World", { exact: true }).fill(id);
    await page.getByLabel("Token").fill(tokens.body.player);
    await page.getByRole("button", { name: "Open", exact: true }).click();
    // Not put in the first free character: the choice is asked, as cards
    const dialog = page.getByRole("dialog");
    await expect(dialog.locator(".seat-card")).toHaveCount(3);
    await expect(dialog).toContainText("Who will you play");
    await dialog.getByRole("button", { name: "Play Bea" }).click();
    const bea = (await api(gm, "GET", `/worlds/${id}/seats`)).body.find((seat) => seat.name === "Bea");
    await expect.poll(() => page.evaluate(() => window.charming.session.summary.player)).toBe(bea.id);
    // The GM is told which seat a token played
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    await expect(people.locator(".seat-line").filter({ hasText: "Bea" })).toContainText("played with a world token");
    await expect(people.locator(".seat-line").filter({ hasText: "Ash" })).toContainText("free to play");
    await context.close();
  });

  test("two holders of one world token never play one seat unawares", async ({ browser }) => {
    const id = await table(gm, "tryout_turns", [], "tryout");
    const tokens = await api(gm, "POST", `/worlds/${id}/tokens?keep_members=true`, {});
    expect(tokens.status).toBe(200);
    const open = async () => {
      const context = await browser.newContext({ viewport: { width: 1366, height: 768 } });
      const page = await context.newPage();
      await page.goto("/");
      await page.locator(".start details.panel > summary").first().click();
      await page.getByLabel("World", { exact: true }).fill(id);
      await page.getByLabel("Token").fill(tokens.body.player);
      await page.getByRole("button", { name: "Open", exact: true }).click();
      return { context, page };
    };
    const seats = async () => (await api(gm, "GET", `/worlds/${id}/seats`)).body;
    const first = await open();
    await first.page.getByRole("dialog").getByRole("button", { name: "Play Bea" }).click();
    const bea = (await seats()).find((seat) => seat.name === "Bea");
    await expect.poll(() => first.page.evaluate(() => window.charming.session.summary.player)).toBe(bea.id);

    // The second is not offered Bea: she is played already, and said to be
    const second = await open();
    const dialog = second.page.getByRole("dialog");
    await expect(dialog.locator(".seat-card")).toHaveCount(2);
    await expect(dialog.getByRole("button", { name: "Play Bea" })).toHaveCount(0);
    await expect(dialog.locator(".seat-cards-taken")).toContainText("Played already: Bea");
    await dialog.getByRole("button", { name: "Play Ash" }).click();
    const ash = (await seats()).find((seat) => seat.name === "Ash");
    await expect.poll(() => second.page.evaluate(() => window.charming.session.summary.player)).toBe(ash.id);

    // The GM's People says each played, and can free one
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    await expect(people.locator(".seat-line").filter({ hasText: "Bea" })).toContainText("played with a world token");
    await expect(people.locator(".seat-line").filter({ hasText: "Ash" })).toContainText("played with a world token");
    await people.locator(".seat-line").filter({ hasText: "Bea" }).getByRole("button", { name: "Free the seat" }).click();
    await expect(people.locator(".seat-line").filter({ hasText: "Bea" })).toContainText("free to play");
    await first.context.close();
    await second.context.close();
  });
});
