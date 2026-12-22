// Kinetic Campus on the page: the real game from `content/`, played as a
// person would, as nothing else plays it here (see Decks and making entities in docs/engine/decks.md).
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, play, signedIn, table } = require("./helpers");

test.describe("Kinetic Campus", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1400, height: 900 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const shot = (who, name) =>
    who.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/kinetic-${name}.png` });

  const action = ({ page }, name) => page.getByRole("button", { name });

  const tokenOn = ({ page }, name) => page.locator(`.token[data-name="${name}"]`);

  async function middle(locator) {
    const box = await locator.boundingBox();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }

  test("two rivals see their own hands and not each other's", async ({ browser }) => {
    const rival = await signedIn(browser, "admin");
    const id = await table(gm, "campus_rivals", [player, rival], "kinetic_campus");
    await play(player, id, "Ren");
    await play(rival, id, "Sam");
    // Turns start with the first action, so asking finds out whose it is.
    await action(player, /Draw obstacles and Traps/).click();
    const where = player.page.locator(".where");
    await expect(where).toContainText(/turn: (Ren|Sam)/);
    const first = (await where.textContent()).includes("turn: Ren") ? player : rival;
    const second = first === player ? rival : player;
    if (first === rival) {
      await action(rival, /Draw obstacles and Traps/).click();
    }
    const drawn = first.page.getByText("Drawn in the break", { exact: false });
    await expect(drawn).toContainText(/\S/);
    // What one drew is on their page, and not on their rival's.
    await expect(first.page.getByText(/Tripwire|Oiled/).first()).toBeVisible();
    await expect(second.page.getByText(/Tripwire|Oiled/)).toHaveCount(0);
    await shot(first, "7-break");
    expect(rival.problems).toEqual([]);
    await rival.context.close();
  });

  test("the first screen is for signing in, until someone has", async ({ browser }) => {
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto("/");
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
    await expect(page.getByText("New world")).toHaveCount(0);
    // The server takes no world tokens, so no form for one
    await expect(page.getByLabel("Token")).toHaveCount(0);
    await expect(page.getByText("Have a world token?")).toHaveCount(0);
    await context.close();
  });

  test("choosing a game for a character can be taken back", async () => {
    await firstScreen(player);
    await player.page.getByRole("button", { name: "Make a character" }).click();
    await expect(player.page.getByText("Which game?")).toBeVisible();
    await player.page.getByRole("button", { name: "Cancel" }).click();
    await expect(player.page.getByRole("button", { name: "Make a character" })).toBeVisible();
  });

  test("enrolling: a character from the first screen to a seat, with a deck", async () => {
    const { page } = player;
    await firstScreen(player);
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Kinetic Campus/ }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    await page.getByLabel("Name").fill("Pat");
    const next = page.getByRole("button", { name: "Next", exact: true });
    await next.click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
    await page.locator(".wz-pick").filter({ hasText: "Theatre Kid" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next.click();
    await expect(page.locator(".wz-step h2")).toHaveText("Skill");
    await page.locator(".wz-pick").filter({ hasText: "Debate" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await shot(player, "8-enrol");
    await next.click();
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Pat is in your library")).toBeVisible();

    const id = await table(gm, "campus_enrol", [player], "kinetic_campus");
    // Going in, the page offers the character, with no seat to ask for.
    await enter(player, id);
    await player.page.getByRole("dialog").getByRole("button", { name: "Put Pat here" }).click();
    await expect(player.page.getByRole("dialog")).toBeHidden();
    await expect(action(player, /Ready for the run/)).toHaveCount(0);
    await action(player, /Collect your starting deck/).click();
    await expect(player.page.getByText("12 in the deck")).toBeVisible();
    // What they own is theirs to see, before any card is drawn.
    await expect(player.page.locator(".game-card", { hasText: "Double Twist" })).toBeVisible();
    await shot(player, "9-enrolled");
    // Their In-Group came with them, and the sheet says only what matters.
    await action(player, "Sheet").click();
    await expect(player.page.getByRole("button", { name: "Why is In-Group Theatre Kid?" })).toBeVisible();
    await expect(player.page.getByText("OBSTACLES")).toHaveCount(0);
    await shot(player, "10-sheet");
    await player.page.getByRole("button", { name: "Close" }).click();

    // Pat can only be in one world, and another says so rather than nothing.
    const other = await table(gm, "campus_enrol", [player], "kinetic_campus");
    await enter(player, other);
    // On the page, which the region read out repeats.
    await expect(player.page.locator("#app").getByText(/Pat is in .*Take them back there/)).toBeVisible();

    // The world Pat is in goes, and Pat is theirs again.
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    await gm.page.getByRole("button", { name: "Remove this world" }).click();
    await expect(gm.page.getByText("Your characters")).toBeVisible();
    await firstScreen(player);
    await expect(player.page.getByText("Pat", { exact: false }).first()).toBeVisible();
    await expect(player.page.getByText(/Pat \((in|offered to) /)).toHaveCount(0);
    // So that the next world this player opens does not offer them Pat.
    const shelves = (await api(player, "GET", "/characters?system=kinetic_campus")).body;
    for (const { id: character } of shelves.systems.flatMap((s) => s.characters)) {
      await api(player, "DELETE", `/characters/${character}`);
    }
  });

  test("a run: ready, along the path to an obstacle, a stunt, and the turn", async () => {
    const id = await table(gm, "campus_dash", [player], "kinetic_campus");
    await enter(player, id);
    await shot(player, "1-start");

    await action(player, /Ready for the run/).click();
    await expect(player.page.getByText("7 in the deck")).toBeVisible();
    await shot(player, "2-ready");

    // Three cells along the path, which is as far as the first obstacle.
    const ren = tokenOn(player, "Ren");
    await expect(ren).toBeVisible();
    const box = await player.page.locator(".map-ground").boundingBox();
    const cell = box.width / 22;
    const from = await middle(ren);
    await player.page.mouse.move(from.x, from.y);
    await player.page.mouse.down();
    await player.page.mouse.move(from.x + cell, from.y, { steps: 4 });
    await player.page.mouse.move(from.x + 3 * cell, from.y, { steps: 4 });
    await player.page.mouse.up();
    // The second Stage Fright drawn, so numbered (see Names told apart in docs/engine/worlds.md)
    await expect(player.page.locator(".log")).toContainText("Ren reaches Stage Fright 2.");
    await shot(player, "3-obstacle");
    // What is being decided is over the map, and a card says what it does.
    await expect(player.page.locator(".above-map")).toContainText("Up against Stage Fright");
    await expect(player.page.locator(".above-map")).toContainText("Difficulty 10");
    const card = player.page.locator(".game-card").first();
    await expect(card).toHaveAttribute("title", /Difficulty|stunt|Trick/);
    // A picture which really came, as a broken one is still an element.
    await expect.poll(() => card.locator("img").evaluate((i) => i.naturalWidth)).toBeGreaterThan(0);

    // A hand of cards is one entry, "Play …, 5 options", which opens them to choose one
    await player.page.locator("details.choose-group > summary", { hasText: /^Play / }).click();
    await action(player, /^Play .*%\)/).first().click();
    await shot(player, "4-playing");
    await action(player, /Go for it/).click();
    await expect(player.page.locator(".log")).toContainText(/Ren tries .* at Stage Fright 2: rolled/);
    await shot(player, "5-played");

    await action(player, /End the turn/).click();
    await expect(player.page.getByText(/Turn 2/)).toBeVisible();
    await shot(player, "6-next-turn");
    const seen = await api(player, "GET", `/worlds/${id}`);
    expect(seen.status).toBe(200);
  });
});
