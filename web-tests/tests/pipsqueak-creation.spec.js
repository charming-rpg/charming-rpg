// Making a Pipsqueak mouse, from the first roll to its sheet in the library (see Making a mouse
// in content/systems/pipsqueak/creation.charmrpg, SRD l.56-99).
const { test, expect } = require("@playwright/test");
const { api, signedIn } = require("./helpers");

const next = (page) => page.getByRole("button", { name: "Next", exact: true });
const heading = (page) => page.locator(".wz-step h2");

/** Goes on to the next step, and sees it, as a button still showing is the last step's. */
async function onTo(page, name) {
  await next(page).click();
  await expect(heading(page)).toHaveText(name);
}

/** Rolls the step's dice, once, and waits until the roll shows. */
async function roll(page) {
  await page.locator("button.main", { hasText: /^Roll / }).click();
  await expect(page.locator(".wz-throw, .wz-die").first()).toBeVisible();
}

test.describe("making a mouse", () => {
  let ann;
  test.beforeEach(async ({ browser }) => {
    ann = await signedIn(browser, "player", { model: "window" });
  });
  test.afterEach(async () => {
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test("a mouse is rolled, step by step, and finished with its background's items", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /^Make a Pipsqueak/ }).click();

    // The three attributes are one roll, 3d6 keeping the two highest three times, shown in the order thrown
    await expect(heading(page)).toHaveText("Roll attributes");
    await expect(page.locator(".wz-step")).toContainText("keeping the two highest");
    await roll(page);

    // Then one swap of two: a rotation of all three is refused, and Choose for me keeps what was rolled
    await onTo(page, "Swap");
    // Pipsqueak has no classes, so the button does not say "your class"
    await expect(page.locator(".wz-suggest")).not.toContainText("class");
    await page.getByRole("button", { name: "Choose for me" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");

    await onTo(page, "HP");
    await roll(page);
    await onTo(page, "Pips");
    await roll(page);

    // The background the two found, and the weapon of choice
    await onTo(page, "Weapon");
    await expect(page.locator(".wz-step")).toContainText("A weapon of your choice");
    // A card says its class with no article to get wrong: "Improvised weapon", not "A Improvised weapon"
    await expect(page.locator(".wz-pick").filter({ hasText: "Improvised weapon, wielded in" })).not.toHaveCount(0);
    await expect(page.locator(".wz-pick").filter({ hasText: /\bA (Improvised|Light|Medium|Heavy)\b/ })).toHaveCount(0);
    await page.locator(".wz-pick").filter({ hasText: "Medium" }).first().click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");

    // What the background gives (a hireling, with its numbers rolled; another background; items)
    // is asked for as it comes, up to the birthsign
    await next(page).click();
    await expect(heading(page)).not.toHaveText("Weapon");
    while (!(await heading(page).innerText()).trim().startsWith("Birthsign")) {
      const was = await heading(page).innerText();
      const rolls = page.locator("button.main", { hasText: /^Roll / });
      if (await rolls.count()) {
        await rolls.click();
        await expect(page.locator(".wz-throw, .wz-die").first()).toBeVisible();
      } else if ((await page.locator(".wz-pick").count()) && !(await page.locator('.wz-pick[aria-pressed="true"]').count())) {
        await page.locator(".wz-pick").first().click();
        await expect(page.locator(".wz-status")).toHaveText("Saved");
      }
      await next(page).click();
      await expect(heading(page)).not.toHaveText(was);
    }
    await expect(heading(page)).toHaveText("Birthsign roll");
    await roll(page);
    await onTo(page, "Birthsign");
    await onTo(page, "Coat colour roll");
    await roll(page);
    await onTo(page, "Coat colour");
    await onTo(page, "Coat pattern roll");
    await roll(page);
    await onTo(page, "Coat pattern");
    await onTo(page, "Detail roll");
    await expect(page.locator(".wz-step")).toContainText("a d66");
    // The button says "Roll d66", not "Roll 1d[d66]"
    await expect(page.getByRole("button", { name: "Roll d66", exact: true })).toBeVisible();
    await roll(page);
    await onTo(page, "Detail");
    await onTo(page, "Name");
    await page.getByLabel("Name", { exact: true }).fill("Wren Thistledown");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo(page, "Review");
    await expect(page.locator(".wz-step")).toContainText("Nothing to put right");
    const had = async () => (await api(ann, "GET", "/characters?system=pipsqueak")).body.systems[0]?.characters ?? [];
    const before = (await had()).map((c) => c.id);
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Wren Thistledown is in your library")).toBeVisible();

    const made = (await had()).find((c) => !before.includes(c.id));
    expect(made.items.find((i) => i.holder === "main_paw").definition).toBe("medium_weapon");
    // What making it chose is on its sheet, from the game's tables
    expect(made.attributes.BACKGROUND.value).toBeTruthy();
    const value = (attribute) => Number(made.attributes[attribute].value);
    expect(value("MAX_HP")).toBe(value("HP"));
    expect(value("MAX_HP")).toBeGreaterThanOrEqual(1);
    expect(value("MAX_HP")).toBeLessThanOrEqual(6);
    for (const attribute of ["MAX_STR", "MAX_DEX", "MAX_WIL"]) {
      expect(value(attribute)).toBeGreaterThanOrEqual(2);
      expect(value(attribute)).toBeLessThanOrEqual(12);
      expect(value(attribute.replace("MAX_", ""))).toBe(value(attribute));
    }
    // The detail is a d66: tens and units of 1 to 6
    expect(value("DETAIL_ROLL") % 10).toBeGreaterThanOrEqual(1);
    expect(value("DETAIL_ROLL") % 10).toBeLessThanOrEqual(6);
  });

  test("a Beetleherd's beetle is made with it, a rotation of attributes is refused, and a birthsign is rolled and another chosen", async () => {
    let draft;
    const call = async (method, path, body) => {
      const said = await api(ann, method, `/drafts/${draft.id}${path}`, body);
      if (said.status === 200 || said.status === 201) draft = said.body.steps ? said.body : draft;
      return said;
    };
    const roll = async (step) => expect((await call("POST", `/steps/${step}/roll`, { revision: draft.revision })).status).toBe(200);
    const put = (step, choice) => call("PUT", `/steps/${step}`, { revision: draft.revision, choice });
    const step = (id) => draft.steps.find((x) => x.id === id);

    // Drafts are made until the dice give HP 2 and pips 2, a Beetleherd's (the dice are the server's)
    for (let tries = 0; tries < 400; tries += 1) {
      draft = (await api(ann, "POST", "/drafts", { system: "pipsqueak" })).body;
      await roll("roll_scores");
      await roll("roll_hp");
      await roll("roll_pips");
      if (step("roll_hp").roll.result.total === "2" && step("roll_pips").roll.result.total === "2") break;
      await api(ann, "DELETE", `/drafts/${draft.id}`);
    }
    expect(step("roll_hp").roll.result.total).toBe("2");

    // The scores are in the order thrown; a swap of two is allowed and a rotation of three is refused
    const thrown = step("roll_scores").roll.result.each.map((e) => e.total);
    const options = ["MAX_STR", "MAX_DEX", "MAX_WIL"];
    const give = (id, value) => put("scores", { value: { id, value: String(value) } });
    for (const [i, id] of options.entries()) expect((await give(id, thrown[i])).status).toBe(200);
    if (new Set(thrown).size === 3) {
      expect((await give("MAX_STR", thrown[1])).status).toBe(200);
      const refused = await give("MAX_WIL", thrown[0]);
      expect(refused.status).toBeGreaterThanOrEqual(400);
      expect(JSON.stringify(refused.body)).toContain("Swap only two");
      // Back as rolled
      for (const [i, id] of options.entries()) {
        const said = await give(id, thrown[i]);
        expect(said.status, JSON.stringify(said.body)).toBe(200);
      }
    }

    expect((await put("weapon", { picked: { chosen: ["light_weapon"] } })).status).toBe(200);
    expect(step("hireling")).toBeTruthy();
    expect((await put("hireling", { picked: { chosen: ["loyal_beetle"] } })).status).toBe(200);
    for (const what of ["hp", "str", "dex", "wil"]) await roll(`hireling_${what}`);

    // Anything else the background asks for: another background's rolls, and its item or hireling
    for (const id of draft.steps.map((x) => x.id)) {
      const x = step(id);
      if (!x || x.kind !== "roll" || !x.roll?.due || !id.startsWith("extra_")) continue;
      await roll(id);
    }
    for (let again = 0; again < 8; again += 1) {
      const next = draft.steps.find((x) => x.kind === "choose" && x.id.startsWith("extra_") && !(x.chosen ?? []).length && !x.id.includes("hireling_"));
      if (!next) break;
      const listed = (await api(ann, "GET", `/drafts/${draft.id}/steps/${next.id}/options`)).body.options;
      const first = listed.find((o) => !o.unavailable);
      if (!first) break;
      await put(next.id, { picked: { chosen: [first.id] } });
      for (const what of ["hp", "str", "dex", "wil"]) if (step(`${next.id}_${what}`)?.roll?.due) await roll(`${next.id}_${what}`);
      for (const x of draft.steps) if (x.kind === "roll" && x.roll?.due && x.id.startsWith("extra_")) await roll(x.id);
    }

    // A birthsign is rolled, and another is chosen in its place: the roll stays shown
    await roll("birthsign_roll");
    const rolledSign = step("birthsign").chosen[0];
    const signs = (await api(ann, "GET", `/drafts/${draft.id}/steps/birthsign/options`)).body.options;
    const other = signs.find((o) => o.id !== rolledSign);
    expect((await put("birthsign", { picked: { chosen: [other.id] } })).status).toBe(200);
    expect(step("birthsign").chosen).toEqual([other.id]);
    expect(step("birthsign_roll").roll.result).toBeTruthy();
    for (const id of ["colour_roll", "pattern_roll", "detail_roll"]) await roll(id);
    expect((await put("name", { text: { text: "Beetle Herder" } })).status).toBe(200);

    const done = await api(ann, "POST", `/drafts/${draft.id}/finish`, {});
    expect(done.status, JSON.stringify(done.body)).toBe(201);
    const made = done.body;
    // The beetle goes with the mouse, with rolled numbers (HP at its most), and the sheet says the sign chosen
    const beetle = made.items.find((i) => i.definition === "loyal_beetle");
    expect(beetle).toBeTruthy();
    const held = (attribute) => Number(beetle.values[attribute]?.value ?? beetle.values[attribute]);
    expect(held("HP"), JSON.stringify(beetle)).toBe(held("MAX_HP"));
    expect(held("STR")).toBeGreaterThanOrEqual(2);
    expect(held("STR")).toBeLessThanOrEqual(12);
    const sheet = await api(ann, "GET", `/characters/${made.id}/sheet/mouse`);
    expect(JSON.stringify(sheet.body)).toContain(other.label);
  });
});
