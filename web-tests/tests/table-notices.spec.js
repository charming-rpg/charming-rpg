const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, passOn, play, settled, signedIn, table } = require("./helpers");

// What a player is told of what happened meanwhile, and where a phone shows
// its prompt and result (see Playing in docs/page/playing.md).
test.describe("what happened meanwhile, and prompts on a phone", () => {
  let gm, player, phone;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
    phone = await signedIn(browser, "player", { viewport: { width: 390, height: 844 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
    expect(phone.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
    await phone.context.close();
  });

  /** The GM acts as a fighter, and the player's page is told. */
  const gmActs = (id, who, action, inputs = {}) =>
    api(gm, "POST", `/worlds/${id}/actions`, { action, inputs }, { "Charming-Character": who });

  test("a change made by another is said in the Log's words, what concerns the player first", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    const done = await gmActs(id, "blue", "jab");
    expect(done.body).toMatchObject({ kind: "accepted" });
    const said = player.page.locator("body > [role=status]");
    await expect(said).toContainText(/^Meanwhile: Blue /);
    await expect(said).not.toContainText("an action");
    // Said where the player sees it, as text
    await expect(player.page.locator("#app .said")).toContainText(/^Meanwhile: Blue /);
  });

  test("a player is told what the Log says of the GM's edit of their fighter's value", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    const edited = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: red, attribute: "LIF", value: { kind: "number", value: "2" } });
    expect(edited.status).toBe(200);
    // An edit has no word of its own: the Log's line, of a value the game logs, is what says it
    const said = player.page.locator("#app .said");
    await expect(said).toContainText(/^Meanwhile: The GM set Red's life from 5 to 2/);
    // The GM, who made it, is not told it as news
    await expect(gm.page.locator(".notices .said:not(:empty)")).toHaveCount(0);
  });

  test("a line the same as the one before is said once, with how many times, and the Log keeps each", async () => {
    // What the card says of steps taken one after another (batch 52: "Nettle Whitlow moves. Nettle Whitlow moves. Nettle Whitlow moves.")
    const said = await player.page.evaluate(async () => {
      const { sameInARun, sentenceOf } = await import("/listen.js");
      const lines = ["Nettle Whitlow moves.", "Nettle Whitlow moves.", "Nettle Whitlow moves.", "Blue jabs!", "Nettle Whitlow moves.", "Red is hurt"];
      const runs = sameInARun(lines);
      return { runs: runs.map(sentenceOf), counted: runs.reduce((n, r) => n + r.times, 0) };
    });
    expect(said.runs).toEqual(["Nettle Whitlow moves (3 times).", "Blue jabs!", "Nettle Whitlow moves.", "Red is hurt."]);
    expect(said.counted, "each line of the Log is counted").toBe(6);
  });

  test("what a notice decided is said before how it was worked out, and a friend's line before the rest", async () => {
    const said = await player.page.evaluate(async () => {
      const { decidedFirst, pickRuns, isMechanical } = await import("/listen.js");
      const own = [
        "Nettle Whitlow casts Magic Missile.",
        "Nettle Whitlow rolls 1d6: 6.",
        "Nettle Whitlow's WIL went from 2 to 0.",
        "Nettle Whitlow is insensible: WIL is zero.",
      ].map((line) => ({ line, times: 1 }));
      const save = ["Bramble Hale rolls 1d20: 10.", "Bramble Hale is asked for a STR save.", "Bramble Hale makes a STR save: it holds."];
      const others = ["Gnawgang rat 2 hits Tuck Pennywhistle.", "Bramble Hale is down: incapacitated.", "Gnawgang rat 3 bites."].map((line) => ({ line, times: 1 }));
      const friends = ["Bramble Hale"];
      const tier = (r) => (isMechanical(r.line) ? 2 : 0) + (friends.some((f) => r.line.includes(f)) ? 0 : 1);
      return {
        own: pickRuns(own, 3, false).map((r) => r.line),
        save: decidedFirst(save),
        friend: pickRuns(others, 1, false, tier).map((r) => r.line),
      };
    });
    // The status is not the line cut, for the dice before it
    expect(said.own).toEqual(["Nettle Whitlow casts Magic Missile.", "Nettle Whitlow rolls 1d6: 6.", "Nettle Whitlow is insensible: WIL is zero."]);
    expect(said.save[0]).toBe("Bramble Hale makes a STR save: it holds.");
    expect(said.friend).toEqual(["Bramble Hale is down: incapacitated."]);
  });

  test("the GM's screen says what a player did, not only that something was done", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await player.page.getByRole("button", { name: /Jab/ }).click();
    const said = gm.page.locator(".notices .said");
    await expect(said).toContainText(/^Meanwhile: Red /);
    await expect(said).not.toContainText("an action");
  });

  test("an event is said once on the GM's screen: the message holds it, then To hand's line", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await player.page.getByRole("button", { name: /Jab/ }).click();
    const said = gm.page.locator(".notices .said");
    await expect(said).toContainText(/^Meanwhile: Red /);
    const log = (await api(gm, "GET", `/worlds/${id}/log`)).body.lines;
    const last = log.at(-1);
    // Said by the message, so not again by the strip
    const count = () => gm.page.locator("#app").evaluate((app, line) => app.textContent.split(line).length - 1, last);
    await expect(gm.page.locator(".to-hand-last")).toHaveCount(0);
    expect(await count()).toBe(1);
    // Put away, the strip has it, still once. Its name starts with what it
    // says, so saying "Dismiss" finds it
    await expect(gm.page.getByRole("button", { name: /^Dismiss/ })).toBeVisible();
    await gm.page.getByRole("button", { name: "Put the message away" }).click();
    await expect(gm.page.locator(".to-hand-last")).toHaveText(last);
    expect(await count()).toBe(1);
    // The party's cards say who plays each
    await gmTab(gm, "Party");
    const cards = gm.page.getByRole("region", { name: "The party" }).locator(".party-cards > li");
    await expect(cards.filter({ hasText: "Red" }).locator(".party-card-player")).toHaveText(/^Played by /);
    await expect(cards.filter({ hasText: "Blue" }).locator(".party-card-player")).toHaveText("Free to play");
  });

  test("the map's top does not move as a creature is chosen and let go, or a notice comes", async () => {
    const id = await table(gm, "duel_square", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Map");
    const ground = gm.page.locator(".map-ground");
    await expect(ground).toBeVisible();
    const top = async () => {
      // After what is drawn has settled
      await settled(gm.page);
      return Math.round((await ground.boundingBox()).y);
    };
    const first = await top();
    await gm.page.locator('.token[data-name="Red"]').click();
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Red");
    expect(await top()).toBe(first);
    // A reminder of its own, and a line of the Log, as the GM's hand does it
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.chosen = null;
      render();
    });
    await expect(gm.page.locator(".to-hand-chosen")).toHaveCount(0);
    expect(await top()).toBe(first);
    // What a player did, said, and another said after it
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(gm.page.locator(".notices .said")).toContainText(/^Meanwhile: Red /);
    expect(await top()).toBe(first);
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.message = { text: "A long message. ".repeat(40), error: false };
      render();
    });
    await expect(gm.page.locator(".notices .said")).toContainText("A long message.");
    expect(await top()).toBe(first);
    // The card is above To hand, and never covers its buttons
    await gm.page.locator('.token[data-name="Red"]').click();
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Red");
    await settled(gm.page);
    const card = await gm.page.locator(".notices").boundingBox();
    const toHand = await gm.page.locator(".to-hand").boundingBox();
    const apart = card.y + card.height <= toHand.y + 1 || toHand.y + toHand.height <= card.y + 1
      || card.x + card.width <= toHand.x + 1 || toHand.x + toHand.width <= card.x + 1;
    expect(apart).toBe(true);
  });

  test("a player's own result stays through what comes meanwhile, and 'an action' alone is not said", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      const { page } = watcher;
      await page.getByRole("button", { name: /Jab/ }).click();
      const said = page.locator("#app .said");
      await expect(said).toContainText(/^Red /);
      const own = (await said.textContent()).trim();
      // Another's actions, one after another: the result stays before them
      await gmActs(id, "blue", "jab");
      await expect(said).toContainText(/Meanwhile: Blue /);
      await gmActs(id, "blue", "jab");
      await expect.poll(async () => (await said.textContent()).startsWith(own.split("Meanwhile")[0].trim())).toBe(true);
      expect(await said.textContent()).toContain("Meanwhile: ");
      // Put away, it is gone, and what then comes says what was done or nothing
      await page.getByRole("button", { name: "Put the message away" }).click();
      await expect(said).toHaveText("");
      await page.route(/\/log\?after=/, (route) => route.fulfill({ json: { last_entry: 99, lines: [] } }));
      await gmActs(id, "blue", "jab");
      await page.waitForTimeout(800);
      // Other kinds of change are still said by their kind
      await expect(said).not.toContainText("an action");
      await expect(said).not.toContainText("Blue");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("time asked for by another is not said to a player, and an answer to their own is", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      // Only the kinds of change are said, not the Log's lines
      await watcher.page.route(/\/log\?after=/, (route) => route.fulfill({ json: { last_entry: 99, lines: [] } }));
      const said = watcher.page.locator("#app .said");
      // Blue asks for time, and the GM answers: none of it is Red's
      await gmActs(id, "blue", "jab");
      await expect(watcher.page.getByText(/Waiting for the GM/).first()).toBeVisible();
      await expect(said).not.toContainText("request for time");
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      await expect(watcher.page.getByText(/Waiting for the GM/)).toHaveCount(0);
      await expect(said).not.toContainText("request for time");
      // Red's own request is Red's to hear the answer to
      await watcher.page.getByRole("button", { name: /Jab/ }).click();
      await expect(watcher.page.getByText(/Waiting for the GM/).first()).toBeVisible();
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      await expect(said).toContainText("an answer to a request for time");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("time another asked for, which a player's own action added to, is theirs to hear the answer to", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      await watcher.page.route(/\/log\?after=/, (route) => route.fulfill({ json: { last_entry: 99, lines: [] } }));
      const said = watcher.page.locator("#app .said");
      // Blue asks, and Red's action adds to the same request: one round
      // either way, so the request's words do not change
      await gmActs(id, "blue", "jab");
      await expect(watcher.page.getByText(/Waiting for the GM/).first()).toBeVisible();
      await watcher.page.getByRole("button", { name: /Jab/ }).click();
      // The request now names both, Red's own among them
      await expect
        .poll(() => watcher.page.evaluate(() => window.charming.session.summary.time_request?.asked_by))
        .toEqual(["Blue", "Red"]);
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      await expect(said).toContainText("an answer to a request for time");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("a player's request the GM holds is still theirs, and its approval is said to them", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      const said = watcher.page.locator("#app .said");
      await watcher.page.route(/\/log\?after=/, (route) => route.fulfill({ json: { last_entry: 99, lines: [] } }));
      // Red asks for time, and the GM holds it: an answer, but it still waits
      await watcher.page.getByRole("button", { name: /Jab/ }).click();
      await expect(watcher.page.getByText(/Waiting for the GM/).first()).toBeVisible();
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "hold" });
      await expect(watcher.page.getByText(/The GM is holding time/).first()).toBeVisible();
      // Something else is said meanwhile, so the approval's words are new
      await watcher.page.unroute(/\/log\?after=/);
      await watcher.page.route(/\/log\?after=/, (route) => route.fulfill({ json: { last_entry: 199, lines: ["Blue circles."] } }));
      await gmActs(id, "blue", "jab");
      await expect(said).toContainText("Blue circles.");
      await watcher.page.unroute(/\/log\?after=/);
      await watcher.page.route(/\/log\?after=/, (route) => route.fulfill({ json: { last_entry: 299, lines: [] } }));
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      await expect(watcher.page.getByText(/The GM is holding time/)).toHaveCount(0);
      await expect(said).toContainText("an answer to a request for time");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("whose turn it is does not stay in a player's own result once the turn has passed", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      // The Log, as the player's panel shows it after the action, ends with
      // the turn passing on
      await watcher.page.route(/\/views\/play/, async (route) => {
        const response = await passOn(route);
        const json = await response.json();
        const log = json.panels?.find((c) => c.kind === "log");
        if (log) {
          log.lines = [...(log.lines ?? []), "Red jabs.", "Blue's turn."];
        }
        await route.fulfill({ response, json });
      });
      await watcher.page.getByRole("button", { name: /Jab/ }).click();
      const said = watcher.page.locator("#app .said");
      await expect(said).toContainText("Red jabs.");
      await expect(said).not.toContainText("turn.");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("a few lines are said, the player's own character's first, then how many more", async ({ browser }) => {
    // Its own model, so the page's request for the Log can be answered
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      await watcher.page.route(/\/log\?after=/, (route) =>
        route.fulfill({
          json: { last_entry: 99, lines: ["Blue circles.", "Blue feints.", "Red is struck.", "Blue lunges.", "Blue shouts.", "Blue laughs."] },
        }));
      await gmActs(id, "blue", "jab");
      await expect(watcher.page.locator("#app .said")).toHaveText(
        "Meanwhile: Red is struck. Blue circles. Blue feints. 3 more in the Log.",
      );
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("what comes while a message of what happened meanwhile is shown adds to it, and takes nothing away", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      // Each reading of the Log, from where: a second notice while the first
      // is still shown reads from where the first did, so what the first told
      // is not lost to it: Ovin's second attack, and then "Brannoc's turn",
      // on 2026-12-13
      const froms = [];
      await watcher.page.route(/\/log\?after=/, async (route) => {
        froms.push(new URL(route.request().url()).searchParams.get("after"));
        await route.continue();
      });
      await gmActs(id, "blue", "jab");
      const said = watcher.page.locator("#app .said");
      await expect(said).toContainText("Blue jab!");
      await gmActs(id, "blue", "jab");
      await expect.poll(() => froms.length).toBeGreaterThanOrEqual(2);
      expect(new Set(froms).size).toBe(1);
      // The newest of what both brought is said, and the rest counted
      const log = (await api(gm, "GET", `/worlds/${id}/log`)).body.lines;
      await expect(said).toContainText(log.at(-1));
      await expect(said).toContainText("1 more in the Log.");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("a fight beginning, and its end, are said to a player, not only shown by the turn bar", async ({ browser }) => {
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      await enter(gm, id);
      const said = watcher.page.locator("#app .said");
      const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
      expect(started.status).toBe(200);
      await expect(said).toContainText("The encounter begins.");
      // The player puts it away, and the end is said when it comes
      await watcher.page.getByRole("button", { name: "Put the message away" }).click();
      await expect(said).toHaveText("");
      const ended = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: false });
      expect(ended.status).toBe(200);
      await expect(said).toContainText("The encounter ends.");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("time passing is said with how much, in the game's units", async ({ browser }) => {
    // Another window of the GM, which hears what the first does
    const watcher = await signedIn(browser, "gm", { model: "window" });
    try {
      const id = await table(gm, "duel_night", []);
      await enter(watcher, id);
      await expect(watcher.page.locator(".gm-tabs")).toBeVisible();
      const passed = await api(gm, "POST", `/worlds/${id}/time`, { kind: "advance", amount: 3 });
      expect(passed.status).toBe(200);
      const said = watcher.page.locator(".notices .said");
      await expect(said).toContainText("3 rounds passed");
      await expect(said).not.toContainText("time passed");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  /** Red's own dice on, for a throw which stops for its faces. */
  const ownDice = async (id) => {
    const set = await api(gm, "PUT", `/worlds/${id}/seats/red/own-dice`, { on: true });
    expect(set.body).toMatchObject({ kind: "accepted" });
  };

  test("a roll's prompt says what it is for, and starts with empty boxes", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await ownDice(id);
    const { page } = player;
    const swing = async (face) => {
      await page.getByRole("button", { name: /Swing/ }).click();
      await expect(page.locator(".waits .roll-for")).toHaveText("For: Swing");
      await expect(page.getByText("Waiting for you: Roll 1d20 for swing")).toBeVisible();
      if (face) {
        await page.getByLabel("1st d20").fill(face);
        await page.getByRole("button", { name: "Enter" }).click();
      }
    };
    await swing("15");
    await expect(page.locator(".log")).toContainText("Red swings: 15");
    await swing(null);
    // Not the last throw, which a quick Enter would send again
    await expect(page.getByLabel("1st d20")).toHaveValue("");
  });

  // A reading for a notice, begun before the action and ended after it, is
  // of the world before it: it once took away what the roll is for, which
  // a busy machine made happen now and then
  test("a roll's prompt keeps what it is for when a reading begun before the action ends after it", async ({ browser }) => {
    // Its own model, so the page's own requests can be held back
    const watcher = await signedIn(browser, "player", { model: "window" });
    try {
      const id = await table(gm, "duel_night", [watcher]);
      await play(watcher, id, "Red");
      const { page } = watcher;
      // The summary read for own dice's notice, as it was then, held back
      let read = null;
      let release;
      const released = new Promise((done) => { release = done; });
      await page.route(new RegExp(`/api/v1/worlds/${id}$`), async (route) => {
        if (read || route.request().method() !== "GET") {
          return route.continue();
        }
        read = await passOn(route);
        await released;
        await route.fulfill({ response: read });
      });
      await ownDice(id);
      await expect.poll(() => read !== null).toBe(true);
      // The action is answered once that reading has ended, which it does
      // with the player's actions
      await page.route(`**/api/v1/worlds/${id}/actions`, async (route) => {
        if (route.request().method() !== "POST") {
          return route.continue();
        }
        const answer = await passOn(route);
        const ended = page.waitForResponse((r) =>
          r.request().method() === "GET" && new URL(r.url()).pathname.endsWith(`/worlds/${id}/actions`));
        release();
        await ended;
        await page.waitForTimeout(100);
        await route.fulfill({ response: answer });
      });
      await page.getByRole("button", { name: /Swing/ }).click();
      await expect(page.getByText("Waiting for you: Roll 1d20 for swing")).toBeVisible();
      await expect(page.locator(".waits .roll-for")).toHaveText("For: Swing");
      expect(watcher.problems).toEqual([]);
    } finally {
      await watcher.context.close();
    }
  });

  test("answering an ask with own dice leaves one prompt, for what was asked", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const red = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Red").id;
    const asked = await api(gm, "POST", `/worlds/${id}/asks`, {
      ask: "nerve",
      on: [red],
      values: { what: { kind: "string", value: "the ghost" }, dc: { kind: "number", value: "12" } },
      secret: false,
    });
    expect(asked.status).toBe(200);
    const { page } = player;
    await page.getByRole("button", { name: "I'll roll" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
    const waits = page.locator(".waits");
    await expect(waits.getByText("Waiting for you: Roll 1d20 for nerve")).toBeVisible();
    await expect(waits.getByText("For: Hold your nerve against the ghost")).toBeVisible();
    // The ask is answered: not offered again beside the throw
    await expect(waits.getByRole("button", { name: "Roll for me" })).toHaveCount(1);
    await expect(waits.getByRole("button", { name: "I'll roll" })).toHaveCount(0);
    await expect(waits.getByText("Asked:")).toHaveCount(0);
  });

  test("another player's waiting roll shows no Roll for me, only to its roller and the GM", async ({ browser }) => {
    const other = await signedIn(browser, "player2");
    try {
      const id = await table(gm, "duel_night", [player, other]);
      await play(player, id, "Red");
      await play(other, id, "Blue");
      const red = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Red").id;
      const asked = await api(gm, "POST", `/worlds/${id}/asks`, {
        ask: "nerve",
        on: [red],
        values: { what: { kind: "string", value: "the ghost" }, dc: { kind: "number", value: "12" } },
        secret: false,
      });
      expect(asked.status).toBe(200);
      await player.page.getByRole("button", { name: "I'll roll" }).click();
      await player.page.getByRole("dialog").getByRole("button", { name: "Grit" }).click();
      await expect(player.page.locator(".waits").getByRole("button", { name: "Roll for me" })).toHaveCount(1);
      // Blue is told whose roll waits, and cannot roll it
      const waits = other.page.locator(".waits");
      await expect(waits.getByText(/^Waiting for Red's player(, [^:]+)?: Roll 1d20 for nerve/)).toBeVisible();
      await expect(waits.getByRole("button", { name: /^Roll for/ })).toHaveCount(0);
      expect(other.problems).toEqual([]);
    } finally {
      await other.context.close();
    }
  });

  test.describe("on a phone", () => {
    /** Scrolls to an action, well down the page, and taps it. */
    async function tapLast(page, name) {
      // A short screen, so the list is longer than it, as on a long list
      await page.setViewportSize({ width: 390, height: 360 });
      const button = page.locator(".actions").getByRole("button", { name });
      await expect(button).toBeVisible();
      await button.evaluate((b) => b.scrollIntoView({ block: "end" }));
      await button.click();
    }

    test("a player's result comes to where they tapped, held at the foot of the screen", async () => {
      const id = await table(gm, "duel_night", [phone]);
      await play(phone, id, "Red");
      const { page } = phone;
      await tapLast(page, /Jab/);
      const said = page.locator("#app .notices .said");
      await expect(said).toContainText("Red");
      await expect(said).toBeInViewport();
      // Held at the foot, so the map and list do not move under a thumb
      const bar = await page.locator(".notices").evaluate((n) => ({
        position: getComputedStyle(n).position,
        bottom: n.getBoundingClientRect().bottom,
        height: window.innerHeight,
      }));
      expect(bar.position).toBe("fixed");
      expect(Math.round(bar.bottom)).toBe(bar.height);
    });

    test("a roll's prompt comes to where they tapped", async () => {
      const id = await table(gm, "duel_night", [phone]);
      await play(phone, id, "Red");
      await ownDice(id);
      const { page } = phone;
      await tapLast(page, /Swing/);
      await expect(page.getByText("Waiting for you: Roll 1d20 for swing")).toBeInViewport();
      await expect(page.getByLabel("1st d20")).toBeInViewport();
      await expect(page.getByRole("button", { name: "Enter" })).toBeInViewport();
      expect(await page.locator(".notices").evaluate((n) => getComputedStyle(n).position)).toBe("fixed");
    });
  });
});
