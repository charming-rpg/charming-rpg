// A library character's notes, what its game says its player writes, are
// written on its sheet in Your characters, as a world's sheet writes them;
// one in a world says they are written there, with a way in (see A
// character's notes in the library, in Markdown in notes in docs/page/module.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn, table, worldId } = require("./helpers");

test.describe("a library character's notes", () => {
  let gm, player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterAll(async () => {
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  test("are written on its sheet in the library, and kept", async () => {
    const name = worldId("Noted");
    const made = await api(player, "POST", "/characters", { system: "tryout", name, attributes: { MIGHT: { kind: "number", value: "3" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    const { page } = player;
    await firstScreen(player);
    const card = page.locator(".who").filter({ hasText: name });
    await card.getByRole("button", { name: `View ${name}` }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("tab", { name: "About" }).click();
    const story = dialog.getByLabel("Story", { exact: true });
    await story.fill("Born on the *marsh*.\n\n<b>Loud</b>");
    await dialog.getByRole("button", { name: "Save" }).click();
    // Markup is refused, as in a world, and said
    await expect(dialog.getByRole("status")).toContainText("Not saved: Story is plain text");
    await story.fill("Born on the *marsh*.\n\nA fisher's child.");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog.getByRole("status")).toHaveText("Saved.");
    await expect(dialog.getByLabel("Story as it reads").locator("em")).toHaveText("marsh");
    const kept = await api(player, "GET", `/characters/${made.body.id}`);
    expect(kept.body.attributes.STORY).toEqual({ kind: "string", value: "Born on the *marsh*.\n\nA fisher's child." });
    // Read again, the sheet has it
    await page.keyboard.press("Escape");
    await card.getByRole("button", { name: `View ${name}` }).click();
    await dialog.getByRole("tab", { name: "About" }).click();
    await expect(dialog.getByLabel("Story", { exact: true })).toHaveValue("Born on the *marsh*.\n\nA fisher's child.");
  });

  test("of one in a world are written in the world's copy, from its sheet here or there", async () => {
    const id = await table(gm, "tryout_turns", [player], "tryout");
    const name = worldId("Played");
    const made = await api(player, "POST", "/characters", { system: "tryout", name, attributes: { MIGHT: { kind: "number", value: "3" } } });
    expect(made.status).toBe(201);
    madeHere.push(made.body.id);
    expect((await api(player, "POST", `/worlds/${id}/seats/ash`, { library: made.body.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${made.body.id}/accept`)).status).toBe(200);
    // Between sessions: one is started and ended, and the notes still write
    expect((await api(gm, "POST", `/worlds/${id}/session`, { kind: "start" })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/session`, { kind: "end", played: ["ash"] })).status).toBe(200);
    const { page } = player;
    await firstScreen(player);
    const card = page.locator(".who").filter({ hasText: name });
    await expect(card.locator(".written-in-world")).toContainText(`Its story is written in ${id}, where it is played`);
    // The library's sheet writes it, into the world
    await card.getByRole("button", { name: `View ${name}` }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.locator(".in-world-sheet")).toContainText("is in a world");
    await dialog.getByRole("tab", { name: "About" }).click();
    await dialog.getByLabel("Story", { exact: true }).fill("Next time: the bridge.");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog.getByRole("status")).toHaveText("Saved.");
    const timeline = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    expect(JSON.stringify(timeline.body)).toContain("Next time: the bridge.");
    // Read again, the library's sheet has the world's
    await page.keyboard.press("Escape");
    await card.getByRole("button", { name: `View ${name}` }).click();
    await dialog.getByRole("tab", { name: "About" }).click();
    await expect(dialog.getByLabel("Story", { exact: true })).toHaveValue("Next time: the bridge.");
    await page.keyboard.press("Escape");
    // The world is the other way in
    await card.getByRole("button", { name: `Open ${id} to write ${name}'s story` }).click();
    await page.waitForFunction((w) => window.charming.session?.world === w, id);
    await expect(page.locator(".panel.characters")).toHaveCount(0);
    const written = await api(player, "PUT", `/worlds/${id}/entities/ash/attributes/STORY`, { value: "Met Bea on the road." });
    expect(written.body.kind).toBe("accepted");
    expect((await api(player, "POST", `/worlds/${id}/seats/ash/take-back`)).status).toBe(200);
    const back = await api(player, "GET", `/characters/${made.body.id}`);
    expect(back.body.attributes.STORY).toEqual({ kind: "string", value: "Met Bea on the road." });
  });
});
