// The GM page (see The GM page in docs/page/playing.md): what a GM owns, in tabs, a
// monster of their own among them, opened where it is made; the same as a
// tab of the workshop; and My Players, with a character a player shows
// their GMs though it was never in a world, and its sheet.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn, table, worldId } = require("./helpers");

test.describe("the GM page", () => {
  let gm, player;
  // What a test made which would change what later tests are offered
  const cleanup = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    for (const id of cleanup) {
      await api(gm, "DELETE", `/designs/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  test("a GM finds what they made by kind, and opens a monster of theirs in the Editor", async () => {
    const name = `Owned ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    const saved = await api(gm, "PUT", `/designs/${made.body.id}/files/ogre.charmrpg`, {
      text: 'definition "ogre" {\n  type   = monster\n  name   = "Ogre"\n  BOUNTY = 30\n}\n',
      revision: made.body.revision,
    });
    expect(saved.body.check.ok).toBe(true);
    const rules = `Rules ${Date.now().toString(36)}`;
    const layer = await api(gm, "POST", "/designs", { name: rules, system: "duel", kind: "layer" });
    expect(layer.status).toBe(201);
    // Gone once the test is done: a GM's house rules are offered in New
    // world, which other tests expect Duel to have none of
    cleanup.push(made.body.id, layer.body.id);

    await firstScreen(gm);
    const page = gm.page;
    await page.getByRole("button", { name: "GM page" }).click();
    await expect(page.getByRole("heading", { name: "GM page", level: 1 })).toBeVisible();
    await expect(page).toHaveURL(/#gm\/scenarios$/);
    const tabs = page.getByRole("tablist", { name: "What you own" });
    const panel = page.getByRole("tabpanel");
    await expect(panel.getByRole("row").filter({ hasText: name })).toContainText("Duel");
    await tabs.getByRole("tab", { name: /^House rules/ }).click();
    await expect(panel.getByRole("row").filter({ hasText: rules })).toBeVisible();
    await expect(panel.getByRole("row").filter({ hasText: name })).toHaveCount(0);

    // A tab for each kind of thing the designs make, by the game's label
    await tabs.getByRole("tab", { name: /^Monster \d+$/ }).click();
    await expect(page).toHaveURL(/#gm\/kind%3AMonster$/);
    const ogre = panel.getByRole("row").filter({ hasText: "Ogre" });
    await expect(ogre).toContainText(name);
    await expect(panel.getByRole("row").filter({ hasText: "Troll" })).toHaveCount(0);

    // A reload comes back to the tab
    await page.reload();
    await expect(page.getByRole("tab", { name: /^Monster/, selected: true })).toBeVisible();

    // The prepared encounters, the copy's own
    await tabs.getByRole("tab", { name: /^Encounters/ }).click();
    await expect(panel.getByRole("row").filter({ hasText: "Goblin rush" })).toContainText(name);

    // Open goes to it in the Editor of its design
    await tabs.getByRole("tab", { name: /^Monster/ }).click();
    await ogre.getByRole("button", { name: `Open Ogre in ${name}` }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await expect(page.getByRole("region", { name: "Form" }).getByRole("heading", { name: "Ogre" })).toBeVisible();

    // The workshop has it as a tab, its design's game chosen
    await page.locator(".ws-tabs").getByRole("button", { name: "Your things" }).click();
    const here = page.locator(".ws-views > .gm-page");
    await expect(here.getByLabel("Game")).toHaveValue("duel");
    await here.getByRole("tab", { name: /^Monster/ }).click();
    await here.getByRole("row").filter({ hasText: "Ogre" }).getByRole("button", { name: /^Open Ogre/ }).click();
    await expect(page.locator(".ws-tabs").getByRole("button", { name: "Editor" })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByRole("region", { name: "Form" }).getByRole("heading", { name: "Ogre" })).toBeVisible();
  });

  test("My Players lists a GM's players, and the characters they show, never in a world", async () => {
    const id = await table(gm, "duel_night", [player]);
    // Named, so the card says its name and not its id
    const name = `Thursday ${id}`.slice(0, 60);
    expect((await api(gm, "PUT", `/worlds/${id}`, { name })).status).toBe(200);
    const hero = worldId("Hero");
    const kept = worldId("Kept");
    for (const name of [hero, kept]) {
      const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: {} });
      expect(made.status).toBe(201);
    }

    // The player chooses which their GMs see
    await firstScreen(player);
    await player.page.getByRole("checkbox", { name: `Show ${hero} to my GMs` }).check();
    await expect(player.page.locator(".characters .said[role=status]").last()).toContainText(`The GMs of your worlds now see ${hero}`);
    await expect(player.page.getByRole("checkbox", { name: `Show ${hero} to my GMs` })).toBeChecked();
    await expect(player.page.getByRole("checkbox", { name: `Show ${kept} to my GMs` })).not.toBeChecked();

    await firstScreen(gm);
    const page = gm.page;
    await page.getByRole("button", { name: "GM page" }).click();
    await page.getByRole("tab", { name: /^My Players/ }).click();
    const card = page.locator(".gm-player").filter({ hasText: "player@example.org" });
    await expect(card.getByRole("button", { name: `Open ${name}` })).toHaveText(name);
    await expect(card).toContainText("(no seat yet)");
    const shown = card.getByRole("listitem").filter({ hasText: hero });
    await expect(shown).toContainText("Not in a world");
    await expect(card).not.toContainText(kept);

    // Its sheet, as its owner's library opens it: Duel shows its
    // characters in a view, and says so to the GM as to its owner
    const heroId = (await api(player, "GET", "/characters")).body.systems
      .flatMap((s) => s.characters)
      .find((c) => c.name === hero).id;
    const owners = await api(player, "GET", `/characters/${heroId}/sheet/-`);
    expect(owners.status).not.toBe(200);
    const users = (await api(gm, "GET", "/players")).body.players;
    const theirs = users.find((u) => u.email === "player@example.org");
    const gms = await api(gm, "GET", `/players/${theirs.id}/characters/${heroId}/sheet/-`);
    expect(gms).toEqual(owners);
    await shown.getByRole("button", { name: `${hero}'s sheet` }).click();
    await expect(page.locator(".gm-page .said")).toContainText("Duel shows its characters in a view.");

    // Hidden again, it is gone from the GM's page
    await firstScreen(player);
    await player.page.getByRole("checkbox", { name: `Show ${hero} to my GMs` }).uncheck();
    await expect(player.page.locator(".characters .said[role=status]").last()).toContainText(`${hero} is hidden from your GMs again.`);
    await page.reload();
    await expect(page.locator(".gm-player").filter({ hasText: "player@example.org" })).not.toContainText(hero);
  });
});
