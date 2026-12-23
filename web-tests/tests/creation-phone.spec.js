// Making a character on a phone (see Previews and Help in docs/page/making-a-character.md): what a
// choice does is not for a pointer alone, a long text does not cover the next
// card, and the count of steps does not say a total which grows.
const { test, expect } = require("@playwright/test");
const { api, passOn, signedIn } = require("./helpers");

async function makeOne(page, game) {
  await page.getByRole("button", { name: "Make a character" }).click();
  await page.getByRole("button", { name: new RegExp(`^Make a ${game}`) }).click();
  await expect(page.locator(".wz-step h2")).toHaveText("Name");
}
const next = (page) => page.getByRole("button", { name: "Next", exact: true });

/** Duel's tricks, and eight more with a long help each, so the step is a
 * list, not a few cards which show all they have. */
async function manyTricks(page) {
  await page.route("**/steps/trick/options**", async (route) => {
    const answer = await passOn(route);
    const body = await answer.json();
    const feint = body.options.find((o) => o.id === "feint");
    for (let i = 1; i <= 8; i++) {
      body.options.push({ ...feint, id: `more_${i}`, label: `Trick ${i}`, card: null, short: `Short ${i}.`, help: `The long help of trick ${i}.`, chosen: false });
    }
    body.total = body.options.length;
    await route.fulfill({ response: answer, json: body });
  });
  await page.reload();
}

for (const [name, options] of [
  ["a pointer at a phone's width", { viewport: { width: 390, height: 844 } }],
  ["a touch screen", { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }],
]) {
  test.describe(`making a character with ${name}`, () => {
    let ann;
    test.beforeEach(async ({ browser }) => {
      ann = await signedIn(browser, "player", { model: "window", ...options });
    });
    test.afterEach(async () => {
      expect(ann.problems).toEqual([]);
      const { body } = await api(ann, "GET", "/drafts");
      for (const { id } of body.drafts) {
        await api(ann, "DELETE", `/drafts/${id}`);
      }
      await ann.context.close();
    });

    test("pointing at a card does not lay its long help over the next, and More reads it in place", async () => {
      const { page } = ann;
      await manyTricks(page);
      await makeOne(page, "Duel");
      await page.getByLabel("Name").fill("Vale");
      await next(page).click();
      await expect(page.locator(".wz-step h2")).toHaveText("Trick");
      const rows = page.locator(".wz-pick-row").filter({ has: page.locator(".wz-pick > strong", { hasText: /^Trick [12]$/ }) });
      const first = rows.nth(0);
      const second = rows.nth(1);
      await first.locator(".wz-pick").hover();
      await first.locator(".wz-pick").focus();
      // Nothing is drawn over the next card, which is what is tapped next
      await expect(first.locator(".wz-more")).toBeHidden();
      const first_ = await first.boundingBox();
      const second_ = await second.boundingBox();
      expect(second_.y).toBeGreaterThanOrEqual(first_.y + first_.height - 1);
      // More is how it is read, in the card, and moves the next down
      await first.getByRole("button", { name: "More about Trick 1" }).click();
      await expect(first.locator(".wz-more")).toBeVisible();
      await expect(first.locator(".wz-more")).toHaveText("The long help of trick 1.");
      const after = await first.boundingBox();
      const secondAfter = await second.boundingBox();
      expect(secondAfter.y).toBeGreaterThanOrEqual(after.y + after.height - 1);
      expect(after.height).toBeGreaterThan(first_.height);
    });

    test("on a wide screen it is still laid over the options under it, without moving them", async () => {
      const { page } = ann;
      await manyTricks(page);
      await makeOne(page, "Duel");
      await page.getByLabel("Name").fill("Vale");
      await next(page).click();
      await expect(page.locator(".wz-step h2")).toHaveText("Trick");
      await page.setViewportSize({ width: 1366, height: 768 });
      const rows = page.locator(".wz-pick-row").filter({ has: page.locator(".wz-pick > strong", { hasText: /^Trick [12]$/ }) });
      const second = await rows.nth(1).boundingBox();
      await rows.nth(0).locator(".wz-pick").hover();
      const long = rows.nth(0).locator(".wz-more");
      // Only where a pointer can point: a touch screen shows it by its More
      const pointer = await page.evaluate(() => matchMedia("(hover: hover)").matches);
      if (pointer) {
        await expect(long).toBeVisible();
        expect(await long.evaluate((n) => getComputedStyle(n).position)).toBe("absolute");
        expect(await rows.nth(1).boundingBox()).toEqual(second);
      }
    });
  });
}

test.describe("making a character on a touch screen", () => {
  let ann;
  test.beforeEach(async ({ browser }) => {
    ann = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  });
  test.afterEach(async () => {
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test("the steps say where one is, not a total which grows as choices open steps", async () => {
    const { page } = ann;
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").fill("Pip");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Calling");
    const narrow = page.locator(".wz-narrow").first();
    const summary = narrow.locator("summary");
    await expect(summary).toHaveText("Step 2: Calling");
    await narrow.locator("summary").tap();
    const said = narrow.locator(".wz-steps-so-far");
    const before = Number((await said.textContent()).match(/^(\d+) steps so far/)[1]);
    // A Medic has a step of its own: the count grows, the words do not claim it
    await page.locator(".wz-pick").filter({ hasText: "Medic" }).tap();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(summary).toHaveText("Step 2: Calling");
    await expect(said).toHaveText(new RegExp(`^${before + 1} steps so far`));
    expect(await said.textContent()).toContain("may add more");
    await expect(summary).not.toContainText(/ of \d/);
  });
});

// A choice which brings a budget adds a line to the bar at the top, and the
// cards under it went down 27px and stayed there.
for (const scrolled of [0, 60]) {
  test(`a budget coming into the bar does not move the step under the finger, the page scrolled ${scrolled}`, async ({ browser }) => {
    const ann = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    const { page } = ann;
    await makeOne(page, "Tryout");
    const name = page.getByLabel("Name", { exact: true });
    // A hero called Pauper has no coin, so no budget
    await name.fill("Pauper");
    await expect(page.locator("#wz-budgets")).toHaveCount(0);
    // A page which scrolls, as a step of many cards makes it: a fifth edition game's
    // backgrounds are 2,100px, and this step is one field
    await page.locator("#wz-step").evaluate((n) => {
      n.style.minHeight = "1400px";
    });
    await page.evaluate((y) => window.scrollTo(0, y), scrolled);
    await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(scrolled);
    const tall = () => page.locator("#wz-bar").evaluate((n) => n.offsetHeight);
    const top = () => name.evaluate((n) => Math.round(n.getBoundingClientRect().top));
    const before = { tall: await tall(), top: await top() };
    await name.evaluate((n) => {
      n.value = "Pip";
      n.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await expect(page.locator("#wz-budgets")).toHaveCount(1);
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    expect(await tall(), "the bar grew").toBeGreaterThan(before.tall);
    expect(Math.abs(await top() - before.top)).toBeLessThanOrEqual(1);
    // Gone again, the step is still where it was
    await name.evaluate((n) => {
      n.value = "Pauper";
      n.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await expect(page.locator("#wz-budgets")).toHaveCount(0);
    expect(Math.abs(await top() - before.top)).toBeLessThanOrEqual(1);
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });
}

// A choice saved says "Saving", then "Saved", and the bar across the top once
// wrapped to another number of lines for each, so the button just pressed
// moved 30 pixels for a frame and a tap or a click found it "not stable".
for (const [width, height] of [[390, 844], [820, 420]]) {
  test(`a button pressed in the maker does not move as the choice is saved, at ${width} by ${height}`, async ({ browser }) => {
    const ann = await signedIn(browser, "player", { model: "window", viewport: { width, height } });
    const { page } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Jit");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    for (let i = 0; i < 3; i++) {
      const moved = await page.evaluate(async () => {
        const button = document.querySelector('[aria-label="Raise Brawn"]');
        const top = () => Math.round(button.getBoundingClientRect().top * 10);
        const first = top();
        let moves = 0;
        button.click();
        const t0 = performance.now();
        while (performance.now() - t0 < 800) {
          if (top() !== first) {
            moves++;
          }
          await new Promise((done) => requestAnimationFrame(done));
        }
        return moves;
      });
      expect(moved).toBe(0);
    }
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });
}
