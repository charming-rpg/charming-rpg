// The page's one condition editor, in an ending's Likely when (see
// Conditions as sentences in docs/page/gm-screen.md): nothing chosen until it is, groups,
// a number compared with a scaled one of its own, where someone is, and
// every choice shown whole.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("conditions as sentences", () => {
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

  /** A design copied from Duel Places, open in its Endings tab. */
  const design = async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Places ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Duel Places" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Endings", exact: true }).click();
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    return { name, page, list, form, likely: form.getByRole("group", { name: "Likely when" }) };
  };

  const fileOf = async (name, path) => {
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    return (await api(gm, "GET", `/designs/${made.id}`)).body.files[path];
  };

  const removed = async (name) => {
    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  /** Says Red's Life is at most 0, as condition `n`. */
  const redDown = async (likely, n) => {
    await likely.getByLabel(`Condition ${n} who`).selectOption({ label: "Red" });
    await likely.getByLabel(`Condition ${n} what`).selectOption({ label: "Life" });
    await likely.getByLabel(`Condition ${n} comparison`).selectOption({ label: "is at most" });
    await likely.getByLabel(`Condition ${n} value`).fill("0");
  };

  const saved = async (page, form) => {
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(page.locator(".workshop > .said")).toContainText("Saved and checked: no errors.");
  };

  test("a new sentence says nothing and is no error until something is chosen", async () => {
    const { name, form, likely } = await design();
    await form.getByLabel("Name", { exact: true }).fill("Nothing yet");
    await likely.getByRole("button", { name: "Add a condition" }).click();
    const what = likely.getByLabel("Condition 1 what");
    await expect(what.locator("option:checked")).toHaveText("Choose what is said");
    // No comparison, no value, no red words, and nothing written
    await expect(likely.getByLabel("Condition 1 comparison")).toHaveCount(0);
    await expect(likely.getByLabel("Condition 1 value")).toHaveCount(0);
    await expect(likely.getByRole("alert")).toHaveCount(0);
    await expect(likely.getByText("Written as")).toHaveCount(0);
    // Once chosen, it says it
    await what.selectOption({ label: "Life" });
    await expect(likely.getByLabel("Condition 1 what").locator("option:checked")).toHaveText("Life");
    await expect(likely).toContainText("Written as");
    await removed(name);
  });

  test("groups: all of these, or any of these, with brackets only where they are needed, read back as the same", async () => {
    const { name, page, list, form, likely } = await design();
    await form.getByLabel("Name", { exact: true }).fill("Cornered");
    await likely.getByRole("button", { name: "Add a condition", exact: true }).click();
    await redDown(likely, 1);
    await likely.getByRole("button", { name: "Add a group", exact: true }).click();
    const group = likely.getByRole("group", { name: "Group 1" });
    await group.getByRole("button", { name: "Add a condition to group 1" }).click();
    await group.getByRole("button", { name: "Add a condition to group 1" }).click();
    await likely.getByLabel("Condition 2 who").selectOption({ label: "Blue" });
    await likely.getByLabel("Condition 2 what").selectOption({ label: "Life" });
    await likely.getByLabel("Condition 2 comparison").selectOption({ label: "is at most" });
    await likely.getByLabel("Condition 2 value").fill("0");
    await likely.getByLabel("Condition 3 who").selectOption({ label: "Red" });
    await likely.getByLabel("Condition 3 what").selectOption({ label: "is in" });
    await likely.getByLabel("Condition 3 value").selectOption({ label: "The door" });
    // All of Red's down and (Blue is down or Red is at the door): brackets needed
    await expect(group).toContainText("Any of these is true");
    const all = "entity.red.LIF <= 0 && (entity.blue.LIF <= 0 || contains(regions_at(entity.red), region.door))";
    await expect(likely.locator("code")).toHaveText(all);
    // Joined the other way, the group needs none
    await likely.getByLabel("How many must be true").selectOption({ label: "Any of these is true" });
    await expect(group).toContainText("All of these are true");
    const any = "entity.red.LIF <= 0 || entity.blue.LIF <= 0 && contains(regions_at(entity.red), region.door)";
    await expect(likely.locator("code")).toHaveText(any);
    await saved(page, form);
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain(`likely     = ${any}`);

    // Read back as the same groups, from another ending and back
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await list.getByRole("button", { name: "Open Cornered" }).click();
    await expect(likely.getByLabel("How many must be true").locator("option:checked")).toHaveText("Any of these is true");
    await expect(likely.getByRole("group", { name: "Group 1" })).toContainText("All of these are true");
    await expect(likely.getByLabel("Condition 3 what").locator("option:checked")).toHaveText("is in");
    await expect(likely.getByLabel("Condition 3 value").locator("option:checked")).toHaveText("The door");
    // And the other, with its brackets
    await likely.getByLabel("How many must be true").selectOption({ label: "All of these are true" });
    await expect(likely.locator("code")).toHaveText(all);
    await saved(page, form);
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await list.getByRole("button", { name: "Open Cornered" }).click();
    await expect(likely.getByRole("group", { name: "Group 1" })).toContainText("Any of these is true");
    await expect(likely.locator(".en-condition")).toHaveCount(3);

    // Brackets which are not needed, or a group in a group the same way,
    // are not what it writes, so they stay as written
    await likely.getByRole("button", { name: "Write Likely when as an expression" }).click();
    const loose = "entity.red.LIF <= 0 && (entity.blue.LIF <= 0)";
    await likely.getByLabel("Likely when, as written").fill(loose);
    await likely.getByRole("button", { name: "Choose Likely when instead" }).click();
    await expect(likely.locator(".en-condition")).toHaveCount(0);
    await removed(name);
  });

  test("a number is compared with another of its own, scaled by a fraction of whole numbers", async () => {
    const { name, page, list, form, likely } = await design();
    await form.getByLabel("Name", { exact: true }).fill("Wounded");
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await redDown(likely, 1);
    const written = likely.locator("code");
    await likely.getByLabel("Condition 1 compared with").selectOption({ label: "its Stride" });
    await expect(likely.getByLabel("Condition 1 value")).toHaveCount(0);
    const scale = likely.getByLabel("Condition 1 scale", { exact: true });
    await expect(written).toHaveText("entity.red.LIF <= entity.red.STRIDE");
    for (const [label, text] of [
      ["half of", "entity.red.LIF <= entity.red.STRIDE / 2"],
      ["a quarter of", "entity.red.LIF <= entity.red.STRIDE / 4"],
      ["three quarters of", "entity.red.LIF <= entity.red.STRIDE * 3 / 4"],
      ["twice", "entity.red.LIF <= entity.red.STRIDE * 2"],
    ]) {
      await scale.selectOption({ label });
      await expect(written).toHaveText(text);
    }
    // × n and ÷ n take a whole number, and a division which does not come
    // out even says how it is rounded
    await scale.selectOption({ label: "× n" });
    await likely.getByLabel("Condition 1 scaled by").fill("5");
    await expect(written).toHaveText("entity.red.LIF <= entity.red.STRIDE * 5");
    await scale.selectOption({ label: "÷ n" });
    await likely.getByLabel("Condition 1 scaled by").fill("0");
    await expect(likely.getByRole("alert")).toContainText("whole number, above 0");
    await likely.getByLabel("Condition 1 scaled by").fill("3");
    await expect(written).toHaveText("entity.red.LIF <= entity.red.STRIDE / 3");
    await expect(likely).toContainText("three decimal places, half away from zero");
    await scale.selectOption({ label: "a third of" });
    await expect(likely).toContainText("a third of 10 is 3.333");
    await scale.selectOption({ label: "half of" });
    await expect(likely).not.toContainText("three decimal places");
    await saved(page, form);
    await expect.poll(() => fileOf(name, "endings.charmrpg")).toContain("likely     = entity.red.LIF <= entity.red.STRIDE / 2");
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await list.getByRole("button", { name: "Open Wounded" }).click();
    await expect(likely.getByLabel("Condition 1 scale", { exact: true }).locator("option:checked")).toHaveText("half of");
    await expect(likely.getByLabel("Condition 1 compared with").locator("option:checked")).toHaveText("its Stride");
    // Back to a number
    await likely.getByLabel("Condition 1 compared with").selectOption({ label: "a number" });
    await likely.getByLabel("Condition 1 value").fill("4");
    await expect(written).toHaveText("entity.red.LIF <= 4");
    // A fraction the choices do not say stays as written
    await likely.getByRole("button", { name: "Write Likely when as an expression" }).click();
    await likely.getByLabel("Likely when, as written").fill("entity.red.LIF <= entity.red.STRIDE * 3 / 5");
    await saved(page, form);
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await list.getByRole("button", { name: "Open Wounded" }).click();
    await expect(likely.getByLabel("Likely when, as written")).toHaveValue("entity.red.LIF <= entity.red.STRIDE * 3 / 5");
    await removed(name);
  });

  test("where someone is: in an area, on a map, on no map, and not", async () => {
    const { name, page, list, form, likely } = await design();
    await form.getByLabel("Name", { exact: true }).fill("Red freed");
    const says = [
      ["Red", "is in", "The door", "contains(regions_at(entity.red), region.door)"],
      ["Red", "is not in", "The far corner", "!contains(regions_at(entity.red), region.corner)"],
      ["Red", "is on", "The Cellar", "entity.red.map == entity.cellar"],
      ["Blue", "is not on", "Trap Pit", "entity.blue.map != entity.pit"],
      ["Blue", "is on no map", null, "entity.blue.map == null"],
      ["Every character in a seat", "is in", "The far corner", "all([for c in seated() : contains(regions_at(c), region.corner)])"],
    ];
    for (const [i, [who, what, place, text]] of says.entries()) {
      const n = i + 1;
      await likely.getByRole("button", { name: "Add a condition", exact: true }).click();
      await likely.getByLabel(`Condition ${n} who`).selectOption({ label: who });
      await likely.getByLabel(`Condition ${n} what`).selectOption({ label: what });
      if (place) {
        await likely.getByLabel(`Condition ${n} value`).selectOption({ label: place });
      } else {
        await expect(likely.getByLabel(`Condition ${n} value`)).toHaveCount(0);
      }
      await expect(likely.getByRole("alert")).toHaveCount(0);
      await expect(likely.locator("code")).toContainText(text);
    }
    await likely.getByLabel("How many must be true").selectOption({ label: "Any of these is true" });
    await saved(page, form);
    const file = await fileOf(name, "endings.charmrpg");
    for (const [, , , text] of says) {
      expect(file).toContain(text);
    }
    // Each is read back as the sentence it was
    await list.getByRole("button", { name: "Open A grudge" }).click();
    await list.getByRole("button", { name: "Open Red freed" }).click();
    await expect(likely.locator(".en-condition")).toHaveCount(says.length);
    for (const [i, [who, what, place]] of says.entries()) {
      const n = i + 1;
      await expect(likely.getByLabel(`Condition ${n} who`).locator("option:checked")).toHaveText(who);
      await expect(likely.getByLabel(`Condition ${n} what`).locator("option:checked")).toHaveText(what);
      if (place) {
        await expect(likely.getByLabel(`Condition ${n} value`).locator("option:checked")).toHaveText(place);
      }
    }
    await removed(name);
  });

  test("every choice of a sentence shows whole, at 1366x768 and at 1920x1080", async () => {
    const { name, page, form, likely } = await design();
    await form.getByLabel("Name", { exact: true }).fill("Layout");
    await likely.getByRole("button", { name: "Add a condition" }).click();
    await likely.getByLabel("Condition 1 who").selectOption({ label: "Every character in a seat" });
    await likely.getByLabel("Condition 1 what").selectOption({ label: "Life" });
    await likely.getByLabel("Condition 1 comparison").selectOption({ label: "is at most" });
    await likely.getByLabel("Condition 1 compared with").selectOption({ label: "its Stride" });
    await likely.getByLabel("Condition 1 scale", { exact: true }).selectOption({ label: "three quarters of" });
    await likely.getByRole("button", { name: "Add a group", exact: true }).click();
    await likely.getByRole("button", { name: "Add a condition to group 1" }).click();
    await likely.getByLabel("Condition 2 who").selectOption({ label: "Every character in a seat" });
    await likely.getByLabel("Condition 2 what").selectOption({ label: "does not have Guarded" });
    for (const [width, height] of [
      [1366, 768],
      [1920, 1080],
    ]) {
      await page.setViewportSize({ width, height });
      // Each select is as wide as the words it shows, to its last letter
      const cut = await likely.locator(".en-condition select").evaluateAll((selects) =>
        selects
          .map((s) => {
            const probe = document.createElement("span");
            Object.assign(probe.style, { font: getComputedStyle(s).font, position: "absolute", visibility: "hidden", whiteSpace: "nowrap" });
            probe.textContent = s.selectedOptions[0]?.textContent ?? "";
            document.body.append(probe);
            const need = probe.getBoundingClientRect().width;
            probe.remove();
            return { label: s.getAttribute("aria-label"), need: Math.round(need), has: Math.round(s.getBoundingClientRect().width) };
          })
          .filter((s) => s.has < s.need + 16),
      );
      expect(cut).toEqual([]);
      // Nothing runs past the form's edge
      const edge = await form.evaluate((n) => n.getBoundingClientRect().right);
      const over = await likely.locator(".en-condition > *").evaluateAll((all, right) => all.filter((n) => n.getBoundingClientRect().right > right + 1).length, edge);
      expect(over).toBe(0);
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/conditions-${width}.png` });
    }
    await page.setViewportSize({ width: 1280, height: 860 });
    await removed(name);
  });
});
