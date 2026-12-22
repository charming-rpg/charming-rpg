const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, play, signedIn, table } = require("./helpers");

// Nothing which arrives moves the map, on a map as large as The Drowned
// the fen (see Playing, The GM's screen in tabs and To hand in PAGE.md).
// The page's other tests of it are on Duel's maps of 12 by 8, which fit any
// screen; a play-test of the temple measured the map moving where those
// tests saw nothing. `duel_fen` is 44 by 36, Red and Blue against four foes,
// with a hut which reminds the GM. The GM is on a laptop, 1366 by 768, and
// the player, as Red, on a phone, 390 by 844. Each arrival is one the person
// measured did not cause, and the map's frame may move by no more than
// `SLACK` pixels.

const SLACK = 2;

/** Where the map is, and what has the focus: the map's frame, the part of
 * it the window shows, how the map is panned and zoomed within it, how far
 * the page has scrolled, and the element focused. */
async function measure({ page }) {
  return page.evaluate(() => {
    const box = (n) => {
      const b = n.getBoundingClientRect();
      return [b.x, b.y, b.width, b.height].map(Math.round);
    };
    const pane = document.querySelector(".map-pane");
    const f = document.activeElement;
    return {
      pane: box(pane),
      shown: Math.round(Math.max(0, Math.min(innerHeight, pane.getBoundingClientRect().bottom) - Math.max(0, pane.getBoundingClientRect().top))),
      view: pane.querySelector(".map-world")?.style.transform ?? null,
      scrolled: Math.round(scrollY),
      focus: f && f !== document.body ? `${f.tagName} ${(f.getAttribute("aria-label") || f.textContent || "").trim().slice(0, 40)}` : null,
      // What is above the map, each with its height, to say what moved it
      above: (() => {
        const seen = [];
        for (let n = pane; n && n !== document.body; n = n.parentElement) {
          for (let p = n.previousElementSibling; p; p = p.previousElementSibling) {
            const h = Math.round(p.getBoundingClientRect().height);
            if (h) {
              seen.push(`${p.tagName.toLowerCase()}.${String(p.className).split(" ")[0]} ${h}`);
            }
          }
        }
        return seen.join(", ");
      })(),
      header: (() => {
        const bar = document.querySelector("header.bar");
        return bar ? `${Math.round(bar.getBoundingClientRect().height)}px: ${bar.innerText.replace(/\s+/g, " ").slice(0, 160)}` : null;
      })(),
    };
  });
}

/** That the map's frame has not moved or changed size by more than SLACK,
 * the page has not scrolled, and, unless `pans` allows it, the map within
 * the frame is panned and zoomed as it was; and focus is where it was. */
function holdsStill(before, after, what, { pans = false } = {}) {
  const moved = after.pane.map((v, i) => v - before.pane[i]);
  expect(moved.every((d) => Math.abs(d) <= SLACK), `${what}: the map's frame moved by ${moved} (x, y, width, height), the page scrolled ${before.scrolled}px then ${after.scrolled}px; above it, ${before.above}, then ${after.above}; the header ${before.header}, then ${after.header}`).toBe(true);
  expect(after.scrolled, `${what}: the page scrolled`).toBe(before.scrolled);
  if (!pans) {
    expect(after.view, `${what}: the map was panned or zoomed`).toBe(before.view);
  }
  expect(after.focus, `${what}: the focus moved`).toBe(before.focus);
}

/** Lets what arrived be drawn, and the map settle. */
const settled = (person) => person.page.waitForTimeout(700);

const box = async (locator) => {
  const b = await locator.boundingBox();
  return [b.x, b.y, b.width, b.height].map(Math.round);
};

test.describe("nothing which arrives moves a large map", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  /** The GM acts as one of the fighters or foes. */
  const gmActs = (who, action, inputs = {}) => api(gm, "POST", `/worlds/${id}/actions`, { action, inputs }, { "Charming-Character": who });

  /** Blue walks along `points`, each `[x, y]`. */
  const blueWalks = async (...points) => {
    const done = await gmActs("blue", "walk", { route: { kind: "path", points: points.map(([x, y]) => ({ x: String(x), y: String(y) })) } });
    expect(done.body.kind).toBe("accepted");
  };

  /** Ends turns, approving a new round, until `ready` says so. */
  async function passUntil(ready) {
    for (let i = 0; i < 12; i++) {
      const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
      if (waiting) {
        await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
        continue;
      }
      if (ready(turns)) {
        return;
      }
      await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
    }
    throw new Error("the turn never came round");
  }

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    // Its own model, as the turns' tests do on a phone
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 390, height: 844 } });
    id = await table(gm, "duel_fen", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmTab(gm, "Map");
    await expect(gm.page.locator('.token[data-name="Ogre"]')).toBeVisible();
    await expect(player.page.locator('.token[data-name="Red"]')).toBeVisible();
    await settled(gm);
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("another's walk, said as Meanwhile, moves neither map", async () => {
    const before = [await measure(gm), await measure(player)];
    const blue = await box(gm.page.locator('.token[data-name="Blue"]'));
    await blueWalks([5, 6], [6, 6]);
    await expect.poll(async () => box(gm.page.locator('.token[data-name="Blue"]'))).not.toEqual(blue);
    await expect(player.page.locator("#app .said")).toContainText(/Meanwhile: Blue/);
    await settled(gm);
    holdsStill(before[0], await measure(gm), "the GM, as Blue walked");
    holdsStill(before[1], await measure(player), "the player, as Blue walked");
  });

  test("a reminder from the map moves neither map", async () => {
    const before = [await measure(gm), await measure(player)];
    await blueWalks([7, 5], [8, 4]);
    await expect(gm.page.locator(".notices .map-reminders")).toContainText("Read the sign on the hut's door.");
    await settled(gm);
    holdsStill(before[0], await measure(gm), "the GM, as the hut's reminder came");
    holdsStill(before[1], await measure(player), "the player, as the hut's reminder came to the GM");
  });

  const aim = ([x, y, w, h]) => [x + w / 2, y + h / 2];

  /** The token under `point`, or else what is there instead. */
  const at = (person, point) =>
    person.page.evaluate(([x, y]) => {
      const n = document.elementFromPoint(x, y);
      const named = [];
      for (let m = n; m && named.length < 3; m = m.parentElement) {
        if (m.className && typeof m.className === "string") {
          named.push(`${m.tagName.toLowerCase()}.${m.className.split(" ").join(".")}`);
        }
      }
      return n?.closest(".token")?.dataset.name ?? `${named.join(" in ")}: ${(n?.textContent ?? "").slice(0, 40)}`;
    }, point);

  /** Approves the round a jab out of a fight asks for, so the next test
   * starts with nothing waiting. */
  const approveWaiting = async () => {
    if ((await api(gm, "GET", `/worlds/${id}`)).body.time_request) {
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
    }
    await expect(gm.page.getByRole("button", { name: "Approve" })).toHaveCount(0);
  };

  test("a tap aimed at a token on the phone is not lost to what arrives meanwhile", async () => {
    const blue = await box(player.page.locator('.token[data-name="Blue"]'));
    expect(await at(player, aim(blue))).toBe("Blue");
    const before = await measure(player);
    expect((await gmActs("blue", "jab")).body.kind).toBe("accepted");
    await expect(player.page.locator("#app .said")).toContainText("Blue jab!");
    await settled(player);
    expect(await at(player, aim(blue)), `the player's aim at Blue, ${blue}; the map ${JSON.stringify(before)} then ${JSON.stringify(await measure(player))}`).toBe("Blue");
    await approveWaiting();
  });

  // Fails today: the map holds still, and the Ogre with it, but the GM's
  // card of what was said and what waits, "Waiting for the GM: 1 round
  // requested.", which Red's and Blue's jabs asked for, comes over the
  // map's lower right at 1366 by 768,
  // over the Ogre's token at (855, 593), so the GM's click lands on the
  // card's buttons, not the Ogre (see priority 1 in BACKLOG.md)
  test("a click aimed at a token on the GM's map is not lost to what arrives meanwhile", async () => {
    const ogre = await box(gm.page.locator('.token[data-name="Ogre"]'));
    expect(await at(gm, aim(ogre))).toBe("Ogre");
    const before = await measure(gm);
    // Red jabs, and Blue, each asking for a round: the GM is told of both,
    // and of the round waiting
    expect((await api(player, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} })).body.kind).toBe("accepted");
    await expect(gm.page.locator(".notices .said")).toContainText(/Meanwhile: .*Red jab/);
    expect((await gmActs("blue", "jab")).body.kind).toBe("accepted");
    await expect(gm.page.locator(".notices .waits")).toContainText("requested");
    await settled(gm);
    expect(await at(gm, aim(ogre)), `the GM's aim at the Ogre, ${ogre}; the map ${JSON.stringify(before)} then ${JSON.stringify(await measure(gm))}`).toBe("Ogre");
    // The GM's click lands on the Ogre, which is chosen
    await gm.page.mouse.click(...aim(ogre));
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Ogre");
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      session.chosen = null;
      render();
    });
    await expect(gm.page.locator(".to-hand-chosen")).toHaveCount(0);
    await approveWaiting();
  });

  // What the GM's map did as the fight started and ended, measured with the
  // player's, and held to it apart, as it fails today
  let gmAtStart, gmAtEnd;

  test("a fight starting moves the player's map's frame not at all", async () => {
    await settled(gm);
    const before = [await measure(gm), await measure(player)];
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
    await expect(gm.page.locator(".to-hand-turn")).toBeVisible();
    await expect(player.page.locator(".turn-dock")).toContainText(/Up:|Your turn/);
    await settled(gm);
    gmAtStart = [before[0], await measure(gm)];
    // Whose turn it is may be panned into sight, as little as it takes (see
    // To hand in PAGE.md): the frame holds still, not the view within it
    holdsStill(before[1], await measure(player), "the player, as the fight started", { pans: true });
  });

  // Fails today: as the fight starts, the GM's header adds "turn: Blue" to
  // where it is, "duelfen… GM · 1 round · turn: Blue · live", whose words
  // wrap at 1366 by 768, and it goes from 54px high to 60, moving the map's
  // frame 6px down (see priority 1 in BACKLOG.md)
  test("a fight starting moves the GM's map's frame not at all", () => {
    holdsStill(...gmAtStart, "the GM, as the fight started", { pans: true });
  });

  test("a turn coming to the player moves neither map", async () => {
    const nextUp = (turns) => turns.order[turns.current] !== "Red" && turns.order[(turns.current + 1) % turns.order.length] === "Red";
    await passUntil(nextUp);
    await expect(player.page.locator(".turn-dock")).toContainText("Up:");
    await settled(player);
    const before = [await measure(gm), await measure(player)];
    await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
    if ((await api(gm, "GET", `/worlds/${id}`)).body.time_request) {
      await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
    }
    await expect(player.page.locator(".turn-dock.mine")).toBeVisible();
    await settled(player);
    holdsStill(before[0], await measure(gm), "the GM, as Red's turn came", { pans: true });
    holdsStill(before[1], await measure(player), "the player, as their turn came");
  });

  test("a request for time, and its approval, move neither map", async () => {
    // Every turn of the round ended, the next round waits for the GM
    let summary = (await api(gm, "GET", `/worlds/${id}`)).body;
    for (let i = 0; i < 12 && !summary.time_request; i++) {
      const last = summary.turns.current === summary.turns.order.length - 1;
      if (last) {
        break;
      }
      await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      summary = (await api(gm, "GET", `/worlds/${id}`)).body;
    }
    await settled(gm);
    const before = [await measure(gm), await measure(player)];
    await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
    const approve = gm.page.getByRole("button", { name: "Approve" });
    await expect(approve).toBeVisible();
    await settled(gm);
    holdsStill(before[0], await measure(gm), "the GM, as the request for time came", { pans: true });
    holdsStill(before[1], await measure(player), "the player, as the request for time came", { pans: true });
    const asked = [await measure(gm), await measure(player)];
    await approve.click();
    await expect(approve).toHaveCount(0);
    await settled(gm);
    // The GM pressed Approve: the frame holds still, and focus may go on
    const approved = await measure(gm);
    holdsStill(asked[0], { ...approved, focus: asked[0].focus }, "the GM, as Approve took the request away", { pans: true });
    holdsStill(asked[1], await measure(player), "the player, as the GM approved", { pans: true });
  });

  test("a fight ending moves the player's map's frame not at all", async () => {
    await settled(gm);
    const before = [await measure(gm), await measure(player)];
    expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: false })).status).toBe(200);
    await expect(gm.page.locator(".to-hand-turn")).toHaveCount(0);
    await expect(player.page.locator(".turn-dock")).not.toContainText("Up:");
    await settled(gm);
    // The GM's dialog of the fight's end is put away, as the GM would
    const ended = gm.page.getByRole("dialog").filter({ hasText: "The encounter has ended" });
    if (await ended.count()) {
      await ended.getByRole("button", { name: "Close" }).click();
      await settled(gm);
    }
    const after = await measure(gm);
    gmAtEnd = [before[0], { ...after, focus: before[0].focus }];
    holdsStill(before[1], await measure(player), "the player, as the fight ended", { pans: true });
  });

  // Fails today: as the fight ends, the header loses "turn: Blue", goes
  // from 60px high to 54, and the map's frame moves 6px up (see priority 1
  // in BACKLOG.md)
  test("a fight ending moves the GM's map's frame not at all", () => {
    holdsStill(...gmAtEnd, "the GM, as the fight ended", { pans: true });
  });

  test("the player's map, at a desk's size too, holds still as Blue walks", async () => {
    // Out of a fight, so Blue may walk whoever's turn it is
    if ((await api(gm, "GET", `/worlds/${id}`)).body.turns) {
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: false })).status).toBe(200);
      await expect(player.page.locator(".turn-dock")).not.toContainText("Up:");
    }
    await player.page.setViewportSize({ width: 1440, height: 900 });
    await settled(player);
    const before = await measure(player);
    await blueWalks([9, 4], [10, 4]);
    await expect(player.page.locator("#app .said")).toContainText(/Meanwhile: .*Blue walk\./);
    await settled(player);
    holdsStill(before, await measure(player), "the player at 1440 by 900, as Blue walked");
    await player.page.setViewportSize({ width: 390, height: 844 });
    await gm.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/still-large-gm.png` });
    await player.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/still-large-player.png` });
  });
});

// Layers, on the same large map, in a world of its own: what came before in
// the one above changes what is drawn above the map
test.describe("Layers on a large map", () => {
  let gm;
  let afterLayers;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    await enter(gm, await table(gm, "duel_fen", []));
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  test("Layers, opened, keeps the GM's map's frame as high", async () => {
    await gmTab(gm, "Map");
    await expect(gm.page.locator('.token[data-name="Ogre"]')).toBeVisible();
    await settled(gm);
    const before = await measure(gm);
    const layers = gm.page.getByRole("button", { name: "Layers", exact: true });
    await layers.click();
    await expect(gm.page.locator(".map-options")).toBeVisible();
    await settled(gm);
    const open = await measure(gm);
    expect(open.pane[3], "the map's frame kept its height with Layers open").toBeGreaterThanOrEqual(before.pane[3] - SLACK);
    expect(open.pane[1], "the map's frame kept its top with Layers open").toBeLessThanOrEqual(before.pane[1] + SLACK);
    // Put away as a tool is, by taking the pointer again
    await gm.page.getByRole("button", { name: "Select", exact: true }).click();
    await expect(gm.page.locator(".map-options")).toBeHidden();
    await settled(gm);
    afterLayers = [before, { ...(await measure(gm)), focus: before.focus }];
  });

  // Fails today: opening Layers scrolls the page 91px down to show its
  // options, and putting it away leaves the page scrolled, so the map's
  // frame stays 91px higher than it was (see priority 1 in BACKLOG.md)
  test("Layers, opened and put away, gives the GM's map back as it was", () => {
    holdsStill(...afterLayers, "the GM, after Layers was closed");
  });
});

// The card of what waits, kept off the tokens on the map (above), is kept off
// the cards on the GM's Party tab, where a play-test of 2026-12-04 found it over
// Ilse's card and its buttons at 1366 by 768, and on any tab with no map
test.describe("the card of what waits on a tab with no map", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
    player = await signedIn(browser, "player", { viewport: { width: 1280, height: 800 } });
    id = await table(gm, "duel_fen", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  /** What the card covers: the tabs, and the cards, buttons and fields of the tab shown,
   * by what each is, where any is under it. */
  const covered = () =>
    gm.page.evaluate(() => {
      const card = document.querySelector(".notices").getBoundingClientRect();
      return [...document.querySelectorAll(".gm-tabs button, .gm-tab-body :is(.party-card, button, input, select, textarea)")]
        .filter((n) => {
          const r = n.getBoundingClientRect();
          return r.width > 0 && r.left < card.right && r.right > card.left && r.top < card.bottom && r.bottom > card.top;
        })
        .map((n) => (n.closest(".party-card")?.querySelector(".slot-name")?.textContent ?? n.textContent).trim().slice(0, 30));
    });

  test("is kept off the party's cards and their buttons, as the page scrolls", async () => {
    await gmTab(gm, "Party");
    // Red and Blue each jab, asking for a round: what waits, and what was said
    expect((await api(player, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} })).body.kind).toBe("accepted");
    expect((await api(gm, "POST", `/worlds/${id}/actions`, { action: "jab", inputs: {} }, { "Charming-Character": "blue" })).body.kind).toBe("accepted");
    await expect(gm.page.locator(".notices .waits")).toContainText("requested");
    await settled(gm);
    expect(await covered(), "what the card covers at the top of the Party tab").toEqual([]);
    // Scrolled to the foot, with the last row clear of it
    await gm.page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
    await settled(gm);
    expect(await covered(), "what the card covers as the Party tab is scrolled to its foot").toEqual([]);
    const last = await gm.page.locator(".party-others > li, .party-cards > li").last().boundingBox();
    const card = await gm.page.locator(".notices").boundingBox();
    const clear = last.y + last.height <= card.y || last.x + last.width <= card.x || last.x >= card.x + card.width;
    expect(clear, `the last card, ${[last.x, last.y, last.width, last.height].map(Math.round)}, is clear of the card, ${[card.x, card.y, card.width, card.height].map(Math.round)}`).toBe(true);
    await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
  });
});
