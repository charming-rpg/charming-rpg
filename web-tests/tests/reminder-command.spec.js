// A rule's `remind` leaves the GM a note which offers a command (see `remind` in docs/dsl/effects.md):
// it waits in the Reminders with a button which opens the command's dialog, as a table's Roll does
// (see Reminders in docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

test.describe("a reminder which offers a command", () => {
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

  test("shows its words and its button, which runs the command, and stays until Done", async () => {
    const id = await table(gm, "lookout_post", [], "lookout");
    const wren = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.find((e) => e.name === "Wren").id;
    await enter(gm, id);
    const done = await api(gm, "POST", `/worlds/${id}/commands`, { command: "overhear", on: [wren] });
    expect(done.status).toBe(200);
    // What the API says of it, for a client
    const waiting = (await api(gm, "GET", `/worlds/${id}/reminders`)).body.reminders;
    expect(waiting).toHaveLength(1);
    expect(waiting[0].command).toEqual({ name: "decide", label: "Decide what it is", on: [wren] });
    // And the card of what waits: its heading, its words and the button
    const note = gm.page.locator(".map-reminder").filter({ hasText: "Wren hears a whisper." });
    await expect(note).toContainText("Something stirs: decide what it is.");
    await note.getByRole("button", { name: "Decide what it is" }).click();
    // Titled as the note's button is, not "Decide: Wren" by the command's label and the one it is run on
    // (batch 58: the players read "Reaction: Nettle Whitlow" of a creature's roll), and Secret is ticked
    // to begin with, as the roll is the GM's to decide on before the table reads it
    const dialog = gm.page.getByRole("dialog", { name: "Decide what it is", exact: true });
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole("checkbox", { name: /Secret/ })).toBeChecked();
    await dialog.getByRole("button", { name: "Decide", exact: true }).click();
    await expect(dialog).toBeHidden();
    // The command ran, and the note waits for Done as any does
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log").getByText("Wren learns what it was.")).toHaveCount(1);
    await expect(note).toBeVisible();
    await note.getByRole("button", { name: "Done" }).click();
    await expect(note).toBeHidden();
  });
});
