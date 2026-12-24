// Gaining levels (see Advancement in docs/engine/characters.md): in the library at once, revised and taken
// back; in a world when the GM makes one due, and with the GM's approval.
const { test, expect } = require("@playwright/test");
const { api, enter, firstScreen, signedIn, table, worldId } = require("./helpers");

/** A duel fighter who knows Riposte, made through the API, as the page's
 * own making is tested in creation.spec.js. */
async function fighter(person, name) {
  let draft = (await api(person, "POST", "/drafts", { system: "duel" })).body;
  for (const [step, choice] of [
    ["name", { text: { text: name } }],
    ["trick", { picked: { chosen: ["riposte"] } }],
  ]) {
    const said = await api(person, "PUT", `/drafts/${draft.id}/steps/${step}`, { revision: draft.revision, choice });
    expect(said.status, JSON.stringify(said.body)).toBe(200);
    draft = said.body;
  }
  const done = await api(person, "POST", `/drafts/${draft.id}/finish`, {});
  expect(done.status, JSON.stringify(done.body)).toBe(201);
  return done.body;
}

const step = (page, name) => page.locator(".wz-wide .wz-steps").getByRole("button", { name });
const button = (page, name) => page.getByRole("button", { name, exact: true });
const pick = (page, name) => page.locator(".wz-pick").filter({ hasText: name });

/** A level's choices: the Blade, no trick forgotten, and Feint, the trick the
 * fighter does not know, as Riposte is not offered. Then Review. */
async function trainAtTheBlade(page) {
  await pick(page, "The Blade").click();
  await expect(page.locator(".wz-status")).toHaveText("Saved");
  await onward(page, "Forget a trick");
  await onward(page, "Lesson");
  await expect(pick(page, "Riposte")).toHaveCount(0);
  await pick(page, "Feint").click();
  await expect(page.locator(".wz-status")).toHaveText("Saved");
  await onward(page, "Review");
}

/** Next, as a level's steps are reached one at a time. */
async function onward(page, to) {
  await button(page, "Next").click();
  await expect(page.locator(".wz-step h2")).toHaveText(to);
}

test.describe("levels", () => {
  let ann;
  test.beforeEach(async ({ browser }) => {
    ann = await signedIn(browser, "player");
  });
  test.afterEach(async () => {
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test("in the library, a level is gained, revised and taken back", async () => {
    const { page } = ann;
    const name = worldId("Vale");
    const vale = await fighter(ann, name);
    await firstScreen(ann);
    const row = () => page.locator("p.who").filter({ hasText: name });
    await row().getByRole("button", { name: `Gain a level for ${name}` }).click();
    await trainAtTheBlade(page);
    await button(page, "Apply").click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();
    const read = await api(ann, "GET", `/characters/${vale.id}`);
    expect(read.body.attributes.LEVEL).toEqual({ kind: "number", value: "2" });

    await firstScreen(ann);
    // Folded to how many and the last, and opened to revise one
    const fold = row().locator(".levels-fold");
    await expect(fold.locator("summary")).toHaveText("Levels gained (1) · last: Level 2: The Blade");
    await expect(row().getByRole("button", { name: `Revise ${name}'s level 2` })).toBeHidden();
    // No Details: Revise is in the fold
    await expect(row().getByRole("button", { name: `Details of ${name}` })).toHaveCount(0);
    await fold.locator("summary").click();
    await expect(fold).toHaveJSProperty("open", true);
    await expect(row().getByRole("button", { name: `Revise ${name}'s level 2` })).toBeVisible();
    // Revised, it opens with its choices
    await row().getByRole("button", { name: `Revise ${name}'s level 2` }).click();
    await step(page, /^Lesson/).click();
    await expect(pick(page, "Feint")).toHaveAttribute("aria-pressed", "true");
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }

    // Taken back, it is gone
    await firstScreen(ann);
    await row().locator(".levels-fold summary").click();
    await expect(row().locator(".levels-fold")).toHaveJSProperty("open", true);
    await row().getByRole("button", { name: `Take back ${name}'s last level` }).click();
    await step(page, /^Review/).click();
    await button(page, "Apply").click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();
    await firstScreen(ann);
    await expect(row()).not.toContainText("Level 2");
    await expect(row().locator(".levels-fold")).toHaveCount(0);
    const back = await api(ann, "GET", `/characters/${vale.id}`);
    expect(back.body.attributes.LEVEL).toEqual({ kind: "number", value: "1" });
  });

  // The cards are drawn again as the window is come back to (see Reading again
  // in docs/page/module.md), which must not shut what the reader opened
  test("levels opened stay open as the library is read again", async () => {
    const { page } = ann;
    const name = worldId("Vale");
    await fighter(ann, name);
    await firstScreen(ann);
    const row = () => page.locator("p.who").filter({ hasText: name });
    await row().getByRole("button", { name: `Gain a level for ${name}` }).click();
    await trainAtTheBlade(page);
    await button(page, "Apply").click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();
    await firstScreen(ann);
    const fold = row().locator(".levels-fold");
    await fold.locator("summary").click();
    await expect(fold).toHaveJSProperty("open", true);
    // Coming back is read at most every three seconds, so ask until the card
    // is drawn anew (the old one is marked)
    await fold.evaluate((node) => {
      node.dataset.old = "yes";
    });
    await expect.poll(async () => {
      await page.evaluate(() => window.dispatchEvent(new Event("focus")));
      return row().locator(".levels-fold[data-old]").count();
    }, { timeout: 15000 }).toBe(0);
    await expect(row().locator(".levels-fold")).toHaveJSProperty("open", true);
    await expect(row().getByRole("button", { name: `Revise ${name}'s level 2` })).toBeVisible();
  });

  // An advancement with no `advance` step levels the character itself, so
  // the wizard opens on its own first step (see Advancement in docs/dsl/choice-processes.md)
  test("a character with no class gains a level by its own steps", async () => {
    const { page } = ann;
    const name = worldId("Pim");
    let draft = (await api(ann, "POST", "/drafts", { system: "carry" })).body;
    const said = await api(ann, "PUT", `/drafts/${draft.id}/steps/name`, { revision: draft.revision, choice: { text: { text: name } } });
    expect(said.status, JSON.stringify(said.body)).toBe(200);
    draft = said.body;
    const done = await api(ann, "POST", `/drafts/${draft.id}/finish`, {});
    expect(done.status, JSON.stringify(done.body)).toBe(201);
    await firstScreen(ann);
    const row = () => page.locator("p.who").filter({ hasText: name });
    await row().getByRole("button", { name: `Gain a level for ${name}` }).click();
    // No class is chosen first: the level's own roll is the first step
    await expect(page.locator(".wz-step h2")).toHaveText("Toughen");
    await page.getByRole("button", { name: "Roll 1d6" }).click();
    await onward(page, "Review");
    await button(page, "Apply").click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();
    const read = await api(ann, "GET", `/characters/${done.body.id}`);
    expect(read.body.attributes.LEVEL).toEqual({ kind: "number", value: "2" });
    await firstScreen(ann);
    // Said by its number alone, with no class after it
    await row().locator(".levels-fold summary").click();
    await expect(row().locator("p.level")).toContainText("Level 2");
    await expect(row().locator("p.level")).not.toContainText("Level 2:");
  });

  test("a level can forget a trick, and the lesson cannot take it back", async () => {
    const { page } = ann;
    const name = worldId("Vale");
    const vale = await fighter(ann, name);
    await firstScreen(ann);
    await page.locator("p.who").filter({ hasText: name }).getByRole("button", { name: `Gain a level for ${name}` }).click();
    await pick(page, "The Blade").click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onward(page, "Forget a trick");
    // What the fighter knows, and nothing else, is offered to forget
    await expect(page.locator(".wz-pick")).toHaveCount(1);
    await pick(page, "Riposte").click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onward(page, "Lesson");
    // Riposte is learnable again, as it is forgotten, but not by taking it back
    const again = pick(page, "Riposte");
    await expect(again).toHaveAttribute("aria-disabled", "true");
    await expect(again).toContainText("You forgot Riposte in Forget a trick, so choose another.");
    await page.locator(".wz-pick").filter({ has: page.locator("strong", { hasText: /^Feint$/ }) }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onward(page, "Review");
    await button(page, "Apply").click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();
    const read = await api(ann, "GET", `/characters/${vale.id}`);
    const tricks = read.body.items.filter((i) => i.holder === "trick").map((i) => i.definition);
    expect(tricks).toEqual(["feint"]);
  });

  test("a fighter is made at 2nd level", async () => {
    const { page } = ann;
    const name = worldId("Vale");
    await button(page, "Make a character").click();
    await page.getByRole("button", { name: /Duel/ }).click();
    await page.getByLabel("Name").fill(name);
    await onward(page, "Trick");
    await pick(page, "Riposte").click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onward(page, "Review");
    await button(page, "Add a level").click();
    await expect(page.locator(".wz-step h2")).toHaveText("School");
    await trainAtTheBlade(page);
    await button(page, "Finish").click();
    await expect(page.getByText(`${name} is in your library`)).toBeVisible();
    const shelf = (await api(ann, "GET", "/characters?system=duel")).body.systems[0].characters;
    const made = shelf.find((c) => c.name === name);
    expect(made.levels).toEqual(["The Blade"]);
    expect(made.attributes.LEVEL).toEqual({ kind: "number", value: "2" });
  });

  test("in a world, a level is due when the GM says, and the GM applies it", async ({ browser }) => {
    const { page } = ann;
    const gm = await signedIn(browser, "gm");
    const id = await table(gm, "duel_night", [ann]);
    const vale = await fighter(ann, worldId("Vale"));
    expect((await api(ann, "POST", `/worlds/${id}/seats/blue`, { library: vale.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${vale.id}/accept`)).status).toBe(200);

    await enter(ann, id);
    await button(page, "Sheet").click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("No level is due yet");

    // The GM raises Vale's fame, which makes a level due
    const seats = (await api(gm, "GET", `/worlds/${id}/seats`)).body;
    const blue = seats.find((s) => s.character === "blue");
    const fame = { kind: "set", entity: blue.id, attribute: "FAME", value: { kind: "number", value: "1" } };
    expect((await api(gm, "POST", `/worlds/${id}/edits`, fame)).status).toBe(200);
    await page.locator("#dialog-close").click();
    await button(page, "Sheet").click();
    await expect(dialog).toContainText("A level is due.");
    await expect(dialog.getByRole("button", { name: `Gain a level for ${vale.name}` })).toBeVisible();
    // The player is told without opening the sheet, and gains it from there
    await page.locator("#dialog-close").click();
    const waits = page.locator(".waits");
    await expect(waits).toContainText("A level is due.");
    await waits.getByRole("button", { name: "Gain a level" }).click();
    await trainAtTheBlade(page);
    await button(page, "Send to the GM").click();
    await expect(page.locator(".said", { hasText: "Sent to the GM." })).toBeVisible();
    // Back in the world, not on the first screen
    await expect(page.locator(".where")).toBeVisible();
    // Gain a level is no longer offered, as the level is with the GM
    await expect(waits).toContainText("Your level is sent to the GM, and waiting.");
    await expect(waits.getByRole("button", { name: "Gain a level" })).toHaveCount(0);

    // The GM is told of it too, until it is applied
    await enter(gm, id);
    const told = gm.page.locator(".waits").filter({ hasText: `${vale.name}: a level is due.` });
    await expect(told).toBeVisible();
    // The line leads to the level waiting to be applied, under People, Edits
    await told.getByRole("button", { name: "Open People" }).click();
    const request = gm.page.locator(".offer").filter({ hasText: vale.name });
    await expect(request).toBeVisible();
    // It is in the seat's name, never its key
    await expect(request).toContainText(`${vale.name}, in ${blue.name},`);
    await expect(request).not.toContainText("in blue");
    await request.getByRole("button", { name: "Apply" }).click();
    await expect(gm.page.locator(".offer").filter({ hasText: vale.name })).toHaveCount(0);
    const after = (await api(ann, "GET", `/worlds/${id}/seats`)).body.find((s) => s.character === "blue");
    expect(after.levels).toEqual(["The Blade"]);
    await gm.page.locator("#dialog-close").click();
    await expect(told).toHaveCount(0);
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });
});
