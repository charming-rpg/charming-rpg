// A token off the ground says how far up it is, on the map and in its name,
// so a flyer is not taken for standing beside the one under it (see The
// `token` block in docs/dsl/maps.md and Maps on the page in docs/page/maps.md).
const { expect, test } = require("@playwright/test");
const { api, enter, signedIn, table } = require("./helpers");

test.describe("A token's height on the map", () => {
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

  test("a token on the ground has no mark, and one in the air says how high, and which way", async () => {
    const id = await table(gm, "duel_square", []);
    await enter(gm, id);
    const red = gm.page.locator('.token[data-name="Red"]');
    await expect(red).toBeVisible();
    await expect(red.locator(".token-height")).toHaveCount(0);
    expect(await red.getAttribute("aria-label")).not.toContain(" up");

    const set = (value) => api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: "red", attribute: "HEIGHT", value: { kind: "number", value } });
    expect((await set("30")).status).toBe(200);
    await expect(red.locator(".token-height text")).toHaveText("up 30");
    await expect(red.locator("title").first()).toContainText("30");
    await expect(red.locator("title").first()).toContainText("up");
    await expect(red).toHaveAttribute("aria-label", /30 .* up/);
    // The mark is on the circle, at its upper left, clear of the marks at its upper right
    const mark = await red.locator(".token-height rect").boundingBox();
    const body = await red.locator(".token-body").boundingBox();
    expect(mark.y + mark.height / 2, "the mark is on the upper half").toBeLessThan(body.y + body.height / 2);
    expect(mark.x, "the mark is at the left").toBeLessThan(body.x + body.width / 2);

    expect((await set("-5")).status).toBe(200);
    await expect(red.locator(".token-height text")).toHaveText("down 5");
    expect((await set("0")).status).toBe(200);
    await expect(red.locator(".token-height")).toHaveCount(0);
  });
});
