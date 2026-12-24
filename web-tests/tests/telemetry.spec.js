// What a person waits for on the page, and how it fails, sent back by the
// model to the server (see What the page measures in docs/page/module.md).
const { expect, test } = require("@playwright/test");
const { api, play, signedIn, table } = require("./helpers");

test.describe("the page's own time, sent back", () => {
  let gm, ann;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.beforeEach(async ({ browser }) => {
    // Her model is the window's own, so its requests are seen
    ann = await signedIn(browser, "player", { model: "window" });
  });

  test.afterEach(async () => {
    expect(gm.problems).toEqual([]);
    expect(ann.problems).toEqual([]);
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** The batches the page sends, as they are sent, and a way to have the
   * model send what it has now, until `seen` finds what it waits for. */
  function batches({ page }) {
    const sent = [];
    page.on("request", (request) => {
      if (request.method() === "POST" && request.url().endsWith("/api/v1/telemetry")) {
        sent.push(request.postDataJSON());
      }
    });
    const statuses = [];
    return {
      sent,
      statuses,
      /** Sends what the model has, and gives every wait sent so far, by kind. */
      async waits() {
        statuses.push(await page.evaluate(() => charming.link.sendMeasures()));
        return sent.flatMap((b) => b.waits.map((w) => w.kind));
      },
    };
  }

  test("a choice and Next in the character maker are sent as waits, with the page's load", async () => {
    const { page } = ann;
    const seen = batches(ann);
    // Each choice sent, with the trace it was sent in
    const traced = [];
    page.on("request", (request) => {
      if (["POST", "PUT"].includes(request.method()) && /\/api\/v1\/drafts\//.test(request.url())) {
        traced.push(request.headers().traceparent);
      }
    });
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Dicey/ }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    await page.getByLabel("Name").fill("Sable Reed");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await page.getByRole("button", { name: "Raise Brawn" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");

    await expect.poll(() => seen.waits()).toEqual(expect.arrayContaining(["maker.choice", "maker.next"]));
    // Each a whole number of milliseconds, and nothing of the character
    const waits = seen.sent.flatMap((b) => b.waits);
    expect(waits.every((w) => Number.isInteger(w.ms) && w.ms >= 0)).toBe(true);
    expect(JSON.stringify(seen.sent)).not.toContain("Sable");
    expect(seen.sent.flatMap((b) => b.loads).length).toBe(1);
    // Taken, by a server with no collector, which drops them
    expect(seen.statuses.filter((s) => s !== 0)).toContain(204);

    // Each an operation from the click to all it drew, with a trace made at
    // the click, which the choice was sent in, so the server's spans are
    // within it; and its drawing a part of it
    const choice = waits.find((w) => w.kind === "maker.choice");
    expect(choice.trace).toMatch(/^[0-9a-f]{32}$/);
    expect(choice.span).toMatch(/^[0-9a-f]{16}$/);
    expect(Number.isInteger(choice.start) && Math.abs(choice.start - Date.now()) < 120000).toBe(true);
    expect(choice.parts.map((p) => p.name)).toContain("draw");
    for (const part of choice.parts) {
      expect(part.start).toBeGreaterThanOrEqual(choice.start);
      expect(part.start + part.ms).toBeLessThanOrEqual(choice.start + choice.ms + 1);
    }
    expect(traced).toContain(`00-${choice.trace}-${choice.span}-01`);
    const batch = seen.sent.find((b) => b.waits.length);
    expect(batch.sender).toMatch(/^[0-9a-f]{32}$/);
    expect(Number.isInteger(batch.now)).toBe(true);
  });

  test("a world opened, and a seat taken with its map, are sent as waits, and an error with what it quotes left out", async () => {
    const { page } = ann;
    const id = await table(gm, "duel_square", [ann]);
    const seen = batches(ann);
    await play(ann, id, "Red");
    await expect(page.locator('.token[data-name="Red"]')).toBeVisible();
    await expect.poll(() => seen.waits()).toEqual(expect.arrayContaining(["world", "seat"]));
    // The seat taken ends once the map it shows is drawn, as part of it,
    // not as a wait of its own
    const seat = seen.sent.flatMap((b) => b.waits).find((w) => w.kind === "seat");
    expect(seat.parts.map((p) => p.name)).toEqual(expect.arrayContaining(["draw", "fill"]));
    expect(seen.sent.flatMap((b) => b.waits).map((w) => w.kind)).not.toContain("map");

    // An error nothing caught, which quotes what someone typed
    await page.evaluate(() => setTimeout(() => {
      throw new Error('Unexpected token, "Sable Reed is here" is not JSON');
    }));
    await expect.poll(async () => {
      await page.evaluate(() => charming.link.sendMeasures());
      return seen.sent.flatMap((b) => b.failures);
    }).toEqual([expect.objectContaining({ kind: "error", level: "error", message: 'Unexpected token, "…" is not JSON', times: 1 })]);
    expect(ann.problems).toEqual(['Unexpected token, "Sable Reed is here" is not JSON']);
    ann.problems.length = 0;
  });

  test("a window going sends what it measured itself, which its shared model then forgets", async ({ browser }) => {
    // This page's model is the browser's shared one, whose requests are not seen
    const bob = await signedIn(browser, "player");
    const { page } = bob;
    try {
      const sent = [];
      page.on("request", (request) => {
        if (request.method() === "POST" && request.url().endsWith("/api/v1/telemetry")) {
          sent.push(request.postDataJSON());
        }
      });
      // What the page gives its model, by kind: Next's wait ends a little
      // after its step is drawn, and a window which goes before that has
      // not measured it yet
      await page.evaluate(() => {
        const given = (window.measuredKinds = []);
        const measured = charming.link.measured;
        charming.link.measured = (item) => {
          given.push(item.wait);
          return measured(item);
        };
      });
      await page.getByRole("button", { name: "Make a character" }).click();
      await page.getByRole("button", { name: /Dicey/ }).click();
      await expect(page.locator(".wz-step h2")).toHaveText("Name");
      await page.getByLabel("Name").fill("Vale");
      await page.getByRole("button", { name: "Next", exact: true }).click();
      await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
      await expect.poll(() => page.evaluate(() => window.measuredKinds)).toContain("maker.next");
      // As the window goes: a worker may not keep a request alive once its
      // last window has gone, so the window sends what it gave the model
      await page.evaluate(() => dispatchEvent(new PageTransitionEvent("pagehide", { persisted: false })));
      await expect.poll(() => sent.flatMap((b) => b.waits.map((w) => w.kind))).toContain("maker.next");
      // The model has nothing of it left to send
      expect(await page.evaluate(() => charming.link.sendMeasures())).toBe(0);
    } finally {
      const { body } = await api(bob, "GET", "/drafts");
      for (const { id } of body.drafts) {
        await api(bob, "DELETE", `/drafts/${id}`);
      }
      await bob.context.close();
    }
  });
});
