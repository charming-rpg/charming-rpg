const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

// The whole party (see The whole party in PAGE.md): what the GM does for the
// party together, and for what it holds together.
test.describe("the whole party", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("what the party holds together is in the Party tab, and given to as a character is", async () => {
    const id = await table(gm, "duel_kitty", []);
    await enter(gm, id);
    await gmTab(gm, "Party");
    const kitty = gm.page.getByRole("region", { name: "The party's kitty", exact: true });
    await expect(kitty).toContainText("Gold");
    await expect(kitty).toContainText("0");
    // Given to from where the party's commands are, by the game's own
    // command, which names no one
    const to = gm.page.getByRole("group", { name: "Give to The party's kitty" });
    await to.getByRole("button", { name: "Pay into the kitty, to The party's kitty" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Pay into the kitty: The party's kitty" })).toBeVisible();
    await dialog.getByLabel("Gold pieces").fill("30");
    await dialog.getByRole("button", { name: "Pay into the kitty", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(kitty).toContainText("30");
    // The characters were given nothing
    await expect(gm.page.getByRole("region", { name: "The party", exact: true })).not.toContainText("30");

    // As a fight ends, in the dialog which offers the party's commands
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    const ended = gm.page.getByRole("dialog");
    await expect(ended.getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    const after = ended.getByRole("region", { name: "For the party, now the fight is over" });
    await after.getByRole("group", { name: "Give to The party's kitty" }).getByRole("button", { name: "Pay into the kitty, to The party's kitty" }).click();
    await ended.getByLabel("Gold pieces").fill("12");
    await ended.getByRole("button", { name: "Pay into the kitty", exact: true }).click();
    // It comes back, for experience and then treasure, until it is closed
    await expect(ended.getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    await ended.getByRole("button", { name: "Close" }).click();
    await gmTab(gm, "Party");
    await expect(kitty).toContainText("42");
  });

  test("a command's dialog says what the game says of it, and a line for each it runs on", async () => {
    const id = await table(gm, "duel_kitty", []);
    await enter(gm, id);
    await gmTab(gm, "Party");
    await gm.page.getByRole("region", { name: "The whole party" }).getByRole("button", { name: "Breather…" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.locator(".command-about")).toContainText("A breather takes a minute");
    await expect(dialog.locator(".command-notes li")).toHaveText(["Red: Fame 0", "Blue: Fame 0"]);
    // A command which says nothing of itself has no such box
    await dialog.getByRole("button", { name: "Close" }).click();
    await gm.page.getByRole("region", { name: "The whole party" }).getByRole("button", { name: "Award fame…" }).click();
    await expect(dialog.locator(".command-about")).toHaveCount(0);
  });

  test("the party's buttons are in the order the game says suits the place", async () => {
    const id = await table(gm, "duel_kitty", []);
    await enter(gm, id);
    // The Party tab and the Time tab: the breather, as its `party_at` says
    await gmTab(gm, "Party");
    await expect(gm.page.getByRole("region", { name: "The whole party" }).locator(".buttons").first().getByRole("button")).toHaveText(["Breather…", "Award fame…", "More…"]);
    await gmTab(gm, "Time");
    await expect(gm.page.getByRole("region", { name: "The whole party" }).locator(".buttons").first().getByRole("button")).toHaveText(["Breather…", "Award fame…", "More…"]);
    // As a fight ends: what it won first, the breather after
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    const after = gm.page.getByRole("dialog").getByRole("region", { name: "For the party, now the fight is over" });
    await expect(after.locator(".buttons").first().getByRole("button")).toHaveText(["Award fame…", "Breather…", "More…"]);
  });

  test("a command for the party leaves out one the GM unticks, and says so", async () => {
    const id = await table(gm, "duel_kitty", []);
    await enter(gm, id);
    await gmTab(gm, "Party");
    await gm.page.getByRole("region", { name: "The whole party" }).getByRole("button", { name: "Award fame…" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.locator("form")).toContainText("For each of: Red, Blue.");
    await dialog.getByRole("checkbox", { name: "Leave out Blue" }).check();
    await expect(dialog.locator("form")).toContainText("For each of: Red.");
    await dialog.getByLabel("Fame").fill("4");
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    await expect(dialog).toBeHidden();
    const fame = async (name) => {
      const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
      const row = list.find((e) => e.name === name);
      return (await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body.attributes.FAME.value;
    };
    expect(await fame("Red")).toBe("4");
    expect(await fame("Blue")).toBe("0");
  });
  test("a fight which a prepared encounter began is named as it ends, and Award fame starts from what it was worth", async () => {
    const id = await table(gm, "duel_ambush", []);
    // Nothing has ended, so the game's own 1 stands
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true, prepared: "ambush" })).status).toBe(200);
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "The ambush has ended" })).toBeVisible();
    const after = dialog.getByRole("region", { name: "For the party, now the fight is over" });
    await after.getByRole("button", { name: "Award fame…" }).click();
    await expect(dialog.getByRole("heading", { name: "Award fame: Red, Blue" })).toBeVisible();
    // Three goblins at 10 and a troll at 50
    await expect(dialog.getByLabel("Fame")).toHaveValue("80");
    await dialog.getByRole("button", { name: "Award fame", exact: true }).click();
    await expect(dialog.getByRole("heading", { name: "The ambush has ended" })).toBeVisible();
    await dialog.getByRole("button", { name: "Close" }).click();
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red");
    expect((await api(gm, "GET", `/worlds/${id}/entities/${red.id}`)).body.attributes.FAME.value).toBe("80");
    // A fight started by hand is the encounter, and the amount is the game's own again
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect(dialog.getByRole("heading", { name: "The encounter has ended" })).toBeVisible();
    await dialog.getByRole("region", { name: "For the party, now the fight is over" }).getByRole("button", { name: "Award fame…" }).click();
    await expect(dialog.getByLabel("Fame")).toHaveValue("1");
  });

  test("a command for one asks which one, none chosen, runs once on it, and the API refuses two", async () => {
    const id = await table(gm, "duel_kitty", []);
    await enter(gm, id);
    await gmTab(gm, "Party");
    await gm.page.getByRole("region", { name: "The whole party" }).getByRole("button", { name: /^More… commands for the whole party/ }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByRole("searchbox", { name: "Find commands" }).fill("speak");
    await dialog.getByRole("searchbox", { name: "Find commands" }).press("Enter");
    // A choice of one, not ticks to leave out, and none chosen yet
    await expect(dialog.getByRole("radiogroup", { name: "Run on one" })).toBeVisible();
    await expect(dialog.getByRole("checkbox", { name: /^Leave out/ })).toHaveCount(0);
    await expect(dialog.getByRole("radio", { name: "Run on Red" })).not.toBeChecked();
    await expect(dialog.getByRole("radio", { name: "Run on Blue" })).not.toBeChecked();
    await dialog.getByRole("button", { name: "Speak up", exact: true }).click();
    await expect(dialog.getByRole("alert")).toContainText("Choose the one it is for.");
    await dialog.getByRole("radio", { name: "Run on Blue" }).check();
    await expect(dialog.locator("form")).toContainText("For: Blue.");
    await dialog.getByRole("button", { name: "Speak up", exact: true }).click();
    await expect(dialog).toBeHidden();
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const fame = async (name) => {
      const row = list.find((e) => e.name === name);
      return (await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body.attributes.FAME.value;
    };
    expect(await fame("Blue")).toBe("1");
    expect(await fame("Red")).toBe("0");
    // The API refuses a run on more than one, and says so
    const both = list.filter((e) => e.name === "Red" || e.name === "Blue").map((e) => e.id);
    const refused = await api(gm, "POST", `/worlds/${id}/commands`, { command: "speak_up", on: both, values: {} });
    expect(refused.body.reason).toContain("is run on one fighter, which the GM names, and 2 are chosen");
    expect(await fame("Red")).toBe("0");
    const offered = (await api(gm, "GET", `/worlds/${id}/commands`)).body.commands;
    expect(offered.find((c) => c.command === "speak_up").one).toBe(true);
  });
});
