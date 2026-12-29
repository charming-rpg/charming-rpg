// What the tests share: signing in through real Dex, as a person would, and
// asking the API for what a test only needs to set up.
const { cover } = require("./cover");
const fs = require("node:fs");
const { expect } = require("@playwright/test");

const credentials = () => {
  const text = fs.readFileSync(process.env.CHARMING_WEB_CREDENTIALS, "utf8");
  return new Map(text.trim().split("\n").map((line) => line.split(": ")));
};

let worlds = 0;

/** Waits for the page to stop moving: each animation and transition has
 * finished, and two frames have been drawn since, so what is measured next is
 * where things stay. Not for a test that nothing moves later: that waits a
 * while, and says why. */
async function settled(page) {
  await page.evaluate(async () => {
    const running = document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity);
    await Promise.all(running.map((a) => a.finished.catch(() => {})));
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  });
}

/** A world id, or a character's name, no other test has used. It ends in a
 * digit: one which ends in "s" is "Cards' sheet" on the page, not "Cards's",
 * and the time in base 36 ends so once in 36. */
const worldId = (name) => `${name}${Date.now().toString(36)}${++worlds}`;

/** In the page, answers the page's own question (see `ask` in app.js) as a
 * person says yes, and keeps what was asked in `window.__asked`, each with
 * its title (if it has one) and buttons. `window.__askAnswer` is "yes", "no", or "hold" to leave it
 * for the test to press. */
function answerAsks() {
  window.__asked = [];
  window.__askAnswer = "yes";
  document.addEventListener("DOMContentLoaded", () => {
    const box = document.getElementById("ask-dialog");
    // Not the page itself, as Dex's is not
    if (!box) {
      return;
    }
    new MutationObserver(() => {
      if (!box.open) {
        return;
      }
      // Its own two, not those a question may hold, as a creature's command
      const buttons = [...box.querySelectorAll(":scope #ask-body > .buttons > button")];
      const text = [...box.querySelectorAll("p")].map((p) => p.textContent).join(" ");
      window.__asked.push({ title: box.querySelector("h2")?.textContent ?? null, text, yes: buttons[0].textContent, no: buttons[1].textContent });
      // The answer as it was when asked: a test may set the next one as soon
      // as it sees this question, before the click below
      const answer = window.__askAnswer;
      if (answer !== "hold") {
        setTimeout(() => buttons[answer === "no" ? 1 : 0].click());
      }
    }).observe(box, { attributes: true, attributeFilter: ["open"] });
  });
}

/** What the page has asked in its own dialog so far, in order. */
const asked = (page) => page.evaluate(() => window.__asked);

/** Waits for the page to have asked a question whose first button is `yes`
 * (a string, or a pattern), which the helpers above answer yes, and for its
 * box to close. */
const answered = async (page, yes) => {
  await expect.poll(async () => (await asked(page)).some((q) => (yes instanceof RegExp ? yes.test(q.yes) : q.yes === yes))).toBe(true);
  await expect(page.locator("#ask-dialog")).toBeHidden();
};

/** Sets how the page's own questions are answered: "yes", "no" or "hold". */
const answerWith = (page, answer) => page.evaluate((a) => { window.__askAnswer = a; }, answer);

/** A person in their own browser, signed in, and with what they did wrong.
 * With `model: "window"`, each window keeps its own model, for a test which
 * watches or changes the page's requests: those a shared worker makes are
 * not seen (see The local model in docs/page/module.md). */
async function signedIn(browser, who, options = {}) {
  for (let left = 2; ; left--) {
    const { signing, changed, context } = await signingIn(browser, who, options);
    const lost = await Promise.race([signing.then(() => null), changed]);
    if (!lost) return signing;
    if (left === 0) throw new Error(`signing in was lost three times: ${lost}`);
    console.log(`Signed in again, at ${new Date().toISOString()}: ${lost}`);
    signing.catch(() => {});
    await context.close();
  }
}

/** Begins signing in as `signedIn` says: `signing` is the person signed in,
 * and `changed` is kept once Chromium drops one of the page's requests
 * because the computer's networks changed (`ERR_NETWORK_CHANGED`), as they do
 * whenever another stack's containers start or stop beside the tests. The
 * sign-in form is not sent again by itself, so the test would wait for its
 * whole time. */
async function signingIn(browser, who, { model, at, wholeShelves = true, welcome = "read", beforeSignIn, ...options } = {}) {
  const context = await browser.newContext(options);
  if (model === "window") {
    await context.addInitScript(() => localStorage.setItem("charming.model", "window"));
  }
  // Every shelf of characters whole, as Show all leaves it: the test
  // accounts' libraries grow as the tests run, past the first six a shelf
  // shows (see The first screen in docs/page/playing.md)
  if (wholeShelves) {
    await context.addInitScript(() => localStorage.setItem("charming.shelves", "all"));
  }
  await cover(context);
  await context.addInitScript(answerAsks);
  const page = await context.newPage();
  const changed = new Promise((resolve) => {
    page.on("requestfailed", (request) => {
      const why = request.failure()?.errorText ?? "";
      if (why.includes("ERR_NETWORK_CHANGED")) resolve(`${request.method()} ${new URL(request.url()).pathname}: ${why}`);
    });
  });
  const signing = (async () => {
    const problems = [];
    page.on("pageerror", (e) => problems.push(e.message));
    page.on("dialog", (d) => d.accept());
    await beforeSignIn?.(page);
    await page.goto(at ?? "/");
    await page.getByRole("button", { name: "Sign in" }).click();
    await page.waitForURL(/dex/);
    await page.fill("input[name=login]", `${who}@example.org`);
    await page.fill("input[name=password]", credentials().get(`${who}@example.org`));
    await page.click("button[type=submit]");
    // Back from the identity provider, at the page's callback
    await page.waitForURL((url) => !/dex/.test(url.href));
    // `welcome: "leave"` leaves Safety and privacy for the test to read
    if (welcome === "leave") {
      await page.waitForFunction(() => window.charming?.ready === true);
      return { page, context, problems };
    }
    await readWelcome(page);
    if (!at) {
      await expect(page.getByText("Your characters")).toBeVisible();
    }
    return { page, context, problems };
  })();
  return { signing, changed, context };
}

/** Reads Safety and privacy, if the page shows it first, as it does the
 * first time someone signs in and whenever it changes (see The first
 * sign-in page in MVP62.md), so a test goes on where it was going. */
async function readWelcome(page) {
  await page.waitForFunction(() => window.charming?.ready === true);
  const read = page.locator(".welcome-read");
  if (await read.count()) {
    const age = read.getByRole("checkbox");
    if (await age.count()) {
      await age.check();
    }
    await read.getByRole("button", { name: "I have read this" }).click();
    await expect(read).toHaveCount(0);
  }
}

/** How long to wait before each time a lost request is sent again, in
 * milliseconds. The first is at once; the waits after it let what lost it
 * pass, as two sent again 16 ms apart were both lost, and the test with them. */
const AGAIN_AFTER = [0, 100, 300, 1000];

/** Sends a request from the test's own process, by `send`, and again if its
 * connection is found closed ("socket hang up"), as the browser itself does
 * with its own. Playwright sends such a request from Node, and on a busy
 * machine a few in a run of every test are lost so. A connection kept from an
 * earlier request, which the server closes after 10 seconds with nothing on it
 * (see Limits in docs/server/api-server.md), can be; one to Dex was lost which
 * was new. Each one sent again is said, which scripts/test-web.sh counts, so one
 * lost for another reason is not hidden. */
async function sentAgain(by, what, send) {
  for (const after of [...AGAIN_AFTER, null]) {
    try {
      return await send();
    } catch (e) {
      if (after === null || !/socket hang up|ECONNRESET/.test(e.message)) throw e;
      console.log(`Sent again by ${by}, at ${new Date().toISOString()}: ${what}: ${e.message.split("\n")[0]}`);
      await new Promise((done) => setTimeout(done, after));
    }
  }
}

/** Sends a request the page made, caught by `page.route`, on to the server,
 * as `route.fetch` does, but sent again if its connection is lost. */
function passOn(route, options = {}) {
  const what = `${route.request().method()} ${new URL(route.request().url()).pathname}`;
  // eslint-disable-next-line no-restricted-syntax -- the one call, sent again here
  return sentAgain("passOn", what, () => route.fetch(options));
}

/** Gets an address as whoever is signed in on this page, without the page, as
 * `page.request.get` does, but sent again if its connection is lost. */
function getAs(page, address) {
  // eslint-disable-next-line no-restricted-syntax -- the one call, sent again here
  return sentAgain("getAs", `GET ${address}`, () => page.request.get(address));
}

/** Asks the API, as whoever is signed in on this page: by the browser's
 * cookie, as the page's own requests are (see Sessions in cookies in
 * docs/server/signing-in.md). */
function api({ page }, method, path, body, headers = {}) {
  return page.evaluate(
    async ([method, path, body, headers]) => {
      // Sent again if its answer is lost, with one nonce, as the page does
      // (see Requests sent again in docs/API.md).
      const nonce = method === "GET" ? {} : { "Idempotency-Key": crypto.randomUUID() };
      const once = () => fetch(`/api/v1${path}`, {
        method,
        headers: {
          "Charming-Page": "1",
          "Content-Type": "application/json",
          ...nonce,
          ...headers,
        },
        body: body ? JSON.stringify(body) : undefined,
      });
      let answer;
      for (const wait of [200, 600, 1200, null]) {
        try {
          answer = await once();
          break;
        } catch (e) {
          if (wait === null) {
            throw e;
          }
          await new Promise((done) => setTimeout(done, wait));
        }
      }
      return { status: answer.status, body: await answer.json().catch(() => null) };
    },
    [method, path, body, headers],
  );
}

/** Makes a world, and has `players` join it by invitation. */
async function table(gm, scenario, players = [], system = "duel") {
  const id = worldId(scenario.replace(/_/g, ""));
  const made = await api(gm, "POST", "/worlds", { id, name: id, system, scenario, seed: 1 });
  expect(made.status).toBe(201);
  for (const player of players) {
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect(invited.status).toBe(201);
    const joined = await api(player, "POST", `/worlds/${id}/join`, { code: invited.body.code });
    expect(joined.status).toBe(200);
  }
  return id;
}

/** Goes to the first screen. A reload alone would go back into the world
 * this tab is in, as the page is meant to. */
async function firstScreen({ page }) {
  // Nor the design open, which a reload comes back to by its address
  await page.evaluate(() => {
    sessionStorage.removeItem("charming.session");
    history.replaceState(null, "", "/");
  });
  await page.reload();
  await expect(page.getByText("Your characters")).toBeVisible();
}

/** Unfolds one of a GM's forms on the first screen, e.g. New world, by
 * its button, unless it is open already (see The first screen in docs/page/playing.md). */
async function opened(page, label) {
  const tool = page.getByRole("button", { name: label, exact: true });
  if ((await tool.getAttribute("aria-expanded")) !== "true") {
    await tool.click();
  }
}

/** The contrast ratio (WCAG 2.2) of an element's text against what is
 * behind it: its own background and its ancestors', each laid over the
 * next where it is see-through. `pseudo`, e.g. "::placeholder", measures
 * that text instead. */
async function contrast(locator, pseudo = null) {
  return locator.evaluate((node, pseudo) => {
    const parse = (c) => {
      const m = c.match(/rgba?\(([^)]+)\)/);
      const p = m ? m[1].split(/[ ,/]+/).filter(Boolean).map(Number) : [0, 0, 0, 0];
      return { r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 };
    };
    const over = (top, under) => ({
      r: top.r * top.a + under.r * (1 - top.a),
      g: top.g * top.a + under.g * (1 - top.a),
      b: top.b * top.a + under.b * (1 - top.a),
      a: 1,
    });
    const layers = [];
    for (let n = node; n; n = n.parentElement) {
      layers.push(parse(getComputedStyle(n).backgroundColor));
    }
    const behind = layers.reverse().reduce((under, top) => over(top, under), { r: 255, g: 255, b: 255, a: 1 });
    const text = over(parse(getComputedStyle(node, pseudo).color), behind);
    const lum = ({ r, g, b }) => {
      const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
      return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
    };
    const [a, b] = [lum(text), lum(behind)].sort((x, y) => y - x);
    return (a + 0.05) / (b + 0.05);
  }, pseudo);
}

/** Opens a world from the first screen. */
async function enter(person, id) {
  await firstScreen(person);
  const { page } = person;
  await page.getByRole("button", { name: new RegExp(`^${id} \\(`) }).click();
}

/** Opens a world, and takes a character. */
async function play(person, id, character) {
  await enter(person, id);
  const seat = person.page.getByRole("dialog").getByRole("listitem").filter({ hasText: character });
  await seat.getByRole("button", { name: "Play", exact: true }).click();
  await expect(person.page.getByRole("dialog")).toBeHidden();
}

/** Shows one of the GM's tabs, by its label, in the first window (see The
 * GM's screen in tabs in docs/page/gm-screen.md). A window of its own has none. */
async function gmTab({ page }, label) {
  // The GM's screen drawn first: tabs in the first window, columns in one
  // of its own
  await page.locator("main.table").first().waitFor();
  const tab = page.getByRole("tab", { name: label, exact: true });
  if (await tab.count()) {
    await tab.click();
    await expect(tab).toHaveAttribute("aria-selected", "true");
  }
}

/** A button of the world's header, by its name: More opened first where the
 * button is in it, as the GM's rarer buttons are on a screen too narrow for
 * all of them in one row (see The GM's header in PAGE.md). */
async function headerButton({ page }, name) {
  // The header drawn, as the world opens
  await expect(page.locator(".bar .help-link")).toBeVisible();
  const more = page.locator(".bar .bar-more");
  if ((await more.isVisible()) && !(await more.evaluate((d) => d.open))) {
    const inMore = await more.evaluate((d, n) => [...d.querySelectorAll(".bar-more-card > button")].some((b) => b.textContent === n), name);
    if (inMore) {
      await more.locator("> summary").click();
    }
  }
  return page.locator(".bar").getByRole("button", { name, exact: true });
}

/** The GM's world list, its tab shown. */
async function worldList(person) {
  await gmTab(person, "The world");
  return person.page.locator(".table-list");
}

/** Chooses something in the GM's list, which shows it in Chosen. */
async function choose(person, name) {
  const { page } = person;
  // By its name, a character or not, not a command in its line, e.g. "Wound: Red"
  const exactly = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  await (await worldList(person)).getByRole("button", { name: new RegExp(`^${exactly}( \\(character\\))?$`) }).click();
  await expect(page.locator(".detail h3").first()).toHaveText(name);
}

/** The workshop's file shown with its text beside its blocks, for a test
 * which types the text: a file opens on Blocks and maps, without it. */
async function showText(page) {
  await page.getByLabel("View").selectOption("text-blocks");
}

/** The chosen encounter by the builder's form, as the Encounters tab
 * shows an encounter's blocks first. */
/** The Editor's form, chosen over its blocks, which it opens on: the
 * choice is kept from one shown to the next. */
async function asForm(form) {
  const button = form.getByRole("group", { name: /^Show .* as$/ }).getByRole("button", { name: "Form", exact: true });
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", "true");
}

/** One of the chosen kind's entries chosen in the Editor's tree, where
 * the kind chosen is open, and not in Yours, which holds the design's own
 * a second time. */
async function inTree(page, name) {
  await page.getByRole("navigation", { name: "Kinds" }).locator(".ed-tree-entry").getByRole("button", { name, exact: true }).click();
}

async function inBuilder(page) {
  await page.getByRole("region", { name: "Encounter", exact: true }).getByRole("group", { name: "Show the encounter as" }).getByRole("button", { name: "Builder" }).click();
}

module.exports = { answered, answerWith, api, asForm, asked, choose, contrast, enter, firstScreen, getAs, gmTab, headerButton, inBuilder, inTree, opened, passOn, play, readWelcome, settled, showText, signedIn, table, worldId, worldList };
