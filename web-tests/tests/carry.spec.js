const { expect, test } = require("@playwright/test");
const { asked, enter, signedIn, table, worldList } = require("./helpers");

// What a thing carries is counted by size, and one thing may fill two slots
// (see Sizes and Filling several slots in docs/dsl/containers.md): the GM's list says how
// full a pack is, and when it is over, and what fills a second slot.
test.describe("what a thing carries", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("the GM's list says how full the pack is, its sizes, and what fills two slots", async () => {
    const id = await table(gm, "carry_pip", [], "carry");
    await enter(gm, id);
    const list = await worldList(gm);
    const holds = list.locator("details.holds").filter({ hasText: "What Pip has" });
    await expect(holds.locator("summary")).toHaveText("What Pip has (3)");
    await holds.locator("summary").click();
    // 3 and 2 slots in a pack of 4: over, and marked so
    const full = holds.locator(".holds-label.over");
    await expect(full).toHaveText("Pack: 5 of 4 (over)");
    await expect(holds.locator(".holds-label")).toHaveCount(2);
    const lines = holds.locator("li.pick");
    await expect(lines.filter({ hasText: "Chest" })).toContainText("size 3");
    await expect(lines.filter({ hasText: "Rope" })).toContainText("size 2");
    // The axe is in the main paw, and fills the off paw too
    await expect(lines.filter({ hasText: "Axe" })).toContainText("also fills Off paw");
  });

  // A status which holds a thing where it is refuses the GM's Move, and says
  // why, and the GM can move it anyway (see Held in place in docs/dsl/statuses.md)
  test("a cursed thing will not leave, unless the GM moves it anyway", async () => {
    const id = await table(gm, "carry_pip", [], "carry");
    await enter(gm, id);
    // The axe is in Pip's paw, so it is chosen from what Pip has
    const list = await worldList(gm);
    const has = list.locator("details.holds").filter({ hasText: "What Pip has" });
    await has.locator("summary").click();
    await has.locator("li.pick").filter({ hasText: "Axe" }).getByRole("button", { name: /^Axe/ }).first().click();
    await expect(gm.page.locator(".detail h3").first()).toHaveText("Axe");
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("curse");
    await gm.page.getByRole("button", { name: "Start Cursed" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Cursed");
    await gm.page.locator(".detail").getByRole("button", { name: "Move", exact: true }).click();
    const form = gm.page.getByRole("dialog");
    await form.getByLabel("To").selectOption({ label: "Pip" });
    await form.getByLabel("Slot or container").selectOption({ label: "Pack" });
    await form.getByRole("button", { name: "Move", exact: true }).click();
    await expect.poll(async () => (await asked(gm.page)).length).toBeGreaterThan(0);
    const [question] = await asked(gm.page);
    expect(question.text).toContain("Axe is cursed, and will not leave Pip's paw.");
    expect([question.yes, question.no]).toEqual(["Move it anyway", "Do not move"]);
    // The helpers answer yes: it is in the pack now
    await expect(gm.page.locator(".detail")).toContainText("in Pip's pack");
  });
});
