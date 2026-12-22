// House rules changed in play reach a character already made (see Characters
// made before the rules changed in docs/engine/characters.md): the GM's
// preview lists the character and how, its player is told on their Sheet, and
// Edit opens the maker under the new rules. Nothing they chose is taken.
// Generous Dicey gives sixteen attribute points where the game gives
// fourteen, so a character made before it has two to spend.
const { test, expect } = require("@playwright/test");
const { api, enter, headerButton, signedIn, worldId } = require("./helpers");

/** A Dicey character made through the API, as the page's own making is tested
 * in creation.spec.js: Brawn and Finesse 4, the rest 3, Fencing 2. */
async function made(person, name) {
  let draft = (await api(person, "POST", "/drafts", { system: "dicey" })).body;
  const choose = async (step, choice) => {
    const said = await api(person, "PUT", `/drafts/${draft.id}/steps/${step}`, { revision: draft.revision, choice });
    expect(said.status, JSON.stringify(said.body)).toBe(200);
    draft = said.body;
  };
  await choose("name", { text: { text: name } });
  for (const [id, value] of [["BRAWN", 4], ["FINESSE", 4], ["GRIT", 3], ["WITS", 3], ["NERVE", 3], ["CHARM", 3]]) {
    await choose("attributes", { value: { id, value: String(value) } });
  }
  await choose("skills", { value: { id: "FENCING", value: "2" } });
  draft = (await api(person, "POST", `/drafts/${draft.id}/steps/coin/roll`, { revision: draft.revision })).body;
  await choose("weapon", { picked: { chosen: ["paring_knife"] } });
  const done = await api(person, "POST", `/drafts/${draft.id}/finish`, {});
  expect(done.status, JSON.stringify(done.body)).toBe(201);
  return done.body;
}

test.describe("house rules reaching a seated character", () => {
  let gm, ann;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    ann = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(ann.problems).toEqual([]);
  });

  test.afterAll(async () => {
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await gm.context.close();
    await ann.context.close();
  });

  test("the GM reads who it reaches, and its player is told what they may now do", async () => {
    // A yard the GM runs by hand, with Ann's Sable in it
    const id = worldId("reach");
    expect((await api(gm, "POST", "/worlds", { id, name: id, system: "dicey", scenario: "dicey_start", seed: 1, role: "gm" })).status).toBe(201);
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "gm", mode: "manual" })).status).toBe(200);
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect((await api(ann, "POST", `/worlds/${id}/join`, { code: invited.body.code })).status).toBe(200);
    const sable = await made(ann, worldId("Sable"));
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${sable.id}/accept`)).status).toBe(200);

    // Nothing to say on the player's Sheet before the rules change
    await enter(ann, id);
    await ann.page.getByRole("button", { name: "Sheet" }).click();
    const sheet = ann.page.getByRole("dialog");
    await expect(sheet.getByRole("button", { name: "Edit" })).toBeVisible();
    await expect(sheet.getByRole("heading", { name: "House rules" })).toHaveCount(0);
    await sheet.getByRole("button", { name: "Close" }).click();

    // The GM ticks Generous Dicey, and reads what it would do before doing it
    await enter(gm, id);
    await (await headerButton(gm, "House rules")).click();
    const rules = gm.page.getByRole("dialog");
    await rules.getByLabel("Generous Dicey 0.1.0", { exact: true }).check();
    await expect(rules.getByRole("heading", { name: "Characters it reaches" })).toBeVisible();
    await expect(rules).toContainText(`${sable.name}: Attributes: 2 points still to spend. You keep what you chose until you change this step.`);
    await gm.page.screenshot({ path: "test-results/house-rules-reach-gm.png" });
    await rules.getByRole("button", { name: "Change house rules" }).click();
    await expect(gm.page.getByRole("dialog")).toBeHidden();

    // Its player, in the world meanwhile, is told as it happens, and where to read how
    await expect(ann.page.locator("#app .said")).toContainText(`the house rules changed, and they reach ${sable.name}`);

    // Its player is told, in the Sheet, and Edit opens the maker under the new rules
    await enter(ann, id);
    await ann.page.getByRole("button", { name: "Sheet" }).click();
    const told = ann.page.getByRole("dialog");
    await expect(told.getByRole("heading", { name: "House rules" })).toBeVisible();
    await expect(told.locator(".house-rules-reach")).toContainText("Attributes: 2 points still to spend");
    await expect(told).toContainText("Nothing you chose has been taken away.");
    await ann.page.screenshot({ path: "test-results/house-rules-reach-player.png" });
    await told.getByRole("button", { name: "Edit" }).click();
    await expect(ann.page.locator(".wz-bar h1")).toHaveText(`Dicey: Editing ${sable.name}`);
    await ann.page.locator(".wz-steps").getByRole("button", { name: /^Attributes/ }).click();
    // Sixteen points now, where Sable spent fourteen: two are left
    await expect(ann.page.locator(".wz-budgets")).toContainText("2 of 16");
  });
});
