const { expect, test } = require("@playwright/test");
const { answerWith, api, asked, contrast, enter, firstScreen, opened, play, signedIn, table, worldId } = require("./helpers");

test.describe("worlds, and joining them", () => {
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

  test("a world is made from the first screen", async () => {
    const id = worldId("made");
    await opened(gm.page, "New world");
    const form = gm.page.locator("form").filter({ hasText: "New world" });
    // Each scenario says its game system, and the list can be narrowed to one
    const scenario = form.getByLabel("Scenario");
    await expect(scenario).toBeEnabled();
    await expect(scenario.locator("option", { hasText: "Morning Bonk · Uugh!" })).toHaveCount(1);
    // Nothing chosen until it is, so Create waits; each game system's
    // scenarios under its name
    await expect(scenario).toHaveValue("");
    await expect(form.getByRole("button", { name: "Create" })).toBeDisabled();
    await expect(scenario.locator('optgroup[label="Duel"] option', { hasText: "Duel Night · Duel" })).toHaveCount(1);
    await form.getByLabel("Game system (optional)").selectOption({ label: "Duel" });
    await expect(scenario.locator("option", { hasText: "Morning Bonk" })).toHaveCount(0);
    await expect(scenario.locator('option:not([value=""])').first()).toHaveText(/· Duel$/);
    await form.getByLabel("Game system (optional)").selectOption({ label: "All game systems" });
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    // The id is made from the scenario's name while no name is typed, and
    // from the name as it is typed, until an id is typed; the seed is folded
    // away under More options
    // (numbered, duel-night-2, where this GM is in a duel-night already,
    // as another test of the same server may have made)
    await expect(form.getByLabel("World id")).toHaveValue(/^duel-night(-\d+)?$/);
    const fromScenario = await form.getByLabel("World id").inputValue();
    await expect(form, "the hint says where the id comes from").toContainText("made from the world's name, or the scenario's while it has none");
    await form.getByLabel("World name").fill("Friday at the Fen!");
    await expect(form.getByLabel("World id")).toHaveValue(/^friday-at-the-fen(-\d+)?$/);
    await form.getByLabel("World name").fill("Пятница");
    await expect(form.getByLabel("World id"), "a name with nothing an id may hold gives the scenario's").toHaveValue(fromScenario);
    await form.getByLabel("World name").fill("");
    await expect(form.getByLabel("World id")).toHaveValue(fromScenario);
    await expect(form.getByLabel("Seed (optional)")).toBeHidden();
    await form.getByLabel("World id").fill(id);
    await form.getByLabel("World name").fill(id);
    await form.getByRole("button", { name: "Create" }).click();
    // Listed in Your worlds at once, with no reload (a play-test, 2026-11-30)
    await expect(gm.page.locator(".world-table .world-id", { hasText: id })).toHaveCount(1);
    await gm.page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(gm.page.getByRole("heading", { name: `Charming · ${id}` })).toBeVisible();
    await expect(gm.page.locator(".where")).toContainText("GM");
  });

  test("a world with an automatic GM says so, and its creator can choose to run it", async () => {
    await firstScreen(gm);
    await opened(gm.page, "New world");
    const form = gm.page.locator("form").filter({ hasText: "New world" });
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    await expect(form).toContainText("This scenario has a GM, who runs it.");
    await expect(form.getByLabel("You will be")).toBeHidden();
    await form.getByLabel("Scenario").selectOption({ label: "Morning Bonk · Uugh!" });
    await expect(form).toContainText("This scenario has an automatic GM");
    // One of the server's GMs runs it, unless they choose to play
    await expect(form.getByLabel("You will be")).toHaveValue("gm");

    const id = worldId("run");
    await form.getByLabel("World id").fill(id);
    await form.getByRole("button", { name: "Create" }).click();
    await expect(gm.page.getByText("You are its GM")).toBeVisible();
    await gm.page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(gm.page.locator(".where")).toContainText("GM");
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
  });

  test("the world someone is in says what they are", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(gm);
    await expect(gm.page.getByRole("button", { name: `${id} (GM)` })).toBeVisible();
    await firstScreen(player);
    await expect(player.page.getByRole("button", { name: `${id} (player)` })).toBeVisible();
  });

  test("a code joins a world from the first screen, once", async () => {
    const id = await table(gm, "duel_night");
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await gm.page.getByRole("button", { name: "Invite a player" }).click();
    const code = (await gm.page.locator("dialog .token").innerText()).trim();
    // Copied in one press, or selected to copy where there is no clipboard
    await gm.page.getByRole("button", { name: "Copy the code" }).click();
    await expect(gm.page.locator("dialog [role=status]").filter({ hasText: /Copied\.|Selected/ })).toBeVisible();

    await firstScreen(player);
    await opened(player.page, "Join a world");
    const form = player.page.locator("form").filter({ hasText: "Invitation code" });
    // Shown as it is pasted, to be checked, not as dots
    await expect(form.getByLabel("Invitation code")).toHaveAttribute("type", "text");
    await form.getByLabel("Invitation code").fill(code);
    // Asked first, as a link is, naming the world: "Not now" joins nothing and
    // keeps the code, which is the same code typed again
    await answerWith(player.page, "no");
    await form.getByRole("button", { name: "Join" }).click();
    await expect(form.getByRole("alert")).toContainText("Not joined");
    await expect(player.page.getByRole("dialog")).toHaveCount(0);
    const refused = (await asked(player.page)).find((q) => q.title === "Invitation");
    expect(refused.text).toMatch(/^You have an invitation to .*, as a player\. Join it\?$/);
    expect(refused.no).toBe("Not now");
    await answerWith(player.page, "yes");
    await form.getByRole("button", { name: "Join" }).click();
    await expect(player.page.getByRole("dialog")).toContainText("Characters");

    const again = await api(player, "POST", `/worlds/${id}/join`, { code: code });
    expect(again.status).toBe(403);
    await gm.page.getByRole("button", { name: "Close" }).click();
  });

  test("a change whose answer never came in four tries says it may or may not have been done", async ({ browser }) => {
    // The window's own model, so the page's routes see its requests
    const own = await signedIn(browser, "gm", { model: "window" });
    const id = await table(own, "duel_night");
    await enter(own, id);
    await own.page.getByRole("button", { name: "People", exact: true }).click();
    let tries = 0;
    await own.page.route(`**/api/v1/worlds/${id}/invites`, (route) => {
      // Only the change, not the list People reads
      if (route.request().method() !== "POST") {
        return route.continue();
      }
      tries += 1;
      return route.abort();
    });
    await own.page.getByRole("button", { name: "Invite a player" }).click();
    const said = own.page.getByText("may or may not have been done");
    await expect(said.first()).toContainText("sent four times");
    await expect(said.first()).toContainText("look for it, or reload the page");
    expect(tries).toBe(4);
    await own.context.close();
  });

  test("an invitation's link joins a world once, signed in, and signs in first when signed out", async ({ browser }) => {
    const id = await table(gm, "duel_night");
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await gm.page.getByRole("button", { name: "Invite a player" }).click();
    const code = (await gm.page.locator("dialog .token").innerText()).trim();
    // The link is offered beside the code, and says it was copied
    await gm.page.getByRole("button", { name: "Copy the link" }).click();
    await expect(gm.page.locator("dialog [role=status]").filter({ hasText: /Copied the link|Copy this link by hand/ })).toBeVisible();
    await gm.page.getByRole("button", { name: "Close" }).click();
    // The question names the world, not its id
    const name = `Saturday ${id}`.slice(0, 60);
    expect((await api(gm, "PUT", `/worlds/${id}`, { name })).status).toBe(200);

    // Signed out, the address says to sign in, and signing in goes on to
    // asking to join
    const signedOut = await browser.newContext();
    const page = await signedOut.newPage();
    await page.goto(`/#join/${code}`);
    await expect(page.getByText("You are invited to a world. Sign in")).toBeVisible();
    await signedOut.close();
    const guest = await signedIn(browser, "player", { at: `/#join/${code}` });
    const asks = await guest.page.evaluate(() => window.__asked);
    const invitation = asks.find((a) => a.title === "Invitation");
    expect(invitation.text).toContain(`You have an invitation to ${name}, as a player. Join it?`);
    expect(invitation.yes).toBe(`Join ${name}`);
    await expect(guest.page.getByRole("dialog")).toContainText("Characters");
    expect(await guest.page.evaluate(() => location.hash)).toBe("");
    const again = await api(guest, "POST", `/worlds/${id}/join`, { code });
    expect(again.status).toBe(403);
    await guest.context.close();
  });

  // An invitation names the seat it is for, in People, with the link first;
  // closing it comes back to People; the one who joins is told, and takes
  // the seat (see Invitations in docs/server/roles.md)
  test("an invitation names the seat it is for, and whoever joins with its link takes it", async ({ browser }) => {
    const id = await table(gm, "duel_night");
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    const line = people.locator("li.seat-line").filter({ hasText: /^Red/ });
    await line.getByRole("button", { name: "Invite someone to play Red" }).click();
    await expect(people.getByRole("heading", { name: "Invitation for Red" })).toBeVisible();
    // The link is first, then the code
    const buttons = await people.getByRole("button").allInnerTexts();
    expect(buttons.indexOf("Copy the link")).toBeGreaterThanOrEqual(0);
    expect(buttons.indexOf("Copy the link")).toBeLessThan(buttons.indexOf("Copy the code"));
    const code = (await people.locator(".token").innerText()).trim();
    // Closing it comes back to People, which says whom it is for
    await people.getByRole("button", { name: "Close" }).click();
    await expect(people.getByRole("heading", { name: "People" })).toBeVisible();
    await expect(people.locator("li.seat-line").filter({ hasText: /^Red/ })).toContainText("invited until");
    await expect(people.locator("li").filter({ hasText: /^Player for Red, until / })).toHaveCount(1);
    await expect(people.locator("li.seat-line").filter({ hasText: /^Blue/ })).not.toContainText("invited");
    await people.getByRole("button", { name: "Close" }).click();

    const guest = await signedIn(browser, "player", { at: `/#join/${code}` });
    const asks = await guest.page.evaluate(() => window.__asked);
    expect(asks.find((a) => a.title === "Invitation").text).toContain("as a player, to play Red. Join it?");
    // In the world with Red already, not asked who to play
    await expect(guest.page.locator(".bar .where")).toBeVisible();
    await expect(guest.page.getByRole("dialog")).toBeHidden();
    const seats = (await api(gm, "GET", `/worlds/${id}/seats`)).body;
    expect(seats.find((x) => x.character === "red").taken).toBe(true);
    expect(seats.find((x) => x.character === "blue").taken).toBe(false);
    await guest.context.close();
  });

  test("a keeper sees the members and invitations, takes one back, and is told what removing a member leaves", async () => {
    const id = await table(gm, "duel_night", [player]);
    const waiting = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect(waiting.status).toBe(201);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    await expect(people.getByRole("heading", { name: "Members" })).toBeVisible();
    const invites = people.locator("li").filter({ hasText: /^Player, until / });
    await expect(invites).toHaveCount(1);
    await invites.getByRole("button", { name: /^Take back the player invitation/ }).click();
    await expect(people.getByRole("heading", { name: "Invitations" })).toHaveCount(0);
    expect((await api(gm, "GET", `/worlds/${id}/invites`)).body).toEqual([]);
    const joined = await api(player, "POST", `/worlds/${id}/join`, { code: waiting.body.code });
    expect(joined.status).toBe(403);

    // The server takes no world tokens, so the question says nothing of them
    // (the helpers answer it; tests/world-tokens.spec.js has it where it does)
    await people.locator("li").filter({ hasText: "(player)" }).getByRole("button", { name: "Remove" }).click();
    await expect.poll(async () => (await asked(gm.page)).at(-1)?.text).toContain("Take player@example.org out of this world?");
    expect((await asked(gm.page)).at(-1).text).not.toContain("token");
    await expect(people.locator("li").filter({ hasText: "(player)" })).toHaveCount(0);
  });

  test("a keeper removes a world", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    // No world tokens, where the server takes none (tests/world-tokens.spec.js
    // has them where it does)
    await expect(gm.page.getByRole("dialog")).toContainText("Members");
    await expect(gm.page.getByRole("dialog").locator(".tokens")).toHaveCount(0);
    await gm.page.getByRole("button", { name: "Remove this world" }).click();
    await expect(gm.page.getByText("Your characters")).toBeVisible();
    await expect(gm.page.getByRole("button", { name: new RegExp(`^${id} \\(`) })).toHaveCount(0);
    expect((await api(gm, "GET", `/worlds/${id}`)).status).toBe(404);
  });

  test("a player who looks after no world cannot remove it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    await expect(player.page.getByRole("button", { name: "Leave this world" })).toBeVisible();
    await expect(player.page.getByRole("button", { name: "Remove this world" })).toHaveCount(0);
    expect((await api(player, "DELETE", `/worlds/${id}`)).status).toBe(403);
  });

  test("a GM who did not make the world cannot remove it, replace its tokens or remove another GM, and is not offered to", async () => {
    const id = await table(gm, "duel_night", [player]);
    // The player is made a GM, as an invitation does
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "gm" });
    expect((await api(player, "POST", `/worlds/${id}/join`, { code: invited.body.code })).status).toBe(200);
    const said = "Only the GM who made this world, or the server's operator, can";
    const removed = await api(player, "DELETE", `/worlds/${id}`);
    expect(removed.status).toBe(403);
    expect(removed.body.error).toBe(`${said} remove it`);
    const replaced = await api(player, "POST", `/worlds/${id}/tokens`);
    expect(replaced.status).toBe(403);
    expect(replaced.body.error).toBe(`${said} replace its tokens`);

    await enter(player, id);
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    const people = player.page.getByRole("dialog");
    await expect(people).toContainText(`${said} remove this world.`);
    await expect(people.getByRole("button", { name: "Remove this world" })).toHaveCount(0);
    await expect(people.getByRole("button", { name: "Leave this world" })).toBeVisible();
    // The first screen offers it to its creator alone
    await firstScreen(player);
    const theirs = player.page.locator(".world-table tr").filter({ hasText: id });
    await expect(theirs.getByRole("button", { name: `Remove ${id}` })).toHaveCount(0);
    await firstScreen(gm);
    await expect(gm.page.locator(".world-table tr").filter({ hasText: id }).getByRole("button", { name: `Remove ${id}` })).toHaveCount(1);
    // The creator still can
    expect((await api(gm, "DELETE", `/worlds/${id}`)).status).toBe(200);
  });

  test("a code which is no good says so", async () => {
    await firstScreen(player);
    await opened(player.page, "Join a world");
    const form = player.page.locator("form").filter({ hasText: "Invitation code" });
    await form.getByLabel("Invitation code").fill("not a code");
    await form.getByRole("button", { name: "Join" }).click();
    // Said in the form, beside the code, as a sentence
    await expect(form.getByRole("alert")).toContainText("ask the GM for another");
    await expect(form.getByRole("alert")).toHaveText(/^[A-Z].*\.$/);
  });

  test("a player brings a library character, and the GM accepts it", async () => {
    const id = await table(gm, "duel_night", [player]);
    const name = worldId("Hero");
    const made = await api(player, "POST", "/characters", {
      system: "duel",
      name,
      attributes: { LIF: { kind: "number", value: "9" }, TITLE: { kind: "string", value: "the Bold" } },
    });
    expect(made.status).toBe(201);

    await enter(player, id);
    const dialog = player.page.getByRole("dialog");
    const seat = dialog.getByRole("listitem").filter({ hasText: "Red" });
    // It asks first, as the character takes the seat's place (the helpers
    // answer it)
    await seat.getByRole("button", { name: `Put ${name} here` }).click();
    await expect.poll(async () => (await asked(player.page)).at(-1)?.text).toBe(`Put ${name} in Red's seat? ${name} plays there in place of Red.`);
    await expect(player.page.locator(".said")).toContainText("The GM will say");

    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const offer = gm.page.locator(".offer");
    await expect(offer).toContainText(name);
    await expect(offer).toContainText("Left out: TITLE");
    // What of Red goes, as the character replaces Red whole (see Bringing a
    // library character into a seat in docs/engine/characters.md)
    await expect(offer).toContainText("What Red learnt goes: Feint");
    await offer.getByRole("button", { name: "Accept" }).click();
    await expect(gm.page.getByRole("dialog").getByRole("listitem").filter({ hasText: name })).toBeVisible();

    await enter(player, id);
    await expect(player.page.getByRole("dialog")).toBeHidden();
    await expect(player.page.locator(".where")).toContainText("Player");
    // A second library character is not offered while one is seated, as
    // the server would refuse it, but says to take the first back
    const second = worldId("Second");
    expect((await api(player, "POST", "/characters", { system: "duel", name: second, attributes: { LIF: { kind: "number", value: "7" } } })).status).toBe(201);
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    const people = player.page.getByRole("dialog");
    await expect(people).toContainText(`${name} is your library character in this world. Take it back to bring another.`);
    await expect(people.getByRole("button", { name: `Put ${second} here` })).toHaveCount(0);
    await player.page.getByRole("button", { name: "Close" }).click();

    await player.page.getByRole("button", { name: "Sheet" }).click();
    await expect(player.page.getByRole("dialog")).toContainText(name);

    await player.page.getByRole("dialog").getByRole("button", { name: "Take back" }).click();
    await expect(player.page.locator(".said")).toContainText(`${name} is back in your library`);
    const read = await api(player, "GET", `/characters/${made.body.id}`);
    expect(read.body.attributes.LIF).toEqual({ kind: "number", value: "9" });
    expect(read.body.attributes.TITLE).toEqual({ kind: "string", value: "the Bold" });
    const seats = await api(player, "GET", `/worlds/${id}/seats`);
    expect(seats.body.find((s) => s.character === "red").taken).toBe(false);
  });

  test("a player makes a character for their own seat, and it is brought into it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    const seat = player.page.getByRole("dialog").getByRole("listitem").filter({ hasText: "Red (you play it)" });
    await seat.getByRole("button", { name: "Make a fighter for Red's seat" }).click();

    const { page } = player;
    const name = worldId("Ash");
    // Until it has a name, it is not "Unnamed"
    await expect(page.locator(".wz-bar h1")).toHaveText("Duel: a new character");
    await page.getByLabel("Name").fill(name);
    await expect(page.locator(".wz-bar h1")).toHaveText(`Duel: ${name}`);
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Trick");
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    await page.getByRole("button", { name: "Finish" }).click();
    // duel_night has a GM, who says whether it comes in
    await expect(page.locator(".said", { hasText: `${name} is in your library, and offered for Red's seat. The GM will say.` })).toBeVisible();
    // Back in the world it was made from, not on the first screen
    await expect(page.locator(".where")).toContainText("Player");
    await expect(page.getByRole("heading", { name: "Your characters" })).toHaveCount(0);
    const offers = await api(gm, "GET", `/worlds/${id}/offers`);
    expect(offers.body.map((o) => o.name)).toContain(name);
  });

  test("copies of one character are told apart in the library and in a seat, and Not checked is readable", async () => {
    const name = worldId("Bramble");
    for (let i = 0; i < 3; i += 1) {
      const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: { LIF: { kind: "number", value: String(7 + i) } } });
      expect(made.status).toBe(201);
    }
    const id = await table(gm, "duel_night", [player]);
    try {
      // On the first screen, each card says when it was made, and Remove asks of the one
      await firstScreen(player);
      const cards = player.page.locator(".shelf .who").filter({ hasText: name });
      await expect(cards).toHaveCount(3);
      const mades = await cards.locator(".made").allTextContents();
      expect(mades).toHaveLength(3);
      for (const card of await cards.all()) {
        await expect(card.locator(".made")).toContainText(/Made \d{4}-\d\d-\d\d \d\d:\d\d:\d\d UTC/);
        // Not checked, with its reason, and not in the faint grey
        const unchecked = card.locator(".checked.unchecked");
        await expect(unchecked).toContainText("Not checked: the game's rules did not make it as it is");
        expect(await contrast(unchecked)).toBeGreaterThanOrEqual(4.5);
        await expect(unchecked).not.toHaveCSS("color", await card.locator(".made").evaluate((n) => getComputedStyle(n).color));
      }
      const removes = await cards.locator(".who-acts button.remove").evaluateAll((list) => list.map((b) => b.getAttribute("aria-label")));
      expect(new Set(removes).size).toBe(3);
      await answerWith(player.page, "no");
      await cards.first().locator(".who-acts button.remove").click();
      await expect.poll(async () => (await asked(player.page)).at(-1)?.text).toMatch(new RegExp(`^Remove ${name} \\(.+\\) for good\\?$`));
      await answerWith(player.page, "yes");

      // In a seat, one button for each copy, each named differently
      await enter(player, id);
      const seat = player.page.getByRole("dialog").getByRole("listitem").filter({ hasText: "Red" });
      const putting = seat.getByRole("button", { name: new RegExp(`^Put ${name}`) });
      await expect(putting).toHaveCount(3);
      const puts = await putting.allTextContents();
      expect(puts).toHaveLength(3);
      expect(new Set(puts).size).toBe(3);
    } finally {
      for (const c of (await api(player, "GET", "/characters")).body.systems.flatMap((s) => s.characters).filter((c) => c.name === name)) {
        await api(player, "DELETE", `/characters/${c.id}`);
      }
    }
  });

  test("a library character's card in a world has no gap between its words and its buttons, beside a taller card", async () => {
    const id = await table(gm, "duel_night", [player]);
    const name = worldId("Placed");
    const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: { LIF: { kind: "number", value: "9" } } });
    expect(made.status).toBe(201);
    expect((await api(player, "POST", `/worlds/${id}/seats/red`, { library: made.body.id })).status).toBe(200);
    await firstScreen(player);
    const card = player.page.locator(".shelf .who").filter({ hasText: name });
    // The world by its scenario, as Your worlds names it, and its id
    await expect(card.locator(".in-world")).toContainText("Offered to ");
    await expect(card.locator(".in-world")).toContainText(id);
    const gap = await card.evaluate((n) => {
      const what = n.querySelector(".who-what").getBoundingClientRect();
      const acts = n.querySelector(".who-acts").getBoundingClientRect();
      return acts.top - what.bottom;
    });
    expect(gap).toBeLessThan(24);
  });

  test("a stranger cannot open a world", async () => {
    const id = await table(gm, "duel_night");
    const opened = await api(player, "GET", `/worlds/${id}`);
    expect(opened.status).toBe(403);
  });

  test("a GM has no character to choose, and a player must", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await expect(gm.page.getByRole("dialog").getByRole("button", { name: "Play" })).toHaveCount(0);
    await gm.page.getByRole("button", { name: "Close" }).click();

    await enter(player, id);
    await expect(player.page.getByRole("dialog")).toContainText("Red (free to play)");
  });

  test("a seat in People says what its character is, and its buttons are on a line of their own", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(player, id);
    const seat = player.page.getByRole("dialog").locator("li.seat-line").filter({ hasText: "Red (free to play)" });
    await expect(seat.locator(".seat-about")).toHaveText("Level 1 duellist");
    // The words come from the game's sheet, as the API gives them
    const seats = await api(player, "GET", `/worlds/${id}/seats`);
    expect(seats.body.find((s) => s.character === "red").summary).toBe("Level 1 duellist");
    // The description is above the buttons, not beside them
    const [about, buttons] = await Promise.all([seat.locator(".seat-about").boundingBox(), seat.locator(".seat-buttons").boundingBox()]);
    expect(buttons.y).toBeGreaterThanOrEqual(about.y + about.height - 1);
  });

  test("a player sees only their own character, and keeps it after a reload", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Blue");
    await player.page.getByRole("button", { name: "Sheet" }).click();
    await expect(player.page.getByRole("dialog")).toContainText("Dear diary");
    await expect(player.page.getByRole("dialog")).toContainText("Blue");
    await player.page.getByRole("button", { name: "Close" }).click();
    await enter(player, id);
    await expect(player.page.getByRole("button", { name: /Jab/ })).toBeVisible();
  });

  // From the first screen, without opening it, as a world this version
  // cannot open can be removed too (see The first screen in docs/page/playing.md)
  test("a GM removes a world from the first screen, and a player is not offered to", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(gm);
    const row = gm.page.locator(".world-table tr").filter({ hasText: id });
    await expect(row).toHaveCount(1);
    // The helper answers yes to "Remove ... for good?"
    await row.getByRole("button", { name: `Remove ${id}` }).click();
    await expect(row).toHaveCount(0);
    await expect(gm.page.getByText(`${id} is removed.`)).toBeVisible();
    expect((await api(gm, "GET", "/me")).body.worlds.map((w) => w.id)).not.toContain(id);

    const other = await table(gm, "duel_night", [player]);
    await firstScreen(player);
    const theirs = player.page.locator(".world-table tr").filter({ hasText: other });
    await expect(theirs).toHaveCount(1);
    await expect(theirs.getByRole("button", { name: `Remove ${other}` })).toHaveCount(0);
  });

  test("a world is downloaded from People, and imported as a new world which its importer runs", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: "People", exact: true }).click();
    await expect(player.page.getByRole("dialog")).toContainText("People");
    await expect(player.page.getByRole("button", { name: "Download this world" })).toHaveCount(0);
    await player.page.getByRole("button", { name: "Close" }).click();

    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const downloading = gm.page.waitForEvent("download");
    await gm.page.getByRole("button", { name: "Download this world" }).click();
    const downloaded = await downloading;
    expect(downloaded.suggestedFilename()).toBe(`${id}.charm`);
    const archive = await downloaded.path();
    // Said, as a browser may save it with no sign; and what takes the world
    // away looks it, apart from Download
    await expect(gm.page.locator(".said", { hasText: `Downloaded ${id}.charm` })).toBeAttached();
    await expect(gm.page.getByRole("button", { name: "Remove this world" })).toHaveClass(/\bremove\b/);
    await expect(gm.page.getByRole("button", { name: "Download this world" })).not.toHaveClass(/\bremove\b/);
    await gm.page.getByRole("button", { name: "Close" }).click();

    await firstScreen(gm);
    await opened(gm.page, "Import…");
    const importing = gm.page.locator("form.import-archive");
    await importing.getByLabel("Archive").setInputFiles(archive);
    await expect(importing.locator(".import-what")).toContainText(", a world");
    // Its id is the first free, and what stays behind is said
    await expect(importing.getByLabel("World id")).toHaveValue(`${id}-2`);
    await expect(importing).toContainText("tokens, members and invitations stay behind");
    // Who played which seat, for the GM to invite them again, before and after
    await expect(importing.locator(".import-seats li")).toHaveCount(1);
    await expect(importing.locator(".import-seats li")).toContainText("Red:");
    await importing.getByRole("button", { name: "As a new world, which you run" }).click();
    await expect(importing).toContainText(`Imported as a new world, ${id}-2, which you run`);
    await expect(importing.locator(".import-seats li")).toContainText("Red:");
    await importing.getByRole("button", { name: `Open ${id}-2` }).click();
    // Imported beside the world it came from, it takes the next free number
    await expect(gm.page.getByRole("heading", { name: `Charming · ${id} (2)`, exact: true })).toBeVisible();
    await expect(gm.page.locator(".where")).toContainText("GM");
    // Its player's seat is free again, and they are not in it
    expect((await api(player, "GET", "/me")).body.worlds.map((w) => w.id)).not.toContain(`${id}-2`);
  });

  test("a member can be taken out, and is told", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await gm.page.getByRole("listitem").filter({ hasText: "player@example.org" })
      .getByRole("button", { name: "Remove" }).click();
    await expect(gm.page.getByRole("dialog")).not.toContainText("player@example.org");
    await gm.page.getByRole("button", { name: "Close" }).click();

    // Their next move finds out, and puts them back at the first screen.
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(player.page.getByText("Your characters")).toBeVisible();
    await expect(player.page.getByRole("button", { name: new RegExp(`^${id} \\(`) })).toHaveCount(0);
  });
});
