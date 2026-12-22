const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, headerButton, play, signedIn, table } = require("./helpers");

// Sessions (see Sessions in docs/engine/seats.md): the GM starts one and ends it, ticking who
// played, and between sessions the player has only downtime.
test.describe("sessions", () => {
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

  /** Opens the player's actions which cost no part of the turn. */
  const others = async () => {
    const other = player.page.locator("section.actions details.cost-group.other");
    if ((await other.count()) && !(await other.evaluate((n) => n.open))) {
      await other.locator(":scope > summary").click();
    }
  };

  // The scenario over, the session still being played is offered its end,
  // not ended by itself (the session of 2026-12-13 never ended its own)
  test("the ending of the scenario offers the GM to end the session, and does not end it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    const bar = gm.page.locator(".bar .buttons");
    await bar.getByRole("button", { name: "Start session 1" }).click();
    await expect(gm.page.locator(".bar .where")).toContainText("session 1");
    // Not while the scenario goes on
    await expect(gm.page.locator(".waits")).not.toContainText("is still being played");
    await (await headerButton(gm, "End the scenario...")).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.locator("label.ending").filter({ hasText: "No ending" }).getByRole("radio").check();
    await dialog.getByRole("button", { name: "End the scenario" }).click();
    await expect(dialog).toBeHidden();
    const waits = gm.page.locator(".waits");
    await expect(waits).toContainText("Session 1 is still being played.");
    await expect(gm.page.locator(".bar .where")).toContainText("session 1");
    // The players are not asked; it is the GM's to end
    await expect(player.page.locator(".waits")).not.toContainText("is still being played");
    await waits.getByRole("button", { name: "End session 1..." }).click();
    await expect(dialog.getByRole("heading", { name: "End session 1" })).toBeVisible();
    await dialog.getByRole("button", { name: "End session 1" }).click();
    await expect(dialog).toBeHidden();
    await expect(waits).not.toContainText("is still being played");
    // The scenario over and no session open, the bar offers no session to start: Next chapter goes on
    await expect(gm.page.locator(".bar").getByRole("button", { name: /^Start session/ })).toHaveCount(0);
    await expect(gm.page.locator(".bar").getByRole("button", { name: /^End session/ })).toHaveCount(0);
    await expect((await headerButton(gm, "Next chapter"))).toBeVisible();
  });

  test("the GM starts a session, ends it for who played, and the player has only downtime between", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    const bar = gm.page.locator(".bar .buttons");
    // In no session, everything plays as before
    await expect(gm.page.locator(".bar .where")).not.toContainText("session");
    await bar.getByRole("button", { name: "Start session 1" }).click();
    await expect(gm.page.locator(".bar .where")).toContainText("session 1");
    await expect(player.page.locator(".bar .where")).toContainText("session 1");

    // Red's player acts, so Red is ticked; Blue is not
    await others();
    const offered = player.page.locator("section.actions").getByRole("button");
    const inSession = await offered.allTextContents();
    expect(inSession.length).toBeGreaterThan(1);
    await player.page.locator("section.actions").getByRole("button", { name: /^Brag$/ }).click();
    await expect(player.page.locator(".said")).toContainText("Red brag");
    await bar.getByRole("button", { name: "End session 1..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "End session 1" })).toBeVisible();
    const red = dialog.locator("label.session-player").filter({ hasText: "Red" });
    const blue = dialog.locator("label.session-player").filter({ hasText: "Blue" });
    await expect(red.getByRole("checkbox")).toBeChecked();
    await expect(red).toContainText("acted this session");
    await expect(blue.getByRole("checkbox")).not.toBeChecked();
    // The GM knows Blue's player was there
    await blue.getByRole("checkbox").check();
    await dialog.getByRole("button", { name: "End session 1" }).click();
    await expect(dialog).toBeHidden();

    // Between sessions: the player is told, and offered only downtime
    await expect(player.page.locator(".bar .where")).toContainText("between sessions");
    await expect(player.page.locator(".waits")).toContainText("Between sessions: only downtime until the GM starts the next.");
    await expect(gm.page.locator(".waits")).toContainText("Between sessions: session 1 has ended.");
    const actions = player.page.locator("section.actions");
    await others();
    await expect(actions.getByRole("button", { name: /^Brag$/ })).toBeVisible();
    // Nothing else offered in the session is downtime; Heavy is the
    // switch of an action modifier above the list, not an action
    const actionsNow = async () => (await offered.allTextContents()).filter((t) => t !== "Heavy");
    await expect.poll(actionsNow).toEqual(["Brag"]);

    // The next one, counted as played before
    await bar.getByRole("button", { name: "Start session 2" }).click();
    await expect(player.page.locator(".bar .where")).toContainText("session 2");
    await expect(player.page.locator(".waits")).not.toContainText("Between sessions");
    await bar.getByRole("button", { name: "End session 2..." }).click();
    await expect(dialog.locator("label.session-player").filter({ hasText: "Blue" })).toContainText("1 played before");
    await gm.page.keyboard.press("Escape");
  });

  test("a player on the first screen is told a session has started, with a way in, in every tab, and it is marked for who opens Charming later", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(player);
    // A second tab of the same browser: the model holds one stream for both
    const second = await player.context.newPage();
    await second.goto("/");
    await expect(second.getByText("Your characters")).toBeVisible();
    await expect.poll(() => second.evaluate(() => window.charming.link.status())).toMatchObject({ windows: 2, mine: true });
    const row = player.page.locator(".world-table tr").filter({ hasText: id });
    await expect(row).not.toContainText("is being played");

    await enter(gm, id);
    await gm.page.locator(".bar .buttons").getByRole("button", { name: "Start session 1" }).click();
    // Said on whatever page is open, as a message to put away
    const told = player.page.locator("#told");
    await expect(told).toHaveAttribute("role", "status");
    await expect(told).toContainText("Session 1 of Duel Night has started.");
    await expect(second.locator("#told")).toContainText("Session 1 of Duel Night has started.");
    // The list says so too, without a reload
    await expect(row).toContainText("Session 1 is being played");
    // The GM who pressed it is told nothing of their own
    await expect(gm.page.locator("#told")).toHaveCount(0);

    // Put away in one tab, and the other keeps it
    await second.locator("#told").getByRole("button", { name: "Put away" }).click();
    await expect(second.locator("#told .told-note")).toHaveCount(0);
    await expect(told.locator(".told-note")).toHaveCount(1);

    // A tab opened later reads which worlds are in session
    const late = await player.context.newPage();
    await late.goto("/");
    await expect(late.locator(".world-table tr").filter({ hasText: id })).toContainText("Session 1 is being played");
    await late.close();
    await second.close();

    // Join opens the world, at its seats, as it is for a player with none
    await told.getByRole("button", { name: `Join ${id}` }).click();
    await expect(told.locator(".told-note")).toHaveCount(0);
    await expect(player.page.getByRole("dialog").getByRole("listitem").filter({ hasText: "Red" })).toBeVisible();

    // Its end is told more quietly, with no way in
    await gm.page.locator(".bar .buttons").getByRole("button", { name: "End session 1..." }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "End session 1" }).click();
    const ended = player.page.locator("#told [data-told=session_ended]");
    await expect(ended).toContainText("Session 1 of Duel Night has ended.");
    await expect(ended.getByRole("button", { name: /^Join/ })).toHaveCount(0);
  });

  test("a player already in the world is told a session has started, with no Join for the world they are in", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gm.page.locator(".bar .buttons").getByRole("button", { name: "Start session 1" }).click();
    const told = player.page.locator("#told");
    await expect(told).toContainText("Session 1 of Duel Night has started.");
    await expect(told.getByRole("button", { name: "Put away" })).toBeVisible();
    await expect(told.getByRole("button", { name: /^Join/ })).toHaveCount(0);
  });

  test("a scenario's question is asked as a session starts, and its answer runs for those ticked alone, nothing unasked", async () => {
    const id = await table(gm, "duel_rest", [player]);
    await enter(gm, id);
    const bar = gm.page.locator(".bar .buttons");
    const fame = async (who) => (await api(gm, "GET", `/worlds/${id}/entities/${who}`)).body.attributes.FAME?.value ?? "0";
    const dialog = gm.page.getByRole("dialog");

    // Session 1: asked, the party ticked, and No chosen to begin with, so
    // starting it runs nothing
    await bar.getByRole("button", { name: "Start session 1" }).click();
    await expect(dialog.getByRole("heading", { name: "Start session 1" })).toBeVisible();
    const question = dialog.getByRole("group", { name: "Did the party earn fame since last time?" });
    await expect(question.getByRole("radio", { name: "No" })).toBeChecked();
    await expect(question.getByRole("radio", { name: "A little fame" })).not.toBeChecked();
    const party = dialog.getByRole("group", { name: "For" });
    await expect(party.getByRole("checkbox", { name: "Red" })).toBeChecked();
    await expect(party.getByRole("checkbox", { name: "Blue" })).toBeChecked();
    await dialog.getByRole("button", { name: "Start session 1" }).click();
    await expect(dialog).toBeHidden();
    await expect(gm.page.locator(".bar .where")).toContainText("session 1");
    expect(await fame("red")).toBe("0");
    expect(await fame("blue")).toBe("0");

    // Session 2: the GM answers, and unticks Blue
    await bar.getByRole("button", { name: "End session 1..." }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "End session 1" }).click();
    await expect(dialog).toBeHidden();
    await bar.getByRole("button", { name: "Start session 2" }).click();
    await question.getByRole("radio", { name: "A little fame" }).check();
    await party.getByRole("checkbox", { name: "Blue" }).uncheck();
    await dialog.getByRole("button", { name: "Start session 2" }).click();
    await expect(dialog).toBeHidden();
    await expect(gm.page.locator(".bar .where")).toContainText("session 2");
    await expect.poll(() => fame("red")).toBe("1");
    expect(await fame("blue")).toBe("0");
  });

  test("the GM's People says who has the world open now, and when they were last here", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    const members = dialog.locator("li", { hasText: "(player" });
    // Not here yet: nothing is said of it
    await expect(members).toHaveCount(1);
    await expect(members).not.toContainText("here now");
    expect((await api(player, "POST", `/worlds/${id}/seats/blue`, {})).status).toBe(200);
    await expect(dialog).toContainText("Blue (played by");
    await expect(dialog.locator(".seat-line", { hasText: "Blue" })).not.toContainText("here now");

    // Opening the world is told to the GM's open People, at once, in both lists
    await enter(player, id);
    await expect(members).toContainText("here now");
    await expect(dialog.locator(".seat-line", { hasText: "Blue" })).toContainText("here now");

    // Leaving it is, a moment after
    // To a page of the server which is not Charming's own, so nothing holds a stream
    await player.page.goto(new URL("api/v1/version", player.page.url()).href);
    await expect(members).toContainText("last here", { timeout: 15000 });
    await expect(members).not.toContainText("here now");
  });
  test("the GM records a session played away, by its date, and who ran each session is told beside who came", async () => {
    const id = await table(gm, "duel_night", [player]);
    expect((await api(player, "POST", `/worlds/${id}/seats/blue`, {})).status).toBe(200);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    // Before the first session, the GM may still record one
    await dialog.getByRole("button", { name: "A session played away..." }).click();
    await expect(dialog.getByRole("heading", { name: "A session played away: session 1" })).toBeVisible();
    await dialog.getByLabel("Played on").fill("2026-11-01");
    await dialog.getByRole("button", { name: "Record session 1" }).click();
    await expect(dialog).toBeHidden();

    // It is the first session, ended, with its date: the next to start is the second
    const bar = gm.page.locator(".bar .buttons");
    await expect(bar.getByRole("button", { name: "Start session 2" })).toBeVisible();
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const attendance = dialog.locator("li.attend-line");
    await expect(attendance.filter({ hasText: "Blue" })).toContainText("came to 1 of 1");
    await expect(attendance.filter({ hasText: "Blue" })).toContainText(/1 November 2026|November 1, 2026/);
    // The GM ran it, as the one who recorded it
    await expect(dialog.locator("li.attend-gm")).toContainText("GM: ran 1 session");
    await gm.page.keyboard.press("Escape");

    // One started here is run by the GM who starts it
    await bar.getByRole("button", { name: "Start session 2" }).click();
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await expect(dialog.locator("li.attend-gm")).toContainText("GM: ran 2 sessions");
    await gm.page.keyboard.press("Escape");
    // A player is told nothing of who ran it
    const record = await api(player, "GET", `/worlds/${id}/attendance`);
    expect(record.body.some((r) => r.gm)).toBe(false);
    const asked = await api(player, "GET", `/worlds/${id}/attendance?gms=true`);
    expect(asked.body.some((r) => r.gm)).toBe(false);
  });
});
