// What a scenario asks of the characters made for it: a seat's maker lists
// what it prefers first, marked with its reason, refuses what it requires with
// the reason, says on Review where the character goes against what it prefers,
// and the GM's offer card says the same (see Characters fitting a scenario in
// docs/dsl/scenarios.md, and Making a character for a seat in PAGE.md). Tryout's
// cellar prefers a candle and lets nothing dear in (`web-tests/content`).
const { expect, test } = require("@playwright/test");
const { api, enter, signedIn, table } = require("./helpers");

const next = (page) => page.getByRole("button", { name: "Next", exact: true });

test.describe("a scenario's rules for its characters", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    const { body } = await api(player, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(player, "DELETE", `/drafts/${id}`);
    }
    const library = await api(player, "GET", "/characters?system=tryout");
    for (const shelf of library.body.systems) {
      for (const c of shelf.characters.filter((x) => x.name === "Moth")) {
        await api(player, "DELETE", `/characters/${c.id}`);
      }
    }
    await gm.context.close();
    await player.context.close();
  });

  /** Makes a hero for Newcomer's seat as far as Wares. */
  async function toWares(id) {
    await enter(player, id);
    const { page } = player;
    const card = page.getByRole("dialog").getByRole("listitem").filter({ hasText: "Newcomer" });
    await card.getByRole("button", { name: "Make a hero for Newcomer's seat" }).click();
    await page.getByLabel("Name", { exact: true }).fill("Moth");
    await next(page).click();
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    await expect(page.locator(".wz-throw")).toHaveCount(3);
    const totals = await page.locator(".wz-throw .wz-throw-total").allTextContents();
    const rolled = totals.map((t) => t.replace("= ", "").trim());
    await next(page).click();
    for (const [i, key] of ["MIGHT", "GRACE", "WITS"].entries()) {
      await page.locator(`#wz-pick-${key}`).selectOption(rolled[i]);
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Wares");
    return page;
  }

  test("the maker offers what the scenario suits first and marked, refuses what it requires, and says what is against it", async () => {
    const id = await table(gm, "tryout_cellar", [player], "tryout");
    const page = await toWares(id);

    // What the scenario says of the step, in its own words
    const says = page.locator("#wz-scenario-says");
    await expect(says).toContainText("The cellar is dark: this scenario suits a candle.");
    await expect(says).toContainText("The cellar's warden lets in nothing dear.");

    // A candle first, marked with its reason; the rest as the game lists them
    const names = await page.locator(".wz-pick strong").evaluateAll((all) => all.map((e) => e.firstChild.textContent));
    expect(names).toEqual(["Candle", "Rope", "Lamp"]);
    const candle = page.locator(".wz-pick", { hasText: "Candle" });
    const mark = candle.locator(".wz-suits");
    await expect(mark).toHaveText("Suits this scenario");
    await expect(mark).toHaveAttribute("title", "The cellar is dark: this scenario suits a candle.");
    await expect(page.locator(".wz-suits")).toHaveCount(1);

    // The scenario's patch is seen: its lamp is dim. Required, so refused, with its reason
    const lamp = page.locator(".wz-pick", { hasText: "Lamp" });
    await expect(lamp).toContainText("Light for the dark, but dim here.");
    await expect(lamp).toHaveAttribute("aria-disabled", "true");
    await expect(lamp.locator(".wz-why-not")).toHaveText("The cellar's warden lets in nothing dear.");

    await page.screenshot({ path: "test-results/character-rules-1366.png" });
    await page.setViewportSize({ width: 1920, height: 1080 });
    await page.screenshot({ path: "test-results/character-rules-1920.png" });
    await page.setViewportSize({ width: 1366, height: 768 });

    // A rope is allowed, though it is not what the scenario suits
    await page.locator(".wz-pick", { hasText: "Rope" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next(page).click();
    // Past the steps which need nothing (Portrait, Story)
    for (const step of ["Portrait", "Story"]) {
      await expect(page.locator(".wz-step h2")).toHaveText(step);
      await next(page).click();
    }
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    const against = page.locator("#wz-against");
    await expect(against).toContainText("Rope (Wares) is not what this scenario suits. The cellar is dark: this scenario suits a candle.");
    await expect(against).toContainText("You may choose so. The GM will see it.");
    await expect(page.getByRole("button", { name: "Finish" })).toBeEnabled();

    // Finished, it is offered; the GM's card says where it goes against the scenario
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.locator(".said", { hasText: "The GM will say." })).toBeVisible();
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const offer = gm.page.getByRole("dialog").locator(".offer").filter({ hasText: "Moth" });
    await expect(offer.locator(".offer-against")).toContainText("Rope (Wares) is not what this scenario suits");
    await expect(offer.locator(".offer-not-fit")).toHaveCount(0);
    await offer.getByRole("button", { name: "Refuse" }).click();
  });

  test("a library character which does not fit is said so on the GM's card, and the GM may accept it", async () => {
    const id = await table(gm, "tryout_cellar", [player], "tryout");
    // Made in the library, with the game alone, so a lamp is allowed
    const made = await api(player, "POST", "/drafts", { system: "tryout" });
    expect(made.status).toBe(201);
    const draft = `/drafts/${made.body.id}`;
    const choose = async (step, choice) => {
      const now = await api(player, "GET", draft);
      const done = await api(player, "PUT", `${draft}/steps/${step}`, { revision: now.body.revision, choice });
      expect(done.status).toBe(200);
      return done.body;
    };
    await choose("name", { text: { text: "Moth" } });
    const now = await api(player, "GET", draft);
    const rolled = await api(player, "POST", `${draft}/steps/roll/roll`, { revision: now.body.revision });
    expect(rolled.status).toBe(200);
    const values = rolled.body.steps.find((s) => s.id === "scores").values;
    for (const [i, key] of ["MIGHT", "GRACE", "WITS"].entries()) {
      await choose("scores", { value: { id: key, value: values[i] } });
    }
    await choose("wares", { picked: { chosen: ["lamp"] } });
    const finished = await api(player, "POST", `${draft}/finish`, {});
    expect(finished.status).toBe(201);
    const offered = await api(player, "POST", `/worlds/${id}/seats/newcomer`, { library: finished.body.id });
    expect(offered.status).toBe(200);
    expect(offered.body.not_fit).toEqual(["Lamp (Wares): The cellar's warden lets in nothing dear."]);

    await enter(gm, id);
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const offer = gm.page.getByRole("dialog").locator(".offer").filter({ hasText: "Moth" });
    await expect(offer.locator(".offer-not-fit")).toContainText("Does not fit this scenario: Lamp (Wares): The cellar's warden lets in nothing dear.");
    await expect(offer.locator(".offer-against")).toContainText("Lamp (Wares) is not what this scenario suits");
    // The GM may accept it all the same
    await offer.getByRole("button", { name: "Accept" }).click();
    await expect(gm.page.getByRole("dialog").locator(".offer").filter({ hasText: "Moth" })).toHaveCount(0);
    await api(player, "POST", `/worlds/${id}/seats/newcomer/take-back`, {});
  });
});
