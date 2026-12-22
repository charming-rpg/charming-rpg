// The Editor's forms: a yes or no field offers its two values once, in
// words, with the default marked, and a hint in an empty field says it is
// one (see The Editor's flags and hints in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, signedIn } = require("./helpers");

test.describe("the Editor's flags and hints", () => {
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

  test("a flag offers Yes and No once, the default marked, and a hint reads as one", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Hints ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    const form = page.getByRole("region", { name: "Form" });
    await kinds.getByRole("button", { name: "Fighter", exact: true }).click();
    await page.getByRole("button", { name: "New fighter" }).click();
    await page.getByLabel("Name of the new fighter").fill("Hinted");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Hinted" })).toBeVisible();
    await asForm(form);

    // A flag: its two values once, the default said to be the default
    const flag = form.locator('select[data-field="DAZED"]');
    await expect(flag.locator("option")).toHaveText(["No (the default)", "Yes"]);
    await expect(flag.locator("option:checked")).toHaveText("No (the default)");
    await flag.selectOption({ label: "Yes" });
    await expect(page.locator(".kept")).toContainText("Saved");
    await expect(flag.locator("option:checked")).toHaveText("Yes");
    await flag.selectOption({ label: "No (the default)" });
    await expect(flag.locator("option:checked")).toHaveText("No (the default)");

    // The kinds' list has the screen's height to scroll in, with a find
    for (const [width, height] of [
      [1366, 768],
      [1920, 1080],
    ]) {
      await page.setViewportSize({ width, height });
      const room = await kinds.locator(".ed-kinds-list").evaluate((n) => parseFloat(getComputedStyle(n).maxHeight));
      expect(room, `${width}x${height}`).toBeGreaterThan(height * 0.75);
    }
    await expect(kinds.getByLabel("Find a kind")).toBeVisible();
    await page.setViewportSize({ width: 1280, height: 860 });

    // A hint says what an empty field means, not a value in it
    const hint = form.locator('input[data-field="LIF"]');
    await expect(hint).toHaveValue("");
    await expect(hint).toHaveAttribute("placeholder", "5 if left empty");

    // Its colour, in the light and the dark, is at least 4.5 to 1 on its field
    for (const scheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme: scheme });
      const ratio = await hint.evaluate((input) => {
        const channels = (text) => text.match(/[\d.]+/g).slice(0, 3).map(Number);
        const luminance = (rgb) => {
          const [r, g, b] = rgb.map((c) => {
            const x = c / 255;
            return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
          });
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const ink = luminance(channels(getComputedStyle(input, "::placeholder").color));
        const paper = luminance(channels(getComputedStyle(input).backgroundColor));
        return (Math.max(ink, paper) + 0.05) / (Math.min(ink, paper) + 0.05);
      });
      expect(ratio, scheme).toBeGreaterThanOrEqual(4.5);
    }
    await page.emulateMedia({ colorScheme: null });

    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });
});
