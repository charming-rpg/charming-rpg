const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, passOn, play, signedIn, table } = require("./helpers");

// Who cannot act (see Who cannot act in docs/dsl/entity-types.md): a dazed fighter's actions are
// all unavailable for that one reason, which the list says once, with the
// actions folded under it (see Playing in docs/page/playing.md).
test.describe("who cannot act", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("the actions of one who cannot act are one line, folded", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    const actions = page.locator(".actions");

    // Able to act, each action is its own button and nothing is folded.
    await expect(actions.getByRole("button", { name: /Swing/ })).toBeEnabled();
    await expect(actions.locator("details.cannot-act")).toHaveCount(0);

    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: red, attribute: "DAZED", value: { kind: "bool", value: true } });

    // One line says why, and the actions are still to hand under it, unavailable.
    const fold = actions.locator("details.cannot-act");
    await expect(fold).toHaveCount(1);
    await expect(fold.locator("summary")).toHaveText("Red cannot act now");
    await fold.locator("summary").click();
    await expect(fold.getByRole("button", { name: /Swing/ })).toBeDisabled();
    await expect(fold.getByRole("button", { name: /Swing/ })).toContainText("Red cannot act now");
  });

  // A fight's Start ticks who is on the map now, and leaves out one who cannot
  // act, as a creature downed in the last fight, though it may be ticked
  test("Start an Encounter does not tick one who cannot act, but lists it", async () => {
    const id = await table(gm, "duel_night", [player]);
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    const before = (await api(gm, "GET", `/worlds/${id}/encounters/current`)).body;
    expect(before.ticked).toContain(red);
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: red, attribute: "DAZED", value: { kind: "bool", value: true } });
    const after = (await api(gm, "GET", `/worlds/${id}/encounters/current`)).body;
    expect(after.could).toContain(red);
    expect(after.ticked).not.toContain(red);
    await enter(gm, id);
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByLabel("Red")).not.toBeChecked();
    await dialog.getByLabel("Red").check();
    await dialog.getByRole("button", { name: "Start" }).click();
    await expect(gm.page.getByRole("button", { name: "End encounter" })).toBeVisible();
    await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: false });
  });

  // Actions used up are listed greyed, "Actions: needs 1, has 0", and a hand
  // of them hid the ones to take: they fold behind their count
  test("actions used up fold away behind a count", async ({ browser }) => {
    // Its own window keeps its own model, as the test changes what it reads
    const own = await signedIn(browser, "player", { model: "window" });
    const id = await table(gm, "duel_night", [own]);
    const { page } = own;
    const used = (body) => {
      const panel = body.panels.find((c) => c.kind === "actions");
      const first = panel.actions[0];
      for (const n of [1, 2, 3, 4]) {
        panel.actions.push({ ...first, action: `spent${n}`, label: `Spent ${n}`, unavailable: "Actions: needs 1, has 0", same_as: undefined });
      }
    };
    const read = (url) => url.pathname.endsWith("/views/play");
    await page.route(read, async (route) => {
      const response = await passOn(route);
      const body = await response.json();
      used(body);
      await route.fulfill({ response, json: body });
    });
    await play(own, id, "Red");
    const actions = page.locator(".actions");
    await expect(actions.getByRole("button", { name: /Swing/ })).toBeEnabled();
    const fold = actions.locator("details.used-up");
    await expect(fold).toHaveCount(1);
    await expect(fold.locator("summary")).toHaveText("4 used up");
    // Folded away, not among the ones to hand
    await expect(actions.getByRole("button", { name: /Spent 1/ })).toBeHidden();
    await fold.locator("summary").click();
    await expect(fold.getByRole("button", { name: /Spent 1/ })).toContainText("Actions: needs 1, has 0");
    await expect(fold.getByRole("button", { name: /Spent 4/ })).toBeDisabled();
    await page.unroute(read);
    expect(own.problems).toEqual([]);
    await own.context.close();
  });
});
