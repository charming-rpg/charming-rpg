const { expect, test } = require("@playwright/test");
const { answerWith, api, asked, enter, gmTab, passOn, play, signedIn, table } = require("./helpers");

// More than a hundred rounds at once is asked about, and more than ten
// thousand is not passed (see Time passing in docs/engine/time.md).
test.describe("the GM passing a lot of time", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("says no time has passed at first, takes a number with its unit, and refuses another", async () => {
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    const now = async () => (await api(gm, "GET", `/worlds/${id}/time`)).body.time.now;
    const before = await now();
    // Not "0 rounds" in the first round
    if (before === 0) {
      await expect(gm.page.locator(".bar .where")).toContainText("no time passed");
      await expect(gm.page.locator(".bar .where")).not.toContainText("0 rounds");
    }
    const pass = async (text) => {
      await gmTab(gm, "Time");
      await gm.page.getByLabel("Units of time to pass").fill(text);
      await gm.page.getByRole("button", { name: "Pass time" }).click();
    };
    // A unit the game has not is refused in words beside the field, which
    // keeps what was typed, and nothing passes
    await pass("1 fortnight");
    await expect(gm.page.locator(".advance-refused")).toContainText('"fortnight" is not a unit of time here');
    await expect(gm.page.locator(".advance-refused")).toContainText("rounds, minutes or hours");
    await expect(gm.page.getByLabel("Units of time to pass")).toHaveValue("1 fortnight");
    expect(await now()).toBe(before);
    // A unit alone, with no number, is refused too, never silently
    await pass("watch");
    await expect(gm.page.locator(".advance-refused")).toContainText('"watch" is not a unit of time here');
    expect(await now()).toBe(before);
    // The game's larger units are taken: a minute is 10 rounds
    await pass("1 minute");
    await expect.poll(now).toBe(before + 10);
    await pass("minute and 2 rounds");
    await expect.poll(now).toBe(before + 22);
    await pass("2 minutes, 3 rounds");
    await expect.poll(now).toBe(before + 45);
    await expect(gm.page.locator(".advance-refused")).toHaveCount(0);
    // The game's own unit is taken, as is a bare number
    await pass("2 rounds");
    await expect.poll(now).toBe(before + 47);
    await pass("1");
    await expect.poll(now).toBe(before + 48);
    expect(gm.problems).toEqual([]);
  });

  test("asks before passing 150 rounds, and refuses 10001 even when sure", async () => {
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    const now = async () => (await api(gm, "GET", `/worlds/${id}/time`)).body.time.now;
    const pass = async (amount) => {
      await gmTab(gm, "Time");
      await gm.page.getByLabel("Units of time to pass").fill(String(amount));
      await gm.page.getByRole("button", { name: "Pass time" }).click();
    };
    const before = await now();

    // Not sure: the page asks, saying how much, and nothing passes
    await answerWith(gm.page, "no");
    await pass(150);
    await expect.poll(async () => (await asked(gm.page)).map((a) => a.text).join("")).toContain("15 minutes would pass, which is more than the 10 minutes");
    const [question] = await asked(gm.page);
    expect(question.text).toContain("Are you sure?");
    expect([question.yes, question.no]).toEqual(["Pass the time", "Not yet"]);
    expect(await now()).toBe(before);

    // Sure: it passes
    await answerWith(gm.page, "yes");
    await pass(150);
    await expect.poll(now).toBe(before + 150);

    // Too much is refused, even when sure, and the GM is told why
    await pass(10001);
    await expect(gm.page.locator("#app").getByText("at most 16 hours and 40 minutes")).toBeVisible();
    expect(await now()).toBe(before + 150);
    expect(gm.problems).toEqual([]);
  });
});

test.describe("the header's age of the world", () => {
  test("says hours without the rounds of a fight long over", async ({ browser }) => {
    const gm = await signedIn(browser, "gm");
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    const now = async () => (await api(gm, "GET", `/worlds/${id}/time`)).body.time.now;
    const pass = async (amount) => {
      await gmTab(gm, "Time");
      await gm.page.getByLabel("Units of time to pass").fill(String(amount));
      await gm.page.getByRole("button", { name: "Pass time" }).click();
    };
    await answerWith(gm.page, "yes");
    const before = await now();
    await pass(3);
    await expect.poll(now).toBe(before + 3);
    await expect(gm.page.locator(".bar .where")).toContainText("3 rounds");
    // An hour and a bit more: the header gives the hour, and not the rounds
    await pass(600 + 3);
    await expect.poll(now).toBe(before + 606);
    await expect(gm.page.locator(".bar .where")).toContainText("1 hour");
    await expect(gm.page.locator(".bar .where")).not.toContainText("rounds");
    // Pointing at it gives the exact age, every unit, with the tick for the GM,
    // and the same words for a screen reader
    const where = gm.page.locator(".bar .where");
    await expect(where).toHaveAttribute("title", /^Exactly 1 hour and 6 rounds have passed\. Tick /);
    await expect(where).toHaveAttribute("aria-label", /Exactly 1 hour and 6 rounds have passed/);
    await pass(40);
    await expect.poll(now).toBe(before + 646);
    await expect(where).toHaveAttribute("title", /Exactly 1 hour, 4 minutes and 6 rounds have passed/);
    await expect(where).not.toContainText("rounds");
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });
});

// A request the GM holds stays in sight, held, for the GM to approve later,
// and the player who asked is told it is held (see The GM's answer in PAGE.md).
test.describe("a request for time the GM holds", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("waits, held, and is approved later", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    const now = async () => (await api(gm, "GET", `/worlds/${id}/time`)).body.time.now;
    const before = await now();
    // A Jab takes a round, which outside an encounter is asked of the GM
    await player.page.locator(".actions").getByRole("button", { name: /Jab/ }).click();
    await expect(player.page.locator("#app")).toContainText("Waiting for the GM:");
    // The player whose action it is told it is done, and the GM is asked to move time on
    await expect(player.page.locator("#app")).toContainText("Your action is done; the GM is asked to move time on.");
    await expect(gm.page.locator("#app")).toContainText("Waiting for the GM:");
    await expect(gm.page.locator("#app")).not.toContainText("Your action is done");

    await gm.page.getByRole("button", { name: "Hold", exact: true }).first().click();
    // The GM still sees it, as held, with Approve and no Hold; the player is told
    await expect(gm.page.locator("#app")).toContainText("Held:");
    await expect(gm.page.getByRole("button", { name: "Approve", exact: true }).first()).toBeVisible();
    await expect(gm.page.getByRole("button", { name: "Hold", exact: true })).toHaveCount(0);
    await expect(player.page.locator("#app")).toContainText("The GM is holding time");
    expect(await now()).toBe(before);

    await gm.page.getByRole("button", { name: "Approve", exact: true }).first().click();
    await expect.poll(now).toBeGreaterThan(before);
    await expect(gm.page.locator("#app")).not.toContainText("Held:");
    await expect(player.page.locator("#app")).not.toContainText("The GM is holding time");
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });
});

// More than 100 units pass a part at a time: the GM is answered as it
// begins, and the banner says how far it has got to everyone until it has
// passed (see Time passing in docs/engine/time.md).
test.describe("a long stretch of time passing in parts", () => {
  test("is answered as it begins, and the banner says how far it has got", async ({ browser }) => {
    const gm = await signedIn(browser, "gm");
    // Its own model, so the page's reading of the world can be changed
    const player = await signedIn(browser, "player", { model: "window" });
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    const now = async () => (await api(gm, "GET", `/worlds/${id}/time`)).body.time.now;
    const before = await now();

    // Over the API, the answer is `passing`, and the time passes
    const passed = await api(gm, "POST", `/worlds/${id}/time`, { kind: "advance", amount: 150, confirm: true });
    expect(passed.body).toMatchObject({ kind: "passing", amount: 150, text: "15 minutes" });
    await expect.poll(now).toBe(before + 150);

    // On the page, passing it is no problem
    await answerWith(gm.page, "yes");
    await gmTab(gm, "Time");
    await gm.page.getByLabel("Units of time to pass").fill("150");
    await gm.page.getByRole("button", { name: "Pass time" }).click();
    await expect.poll(now).toBe(before + 300);

    // While it passes, the player's banner says how far it has got, from
    // the summary, until it has passed
    const passing = { amount: 4800, passed: 1200, text: "2 hours of 8 hours" };
    const summary = new RegExp(`/api/v1/worlds/${id}$`);
    await player.page.route(summary, async (route) => {
      if (route.request().method() !== "GET") {
        return route.continue();
      }
      // Read whole, not as unchanged since the page last read it
      const headers = { ...route.request().headers() };
      delete headers["if-none-match"];
      const read = await passOn(route, { headers });
      const kept = { ...read.headers() };
      delete kept["content-length"];
      delete kept["etag"];
      await route.fulfill({ status: read.status(), headers: kept, json: { ...(await read.json()), passing } });
    });
    expect((await api(gm, "POST", `/worlds/${id}/time`, { kind: "advance", amount: 1 })).body.kind).toBe("accepted");
    await expect(player.page.locator("#app")).toContainText("Time is passing: 2 hours of 8 hours.");
    await player.page.unroute(summary);
    expect((await api(gm, "POST", `/worlds/${id}/time`, { kind: "advance", amount: 1 })).body.kind).toBe("accepted");
    await expect(player.page.locator("#app")).not.toContainText("Time is passing");
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
    await gm.context.close();
    await player.context.close();
  });
});
