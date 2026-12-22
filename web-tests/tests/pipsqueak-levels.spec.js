// A Pipsqueak mouse gaining a level in the library, through the wizard (see Level up in
// content/systems/pipsqueak/advancement.charmrpg, SRD l.480-512): a d20 over each of STR, DEX and
// WIL, and Hit Dice, each rolled, with the rolls on the mouse.
const { test, expect } = require("@playwright/test");
const { api, firstScreen, signedIn, worldId } = require("./helpers");

/** Makes a mouse through the API, as the page's own making is tested in pipsqueak-creation.spec.js:
 * every roll rolled, the first of what is chosen, and the scores as rolled. */
async function mouse(person, name) {
  let draft = (await api(person, "POST", "/drafts", { system: "pipsqueak" })).body;
  const send = async (method, path, body) => {
    const said = await api(person, method, `/drafts/${draft.id}${path}`, body);
    expect(said.status, `${path}: ${JSON.stringify(said.body)}`).toBeLessThan(300);
    if (said.body.steps) draft = said.body;
  };
  const roll = (id) => send("POST", `/steps/${id}/roll`, { revision: draft.revision });
  const put = (id, choice) => send("PUT", `/steps/${id}`, { revision: draft.revision, choice });
  await roll("roll_scores");
  const thrown = draft.steps.find((s) => s.id === "roll_scores").roll.result.each.map((e) => e.total);
  for (const [i, id] of ["MAX_STR", "MAX_DEX", "MAX_WIL"].entries()) {
    await put("scores", { value: { id, value: String(thrown[i]) } });
  }
  await roll("roll_hp");
  await roll("roll_pips");
  // What the background asks for comes as steps are made live: until nothing is owed
  for (let guard = 0; guard < 40; guard += 1) {
    const owed = draft.steps.find((s) => s.id !== "name" && s.id !== "review" && s.unfinished?.length);
    if (!owed) break;
    if (owed.kind === "roll") await roll(owed.id);
    else if (owed.kind === "choose") {
      const { body } = await api(person, "GET", `/drafts/${draft.id}/steps/${owed.id}/options`);
      const first = body.options.find((o) => !o.unavailable);
      await put(owed.id, { picked: { chosen: [first.id] } });
    } else throw new Error(`a ${owed.kind} step ${owed.id} is owed`);
  }
  await put("name", { text: { text: name } });
  const done = await api(person, "POST", `/drafts/${draft.id}/finish`, {});
  expect(done.status, JSON.stringify(done.body)).toBe(201);
  return done.body;
}

const button = (page, name) => page.getByRole("button", { name, exact: true });
const heading = (page) => page.locator(".wz-step h2");

test.describe("a mouse levelling up", () => {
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

  test("in the library, a level is gained by rolling each step of the wizard", async () => {
    const { page } = ann;
    const name = worldId("Wren");
    const wren = await mouse(ann, name);
    const was = (await api(ann, "GET", `/characters/${wren.id}`)).body.attributes;
    await firstScreen(ann);
    await page.locator("p.who").filter({ hasText: name }).getByRole("button", { name: `Gain a level for ${name}` }).click();
    for (const label of ["STR", "DEX", "WIL", "Hit Dice"]) {
      await expect(heading(page)).toHaveText(label);
      await page.locator("button.main", { hasText: /^Roll / }).click();
      await expect(page.locator(".wz-throw, .wz-die").first()).toBeVisible();
      await button(page, "Next").click();
    }
    await expect(heading(page)).toHaveText("Review");
    await button(page, "Apply").click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();

    const now = (await api(ann, "GET", `/characters/${wren.id}`)).body.attributes;
    expect(now.LEVEL).toEqual({ kind: "number", value: "2" });
    // An attribute rises by one if the d20 is over it, never falls; HP is at least one more
    for (const a of ["MAX_STR", "MAX_DEX", "MAX_WIL"]) {
      const before = Number(was[a].value);
      expect([before, before + 1]).toContain(Number(now[a].value));
      expect(Number(now[a.replace("MAX_", "")].value)).toBe(Number(now[a].value));
    }
    expect(Number(now.MAX_HP.value)).toBeGreaterThanOrEqual(Number(was.MAX_HP.value) + 1);
    expect(Number(now.HP.value)).toBe(Number(now.MAX_HP.value));
  });
});
