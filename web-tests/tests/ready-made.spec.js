// Make a character offers "Take a ready-made one": the party of a scenario on
// the server as cards, each copied into the library as it is, to change as any
// character (see Ready-made characters in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, passOn, signedIn } = require("./helpers");

test.describe("a ready-made character", () => {
  let player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterAll(async () => {
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await player.context.close();
  });

  test("is taken from a scenario's party into the library as it is", async () => {
    const parties = await api(player, "GET", "/ready-made");
    const party = parties.body.scenarios.find((s) => s.scenario === "tryout_party");
    expect(party.characters.map((c) => c.name)).toEqual(["Pip", "Quill"]);
    const { page } = player;
    await firstScreen(player);
    await page.getByRole("button", { name: "Make a character" }).click();
    // Tryout is a fixture among others: its card offers the party
    const card = page.locator(".game-choice").filter({ hasText: "Tryout" }).first();
    await card.getByRole("button", { name: /Take a ready-made/ }).click();
    // Tryout has more than one scenario with a party, so its ready-made say which
    await page.getByRole("combobox", { name: "From" }).selectOption({ label: "Tryout Party" });
    const cards = page.locator(".ready-card");
    await expect(cards.filter({ hasText: "Pip" })).toHaveCount(1);
    await expect(cards.filter({ hasText: "Quill" })).toHaveCount(1);
    await page.getByRole("button", { name: "Take Pip of Tryout Party" }).click();
    const mine = page.locator(".who").filter({ hasText: "Pip" });
    await expect(mine.first()).toBeVisible();
    const library = await api(player, "GET", "/characters");
    const pip = library.body.systems.flatMap((s) => s.characters).find((c) => c.name === "Pip");
    expect(pip.system).toBe("tryout");
    expect(pip.attributes.MIGHT).toEqual({ kind: "number", value: "4" });
    madeHere.push(pip.id);
    // It is theirs: changing it leaves the scenario's alone
    const after = await api(player, "GET", "/ready-made");
    expect(after.body.scenarios.find((s) => s.scenario === "tryout_party").characters[0].name).toBe("Pip");
  });

  test("has its Take button in a row with the next card's, whatever its summary's lines", async ({ browser }) => {
    // In the window, not a worker, so the page's requests can be stubbed
    const stubbed = await signedIn(browser, "player", { model: "window", viewport: { width: 1366, height: 768 } });
    const { page } = stubbed;
    // Pip's summary takes three lines where Quill's takes one
    const asked = "**/ready-made*";
    await page.route(asked, async (route) => {
      if (route.request().method() !== "GET") {
        return route.continue();
      }
      const answer = await passOn(route);
      const body = await answer.json();
      const party = body.scenarios.find((s) => s.scenario === "tryout_party");
      party.characters[0].summary = "A very long summary which runs on and on, as a high elf's of many classes and a long background may, over three lines";
      party.characters[1].summary = "Short";
      return route.fulfill({ response: answer, json: body });
    });
    await firstScreen(stubbed);
    await page.getByRole("button", { name: "Make a character" }).click();
    const card = page.locator(".game-choice").filter({ hasText: "Tryout" }).first();
    await card.getByRole("button", { name: /Take a ready-made/ }).click();
    // Tryout has more than one scenario with a party, so its ready-made say which
    await page.getByRole("combobox", { name: "From" }).selectOption({ label: "Tryout Party" });
    const cards = page.locator(".ready-card");
    await expect(cards).toHaveCount(2);
    const tops = await cards.evaluateAll((ns) => ns.map((n) => ({
      summary: n.querySelector(".ready-summary").getBoundingClientRect().height,
      button: n.querySelector("button").getBoundingClientRect().top,
    })));
    expect(tops[0].summary).toBeGreaterThan(tops[1].summary * 1.5);
    expect(tops[0].button).toBe(tops[1].button);
    await stubbed.context.close();
  });
});
