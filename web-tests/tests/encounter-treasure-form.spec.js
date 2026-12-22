// An encounter's treasure made in the workshop by the form the Endings tab's
// rewards use, in the builder and in the encounter wizard, written as the
// encounter's effects and its `rewards`, and given in one press in a test
// world (see The builder's treasure in docs/page/gm-screen.md, and An encounter's treasure
// in docs/dsl/content-layers.md). Duel Ambush's ambush gives 40 gold and a lucky charm to the
// prize purse.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, gmTab, inBuilder, signedIn } = require("./helpers");

test.describe("an encounter's treasure, made by the form", () => {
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

  /** A design copied from Duel Ambush, open in its Encounters tab. */
  const design = async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Treasure ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Ambush" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    return name;
  };

  const found = async (name) => (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
  const fileOf = async (name, path) => (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.files[path];

  /** Leaves nothing for the tests after: the design, and its worlds. */
  const removed = async (name) => {
    const made = await found(name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  test("the builder reads the treasure back, changes it, and Give the treasure gives it in a test world", async () => {
    const name = await design();
    const page = gm.page;
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await inBuilder(page);
    const treasure = build.locator(".en-treasure");
    await expect(treasure.getByRole("heading", { name: "Give the treasure" })).toBeVisible();

    // What it gives, written in the text, read back as rewards chosen
    const rewards = treasure.locator(".ending-reward");
    await expect(rewards).toHaveCount(2);
    await expect(rewards.nth(0).locator("strong")).toHaveText("Gold");
    await expect(rewards.nth(0).getByLabel("Gold pieces")).toHaveValue("40");
    await expect(rewards.nth(0).getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("The prize purse");
    await expect(rewards.nth(1).locator("strong")).toHaveText("A charm");
    await expect(rewards.nth(1).getByRole("combobox", { name: "Charm", exact: true }).locator("option:checked")).toHaveText("Lucky charm");
    await expect(treasure.getByLabel("In words", { exact: true })).toHaveValue("40 gold, a lucky charm");
    // What a reward to a holder gives, plainly, as an ending's says it
    await expect(rewards.nth(0).locator(".ending-gives")).toHaveText("Gives this gold once, to The prize purse, where the party can share it out. For one to share, not one each.");

    // 25 gold in place of both, its words from it, then saved
    await treasure.getByRole("button", { name: "Remove A charm" }).click();
    await treasure.getByRole("button", { name: "Remove Gold" }).click();
    await expect(treasure).toContainText("None yet.");
    await treasure.getByLabel("Add a reward").selectOption({ label: "Gold" });
    await expect(rewards).toHaveCount(1);
    await rewards.nth(0).getByLabel("Gold pieces").fill("25");
    await treasure.getByRole("button", { name: "Write it from the rewards" }).click();
    await expect(treasure.getByLabel("In words", { exact: true })).toHaveValue("25 gold pieces to the prize purse");
    await expect.poll(() => fileOf(name, "scenario.charmrpg")).toContain('"25 gold pieces to the prize purse"');
    // Written as the words alone until it is saved: the effects are as they were
    expect(await fileOf(name, "scenario.charmrpg")).toContain('effect "give_charm" {');
    await treasure.getByRole("button", { name: "Save the treasure" }).click();
    await expect(page.locator(".workshop > .said")).toContainText("Saved: Give the treasure gives it, as the fight ends.");
    await expect.poll(() => fileOf(name, "scenario.charmrpg")).not.toContain("give_charm");
    const written = await fileOf(name, "scenario.charmrpg");
    expect(written).toContain('  rewards  = "25 gold pieces to the prize purse"');
    expect(written).toContain('  effect "pay_purse" {\n    to     = entity.prize\n    amount = 25\n  }');
    expect(written).not.toContain("give_charm");
    // Read back as it was saved, and the design has no errors
    await expect(rewards).toHaveCount(1);
    await expect(rewards.nth(0).getByLabel("Gold pieces")).toHaveValue("25");
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await page.getByRole("button", { name: "Encounters", exact: true }).click();

    // Played: the fight's end gives it in one press, to the prize purse
    await build.getByRole("button", { name: "Play The ambush" }).click();
    await expect(page.getByRole("heading", { name: /^Charming · .+-test-1$/ })).toBeVisible();
    const world = (await api(gm, "GET", `/designs/${(await found(name)).id}`)).body.worlds[0].world;
    const prize = async () => {
      const list = (await api(gm, "GET", `/worlds/${world}/entities`)).body.entities;
      const row = list.find((e) => e.name === "The prize purse");
      return (await api(gm, "GET", `/worlds/${world}/entities/${row.id}`)).body.attributes.GOLD.value;
    };
    expect(await prize()).toBe("0");
    await gmTab(gm, "Turns");
    await page.getByRole("button", { name: "End encounter" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("region", { name: "Treasure" }).getByRole("button", { name: "Give the treasure: 25 gold pieces to the prize purse" }).click();
    await expect.poll(prize).toBe("25");
    await dialog.getByRole("button", { name: "Close" }).click();

    await page.getByRole("button", { name: "Back to the design" }).click();
    await removed(name);
  });

  test("the wizard makes a new encounter's treasure, with its words, as one change", async () => {
    const name = await design();
    const page = gm.page;
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    const next = () => build.getByRole("button", { name: "Next", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Second wave");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    await next();
    await next();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await next();
    await next();

    // What the GM has: the treasure given in one press, as the builder has it
    const treasure = build.locator(".en-treasure");
    await expect(treasure.getByRole("heading", { name: "Give the treasure" })).toBeVisible();
    await expect(treasure).toContainText("None yet.");
    await treasure.getByLabel("Add a reward").selectOption({ label: "A charm" });
    const charm = treasure.locator(".ending-reward");
    await charm.getByRole("combobox", { name: "Charm", exact: true }).selectOption({ label: "Lucky charm" });
    await expect(charm.getByRole("combobox", { name: "To", exact: true }).locator("option:checked")).toHaveText("The prize purse");
    await next();
    // Back and on again, the reward is as it was left
    await build.getByRole("button", { name: "Back", exact: true }).click();
    await expect(treasure.locator(".ending-reward strong")).toHaveText("A charm");
    await next();
    await next();

    // Done says it, and shows the effect it writes
    await expect(build.locator(".en-words")).toContainText("its treasure to give in one press");
    await build.getByText("The text it writes").click();
    await expect(build.locator(".en-preview").first()).toContainText('effect "give_charm" {');
    expect(await fileOf(name, "scenario.charmrpg")).not.toContain("second_wave");
    await build.getByRole("button", { name: "Done", exact: true }).click();
    await expect.poll(() => fileOf(name, "scenario.charmrpg")).toContain('encounter "second_wave"');
    const written = await fileOf(name, "scenario.charmrpg");
    const block = written.slice(written.indexOf('encounter "second_wave"'));
    // Its words were none, so they are made from its rewards for the button
    expect(block).toMatch(/rewards\s*= "Lucky charm to the prize purse"/);
    expect(block).toMatch(/effect "give_charm" \{\n\s*to\s*= entity\.prize\n\s*charm = definition\.lucky_charm\n\s*\}/);
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await expect(page.getByLabel("Check", { exact: true })).toContainText("No errors.");
    await removed(name);
  });

  test("a reward row the GM scrolls or tabs to is not under the wizard's Back and Next bar, at 1366x768 and 1920x1080", async () => {
    test.setTimeout(60000);
    const name = await design();
    const page = gm.page;
    await page.setViewportSize({ width: 1366, height: 768 });
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Long treasure");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    await build.getByRole("button", { name: "Step 3: Who" }).click();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await build.getByRole("button", { name: "Step 5: What the GM has" }).click();
    const treasure = build.locator(".en-treasure");
    for (let i = 0; i < 4; i++) {
      await treasure.getByLabel("Add a reward").selectOption({ label: "Gold" });
    }
    const rewards = treasure.locator(".ending-reward");
    await expect(rewards).toHaveCount(4);

    // How far up the bar's top is, and how far down the row's bottom
    const clear = async (what, locator) => {
      const bar = await build.locator(".buttons").boundingBox();
      const box = await locator.boundingBox();
      expect(box.y + box.height, what).toBeLessThanOrEqual(bar.y + 0.5);
    };
    for (const size of [{ width: 1366, height: 768 }, { width: 1920, height: 1080 }]) {
      await page.setViewportSize(size);
      const label = `${size.width}x${size.height}`;
      if (process.env.CHARMING_WEB_RESULTS) {
        await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/treasure-bar-${label}.png` });
      }
      // Each row's last field, in turn, as tabbing from the top reaches them
      for (let i = 0; i < 4; i++) {
        await page.evaluate(() => window.scrollTo(0, 0));
        const last = rewards.nth(i).getByLabel("Gold pieces");
        await last.focus();
        await expect(last).toBeFocused();
        await clear(`${label}: the focused field of reward ${i + 1}`, last);
      }
      // And a row scrolled to as the last thing on the screen
      await page.evaluate(() => window.scrollTo(0, 0));
      await rewards.nth(3).evaluate((row) => row.scrollIntoView({ block: "end" }));
      await clear(`${label}: the last reward scrolled to the foot`, rewards.nth(3));
      if (process.env.CHARMING_WEB_RESULTS) {
        await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/treasure-bar-scrolled-${label}.png` });
      }
    }
    await page.setViewportSize({ width: 1920, height: 1080 });
    await build.getByRole("button", { name: "Cancel", exact: true }).click();
    await removed(name);
  });
});
