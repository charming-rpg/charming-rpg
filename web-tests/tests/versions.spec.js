const { expect, test } = require("@playwright/test");
const { passOn, signedIn } = require("./helpers");

// The page and the server in step (see Versions in docs/page/module.md): a page open
// across an upgrade is told to reload; one asked for by an old stamp is
// refused; models of one browser share the one cookie and its refresh token,
// and find who it signs in; a request which
// hangs is given up; and a changed account starts its reads afresh.
test.describe("a page in step with its server's version", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    // Its own model, so the page's requests can be seen and changed
    gm = await signedIn(browser, "gm", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("a page whose server was upgraded under it says to reload", async () => {
    const { page } = gm;
    await expect(page.locator("#stale")).toHaveCount(0);
    await page.evaluate(() => charming.api("/worlds"));
    await expect(page.locator("#stale")).toHaveCount(0);
    // The server answers as a new build
    await page.route(/\/api\/v1\/worlds$/, async (route) => {
      const real = await passOn(route);
      await route.fulfill({ response: real, headers: { ...real.headers(), "charming-build": "0123456789abcdef" } });
    });
    await page.evaluate(() => charming.api("/worlds"));
    await expect(page.locator("#stale")).toContainText("Charming has been upgraded");
    await expect(page.locator("#stale").getByRole("button", { name: "Reload" })).toBeVisible();
    // No module for a page left behind: the server is asked
    expect(await page.evaluate(() => document.documentElement.dataset.stale)).toBe("yes");
    await page.unroute(/\/api\/v1\/worlds$/);
    await page.reload();
    await expect(page.getByText("Your characters")).toBeVisible();
    await expect(page.locator("#stale")).toHaveCount(0);
  });

  test("a page left alone on the first screen learns of an upgrade from the user's own stream", async () => {
    // A new window, whose own stream answers as a new build before anything else is asked of the page
    const page = await gm.context.newPage();
    await page.route(/\/api\/v1\/me\/events$/, (route) =>
      route.fulfill({
        status: 200,
        headers: { "content-type": "text/event-stream", "charming-build": "0123456789abcdef" },
        body: ": listening\n\n",
      }),
    );
    await page.goto("/");
    await expect(page.getByText("Your characters")).toBeVisible();
    await expect(page.locator("#stale")).toContainText("Charming has been upgraded");
    await page.unroute(/\/api\/v1\/me\/events$/);
    await page.close();
  });

  test("a file asked for by an old stamp is refused, and by its stamp is sent", async () => {
    const { page } = gm;
    const statuses = await page.evaluate(async () => {
      const mine = [...document.querySelectorAll("script[src]")].map((s) => s.getAttribute("src")).find((s) => s.startsWith("main.js"));
      const old = await fetch("app.js?v=0123456789abcdef");
      const now = await fetch(mine);
      return [old.status, old.headers.get("cache-control"), now.status];
    });
    expect(statuses).toEqual([410, "no-store", 200]);
  });


  /** What a window says to a model, as one does: a way to ask it, which
   * waits for the answer (a hello's has no id). */
  const talking = () =>
    gm.page.evaluate(() => {
      window.talk ??= (model) => {
        const channel = new MessageChannel();
        model.connect(channel.port1);
        const waiting = new Map();
        channel.port2.onmessage = (event) => waiting.get(event.data.kind === "hello" ? "hello" : event.data.id)?.(event.data);
        let next = 0;
        const talk = (message) =>
          new Promise((done) => {
            const id = message.kind === "hello" ? "hello" : ++next;
            waiting.set(id, done);
            channel.port2.postMessage({ ...message, id });
          });
        talk.port = channel.port2;
        return talk;
      };
    });

  /** Two models of one browser, as an old shared worker and a new one, each
   * the way a window talks to it. */
  const twoModels = async () => {
    await talking();
    return gm.page.evaluate(async () => {
      const talk = window.talk;
      const was = charming.account.session;
      const one = talk(Model.create(false));
      const other = talk(Model.create(false));
      await one({ kind: "hello" });
      await other({ kind: "hello" });
      // Each finds who the browser's cookie signs in, which the page
      // cannot read
      const found = await Promise.all([one({ kind: "who" }), other({ kind: "who" })]);
      // Both have the browser's one single-use refresh token, and renew at
      // once
      const renewed = await Promise.all([one({ kind: "renew" }), other({ kind: "renew" })]);
      // What one renewed, the other is told
      await new Promise((done) => setTimeout(done, 200));
      const held = await Promise.all([one({ kind: "who" }), other({ kind: "who" })]);
      return {
        found: found.map((f) => f.account?.user?.id ?? null),
        renewed: renewed.map((r) => r.renewed),
        held: held.map((h) => h.account?.session ?? null),
        was,
      };
    });
  };

  test("two models sharing a refresh token are neither signed out", async () => {
    const { found, renewed, held, was } = await twoModels();
    const me = await gm.page.evaluate(() => charming.account.user.id);
    expect(found).toEqual([me, me]);
    expect(renewed).toEqual([true, true]);
    expect(held[0]).not.toBeNull();
    expect(held[0]).not.toBe(was);
    expect(held[1]).toBe(held[0]);
    // The page's own model was told too, and goes on
    await expect.poll(() => gm.page.evaluate(() => charming.api("/worlds").then((w) => Array.isArray(w.worlds)))).toBe(true);
  });

  test("a request which hangs is given up, and its place in the reads is not held", async () => {
    const { page } = gm;
    let asked = 0;
    await page.route(/\/api\/v1\/me$/, async (route) => {
      asked += 1;
      if (asked <= 4) {
        // Never answered
        return;
      }
      await route.continue();
    });
    await talking();
    const result = await page.evaluate(async () => {
      const talk = window.talk(Model.create(false, { requestMs: 300 }));
      await talk({ kind: "hello" });
      const hung = await talk({ kind: "ask", path: "/me", options: {} });
      const after = await talk({ kind: "ask", path: "/me", options: {} });
      return { hung: [hung.ok, hung.status], after: after.ok };
    });
    expect(result).toEqual({ hung: [false, 0], after: true });
    await page.unroute(/\/api\/v1\/me$/);
  });

  test("an account changed starts its reads afresh, and a refresh after sign-out puts nothing back", async () => {
    const { page } = gm;
    let reads = 0;
    await page.route(/\/api\/v1\/version$/, async (route) => {
      reads += 1;
      await new Promise((done) => setTimeout(done, 400));
      await route.continue();
    });
    let refreshes = 0;
    await page.route(/\/api\/v1\/auth\/refresh$/, async (route) => {
      refreshes += 1;
      await new Promise((done) => setTimeout(done, 400));
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ user: { id: "u-a" }, expires_in: 3600 }),
      });
    });
    await talking();
    const result = await page.evaluate(async () => {
      const talk = window.talk(Model.create(false));
      const call = talk;
      const channel = { port2: talk.port };
      const user = (id) => ({ session: `s-${id}`, user: { id } });
      // The page's own model hears what these say, as any of the browser's
      // does, so it is given its account back after
      const mine = charming.account;
      await call({ kind: "hello" });
      await call({ kind: "who" });
      channel.port2.postMessage({ kind: "account", account: user("u-a") });
      const first = call({ kind: "ask", path: "/version", options: {} });
      channel.port2.postMessage({ kind: "account", account: user("u-b") });
      const second = call({ kind: "ask", path: "/version", options: {} });
      await Promise.all([first, second]);
      // A refresh begun, and the user signs out before it comes back
      const renewing = call({ kind: "renew" });
      await new Promise((done) => setTimeout(done, 150));
      channel.port2.postMessage({ kind: "account", account: null });
      await renewing;
      const held = await call({ kind: "who" });
      charming.link.setAccount(mine);
      return { held: held.account, keys: [Model.followKey("/w", null, "u-a"), Model.followKey("/w", null, "u-b"), Model.followKey("/w", "tok", "u-a"), Model.followKey("/w", "tok", "u-b")] };
    });
    // Another user's read is not the first user's, so it is asked for again
    expect(reads).toBe(2);
    expect(refreshes).toBe(1);
    expect(result.held).toBeNull();
    // A world's stream is shared by one user's windows, not another's; a
    // token's holder is the same whoever is signed in
    expect(result.keys[0]).not.toBe(result.keys[1]);
    expect(result.keys[2]).toBe(result.keys[3]);
    await page.unroute(/\/api\/v1\/version$/);
    await page.unroute(/\/api\/v1\/auth\/refresh$/);
  });
});
