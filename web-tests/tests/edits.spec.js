// Editing a finished character (see Editing a character in play in docs/engine/characters.md): in the library, in a world
// with the GM's approval, and an offer sent back.
const { test, expect } = require("@playwright/test");
const { api, enter, firstScreen, passOn, signedIn, worldId } = require("./helpers");

/** Makes a Dicey character through the API, as the page's own making is
 * tested in creation.spec.js: every attribute at 3 but Brawn and Finesse
 * at 4, Fencing 2, and a paring knife. */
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
  const rolled = await api(person, "POST", `/drafts/${draft.id}/steps/coin/roll`, { revision: draft.revision });
  draft = rolled.body;
  await choose("weapon", { picked: { chosen: ["paring_knife"] } });
  const done = await api(person, "POST", `/drafts/${draft.id}/finish`, {});
  expect(done.status, JSON.stringify(done.body)).toBe(201);
  return done.body;
}

/** A Dicey yard which the GM runs by hand, with `player` in it. Gives its
 * id. The rules run Dicey's yard, so the GM creates it as its GM. */
async function yard(gm, player) {
  const id = worldId("yard");
  const world = await api(gm, "POST", "/worlds", { id, name: id, system: "dicey", scenario: "dicey_start", seed: 1, role: "gm" });
  expect(world.status).toBe(201);
  const manual = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "gm", mode: "manual" });
  expect(manual.status).toBe(200);
  const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
  const joined = await api(player, "POST", `/worlds/${id}/join`, { code: invited.body.code });
  expect(joined.status).toBe(200);
  return id;
}

const step = (page, name) => page.locator(".wz-wide .wz-steps").getByRole("button", { name });
const button = (page, name) => page.getByRole("button", { name, exact: true });

/** The GM's People, read afresh. A GM with no character is shown it on
 * entering the world, to choose one; it is read once, so it is closed and
 * opened again to see what has come since. */
async function people({ page }, fresh = false) {
  const title = page.locator("#dialog-title");
  if (fresh) {
    await page.locator("#dialog-close").click();
    await expect(page.getByRole("dialog")).toBeHidden();
    await button(page, "People").click();
  }
  await expect(title).toHaveText("People");
}

/** Moves Fencing's two points to Lore in an open edit, and goes to Review. */
async function retrain(page) {
  await step(page, /^Skills/).click();
  await expect(page.locator(".wz-step h2")).toHaveText("Skills");
  for (const name of ["Lower Fencing", "Lower Fencing", "Raise Lore", "Raise Lore"]) {
    await button(page, name).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
  }
  await step(page, /^Review/).click();
  await expect(page.locator("#wz-change")).toContainText("Fencing 2 → 0");
  await expect(page.locator("#wz-change")).toContainText("Lore 0 → 2");
}

test.describe("editing a character", () => {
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

  test("in the library, a choice changes, and a fixed step cannot", async () => {
    const { page } = ann;
    const name = worldId("Sable");
    const sable = await made(ann, name);
    await firstScreen(ann);
    const row = page.locator("p.who").filter({ hasText: name });
    await row.getByRole("button", { name: "Edit" }).click();
    await expect(page.locator(".wz-bar h1")).toHaveText(`Dicey: Editing ${name}`);

    await step(page, /^Weapon/).click();
    await expect(page.locator(".wz-fixed legend")).toHaveText("Fixed once made");

    await retrain(page);
    await expect(page.locator("#wz-change")).toContainText("Play is kept");
    await page.getByRole("button", { name: "Apply" }).click();
    await expect(page.getByText(`${name} is changed.`)).toBeVisible();
    const read = await api(ann, "GET", `/characters/${sable.id}`);
    expect(read.body.attributes.LORE).toEqual({ kind: "number", value: "2" });
    expect(read.body.attributes.FENCING).toEqual({ kind: "number", value: "0" });
    expect(read.body.checked).toBe(sable.checked);
    expect(read.body.edits).toHaveLength(1);
  });

  test("an unfinished edit shows on its character, not as a second one among the unfinished", async () => {
    // A human QA pass: Bob was in both the library and the unfinished
    const { page } = ann;
    const name = worldId("Ash");
    await made(ann, name);
    await firstScreen(ann);
    const row = page.locator("p.who").filter({ hasText: name });
    await row.getByRole("button", { name: "Edit" }).click();
    await expect(page.locator(".wz-bar h1")).toHaveText(`Dicey: Editing ${name}`);
    await page.getByRole("button", { name: "Leave" }).click();
    const card = page.locator("p.who").filter({ hasText: name });
    await expect(card).toHaveCount(1);
    await expect(card).toContainText("An edit is unfinished");
    await expect(card.getByRole("button", { name: `Edit ${name}`, exact: true })).toHaveCount(0);
    // Its buttons, three now, stay within the card, as wide as the shelf
    // gives it (a narrower card had them run under the next)
    const edge = await card.boundingBox();
    for (const b of await card.getByRole("button").all()) {
      const at = await b.boundingBox();
      expect(at.x + at.width).toBeLessThanOrEqual(edge.x + edge.width);
    }
    await card.getByRole("button", { name: "Carry on editing" }).click();
    await expect(page.locator(".wz-bar h1")).toHaveText(`Dicey: Editing ${name}`);
    await page.getByRole("button", { name: "Leave" }).click();
    await page.locator("p.who").filter({ hasText: name }).getByRole("button", { name: `Throw away the edit of ${name}` }).click();
    await expect(page.locator("p.who").filter({ hasText: name })).not.toContainText("An edit is unfinished");
    await expect(page.locator("p.who").filter({ hasText: name }).getByRole("button", { name: `Edit ${name}`, exact: true })).toBeVisible();
  });

  test("in a world, an edit goes to the GM, who sends it back, then applies it", async ({ browser }) => {
    const { page } = ann;
    const gm = await signedIn(browser, "gm");
    const id = await yard(gm, ann);
    const sable = await made(ann, worldId("Sable"));
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${sable.id}/accept`)).status).toBe(200);

    await enter(ann, id);
    await page.getByRole("button", { name: "Sheet" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Edit" }).click();
    await expect(page.locator(".wz-bar h1")).toHaveText(`Dicey: Editing ${sable.name}`);
    await retrain(page);
    await page.getByRole("button", { name: "Send to the GM" }).click();
    await expect(page.locator(".said", { hasText: "Sent to the GM." })).toBeVisible();

    await enter(gm, id);
    await button(gm.page, "People").click();
    await people(gm);
    const request = gm.page.locator(".offer").filter({ hasText: sable.name });
    await expect(request).toContainText("Skills, Fencing 2 → 0, Lore 0 → 2");
    gm.page.removeAllListeners("dialog");
    gm.page.once("dialog", (d) => d.accept("Not mid-dungeon."));
    await request.getByRole("button", { name: "Send back" }).click();
    await expect(gm.page.locator(".offer").filter({ hasText: sable.name })).toHaveCount(0);

    await firstScreen(ann);
    await page.locator("p.who").filter({ hasText: `Editing ${sable.name}` }).getByRole("button", { name: "Carry on" }).click();
    await expect(page.getByText("Sent back by the GM: Not mid-dungeon.")).toBeVisible();
    await step(page, /^Review/).click();
    await page.getByRole("button", { name: "Send to the GM" }).click();
    await expect(page.locator(".said", { hasText: "Sent to the GM." })).toBeVisible();

    await people(gm, true);
    await gm.page.locator(".offer").filter({ hasText: sable.name }).getByRole("button", { name: "Apply" }).click();
    await expect(gm.page.locator(".offer").filter({ hasText: sable.name })).toHaveCount(0);
    // The draft has gone, as the edit is applied
    const { body } = await api(ann, "GET", "/drafts");
    expect(body.drafts.filter((d) => d.editing === sable.name)).toEqual([]);
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });

  test("a draft waiting for the GM says what became of it when Take it back is refused", async ({ browser }) => {
    const { page } = ann;
    const gm = await signedIn(browser, "gm");
    const id = await yard(gm, ann);
    const sable = await made(ann, worldId("Sable"));
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${sable.id}/accept`)).status).toBe(200);
    await enter(ann, id);
    await page.getByRole("button", { name: "Sheet" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Edit" }).click();
    await retrain(page);
    await page.getByRole("button", { name: "Send to the GM" }).click();
    await expect(page.locator(".said", { hasText: "Sent to the GM." })).toBeVisible();
    await firstScreen(ann);
    await page.locator("p.who").filter({ hasText: `Editing ${sable.name}` }).getByRole("button", { name: "Carry on" }).click();
    await expect(page.getByText("Sent to the GM, and waiting")).toBeVisible();

    // The GM answers while the page still says it waits
    const waiting = await api(gm, "GET", `/worlds/${id}/edit-requests`);
    expect(waiting.status).toBe(200);
    const sent = await api(gm, "POST", `/worlds/${id}/edit-requests/${waiting.body[0].id}/send-back`, { reason: "Not now." });
    expect(sent.status, JSON.stringify(sent.body)).toBe(200);
    await page.getByRole("button", { name: "Take it back" }).click();
    // Refused, and read again: the bar says what became of it
    await expect(page.getByText("Sent back by the GM: Not now.")).toBeVisible();
    await expect(page.getByText("Sent to the GM, and waiting")).toHaveCount(0);
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });

  test("the GM's bar says a character is offered, with Open People, and People names the seat, not its key", async ({ browser }) => {
    const gm = await signedIn(browser, "gm");
    const id = await yard(gm, ann);
    const sable = await made(ann, worldId("Sable"));
    await enter(gm, id);
    await expect(gm.page.locator(".waits").filter({ hasText: "is offered for" })).toHaveCount(0);
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);
    const told = gm.page.locator(".waits").filter({ hasText: `${sable.name} is offered for` });
    await expect(told).toBeVisible();
    // The seat is told by its name
    await expect(told).not.toContainText("first_hero");
    await told.getByRole("button", { name: "Open People" }).click();
    const offer = gm.page.locator(".offer").filter({ hasText: sable.name });
    await expect(offer).toContainText(/For .+, from /);
    await expect(offer).not.toContainText("first_hero");
    await offer.getByRole("button", { name: "Accept" }).click();
    await expect(gm.page.locator(".offer").filter({ hasText: sable.name })).toHaveCount(0);
    await gm.page.keyboard.press("Escape");
    // Answered, the bar has nothing to say of it
    await expect(gm.page.locator(".waits").filter({ hasText: "is offered for" })).toHaveCount(0);
    await gm.context.close();
  });

  test("People stays open, and reads again, on an offer another GM answered first", async ({ browser }) => {
    const gm = await signedIn(browser, "gm", { model: "window" });
    const id = await yard(gm, ann);
    const sable = await made(ann, worldId("Sable"));
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);
    await enter(gm, id);
    await button(gm.page, "People").click();
    await people(gm);
    const offer = gm.page.locator(".offer").filter({ hasText: sable.name });
    await expect(offer).toHaveCount(1);
    // Another GM answers it first, so the page's own answer is refused
    await gm.page.route("**/offers/*/accept", async (route) => {
      await passOn(route);
      await route.fulfill({ status: 404, json: { error: "there is no offer from that character; another GM answered it" } });
    });
    await offer.getByRole("button", { name: "Accept" }).click();
    await expect(gm.page.locator("#dialog-title")).toHaveText("People");
    await expect(gm.page.getByRole("dialog").locator(".said.error")).toBeVisible();
    await expect(gm.page.locator(".offer").filter({ hasText: sable.name })).toHaveCount(0);
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });

  test("the GM sends back an offer, saying why, and sees edits made away from the table", async ({ browser }) => {
    const { page } = ann;
    const gm = await signedIn(browser, "gm");
    const id = await yard(gm, ann);
    const sable = await made(ann, worldId("Sable"));
    const edit = (await api(ann, "POST", `/characters/${sable.id}/edit`)).body;
    let revision = edit.revision;
    for (const [id, value] of [["FENCING", "0"], ["LORE", "2"]]) {
      const said = await api(ann, "PUT", `/drafts/${edit.id}/steps/skills`, { revision, choice: { value: { id, value } } });
      expect(said.status, JSON.stringify(said.body)).toBe(200);
      revision = said.body.revision;
    }
    expect((await api(ann, "POST", `/drafts/${edit.id}/finish`, {})).status).toBe(200);
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);

    await enter(gm, id);
    await button(gm.page, "People").click();
    await people(gm);
    const offer = gm.page.locator(".offer").filter({ hasText: sable.name });
    await expect(offer).toContainText("Edited since it last played: Skills, Fencing 2 → 0, Lore 0 → 2");
    gm.page.removeAllListeners("dialog");
    gm.page.once("dialog", (d) => d.accept("Red needs a weapon for this one."));
    await offer.getByRole("button", { name: "Send back" }).click();
    await expect(gm.page.locator(".offer").filter({ hasText: sable.name })).toHaveCount(0);

    await firstScreen(ann);
    await expect(page.locator("p.who").filter({ hasText: sable.name })).toContainText(
      "Sent back by the GM of",
    );
    await expect(page.locator("p.who").filter({ hasText: sable.name })).toContainText("Red needs a weapon for this one.");
    expect(gm.problems).toEqual([]);
    await gm.context.close();
  });

  test("in a world, a card says Download is the library's copy", async ({ browser }) => {
    const gm = await signedIn(browser, "gm");
    const id = await yard(gm, ann);
    const sable = await made(ann, worldId("Sable"));
    expect((await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: sable.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${sable.id}/accept`)).status).toBe(200);
    await firstScreen(ann);
    const card = ann.page.locator("p.who").filter({ hasText: sable.name });
    await expect(card).toContainText("Download is the library's copy, as it was before it went into");
    await expect(card.getByRole("button", { name: `Download ${sable.name}` })).toBeVisible();
    await gm.context.close();
  });
});
