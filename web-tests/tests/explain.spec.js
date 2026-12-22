const { expect, test } = require("@playwright/test");
const { api, choose, enter, play, settled, signedIn, table } = require("./helpers");

// Explain: attribute provenance (see Explain in docs/engine/explain.md). A value on a sheet says how
// it was worked out, showing a player only what they may see.
test.describe("why a value is what it is", () => {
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

  test("a value which reads one thing says what and whose, in words, not in a circle", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    // Pace is Stride, no more: "60, from: 60 Red's Stride" said it twice
    await page.getByRole("button", { name: "Why is Pace 60?" }).click();
    const why = page.getByRole("region", { name: "Why Pace is 60" });
    await expect(why).toContainText("60, from:");
    await expect(why.locator(".why-reads li")).toHaveText(["60 Stride from Red"]);
    await expect(why).not.toContainText("Red's Stride");
    // And it still opens, to say how Stride came to be
    await why.getByRole("button", { name: "Stride from Red" }).click();
    await expect(why.locator(".why-sub")).toContainText("60, as it started");
  });

  test("a player sees what a value read, a hidden part as hidden, and a bonus", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();

    // 10, Stride 60 halved twice over, and the GM's Omen
    await page.getByRole("button", { name: "Why is Defence 13?" }).click();
    const why = page.getByRole("region", { name: "Why Defence is 13" });
    await expect(why).toContainText("13, from:");
    await expect(why).toContainText("60 Red's Stride");
    await expect(why).toContainText("something you cannot see");
    // It reads what the player may not see, so it is not told as a sum,
    // whose terms would tell Omen's value
    await expect(why.locator(".why-terms")).toHaveCount(0);
    await expect(why).not.toContainText("Omen");
    await expect(why).not.toContainText("OMEN");
    await expect(page.getByRole("button", { name: "Why is Defence 13?" })).toHaveAttribute("aria-expanded", "true");

    // Stride explains in turn, beneath its line, and closes again
    const stride = why.getByRole("button", { name: "Red's Stride" });
    await stride.click();
    await expect(why.locator(".why-sub")).toContainText("60, as it started");
    await stride.click();
    await expect(why.locator(".why-sub")).toHaveCount(0);

    // Reach reads only what the player sees, so it adds up, a term to a
    // line; the formula is the author's, and the GM's alone
    await page.getByRole("button", { name: "Why is Reach 3?" }).click();
    const reach = page.getByRole("region", { name: "Why Reach is 3" });
    await expect(reach).toContainText("3, adding up:");
    await expect(reach).not.toContainText("3 from");
    await expect(reach.locator(".why-terms li")).toHaveText(["2 Red's Stride 60", "+1"]);
    await expect(reach.locator("details.why-formula")).toHaveCount(0);
    await expect(reach).not.toContainText("Formula");

    // Guarded adds 2, and the explanation left open is there again, worked
    // out afresh, when the sheet is
    // One is open at a time, so ask Defence again
    await page.getByRole("button", { name: "Why is Defence 13?" }).click();
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: /^Guard$/ }).click();
    await page.getByRole("button", { name: "Sheet" }).click();
    const guarded = page.getByRole("region", { name: "Why Defence is 15" });
    await expect(guarded).toContainText("+2 Guarded");
  });

  test("Explain opens over the page, and moves nothing of it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const defence = page.getByRole("button", { name: "Why is Defence 13?" });
    const reach = page.getByRole("button", { name: "Why is Reach 3?" });
    const before = [await defence.boundingBox(), await reach.boundingBox()];
    await defence.click();
    const why = page.getByRole("region", { name: "Why Defence is 13" });
    await expect(why).toContainText("13, from:");
    await expect.poll(async () => (await why.locator("xpath=..").boundingBox())?.height ?? 0).toBeGreaterThan(40);
    // It is over the page, a popover, and under what asked
    const box = await why.locator("xpath=..").boundingBox();
    expect(await why.locator("xpath=..").evaluate((n) => getComputedStyle(n).position)).toBe("fixed");
    const view = page.viewportSize();
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(view.width);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(view.height);
    // Nothing moved or stretched
    expect(await defence.boundingBox()).toEqual(before[0]);
    expect(await reach.boundingBox()).toEqual(before[1]);
    for (const [width, height] of [[1366, 768], [1920, 1080]]) {
      await page.setViewportSize({ width, height });
      await settled(page);
      await page.screenshot({ path: `test-results/shots/explain-player-${width}.png` });
    }
    // The sheet closed with it open, it is placed no more: nothing is
    // asked of each frame, though it stays open for the sheet's return
    await page.getByRole("button", { name: "Close" }).click();
    await expect(why).toBeHidden();
    const frames = await page.evaluate(async () => {
      const ask = window.requestAnimationFrame.bind(window);
      let asked = 0;
      window.requestAnimationFrame = (f) => {
        asked += 1;
        return ask(f);
      };
      await new Promise((done) => setTimeout(done, 500));
      window.requestAnimationFrame = ask;
      return asked;
    });
    expect(frames).toBeLessThan(5);
    // The sheet back, the explanation is too, placed under what asked
    await page.getByRole("button", { name: "Sheet" }).click();
    await expect(why).toBeVisible();
    await expect
      .poll(async () => {
        const [popover, asker] = [await why.locator("xpath=..").boundingBox(), await defence.boundingBox()];
        // Under it, over it, or, in a dialog with no room for either, beside it
        return Math.abs(popover.y - (asker.y + asker.height)) < 12 || popover.y + popover.height <= asker.y || popover.x >= asker.x + asker.width;
      })
      .toBe(true);
  });

  // The popover is kept inside the window and the dialog which holds the
  // sheet, and off the value it explains
  test("Explain on a sheet stays inside the sheet's dialog and the window, and off its value", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const dialog = page.getByRole("dialog");
    for (const [width, height] of [[1366, 768], [1920, 1080], [1000, 600]]) {
      await page.setViewportSize({ width, height });
      for (const name of ["Why is Defence 13?", "Why is Reach 3?", "Why is Life (most) 20?"]) {
        const asker = page.getByRole("button", { name }).first();
        if ((await asker.count()) === 0) {
          continue;
        }
        await asker.scrollIntoViewIfNeeded();
        await asker.click();
        const box = page.locator(".why-box:not(:empty)").first();
        await expect(box).toBeVisible();
        await settled(page);
        const [b, d, a] = [await box.boundingBox(), await dialog.boundingBox(), await asker.boundingBox()];
        expect(b.x, `${name} at ${width}`).toBeGreaterThanOrEqual(Math.max(0, d.x) - 1);
        expect(b.y, `${name} at ${width}`).toBeGreaterThanOrEqual(Math.max(0, d.y) - 1);
        expect(b.x + b.width, `${name} at ${width}`).toBeLessThanOrEqual(Math.min(width, d.x + d.width) + 1);
        expect(b.y + b.height, `${name} at ${width}`).toBeLessThanOrEqual(Math.min(height, d.y + d.height) + 1);
        // Not over the value it explains
        const apart = b.y >= a.y + a.height - 1 || b.y + b.height <= a.y + 1 || b.x >= a.x + a.width || b.x + b.width <= a.x;
        expect(apart, `${name} at ${width} is over its value`).toBe(true);
        await page.screenshot({ path: `test-results/shots/explain-dialog-${width}-${name.replace(/\W+/g, "_")}.png` });
        await asker.click();
      }
    }
  });

  test("the GM's Explain, from the chosen one, moves neither the chosen one's panel nor the value beside it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await choose(gm, "Red");
    const edit = gm.page.locator(".detail details.edit-values");
    await edit.locator("> summary").click();
    // The chosen one's panel, as the map is, is what Explain must not push
    const ground = gm.page.locator(".detail");
    await expect(ground).toBeVisible();
    const life = edit.getByRole("button", { name: "Why is Life 5?" });
    // Clicking may scroll the page, so measure the panel's size and where the value is in it
    const measure = async () => {
      const [g, l] = [await ground.boundingBox(), await life.boundingBox()];
      return { height: g.height, width: g.width, lifeAt: l.y - g.y, lifeSize: [l.width, l.height] };
    };
    await life.scrollIntoViewIfNeeded();
    const before = await measure();
    await life.click();
    const why = gm.page.getByRole("region", { name: "Why Life is 5" });
    await expect(why).toContainText("5, as it started");
    expect(await measure()).toEqual(before);
    // It is in view, under the value it explains
    const popover = await why.locator("xpath=..").boundingBox();
    const value = await life.boundingBox();
    const view = gm.page.viewportSize();
    expect(popover.y).toBeGreaterThanOrEqual(0);
    expect(popover.y + popover.height).toBeLessThanOrEqual(view.height);
    expect(Math.abs(popover.y - (value.y + value.height))).toBeLessThan(12);
    await gm.page.screenshot({ path: `test-results/shots/explain-gm.png` });
    await gm.page.keyboard.press("Escape");
    await expect(why).toBeHidden();
    await expect(life).toBeFocused();
  });

  test("the GM sees the formula, and what is hidden from the player", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    await choose(gm, "Red");
    // Red's stored values, folded behind its sheet (see The GM's table on the page in docs/page/gm-screen.md)
    await gm.page.locator(".detail details.edit-values > summary").click();
    await gm.page.locator(".detail details.edit-values").getByRole("button", { name: "Why is Life 5?" }).click();
    await expect(gm.page.getByRole("region", { name: "Why Life is 5" })).toContainText("5, as it started");
    // The GM is sent the formula, and the player is not (the GM's page
    // folds it under Formula, closed)
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const red = list.find((e) => e.name === "Red").id;
    const theirs = (await api(player, "GET", `/worlds/${id}/entities/${red}/explain/REACH`)).body;
    expect(theirs.start.formula).toBeUndefined();
    const ours = (await api(gm, "GET", `/worlds/${id}/entities/${red}/explain/REACH`)).body;
    expect(ours.start.formula).toBe("floor(self.STRIDE / 30) + 1");
    // Escape closes them, outside a dialog
    await gm.page.keyboard.press("Escape");
    await expect(gm.page.getByRole("region", { name: "Why Life is 5" })).toBeHidden();
    await expect(gm.page.locator(".detail details.edit-values").getByRole("button", { name: "Why is Life 5?" })).toHaveAttribute("aria-expanded", "false");
  });
});
