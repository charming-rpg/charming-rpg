// The GM's Timeline goes to its end, and follows play while open: a reader at
// the end is carried down, one scrolled up is told what is new (see The
// Timeline in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, enter, signedIn, table, worldId } = require("./helpers");

test.describe("the Timeline dialog", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  const place = async (id, name) => {
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "create", name, entity_type: "monster", location: "arena" })).status).toBe(200);
  };
  // The dialog's body scrolls under its title bar, not the dialog itself
  const fromEnd = (page) =>
    page.locator("#dialog-body").evaluate((d) => d.scrollHeight - d.scrollTop - d.clientHeight);

  test("goes to the end, follows a reader at the end, and counts for one who has scrolled up", async () => {
    const id = await table(gm, "duel_night", []);
    const tag = worldId("Mob").replace(/[^A-Za-z0-9]/g, "");
    for (let i = 0; i < 40; i += 1) {
      await place(id, `${tag}${i}`);
    }
    await enter(gm, id);
    await gm.page.getByRole("button", { name: "Timeline", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText(`${tag}39`);
    // It opens at its top, with a way to its end
    expect(await fromEnd(gm.page)).toBeGreaterThan(200);
    await dialog.getByRole("button", { name: "To the end" }).click();
    expect(await fromEnd(gm.page)).toBeLessThan(30);

    // At the end, a new entry is shown, and the reader is carried to it
    await place(id, `${tag}late`);
    await expect(dialog).toContainText(`${tag}late`);
    await expect.poll(() => fromEnd(gm.page)).toBeLessThan(30);
    await expect(dialog.locator(".timeline-new")).toHaveCount(0);

    // Scrolled up, the reader stays where they are, and is told how many are new
    await gm.page.locator("#dialog-body").evaluate((d) => {
      d.scrollTop = 0;
    });
    await place(id, `${tag}one`);
    await place(id, `${tag}two`);
    // Each edit is an entry or more
    await expect(dialog.locator(".timeline-new")).toHaveText(/^[2-9]\d* new entries below$/);
    expect(await gm.page.locator("#dialog-body").evaluate((d) => d.scrollTop)).toBe(0);
    await dialog.getByRole("button", { name: "To the end" }).click();
    await expect(dialog.locator(".timeline-new")).toHaveCount(0);
    expect(await fromEnd(gm.page)).toBeLessThan(30);
    await expect(dialog).toContainText(`${tag}two`);
  });
});
