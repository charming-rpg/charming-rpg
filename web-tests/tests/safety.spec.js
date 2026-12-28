const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, headerButton, opened, passOn, play, settled, signedIn, table } = require("./helpers");

// The table's safety tools (see Safety tools in docs/page/playing.md): lines and veils
// for each world, added by anyone and shown to the GM at a glance; the
// X-card and Pause, which the GM hears at once with no name; and the
// scenario's content notes, marked where they meet a line.
test.describe("safety", () => {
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

  test("New world says what a scenario holds", async () => {
    await firstScreen(gm);
    await opened(gm.page, "New world");
    const form = gm.page.locator("form").filter({ hasText: "New world" });
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    await expect(form.getByText("Content notes: the dark, duels to the death")).toBeVisible();
    // And the least age it suits (see Age in MVP62.md)
    await expect(form.getByText("For: 13 and older")).toBeVisible();
  });

  test("a world is for its scenario's least age until its GM sets its own, which the players see before a seat", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "Safety", exact: true }).click();
    const setting = gm.page.getByRole("dialog");
    await expect(setting.locator(".safety-age")).toContainText("This world is for 13 and older.");
    await expect(setting.locator(".safety-age")).toContainText("as its scenario says");
    await setting.getByRole("spinbutton", { name: "This world's least age" }).fill("16");
    await setting.getByRole("button", { name: "Set this world's least age" }).click();
    await expect(setting.locator(".safety-age")).toContainText("This world is for 16 and older.");
    await expect(setting.locator(".safety-age")).toContainText("set by its GM; its scenario says 13");
    await setting.getByRole("button", { name: "Close" }).click();

    // A player is told before they take a seat, in People, which opens as
    // they come in without one
    await enter(player, id);
    await expect(player.page.getByRole("dialog").locator(".seat-age")).toHaveText("This world is for 16 and older.");
    await player.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();

    // And back to the scenario's
    await gm.page.getByRole("button", { name: "Safety", exact: true }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Back to the scenario's" }).click();
    await expect(gm.page.getByRole("dialog").locator(".safety-age")).toContainText("This world is for 13 and older.");
    await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
  });

  test("a player adds a line anonymously, which the GM sees at a glance, with no name", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await play(player, id, "Red");

    const { page } = player;
    await page.getByRole("button", { name: "Safety", exact: true }).click();
    const setting = page.getByRole("dialog");
    await expect(setting.getByRole("heading", { name: "Lines" })).toBeVisible();
    // Said plainly, and true: others never see who added one, the GM does
    // unless it was added anonymously
    await expect(setting).toContainText("The other players never see who did, and the GM sees who only if it was not added anonymously.");
    // The pages tables use, linked where their makers publish them
    await expect(setting.getByRole("link", { name: "Consent in Gaming" })).toHaveAttribute("href", "https://www.montecookgames.com/consent-in-gaming/");
    await expect(setting.getByRole("link", { name: "TTRPG Safety Toolkit" })).toHaveAttribute("target", "_blank");
    // The scenario's notes, none of them meeting anything yet
    await expect(setting.getByText("duels to the death")).toBeVisible();
    await expect(setting.getByText("meets a line of this world")).toHaveCount(0);

    await setting.getByRole("combobox", { name: "Line or veil" }).selectOption("line");
    await setting.getByRole("textbox", { name: "What it is, in a few words" }).fill("the dark");
    await setting.getByRole("checkbox", { name: /Add it anonymously/ }).check();
    await setting.getByRole("button", { name: "Add it" }).click();
    await expect(setting.locator(".safety-list li", { hasText: "the dark" })).toBeVisible();
    await expect(setting.getByText("meets a line of this world")).toBeVisible();
    // Anonymous, so not even theirs to take away
    await expect(setting.getByRole("button", { name: "Take away the dark" })).toHaveCount(0);
    await setting.getByRole("button", { name: "Close" }).click();

    // The GM sees it at once, without asking, and is not told who
    await expect(gm.page.locator(".safety-glance")).toHaveText("Lines: the dark");
    await gm.page.getByRole("button", { name: "Safety", exact: true }).click();
    const gmSetting = gm.page.getByRole("dialog");
    const line = gmSetting.locator(".safety-list li", { hasText: "the dark" });
    await expect(line).toBeVisible();
    await expect(line).not.toContainText("from");
    await gmSetting.getByRole("button", { name: "Take away the dark" }).click();
    await expect(gmSetting.locator(".safety-list li", { hasText: "the dark" })).toHaveCount(0);
    await gmSetting.getByRole("button", { name: "Close" }).click();
    await expect(gm.page.locator(".safety-glance")).toHaveCount(0);
  });

  test("the X-card reaches the GM at once, with no name, until the GM has seen it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await play(player, id, "Red");
    // The GM has no X-card of their own to tap
    await expect(gm.page.getByRole("button", { name: /^X-card/ })).toHaveCount(0);

    await player.page.getByRole("button", { name: /^X-card/ }).click();
    await expect(player.page.locator(".said")).toContainText("The GM has been told someone tapped the X-card");
    const alert = gm.page.locator(".safety-signal");
    await expect(alert).toContainText("Someone tapped the X-card.");
    await expect(alert).toContainText("Nobody is told who");
    // Nothing on the player's screen says it was tapped
    await expect(player.page.locator(".safety-signal")).toHaveCount(0);

    await player.page.getByRole("button", { name: /^Pause/ }).click();
    await expect(alert).toContainText("Someone tapped Pause");
    await alert.getByRole("button", { name: "Seen" }).click();
    await expect(gm.page.locator(".safety-signal")).toHaveCount(0);
    const told = await api(gm, "GET", `/worlds/${id}/safety`);
    expect(told.body.signals).toEqual([]);
  });

  test("a signal is not lost when the answer from before it comes last", async ({ browser }) => {
    const id = await table(gm, "duel_night", [player]);
    // The GM's own window's requests, which this test holds: a shared
    // worker's are not seen (see signedIn)
    const watching = await signedIn(browser, "gm", { model: "window" });
    await enter(watching, id);
    await play(player, id, "Red");
    // The GM's next read is answered as it stands, with the X-card alone, and
    // its answer held until the one after it, with Pause too, is shown
    const read = (url) => url.pathname.endsWith(`/worlds/${id}/safety`);
    let release;
    const held = new Promise((done) => {
      release = done;
    });
    let first;
    let reads = 0;
    await watching.page.route(read, async (route) => {
      reads += 1;
      if (reads > 1) {
        await route.continue();
        return;
      }
      const response = await passOn(route);
      first = await response.json();
      await held;
      await route.fulfill({ response, json: first });
    });
    await player.page.getByRole("button", { name: /^X-card/ }).click();
    await expect.poll(() => first?.signals.length).toBe(1);
    await player.page.getByRole("button", { name: /^Pause/ }).click();
    const alert = watching.page.locator(".safety-signal");
    await expect(alert).toContainText("Pause");
    const late = watching.page.waitForEvent("requestfinished", (request) => read(new URL(request.url())));
    release();
    await late;
    // The older answer has come, and the page has drawn since
    await settled(watching.page);
    await expect(alert).toContainText("Pause");
    expect(watching.problems).toEqual([]);
    await watching.context.close();
  });

  test("a signal is shown at once, though the read after it is not answered", async ({ browser }) => {
    const id = await table(gm, "duel_night", [player]);
    const watching = await signedIn(browser, "gm", { model: "window" });
    await enter(watching, id);
    await play(player, id, "Red");
    // The first read is answered once the second is asked for, and the second
    // only when the first has been shown
    let asked;
    const second = new Promise((done) => {
      asked = done;
    });
    let release;
    const held = new Promise((done) => {
      release = done;
    });
    let first;
    let reads = 0;
    await watching.page.route((url) => url.pathname.endsWith(`/worlds/${id}/safety`), async (route) => {
      reads += 1;
      if (reads === 1) {
        const response = await passOn(route);
        first = await response.json();
        await second;
        await route.fulfill({ response, json: first });
        return;
      }
      asked();
      await held;
      await route.continue();
    });
    await player.page.getByRole("button", { name: /^X-card/ }).click();
    await expect.poll(() => first?.signals.length).toBe(1);
    await player.page.getByRole("button", { name: /^Pause/ }).click();
    const alert = watching.page.locator(".safety-signal");
    await expect(alert).toContainText("X-card");
    await expect(alert).not.toContainText("Pause");
    release();
    await expect(alert).toContainText("Pause");
    expect(watching.problems).toEqual([]);
    await watching.context.close();
  });

  test("with an automatic GM the whole table hears the X-card, with no name, and any of them clears it", async () => {
    const id = await table(gm, "duel_night", [player]);
    // The GM hands the world to the rules: nobody is there to hear it
    const handed = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "gm", mode: "auto" });
    expect(handed.status).toBe(200);
    await enter(gm, id);
    await play(player, id, "Red");

    await player.page.getByRole("button", { name: /^X-card/ }).click();
    // The same on every screen, the one who tapped it too, and nobody named
    for (const who of [player, gm]) {
      const alert = who.page.locator(".safety-signal");
      await expect(alert).toContainText("Someone tapped the X-card.");
      await expect(alert).toContainText("Nobody is told who");
      await expect(alert).toContainText("talk as a table");
    }
    // Seen again until the table clears it: a reload comes back to it
    await player.page.reload();
    await expect(player.page.locator(".safety-signal")).toContainText("Someone tapped the X-card.");
    // Any of the table clears it, for all of them
    await player.page.locator(".safety-signal").getByRole("button", { name: "Carry on" }).click();
    await expect(player.page.locator(".safety-signal")).toHaveCount(0);
    await expect(gm.page.locator(".safety-signal")).toHaveCount(0);
  });

  test("the workshop's list of designs says what each holds, before it is published", async () => {
    const name = `Notes ${Date.now().toString(36)}`;
    const made = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_night" });
    expect(made.status).toBe(201);
    await firstScreen(gm);
    const row = gm.page.locator(".workshop-panel .designs li").filter({ hasText: name });
    await expect(row).toContainText("Content notes: the dark, duels to the death");
  });

  test("the scenarios a next chapter may be are marked where they meet the world's lines", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await api(gm, "POST", `/worlds/${id}/safety/items`, { kind: "line", text: "the dark" });
    await (await headerButton(gm, "Next chapter")).click();
    const dialog = gm.page.getByRole("dialog");
    // Marked as the Safety setting marks it: duel night holds the dark
    await expect(dialog.locator(".safety-notes li.meets")).toContainText("the dark meets a line of this world");
    await expect(dialog.getByLabel("Scenario").locator("option:checked")).toContainText("meets this world's lines or veils");
    // One which holds nothing of the kind is not marked
    await dialog.getByLabel("Scenario").selectOption({ label: "Duel Dawn" });
    await expect(dialog.locator(".safety-notes li.meets")).toHaveCount(0);
    await dialog.getByRole("button", { name: "Close" }).click();
  });
});
