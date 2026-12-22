// Help for players and GMs (see Guides in docs/page/module.md): each guide opened from
// where it is needed, in a tab of its own, and every link in it followed.
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, play, signedIn, table } = require("./helpers");

test.describe("help", () => {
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

  /** Opens a Help link in its own tab, and gives the tab once its guide's
   * title is shown. */
  const opened = async (page, link, title) => {
    await expect(link).toHaveAttribute("target", "_blank");
    const [tab] = await Promise.all([page.waitForEvent("popup"), link.click()]);
    await expect(tab.getByRole("heading", { level: 1, name: title })).toBeVisible();
    return tab;
  };

  test("the first screen's card opens the guides, and each link in them is there", async () => {
    await firstScreen(gm);
    const card = gm.page.getByRole("region", { name: "Help", exact: true });
    const tab = await opened(gm.page, card.getByRole("link", { name: "What Charming is" }), "What Charming is");
    const guides = tab.getByRole("navigation", { name: "Guides" }).getByRole("link");
    await expect(guides).toHaveText([
      "What Charming is",
      "The player's guide",
      "The GM's guide",
      "Scenario Design",
      "Designing a scenario in the workshop",
      "Painting maps",
      "The game definition language",
      "How a World Runs",
      "The page",
      "Running Charming",
      "Charming Cookbook",
      "Charming Glossary for Game Authors",
    ]);
    await expect(guides.first()).toHaveAttribute("aria-current", "page");
    // Each guide, by the list, and every link in it, to a guide which is
    // there, at a heading it has
    for (const title of ["The player's guide", "The GM's guide", "Scenario Design", "Designing a scenario in the workshop", "The game definition language", "How a World Runs", "The page", "Running Charming", "What Charming is"]) {
      await tab.getByRole("navigation", { name: "Guides" }).getByRole("link", { name: title, exact: true }).click();
      await expect(tab.getByRole("heading", { level: 1, name: title })).toBeVisible();
      const links = await tab.locator("main a").evaluateAll((all) => all.map((a) => a.href));
      for (const href of links) {
        // A link to another site, such as a game system's repository, is
        // not fetched: the test does not depend on the internet, or on a
        // repository being public yet. It goes by https
        if (new URL(href).origin !== new URL(tab.url()).origin) {
          expect(href, "a link to another site").toMatch(/^https:\/\//);
          continue;
        }
        const [address, heading] = href.split("#");
        const answer = await tab.request.get(address);
        expect(answer.status(), href).toBe(200);
        if (heading) {
          expect(await answer.text(), href).toContain(`id="${heading}"`);
        }
      }
    }
    // Its stylesheet and its policy are the page's, and it works with
    // nothing refused
    const refused = [];
    tab.on("console", (m) => m.type() === "error" && refused.push(m.text()));
    await tab.reload();
    await expect(tab.locator("main")).toHaveCSS("max-width", /px$/);
    expect(refused).toEqual([]);
    await tab.close();
  });

  test("nobody signed in reads the first guide alone, and the sign-in page leads only to it", async ({ browser }) => {
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto("/");
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
    // Every guide the page links to there is the first
    const links = await page.locator("a[href^='help/']").evaluateAll((all) => all.map((a) => a.getAttribute("href")));
    expect(links.length).toBeGreaterThan(0);
    expect(new Set(links)).toEqual(new Set(["help/start"]));
    expect((await page.request.get("help/start")).status()).toBe(200);
    for (const guide of ["player", "gm", "design", "workshop", "maps", "language", "cookbook", "glossary"]) {
      const refused = await page.request.get(`help/${guide}`);
      expect(refused.status(), guide).toBe(401);
      expect(await refused.text()).toContain("signed in");
    }
    await context.close();
    // Signed in, each opens: the session goes to the guides as a cookie
    for (const guide of ["player", "gm", "language"]) {
      expect((await gm.page.request.get(`help/${guide}`)).status(), guide).toBe(200);
    }
  });

  test("on a phone the list of guides is folded, so a guide opens on its own text; on a wide screen it stands in sight", async () => {
    const tab = await player.context.newPage();
    await tab.setViewportSize({ width: 390, height: 844 });
    await tab.goto("help/player");
    const heading = tab.getByRole("heading", { level: 1 });
    await expect(heading).toBeVisible();
    // Folded: only its summary is there, and the guide starts near the top
    const list = tab.getByRole("navigation", { name: "Guides" });
    await expect(list).toHaveCount(0);
    const fold = tab.locator("details.help-fold");
    await expect(fold.locator("summary")).toHaveText("Guides");
    expect((await heading.boundingBox()).y).toBeLessThan(160);
    // Pressed, it lists the guides a player has, and the one shown is marked
    await fold.locator("summary").click();
    await expect(tab.getByRole("navigation", { name: "Guides" }).getByRole("link", { name: "The player's guide" })).toHaveAttribute("aria-current", "page");
    // Wide, as it was
    await tab.setViewportSize({ width: 1366, height: 768 });
    await expect(fold).toBeHidden();
    await expect(tab.locator("nav.help-list").getByRole("link", { name: "The player's guide" })).toBeVisible();
    await tab.close();
  });

  test("how a world runs, the page and running Charming are for GMs: a player's list leaves them out, and opening them is refused", async () => {
    const GM_ONLY = ["engine", "page", "server"];
    const listed = async (who) => {
      const html = await (await who.page.request.get("help/start")).text();
      return [...html.split("</header>")[0].matchAll(/href="help\/([a-z]+)"/g)].map((m) => m[1]);
    };
    const forPlayer = await listed(player);
    for (const guide of GM_ONLY) {
      expect(forPlayer, guide).not.toContain(guide);
      const refused = await player.page.request.get(`help/${guide}`);
      expect(refused.status(), guide).toBe(403);
      expect(await refused.text()).toContain("for GMs");
    }
    expect(forPlayer).toEqual(expect.arrayContaining(["start", "player", "gm", "language", "cookbook", "glossary"]));
    // A GM has them in the list, and reads them
    const forGm = await listed(gm);
    for (const guide of GM_ONLY) {
      expect(forGm, guide).toContain(guide);
      expect((await gm.page.request.get(`help/${guide}`)).status(), guide).toBe(200);
    }
  });

  test("the first screen's card lists a GM's guides, or a player's; hidden, Help beside Sign out brings it back", async () => {
    await firstScreen(gm);
    const card = gm.page.getByRole("region", { name: "Help", exact: true });
    await expect(card.getByRole("heading", { name: "New to Charming?" })).toBeVisible();
    await expect(card.getByRole("link")).toHaveText([
      "What Charming is",
      "The player's guide",
      "The GM's guide",
      "Scenario design",
      "Designing a scenario",
      "Painting maps",
      "The game definition language",
      "The cookbook",
    ]);
    // Above Your worlds, where it is seen first
    const above = await gm.page.evaluate(() => {
      const help = document.querySelector(".help-card");
      const worlds = document.querySelector(".worlds");
      return Boolean(help.compareDocumentPosition(worlds) & Node.DOCUMENT_POSITION_FOLLOWING);
    });
    expect(above).toBe(true);
    const tab = await opened(gm.page, card.getByRole("link", { name: "The GM's guide" }), "The GM's guide");
    await tab.close();
    await firstScreen(player);
    await expect(player.page.getByRole("region", { name: "Help", exact: true }).getByRole("link")).toHaveText([
      "What Charming is",
      "The player's guide",
    ]);
    // As wide as its words, not the card
    const [hideBox, cardBox] = await Promise.all([card.getByRole("button", { name: "Hide this" }).boundingBox(), card.boundingBox()]);
    expect(hideBox.width).toBeLessThan(cardBox.width / 3);
    await card.getByRole("button", { name: "Hide this" }).click();
    await expect(card).toBeHidden();
    // The focus goes to Help, where it comes back from
    const help = gm.page.locator(".who").getByRole("button", { name: "Help", exact: true });
    await expect(help).toBeFocused();
    await firstScreen(gm);
    await expect(gm.page.getByRole("heading", { name: "New to Charming?" })).toBeHidden();
    // Help beside Sign out, as tall as Sign out, brings it back, in sight,
    // and it stays
    await expect(help).toBeVisible();
    const [helpBox, signOutBox] = await Promise.all([
      help.boundingBox(),
      gm.page.getByRole("button", { name: "Sign out" }).boundingBox(),
    ]);
    expect(Math.abs(helpBox.height - signOutBox.height)).toBeLessThan(1);
    // However narrow the line, no button in it breaks in two, so all stay
    // one height: an operator's Operator functions and Sign out did
    await gm.page.setViewportSize({ width: 900, height: 800 });
    const heights = await gm.page.locator(".start-wide > .who > button").evaluateAll((all) =>
      all.map((b) => [b.textContent, getComputedStyle(b).whiteSpace, Math.round(b.getBoundingClientRect().height)]),
    );
    for (const [text, wrap, height] of heights) {
      expect(wrap, text).toBe("nowrap");
      expect(height, text).toBe(Math.round(helpBox.height));
    }
    await gm.page.setViewportSize({ width: 1280, height: 860 });
    await help.click();
    await expect(card).toBeVisible();
    await expect(card.getByRole("heading", { name: "New to Charming?" })).toBeFocused();
    await firstScreen(gm);
    await expect(card).toBeVisible();
    await help.click();
    await expect(card).toBeVisible();
  });

  test("a world's Help is the GM's guide for its GM, and the player's for a player", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    // As tall as the bar's buttons beside it
    const barHelp = gm.page.locator(".bar").getByRole("link", { name: "Help" });
    const leave = gm.page.locator(".bar").getByRole("button", { name: "Leave" });
    await expect(barHelp).toBeVisible();
    await expect(leave).toBeVisible();
    const [helpBox, leaveBox] = await Promise.all([barHelp.boundingBox(), leave.boundingBox()]);
    expect(Math.abs(helpBox.height - leaveBox.height)).toBeLessThan(1);
    const gmTab = await opened(gm.page, barHelp, "The GM's guide");
    await gmTab.close();
    await play(player, id, "Red");
    const playerTab = await opened(player.page, player.page.locator(".bar").getByRole("link", { name: "Help" }), "The player's guide");
    await playerTab.close();
    expect((await api(gm, "DELETE", `/worlds/${id}`)).status).toBe(200);
  });

  test("the workshop's Help is the guide to designing", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Help ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    const tab = await opened(page, page.locator(".ws-header").getByRole("link", { name: "Help" }), "Designing a scenario in the workshop");
    await tab.close();
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });
});
