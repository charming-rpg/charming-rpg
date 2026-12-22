// @ts-check
// The Editor's kinds take their own width, their longest line, within a
// share of the window, and a bar at their side makes them wider or
// narrower, dragged or by the arrow keys, kept in this browser (see The
// Editor in PAGE.md).

const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("the width of the Editor's kinds", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });
  test.afterAll(async () => {
    await gm?.context.close();
  });

  test("is their own, dragged or moved by the keys, and kept", async () => {
    await firstScreen(gm);
    const page = gm.page;
    await page.setViewportSize({ width: 1280, height: 720 });
    const name = `Splitter ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Duel" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    const kinds = page.getByRole("navigation", { name: "Kinds" });
    await expect(kinds.getByRole("button", { name: "Monster", exact: true })).toBeVisible();
    const wide = async () => Math.round((await kinds.boundingBox()).width);

    // Their own width: no line of theirs wider than they are, within a
    // share of the window and no narrower than the least
    const own = await wide();
    expect(own).toBeGreaterThanOrEqual(160);
    expect(own).toBeLessThanOrEqual(Math.round(1280 * 0.24) + 1);
    const lines = kinds.locator(".ed-kinds-list");
    expect(await lines.evaluate((n) => n.scrollWidth <= n.clientWidth)).toBe(true);

    // Dragged wider by the bar at their side
    const bar = page.getByRole("separator", { name: "Width of the kinds" });
    await expect(bar).toBeVisible();
    const at = await bar.boundingBox();
    await page.mouse.move(at.x + at.width / 2, at.y + 40);
    await page.mouse.down();
    await page.mouse.move(at.x + at.width / 2 + 60, at.y + 40, { steps: 4 });
    await page.mouse.move(at.x + at.width / 2 + 120, at.y + 40, { steps: 4 });
    await page.mouse.up();
    await expect.poll(wide).toBe(own + 120);
    await expect(bar).toHaveAttribute("aria-valuenow", String(own + 120));
    // The form moves over for them
    const form = page.locator(".ed-form");
    expect((await form.boundingBox()).x).toBeGreaterThan((await kinds.boundingBox()).x + own + 120);

    // By the keys: a little, or more with Shift
    await bar.focus();
    await page.keyboard.press("ArrowLeft");
    await expect.poll(wide).toBe(own + 104);
    await page.keyboard.press("Shift+ArrowRight");
    await expect.poll(wide).toBe(own + 168);

    // No wider than half the Editor, nor narrower than the least
    await page.mouse.move(at.x + at.width / 2, at.y + 40);
    await page.mouse.down();
    await page.mouse.move(1270, at.y + 40, { steps: 6 });
    await page.mouse.up();
    const layout = await page.locator(".ed-layout").boundingBox();
    expect(await wide()).toBeLessThanOrEqual(Math.round(layout.width / 2) + 1);
    await bar.focus();
    for (let i = 0; i < 40; i++) {
      await page.keyboard.press("Shift+ArrowLeft");
    }
    await expect.poll(wide).toBe(160);

    // Kept in this browser: the design opened again has them as left
    await page.keyboard.press("Shift+ArrowRight");
    await expect.poll(wide).toBe(224);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await expect(kinds.getByRole("button", { name: "Monster", exact: true })).toBeVisible();
    await expect.poll(wide).toBe(224);

    // Double-clicked, their own width again, and forgotten
    await bar.dblclick();
    await expect.poll(wide).toBe(own);
    expect(await page.evaluate(() => localStorage.getItem("charming.editor-kinds"))).toBeNull();
    // Home does the same
    await bar.focus();
    await page.keyboard.press("ArrowRight");
    await expect.poll(wide).toBe(own + 16);
    await page.keyboard.press("Home");
    await expect.poll(wide).toBe(own);

    // A narrow window has the kinds above the list, and no bar
    await page.setViewportSize({ width: 900, height: 720 });
    await expect(bar).toBeHidden();
    await page.setViewportSize({ width: 1280, height: 720 });

    const designs = (await api(gm, "GET", "/designs")).body.designs;
    const made = designs.find((d) => d.name === name);
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  });
});
