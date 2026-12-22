const { expect, test } = require("@playwright/test");
const { api, enter, play, signedIn, table } = require("./helpers");

// The GM's Timeline reads as what happened: the program's own working is
// folded, each roll is one line, keys are labels, and the whole record is
// there on asking (see The Timeline in PAGE.md).
test.describe("the Timeline in the table's words", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
    id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await player.page.getByRole("button", { name: /Swing/ }).click();
    await expect(player.page.locator(".log")).toContainText("Red swings:");
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("folds what changes nothing, and has each roll as one line", async () => {
    await gm.page.getByRole("button", { name: "Timeline", exact: true }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText("Red swings:");
    const lines = dialog.locator(".lines p");
    const shown = await lines.count();
    const text = await dialog.locator(".lines").innerText();
    // None of the program's marks: a tick's number, a condition read, a
    // value worked out, an event the engine sends, an arrow
    expect(text).not.toMatch(/\bt\d+\.p\d+\.\d+\b/);
    expect(text).not.toContain("condition effect");
    expect(text).not.toContain("engine.roll_");
    expect(text).not.toMatch(/\d -> \d/);
    expect(text).not.toMatch(/^value /m);
    // One line for the roll
    expect(text.match(/roll swing 1d20/g)).toHaveLength(1);

    // On asking, the whole record is there, and the page says how many were folded
    const more = dialog.getByRole("button", { name: /^Show everything \(\d+ more\)$/ });
    await expect(more).toBeVisible();
    const folded = Number((await more.textContent()).match(/\((\d+) more\)/)[1]);
    await more.click();
    await expect(dialog.getByRole("button", { name: "Show what happened" })).toBeVisible();
    await expect(dialog.locator(".lines p")).toHaveCount(shown + folded);
    await expect(dialog.locator(".lines")).toContainText("engine.roll_");
    await dialog.getByRole("button", { name: "Show what happened" }).click();
    await expect(dialog.locator(".lines p")).toHaveCount(shown);
  });

  test("an attribute is its label, and a change which changes nothing is folded", async () => {
    const answer = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const entries = answer.body.entries;
    for (const e of entries) {
      expect(Boolean(e.words) !== Boolean(e.quiet)).toBe(true);
      expect(e.text).toBeTruthy();
    }
    for (const e of entries.filter((x) => x.words)) {
      expect(e.words).not.toMatch(/ -> /);
      expect(e.words).not.toMatch(/\bt\d+\.p\d+/);
    }
    expect(entries.some((e) => e.quiet)).toBe(true);
  });
});
