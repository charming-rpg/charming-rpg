const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

// The local model (see The local model in docs/page/module.md): one for the browser, in
// a shared worker, which every window of the page shares; or the window's
// own, where it is told to keep one.
test.describe("the local model", () => {
  let gm, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", []);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  const status = (page) => page.evaluate(() => charming.link.status());

  /** A second window of the same browser, with what it did wrong. */
  async function secondWindow() {
    const page = await gm.context.newPage();
    const problems = [];
    page.on("pageerror", (e) => problems.push(e.message));
    page.on("dialog", (d) => d.accept());
    return { page, problems, context: gm.context };
  }

  test("two windows share one sign-in, and one stream of a world", async () => {
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    // The world is followed once it has been read.
    await expect.poll(() => status(gm.page)).toMatchObject({ shared: true, streams: 1, following: 1 });

    // Signed in already, as the model holds the session.
    const second = await secondWindow();
    await second.page.goto("/");
    await expect(second.page.getByText("Your characters")).toBeVisible();
    await second.page.getByRole("button", { name: new RegExp(`^${id} \\(`) }).click();
    await expect(second.page.locator(".gm-tabs")).toBeVisible();
    await expect.poll(() => status(second.page)).toMatchObject({ shared: true, windows: 2, streams: 1, following: 2 });

    // What one window does, the other hears of.
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await gmTab(second, "Turns");
    await expect(second.page.getByRole("button", { name: "End encounter" })).toBeVisible();

    // The second window gone, the stream is the first's alone.
    await second.page.close();
    await expect.poll(async () => (await status(gm.page)).following).toBe(1);
    expect(second.problems).toEqual([]);
  });

  test("a session which has run out is refreshed once, for both windows", async () => {
    await enter(gm, id);
    const second = await secondWindow();
    await second.page.goto("/");
    await expect(second.page.getByText("Your characters")).toBeVisible();
    const before = (await status(gm.page)).renewals;

    // The session runs out: the browser's cookie is no longer any good.
    const was = await gm.page.evaluate(() => charming.account.session);
    const [cookie] = (await gm.context.cookies()).filter((c) => c.name === "charming_session");
    await gm.context.addCookies([{ ...cookie, value: "run-out" }]);
    const asked = await Promise.all(
      [gm.page, second.page].map((page) => page.evaluate(() => charming.api("/worlds").then((w) => w.worlds.length))),
    );
    expect(asked[0]).toBeGreaterThan(0);
    expect(asked[1]).toBe(asked[0]);
    expect((await status(gm.page)).renewals).toBe(before + 1);
    // Both windows have the new session, by the browser's new cookie.
    const session = await gm.page.evaluate(() => charming.account.session);
    expect(session).not.toBe(was);
    expect(await second.page.evaluate(() => charming.account.session)).toBe(session);
    const [renewed] = (await gm.context.cookies()).filter((c) => c.name === "charming_session");
    expect(renewed.value).not.toBe("run-out");
    expect((await api(gm, "GET", "/worlds")).status).toBe(200);
    await second.page.close();
    expect(second.problems).toEqual([]);
  });

  test("a window told to keep its own model works alone", async ({ browser }) => {
    const own = await signedIn(browser, "gm", { model: "window" });
    await enter(own, id);
    await expect(own.page.locator(".gm-tabs")).toBeVisible();
    await expect.poll(() => status(own.page)).toMatchObject({ shared: false, windows: 1, streams: 1 });
    await gmTab(own, "Turns");
    await own.page.getByRole("button", { name: "Start encounter" }).click();
    await own.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(own.page.getByRole("button", { name: "End encounter" })).toBeVisible();
    expect(own.problems).toEqual([]);
    await own.context.close();
  });
});
