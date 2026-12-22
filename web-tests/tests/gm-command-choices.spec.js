const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

// A command's choices which read the one it is for (see Commands in
// docs/dsl/commands.md): Duel's Drill offers hours up to a fighter's level.
test.describe("a command's choices which read the one it is for", () => {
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

  const openDrill = (names) => openCommand(names, "Drill");

  const openCommand = async (names, label) => {
    await gmTab(gm, "The world");
    for (const name of names) {
      await gm.page.getByRole("checkbox", { name: `Select ${name}` }).check();
    }
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog", { name: "Run a command" });
    await dialog.getByRole("searchbox", { name: "Find command" }).fill(label.toLowerCase());
    await dialog.getByRole("button", { name: label, exact: true }).click();
    return dialog;
  };

  const hours = (dialog) => dialog.getByRole("combobox", { name: "Hours" });

  test("one is offered its own, and several what holds for every one", async () => {
    const id = await table(gm, "duel_own", []);
    await enter(gm, id);
    // Blue, level 3, is offered 1 to 3, and starts at its level
    let dialog = await openDrill(["Blue"]);
    await expect(hours(dialog).locator("option")).toHaveText(["1", "2", "3"]);
    await expect(hours(dialog)).toHaveValue(JSON.stringify({ kind: "number", value: "3" }));
    await dialog.getByRole("button", { name: "Close" }).click();
    await gm.page.getByRole("checkbox", { name: "Select Blue" }).uncheck();

    // Red, level 1, is offered 1 alone; both, what holds for both, said
    dialog = await openDrill(["Red", "Blue"]);
    await expect(hours(dialog).locator("option")).toHaveText(["1"]);
    const each = dialog.locator(".each-own");
    await expect(each).toContainText("only what is open to every one of them is offered");
    await expect(each.locator("li")).toHaveText(["Red: 1", "Blue: 1, 2, 3"]);

    // Run, it gives each the hours, in fame
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog).toBeHidden();
    const fame = async (name) => {
      const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
      const row = list.find((e) => e.name === name);
      return (await api(gm, "GET", `/worlds/${id}/entities/${row.id}`)).body.attributes.FAME.value;
    };
    expect(await fame("Red")).toBe("1");
    expect(await fame("Blue")).toBe("1");
  });

  test("a choice whose default is null starts with nothing chosen, and is asked for", async () => {
    const id = await table(gm, "duel_own", []);
    await enter(gm, id);
    const whom = (dialog) => dialog.getByRole("combobox", { name: "Whom" });
    // Blue has one of a lower level to dare, so starts at them
    let dialog = await openCommand(["Blue"], "Dare");
    await expect(whom(dialog).locator("option")).toHaveText(["Red"]);
    await dialog.getByRole("button", { name: "Close" }).click();
    await gm.page.getByRole("checkbox", { name: "Select Blue" }).uncheck();

    // Red has none, so nothing is chosen, and nothing runs until it is
    dialog = await openCommand(["Red"], "Dare");
    await expect(whom(dialog).locator("option")).toHaveText(["Choose...", "Blue"]);
    await expect(whom(dialog)).toHaveValue("");
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog.getByRole("alert")).toHaveText("Choose whom.");
    await expect(whom(dialog)).toBeFocused();
    await whom(dialog).selectOption("Blue");
    await dialog.getByRole("button", { name: "Run" }).click();
    await expect(dialog).toBeHidden();
  });

  test("the API gives each one's own, and skips one a value is not for", async () => {
    const id = await table(gm, "duel_own", []);
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const [red, blue] = ["Red", "Blue"].map((n) => list.find((e) => e.name === n).id);
    const got = (await api(gm, "GET", `/worlds/${id}/commands?on=${red},${blue}`)).body.commands;
    const hoursParam = got.find((c) => c.command === "drill").params[0];
    expect(hoursParam.reads_self).toBe(true);
    expect(hoursParam.options).toEqual([{ kind: "number", value: "1" }]);
    expect(hoursParam.each.map((e) => e.options.length)).toEqual([1, 3]);
    const ran = (
      await api(gm, "POST", `/worlds/${id}/commands`, { command: "drill", on: [red, blue], values: { hours: { kind: "number", value: "3" } } })
    ).body;
    expect(ran.skipped.map((s) => s.entity)).toEqual([red]);
    expect(JSON.stringify(ran.skipped[0].reason)).toContain("Hours must be one of 1 for Red.");
  });
});
