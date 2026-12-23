// Making a character, from the first screen to playing it (see Creation in docs/engine/characters.md).
const { test, expect } = require("@playwright/test");
const { api, enter, firstScreen, passOn, signedIn, table } = require("./helpers");

async function makeOne(page, game) {
  await page.getByRole("button", { name: "Make a character" }).click();
  await page.getByRole("button", { name: new RegExp(`^Make a ${game}`) }).click();
  await expect(page.locator(".wz-step h2")).toHaveText("Name");
}

const step = (page, name) => page.locator(".wz-wide .wz-steps").getByRole("button", { name });
const next = (page) => page.getByRole("button", { name: "Next", exact: true });
const sheet = (page, label) => page.locator(".wz-wide .wz-line").filter({ hasText: new RegExp(`^${label}`) }).first();
const raise = (page, label) => page.getByRole("button", { name: `Raise ${label}` });

/** Goes on to a step, and sees it, as a button still showing is the last
 * step's. */
async function onTo(page, name) {
  await next(page).click();
  await expect(page.locator(".wz-step h2")).toHaveText(name);
}

/** Name, then every attribute at 3 and Brawn and Finesse at 4. */
async function throughAttributes(page, name) {
  await page.getByLabel("Name").fill(name);
  await next(page).click();
  await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
  for (const [label, times] of [["Brawn", 3], ["Finesse", 3], ["Grit", 2], ["Wits", 2], ["Nerve", 2], ["Charm", 2]]) {
    for (let i = 0; i < times; i++) {
      await raise(page, label).click();
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
  }
  await expect(page.locator(".wz-budgets")).toContainText("0 of 14");
}

/** Counts each call the page makes of the engine in the browser, by the
 * module's function, in `window.engineAsked`. */
async function countEngineCalls(page) {
  await page.addInitScript(() => {
    // Once, though a test before may have asked for it on the same page
    if (window.engineAsked) {
      return;
    }
    window.engineAsked = {};
    const instantiate = WebAssembly.instantiate;
    WebAssembly.instantiate = async (...args) => {
      const made = await instantiate(...args);
      if (!made.instance?.exports?.previews) {
        return made;
      }
      const exports = { ...made.instance.exports };
      for (const [name, f] of Object.entries(exports)) {
        if (typeof f === "function" && !["alloc", "release"].includes(name)) {
          exports[name] = (...a) => {
            window.engineAsked[name] = (window.engineAsked[name] ?? 0) + 1;
            return f(...a);
          };
        }
      }
      return { ...made, instance: { exports } };
    };
  });
}

/** How many times the engine was asked what options would do, by the page
 * and by its worker (see Sheets in the module in docs/page/module.md). */
const previewsAsked = async (page) =>
  (await page.evaluate(() => (window.engineAsked.preview ?? 0) + (window.engineAsked.previews ?? 0))) +
  (await apartAsked(page));

/* global calls -- previews.js's own, read in its worker */
/** How many times the worker was asked for a step's options. */
async function apartAsked(page) {
  const worker = page.workers().find((w) => /previews\.js/.test(w.url()));
  return worker ? worker.evaluate(() => calls.previews ?? 0) : 0;
}

test.describe("making a character", () => {
  let ann;
  test.beforeEach(async ({ browser }) => {
    ann = await signedIn(browser, "player", { model: "window" });
  });
  test.afterEach(async () => {
    expect(ann.problems).toEqual([]);
    // She is the same person in every test, and can hold only 20 drafts.
    const { body } = await api(ann, "GET", "/drafts");
    for (const { id } of body.drafts) {
      await api(ann, "DELETE", `/drafts/${id}`);
    }
    await ann.context.close();
  });

  test("a field and a button are the elements drawn again, keeping focus and caret, as choices are saved", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    // The name is typed while the bar says "Saving", and then "Saved": the
    // field is the one typed in, still focused, with its caret where it was
    const field = page.getByLabel("Name");
    await field.click();
    await field.pressSequentially("Sable Reed");
    await field.evaluate((n) => {
      n.dataset.mark = "kept";
      n.setSelectionRange(3, 3);
    });
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(field).toHaveAttribute("data-mark", "kept");
    await expect(field).toBeFocused();
    expect(await field.evaluate((n) => [n.selectionStart, n.value])).toEqual([3, "Sable Reed"]);
    // A value raised: the button pressed is the one drawn again, with focus
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    const brawn = raise(page, "Brawn");
    await brawn.evaluate((n) => n.setAttribute("data-mark", "kept"));
    await brawn.click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(page.locator(".wz-budgets")).toContainText("of 14");
    await expect(brawn).toHaveAttribute("data-mark", "kept");
    await expect(brawn).toBeFocused();
  });

  test("a whole character, from the first screen to a seat, playing with what it bought", async ({ browser }) => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    // Next with no name yet looks as unusable as it is
    await expect(next(page)).toHaveAttribute("aria-disabled", "true");
    await expect(next(page)).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
    await throughAttributes(page, "Sable Reed");
    // Every point spent: a raise says it needs more, quietly, as it is no fault
    await expect(page.locator(".wz-opt .wz-why").first()).toContainText("left");
    await expect(page.locator(".wz-opt .wz-why.wz-blocked")).toHaveCount(0);
    await next(page).click();

    await expect(page.locator(".wz-step h2")).toHaveText("Skills");
    // Attribute points must be spent, and are: past their step, they say
    // nothing more (a play-test of a fifth edition game)
    await expect(page.locator(".wz-budgets")).toContainText("Skill points");
    await expect(page.locator(".wz-budgets")).not.toContainText("Attribute points");
    await raise(page, "Fencing").click();
    await expect(sheet(page, "Attack bonus")).toContainText("5");
    await next(page).click();

    await page.getByRole("button", { name: /^Roll 5d6/ }).click();
    await expect(page.locator(".wz-die")).toHaveCount(5);
    await page.reload();
    await expect(page.locator(".wz-step h2")).toHaveText("Coin");
    await expect(page.locator(".wz-die")).toHaveCount(5);
    await expect(page.getByRole("button", { name: /^Roll \d/ })).toHaveCount(0);
    // The Log opened stays open, coming back to the roll
    await page.locator("#wz-log summary").click();
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Weapon");
    await page.getByRole("button", { name: "Back", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Coin");
    await expect(page.locator("#wz-log")).toHaveJSProperty("open", true);
    await next(page).click();

    await expect(page.locator(".wz-step h2")).toHaveText("Weapon");
    await page.locator(".wz-pick").filter({ hasText: "Paring knife" }).click();
    await expect(sheet(page, "Weapon")).toContainText("Paring knife");
    await expect(page.locator(".wz-nav")).not.toContainText("None chosen");
    // A step which may have none has no None to press, so it says how
    await onTo(page, "Armour");
    await expect(page.locator(".wz-nav")).toContainText("None chosen. Next goes on without.");
    await onTo(page, "Trinket");
    await onTo(page, "Review");
    await expect(page.locator(".wz-step")).toContainText("Nothing to put right");
    const had = async () => (await api(ann, "GET", "/characters?system=dicey")).body.systems[0]?.characters ?? [];
    const before = (await had()).map((c) => c.id);
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Sable Reed is in your library: View shows their sheet.")).toBeVisible();
    // A run repeated has earlier ones in the same library. What it was
    // checked against is the usual case, so not on the card
    const card = page.locator(".shelf > .who").filter({ hasText: "Sable Reed" }).last();
    await expect(card).toBeVisible();
    await expect(card).not.toContainText("Checked against");
    await expect(card.getByRole("button", { name: /^Details/ })).toHaveCount(0);

    // By name, then a random id, so the last is not always the newest.
    const made = (await had()).find((c) => !before.includes(c.id));
    expect(made.items).toEqual([{ definition: "paring_knife", holder: "weapon" }]);
    // The one just made is marked, among those of earlier runs, and in sight
    const fresh = page.locator("p.who.fresh");
    await expect(fresh).toHaveCount(1);
    await expect(fresh.getByRole("button", { name: "View Sable Reed" })).toBeVisible();
    await expect(fresh.locator(".new-mark")).toHaveText("New");
    await expect(fresh).toBeInViewport();

    const gm = await signedIn(browser, "gm");
    const id = await table(gm, "dicey_start", [ann], "dicey");
    const brought = await api(ann, "POST", `/worlds/${id}/seats/first_hero`, { library: made.id });
    expect(brought.status).toBe(200);
    await enter(ann, id);
    await expect(page.getByRole("button", { name: /Strike Straw post/ })).toBeVisible();
    await gm.context.close();
  });

  test("an option is drawn by its game's card, in the card of the page", async () => {
    // See An option drawn by its game's card in ENGINE.md: Duel's tricks have a `card`
    const { page } = ann;
    await makeOne(page, "Duel");
    await page.getByLabel("Name").fill("Vale");
    await onTo(page, "Trick");
    const riposte = page.locator(".wz-pick").filter({ hasText: "Riposte" });
    // The game's facts are fields, and its words are what the card says
    await expect(riposte.locator(".wz-card .sheet-form")).toHaveAttribute("data-place", "option");
    await expect(riposte.locator(".wz-card")).toContainText("Timing");
    await expect(riposte.locator(".wz-card")).toContainText("After a parry");
    await expect(riposte.locator(".wz-card")).toContainText("A thrust back, as the blade is turned.");
    // A trick which gives none has its type's default
    await expect(page.locator(".wz-pick").filter({ has: page.locator("strong", { hasText: /^Feint$/ }) }).locator(".wz-card")).toContainText("Any time");
    // The page's own card is round it: the name, and the choosing
    await expect(riposte.locator(":scope > strong")).toHaveText("Riposte");
    await expect(riposte).toHaveAttribute("aria-pressed", "false");
    await riposte.click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(riposte).toHaveAttribute("aria-pressed", "true");
    // The card is not a second name
    await expect(riposte.locator(".form-title")).toHaveCount(0);
    // Its fields are one table: every value starts where the others do
    const starts = await page.locator(".wz-pick").filter({ hasText: "Riposte" }).locator(".wz-card .sheet-row > .sheet-value, .wz-card .sheet-chips-part > .sheet-chips").evaluateAll((els) => els.map((e) => Math.round(e.getBoundingClientRect().left)));
    expect(starts.length).toBeGreaterThan(1);
    expect(new Set(starts).size).toBe(1);
    // Its chips of definitions are words, each by its name, and a step of few
    // options shows what each says, and the whole of its text, uncut
    await expect(riposte.locator(".wz-card .sheet-chip")).toHaveText(["Feint"]);
    await expect(riposte.locator(".wz-card .sheet-chip")).toHaveCSS("border-style", "none");
    await expect(riposte.locator(".wz-card-more")).toContainText("A false opening.");
    await expect(riposte.locator(".wz-card")).toContainText("Then the next blow comes faster.");
  });

  test("Make a character says it is loading the games, comes into view, and its buttons are one width", async () => {
    const { page } = ann;
    await page.route("**/content", async (route) => {
      await new Promise((done) => setTimeout(done, 700));
      await route.continue();
    });
    await page.setViewportSize({ width: 1366, height: 500 });
    await page.reload();
    await page.getByRole("button", { name: "Make a character" }).click();
    // Said while the games are read, in place of the buttons
    await expect(page.locator(".making-loading")).toHaveText("Loading the games…");
    await expect(page.getByRole("button", { name: "Make a character" })).toHaveCount(0);
    const games = page.locator(".games .game-choice > button");
    await expect(games.first()).toBeVisible();
    await expect(page.locator(".making-loading")).toHaveCount(0);
    // The picker is brought into sight, however far down the page it is
    await expect(page.locator(".games").first()).toBeInViewport();
    // One width, none wrapping, at a laptop's width and a monitor's
    for (const width of [1366, 1920]) {
      await page.setViewportSize({ width, height: 900 });
      const boxes = await games.evaluateAll((bs) => bs.map((b) => b.getBoundingClientRect()).map((r) => [Math.round(r.width), Math.round(r.height)]));
      expect(boxes.length).toBeGreaterThan(1);
      expect(new Set(boxes.map((b) => b[0])).size).toBe(1);
      expect(new Set(boxes.map((b) => b[1])).size).toBe(1);
    }
  });

  test("an option's long text is cut to its first lines until More opens it", async () => {
    const { page } = ann;
    const long = Array.from({ length: 40 }, (_, i) => `Word${i}`).join(" ");
    await page.route("**/steps/trick/options**", async (route) => {
      const answer = await passOn(route);
      const body = await answer.json();
      const feint = body.options.find((o) => o.id === "feint");
      for (let i = 1; i <= 8; i++) {
        body.options.push({ ...feint, id: `spell_${i}`, label: `Spell ${i}`, card: null, help: null, short: `${long}\n\nThe second paragraph, ${i}.`, chosen: false });
      }
      body.total = body.options.length;
      await route.fulfill({ response: answer, json: body });
    });
    await page.reload();
    await makeOne(page, "Duel");
    await page.getByLabel("Name").fill("Vale");
    await onTo(page, "Trick");
    await page.mouse.move(0, 0);
    const spell = page.locator(".wz-pick-row").filter({ has: page.locator(".wz-pick > strong", { hasText: /^Spell 1$/ }) });
    await expect(spell.locator(".wz-desc")).not.toContainText("The second paragraph");
    await spell.getByRole("button", { name: "More about Spell 1" }).click();
    await expect(spell.locator(".wz-desc")).toContainText("The second paragraph, 1.");
    await spell.getByRole("button", { name: "Less about Spell 1" }).click();
    await expect(spell.locator(".wz-desc")).not.toContainText("The second paragraph");
  });

  test("an option's More is in its card's corner, and opening it asks the engine nothing again", async () => {
    const { page } = ann;
    await countEngineCalls(page);
    // Duel has few tricks, each shown whole; with more, as a fifth edition game has
    // spells, each shows its first paragraph and has More for the rest
    await page.route("**/steps/trick/options**", async (route) => {
      const answer = await passOn(route);
      const body = await answer.json();
      const feint = body.options.find((o) => o.id === "feint");
      for (let i = 1; i <= 6; i++) {
        body.options.push({ ...feint, id: `feint_${i}`, label: `Feint ${i}`, chosen: false });
      }
      body.total = body.options.length;
      await route.fulfill({ response: answer, json: body });
    });
    await page.reload();
    await makeOne(page, "Duel");
    await page.getByLabel("Name").fill("Vale");
    await onTo(page, "Trick");
    await page.mouse.move(0, 0);
    const riposte = page.locator(".wz-pick-row").filter({ has: page.locator(".wz-pick > strong", { hasText: /^Riposte$/ }) });
    await expect(riposte.locator(".wz-card")).not.toContainText("Then the next blow comes faster.");
    // In the card's bottom corner, over it, not a ? in a column of its own
    const more = riposte.getByRole("button", { name: "More about Riposte" });
    await expect(more).toHaveText("More");
    await expect(riposte.locator(".wz-help")).toHaveCount(0);
    const card = await riposte.locator(".wz-pick").boundingBox();
    const corner = await more.boundingBox();
    expect(corner.x + corner.width).toBeLessThanOrEqual(card.x + card.width);
    expect(corner.y + corner.height).toBeLessThanOrEqual(card.y + card.height);
    expect(corner.x).toBeGreaterThan(card.x + card.width / 2);
    expect(corner.y).toBeGreaterThan(card.y + card.height / 2);
    // Opened, the whole text and what its chips say; then Less
    const asked = await previewsAsked(page);
    expect(asked).toBeGreaterThan(0);
    await more.click();
    const less = riposte.getByRole("button", { name: "Less about Riposte" });
    await expect(less).toHaveText("Less");
    await expect(less).toHaveAttribute("aria-expanded", "true");
    await expect(riposte.locator(".wz-card")).toContainText("Then the next blow comes faster.");
    await expect(riposte.locator(".wz-card-more")).toContainText("A false opening.");
    // Nothing was chosen by it
    await expect(riposte.locator(".wz-pick")).toHaveAttribute("aria-pressed", "false");
    await less.click();
    await expect(more).toHaveAttribute("aria-expanded", "false");
    await expect(riposte.locator(".wz-card")).not.toContainText("Then the next blow comes faster.");
    // Each option was previewed as the step was drawn, and the draft is as
    // it was: opening one works none out again (a page of a fifth edition game's spells
    // took a second to open one)
    await page.mouse.move(0, 0);
    expect(await previewsAsked(page)).toBe(asked);
  });

  test("a step's options are worked out together, once the step has shown, apart from the page", async () => {
    const { page } = ann;
    await countEngineCalls(page);
    await page.reload();
    await makeOne(page, "Duel");
    await page.getByLabel("Name").fill("Vale");
    await onTo(page, "Trick");
    await page.mouse.move(0, 0);
    // Every option of the step in one call, the draft worked out once for
    // them all, in the worker, so the page goes on answering while it is:
    // a page of a fifth edition game's spells took a second, each worked out alone, and
    // the click waited for them; then half a second of the page's own
    await expect.poll(() => apartAsked(page)).toBeGreaterThan(0);
    expect(await page.evaluate(() => window.engineAsked.preview ?? 0)).toBe(0);
    expect(await page.evaluate(() => window.engineAsked.previews ?? 0)).toBe(0);
    // The page holds no copy of the module or the game system: the worker
    // fetches and loads both, so none passes through the page's thread
    expect(await page.evaluate(() => window.engineAsked.load ?? 0)).toBe(0);
    const before = await apartAsked(page);
    // A choice: the draft changes, and its options are worked out again,
    // together, once
    const riposte = page.locator(".wz-pick", { has: page.locator("strong", { hasText: /^Riposte$/ }) });
    await riposte.click();
    await expect(riposte).toHaveAttribute("aria-pressed", "true");
    await page.mouse.move(0, 0);
    await expect.poll(() => apartAsked(page)).toBe(before + 1);
    expect(await page.evaluate(() => window.engineAsked.preview ?? 0)).toBe(0);
  });

  test("with no worker, the page's own module works a step's options out", async () => {
    const { page } = ann;
    await countEngineCalls(page);
    await page.route("**/previews.js*", (route) => route.abort());
    await page.reload();
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Apart");
    await next(page).click();
    await page.mouse.move(0, 0);
    const brawn = page.locator(".wz-opt").filter({ hasText: "Brawn" });
    await expect(brawn.locator(".wz-why")).toContainText("Can carry 4 to 8");
    expect(await page.evaluate(() => window.engineAsked.previews ?? 0)).toBeGreaterThan(0);
    expect(await page.evaluate(() => window.engineAsked.load ?? 0)).toBe(1);
    expect(await apartAsked(page)).toBe(0);
  });

  test("an ability chosen is kept in the library, and learnt in a seat", async ({ browser }) => {
    // See Abilities chosen as a character is made in docs/engine/characters.md: Duel's fighter is made with a trick.
    const { page } = ann;
    await makeOne(page, "Duel");
    await page.getByLabel("Name").fill("Vale");
    await onTo(page, "Trick");
    await page.locator(".wz-pick").filter({ hasText: "Riposte" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo(page, "Review");
    await expect(page.locator(".wz-step")).toContainText("Nothing to put right");
    const had = async () => (await api(ann, "GET", "/characters?system=duel")).body.systems[0]?.characters ?? [];
    const before = (await had()).map((c) => c.id);
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Vale is in your library")).toBeVisible();
    const made = (await had()).find((c) => !before.includes(c.id));
    expect(made.items).toEqual([{ definition: "riposte", holder: "trick" }]);

    const gm = await signedIn(browser, "gm");
    const id = await table(gm, "duel_night", [ann]);
    const brought = await api(ann, "POST", `/worlds/${id}/seats/blue`, { library: made.id });
    expect(brought.status).toBe(200);
    // Duel has a GM, who takes what a player brings.
    expect((await api(gm, "POST", `/worlds/${id}/offers/${made.id}/accept`)).status).toBe(200);
    await enter(ann, id);
    await page.getByRole("button", { name: /^Riposte$/ }).click();
    await expect(page.locator(".log")).toContainText("Vale ripostes.");
    await gm.context.close();
  });

  test("a value on the sheet says how it was worked out", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Ash Wren");
    // 8, and Finesse 4, with no armour or trinket, a term to a line
    await sheet(page, "Guard").getByRole("button", { name: "Why is Guard 12?" }).click();
    const why = page.getByRole("region", { name: "Why Guard is 12" });
    await expect(why).toContainText("12, adding up:");
    // Each amount first, signed; what adds nothing now is greyed and says so
    await expect(why.locator(".wz-terms li")).toHaveText([
      "8",
      "+4 Finesse",
      "+0 Armour nothing (adds nothing now)",
      "+0 Trinket nothing (adds nothing now)",
    ]);
    await expect(why.locator(".wz-terms li.wz-nil")).toHaveCount(2);
    // Finesse opens its own explanation beneath its line, as a tree
    await why.getByRole("button", { name: "Finesse" }).click();
    await expect(why.locator(".wz-why-sub")).toContainText("4, chosen at Attributes");
    await expect(why.getByRole("button", { name: "Finesse" })).toHaveAttribute("aria-expanded", "true");
    await page.getByRole("button", { name: "Close" }).click();
    await expect(page.getByRole("region", { name: /^Why / })).toHaveCount(0);
  });

  test("an explanation writes a value below zero with a minus sign, as the sheet does", async () => {
    const { page } = ann;
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").fill("Minus");
    await next(page).click();
    await page.locator(".wz-pick").filter({ hasText: "Medic" }).click();
    await next(page).click();
    await page.getByLabel("Sense value").selectOption("-1");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.locator(".wz-wide").getByRole("button", { name: /^Why is Sense / }).click();
    const why = page.getByRole("region", { name: /^Why Sense is / });
    await expect(why).toContainText("Sense −1");
    await expect(why).not.toContainText("-1");
  });

  test("a preview is what choosing it then gives", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Preview");
    await next(page).click();

    // In words beside the row, from the engine in the browser
    const brawn = page.locator(".wz-opt").filter({ hasText: "Brawn" });
    await expect(brawn.locator(".wz-why")).toContainText("Can carry 4 to 8");
    await raise(page, "Grit").hover();
    await expect(sheet(page, "Stamina").locator("dd")).toContainText("12");
    await expect(sheet(page, "Stamina").locator(".wz-was")).toHaveText("10");
    // From what it is to what it would be, not two numbers side by side
    await expect(sheet(page, "Stamina").locator("dd")).toContainText("10 → 12");
    await raise(page, "Grit").click();
    await page.mouse.move(0, 0);
    await expect(sheet(page, "Stamina").locator("dd")).toHaveText("12");
    await expect(sheet(page, "Stamina").locator(".wz-was")).toHaveCount(0);
  });

  test("pointing at what is chosen says the preview is of taking it off", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Offhand");
    await onTo(page, "Skills");
    await onTo(page, "Coin");
    await page.getByRole("button", { name: /^Roll 5d6/ }).click();
    await expect(page.locator(".wz-die")).toHaveCount(5);
    await onTo(page, "Weapon");

    const knife = page.locator(".wz-pick").filter({ hasText: "Paring knife" });
    await knife.hover();
    await expect(page.locator(".wz-wide .wz-preview-note")).toHaveCount(0);
    await knife.click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.mouse.move(0, 0);
    await knife.hover();
    await expect(page.locator(".wz-wide .wz-preview-note")).toHaveText("If you take Paring knife off:");
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-wide .wz-preview-note")).toHaveCount(0);
  });

  test("a preview and a change mark only the rows they change", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Only");
    await next(page).click();

    // Grit moves Stamina, and Guard comes from Finesse. A row which can be
    // asked why was once marked, as its button was compared with the text.
    await raise(page, "Grit").hover();
    await expect(sheet(page, "Stamina").locator(".wz-was")).toHaveText("10");
    await expect(sheet(page, "Guard").locator(".wz-was")).toHaveCount(0);
    await expect(sheet(page, "Guard").locator("dd")).not.toHaveClass(/wz-moved/);
    await raise(page, "Grit").click();
    await page.mouse.move(0, 0);
    await expect(sheet(page, "Stamina").locator("dd")).toHaveText("12");
    await expect(sheet(page, "Guard").locator("dd")).not.toHaveClass(/wz-flash/);
  });

  test("with no module, it all works, and shows no previews", async () => {
    const { page } = ann;
    await page.route("**/creation.wasm*", (route) => route.abort());
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Plain");
    await next(page).click();
    await expect(page.locator(".wz-opt").first()).toContainText("Next: 1 point");
    await expect(page.locator(".wz-opt").first()).not.toContainText("Can carry");
    await raise(page, "Brawn").click();
    await expect(page.locator(".wz-budgets")).toContainText("13 of 14");
  });

  test("what is in the way is red only while pointing at it, or once it is broken", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Reds");
    await page.getByRole("button", { name: "Lower Charm" }).click();
    await raise(page, "Nerve").click();
    await next(page).click();

    const red = page.locator(".wz-wide dt.wz-stops");
    await page.mouse.move(0, 0);
    await expect(red).toHaveCount(0);
    await page.locator(".wz-opt").filter({ hasText: "Haggling" }).hover();
    await expect(red).toContainText("Charm");
    await expect(page.locator(".wz-wide dd.wz-stops")).toContainText("needs 3");
    await page.mouse.move(0, 0);
    await expect(red).toHaveCount(0);

    // Finesse is 4, so only Prowling stands in the way of Tumbling
    await page.locator(".wz-opt").filter({ hasText: "Tumbling" }).hover();
    await expect(red).toHaveCount(1);
    await expect(red).toContainText("Prowling");
  });

  test("help is short always, and long on pointing, everywhere it is", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Helped");
    await next(page).click();
    const brawn = page.locator(".wz-opt").filter({ hasText: "Brawn" });
    await expect(brawn.locator(".wz-short")).toHaveText("Hits hard, and carries more.");
    await expect(brawn.locator(".wz-long")).toBeHidden();
    await brawn.locator("strong").hover();
    await expect(brawn.locator(".wz-long")).toBeVisible();

    // The sheet shows none until pointed at, on the whole of its line
    await expect(page.locator(".wz-sheet .wz-wide .wz-short")).toHaveCount(0);
    const stamina = sheet(page, "Stamina");
    await stamina.locator("dd").hover();
    await expect(stamina.locator(".wz-long")).toContainText("8, plus 2 for each Grit");
  });

  test("changing your mind flags what it breaks, and nothing is removed", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Changing");
    await next(page).click();
    await raise(page, "Prowling").click();
    await raise(page, "Tumbling").click();
    await raise(page, "Tumbling").click();
    await expect(page.locator(".wz-budgets")).toContainText("1 of 5");

    await step(page, /Attributes/).click();
    await page.getByRole("button", { name: "Lower Wits" }).click();
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-budgets")).toContainText("0 of 4");
    await page.getByRole("button", { name: "Lower Wits" }).click();
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-budgets")).toContainText("-1 of 3");
    await page.getByRole("button", { name: "Lower Finesse" }).click();
    await expect(sheet(page, "Finesse")).toContainText("3");
    await page.mouse.move(0, 0);
    await expect(step(page, /Skills/)).toContainText("1 to put right");
    await expect(sheet(page, "Tumbling")).toContainText("2");

    await step(page, /Skills/).click();
    await expect(page.locator(".wz-step .wz-problems")).toContainText("overspent");
    await expect(page.locator(".wz-opt").filter({ hasText: "Tumbling" }).locator(".wz-stepper input")).toHaveValue("2");
  });

  test("a change which takes off a later choice asks first, and can be kept as it was", async () => {
    // A human QA pass, 5 to 7: Haggling needs Charm 3, so lowering Charm
    // would take it off. The page says so, and nothing changes until the
    // player goes on
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Haggler");
    await next(page).click();
    await raise(page, "Haggling").click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await step(page, /Attributes/).click();

    await page.getByRole("button", { name: "Lower Charm" }).click();
    const asking = page.getByRole("alertdialog", { name: "This takes off other choices" });
    await expect(asking).toContainText("This takes off Haggling 1 (Skills)");
    await asking.getByRole("button", { name: "Keep as it was" }).click();
    await expect(asking).toHaveCount(0);
    await page.mouse.move(0, 0);
    await expect(page.getByLabel("Charm value")).toHaveValue("3");
    await expect(sheet(page, "Haggling")).toContainText("1");

    await page.getByRole("button", { name: "Lower Charm" }).click();
    await asking.getByRole("button", { name: "Change anyway" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(page.locator(".wz-step [role=status]")).toContainText("Taken off: Haggling 1 (Skills).");
    await page.mouse.move(0, 0);
    await expect(page.getByLabel("Charm value")).toHaveValue("2");
    await expect(sheet(page, "Haggling")).toContainText("0");
  });

  test("the next step opens in the list as Next does, and a step says what is left of what it spends", async () => {
    // A human QA pass, 20 and 25
    const { page } = ann;
    await makeOne(page, "Dicey");
    await expect(step(page, /Attributes/)).toBeDisabled();
    await page.getByLabel("Name").fill("Listed");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(step(page, /Attributes/)).toBeEnabled();
    await expect(step(page, /Attributes/)).toContainText("next");
    await step(page, /Attributes/).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await expect(page.locator(".wz-step .wz-spends")).toContainText("left 14");
  });

  test("Choose for me gives each stat what the game suggests", async () => {
    // A human QA pass, 18: a medic's Heart highest, one press for all four
    const { page } = ann;
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").fill("Suggested");
    await next(page).click();
    await page.locator(".wz-pick").filter({ hasText: "Medic" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next(page).click();
    await page.getByRole("button", { name: "Choose for me" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    for (const [label, value] of [["Heart", "2"], ["Sense", "1"], ["Salt", "0"], ["Shadow", "-1"]]) {
      await expect(page.getByLabel(`${label} value`)).toHaveValue(value);
    }
    await expect(next(page)).not.toHaveAttribute("aria-disabled", "true");
  });

  test("a lost connection is told, and nothing is shown as saved which is not", async () => {
    const { page, context } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Offline");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await context.setOffline(true);
    await raise(page, "Brawn").click();
    await expect(page.locator(".wz-status")).toHaveText("Not saved. Trying again.");
    await context.setOffline(false);
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-budgets")).toContainText("13 of 14");
  });

  test("choices made while one is saving are all kept", async () => {
    const { page } = ann;
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").fill("Quick");
    await next(page).click();
    await page.locator(".wz-pick").filter({ hasText: "Medic" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next(page).click();
    await expect(page.getByLabel("Salt value")).toBeVisible();

    // The first is held at the server, so the others are made while it saves.
    let arrive;
    const held = new Promise((resolve) => {
      arrive = resolve;
    });
    await page.route("**/steps/*", async (route) => {
      if (route.request().method() === "PUT") {
        await held;
      }
      await route.continue();
    });
    await page.getByLabel("Salt value").selectOption("2");
    await expect(page.locator(".wz-status")).toHaveText("Saving");
    await page.getByLabel("Shadow value").selectOption("1");
    await page.getByLabel("Heart value").selectOption("0");
    await page.getByLabel("Sense value").selectOption("-1");
    arrive();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.unroute("**/steps/*");

    for (const [label, value] of [["Salt", "2"], ["Shadow", "1"], ["Heart", "0"], ["Sense", "-1"]]) {
      await expect(page.getByLabel(`${label} value`)).toHaveValue(value);
    }
    await page.reload();
    await expect(page.getByLabel("Sense value")).toHaveValue("-1");
    await expect(page.getByLabel("Shadow value")).toHaveValue("1");
    await expect(next(page)).not.toHaveAttribute("aria-disabled", "true");
  });

  test("a raise made while the one before it saves goes on from it, so two raises are two", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Twice");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Skills");
    await raise(page, "Prowling").click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    // The first is held at the server, so the second is made while the
    // page still shows the skill as it was
    let arrive;
    const held = new Promise((resolve) => {
      arrive = resolve;
    });
    await page.route("**/steps/*", async (route) => {
      if (route.request().method() === "PUT") {
        await held;
      }
      await route.continue();
    });
    await raise(page, "Tumbling").click();
    await expect(page.locator(".wz-status")).toHaveText("Saving");
    await raise(page, "Tumbling").click();
    arrive();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.unroute("**/steps/*");
    await expect(page.locator(".wz-opt").filter({ hasText: "Tumbling" }).locator(".wz-stepper input")).toHaveValue("2");
  });

  test("Next pressed while a choice saves waits for it, and is not told the draft changed elsewhere", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await throughAttributes(page, "Hasty");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Skills");
    await raise(page, "Fencing").click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo(page, "Coin");
    await page.getByRole("button", { name: /^Roll 5d6/ }).click();
    await expect(page.locator(".wz-die")).toHaveCount(5);
    await onTo(page, "Weapon");
    // The choice is held at the server, and Next is pressed meanwhile: the
    // step is reached from the revision the choice gives, not the old one
    let arrive;
    const held = new Promise((resolve) => {
      arrive = resolve;
    });
    await page.route("**/steps/*", async (route) => {
      if (route.request().method() === "PUT") {
        await held;
      }
      await route.continue();
    });
    await page.locator(".wz-pick").filter({ hasText: "Paring knife" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saving");
    // A page which sent the step's reach now would have it answered before the
    // choice reaches the server, which then holds the old revision; this one
    // sends nothing until the choice is saved, so the wait ends unanswered
    const reached = page.waitForResponse((r) => r.url().includes("/reach"), { timeout: 1500 }).catch(() => null);
    await next(page).click();
    await reached;
    arrive();
    await expect(page.locator(".wz-step h2")).toHaveText("Armour");
    await page.unroute("**/steps/*");
    await expect(page.getByText("changed elsewhere")).toHaveCount(0);
    await page.getByRole("button", { name: "Back", exact: true }).click();
    await expect(sheet(page, "Weapon")).toContainText("Paring knife");
  });

  test("a name is saved once typing pauses, and letters typed while it saves are kept", async () => {
    // A human QA pass, 29: each letter was saved, and a save coming back
    // drew the name as it was when sent
    const { page } = ann;
    await makeOne(page, "Lanterns");
    let saves = 0;
    let arrive;
    const held = new Promise((resolve) => {
      arrive = resolve;
    });
    await page.route("**/steps/name", async (route) => {
      if (route.request().method() === "PUT") {
        saves += 1;
        if (saves === 1) {
          await held;
        }
      }
      await route.continue();
    });
    const name = page.getByLabel("Name");
    await name.pressSequentially("Ash", { delay: 150 });
    await expect(page.locator(".wz-status")).toHaveText("Saving");
    await expect.poll(() => saves).toBe(1);
    // The first save is held: more is typed, then it comes back
    await name.pressSequentially("ford", { delay: 150 });
    arrive();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(name).toHaveValue("Ashford");
    // The field is not taken away as the first save is drawn, so the rest
    // is saved when typing pauses, not by leaving a field which was removed
    await expect.poll(() => saves).toBe(2);
    await page.unroute("**/steps/name");
    await expect(async () => {
      await page.reload();
      await expect(page.getByLabel("Name")).toHaveValue("Ashford", { timeout: 2000 });
    }).toPass();
  });

  test("a step of several lines keeps them, and shows them as they will read", async () => {
    // A backstory, as a fifth edition game asks for one (What players said of making a
    // character, in BACKLOG.md): a box of lines, with Markdown, as a note is
    const { page } = ann;
    await makeOne(page, "Tryout");
    await page.getByLabel("Name", { exact: true }).fill("Pip");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo(page, "Roll");
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    await expect(page.locator(".wz-throw")).toHaveCount(3);
    const totals = await page.locator(".wz-throw .wz-throw-total").allTextContents();
    const rolled = totals.map((t) => t.replace("= ", "").trim());
    await onTo(page, "Scores");
    for (const [i, id] of ["MIGHT", "GRACE", "WITS"].entries()) {
      await page.locator(`#wz-pick-${id}`).selectOption(rolled[i]);
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    await onTo(page, "Wares");
    await onTo(page, "Portrait");
    await onTo(page, "Story");
    const story = page.getByLabel("Story", { exact: true });
    expect(await story.evaluate((n) => n.tagName)).toBe("TEXTAREA");
    await expect(page.locator(".wz-field .wz-quiet")).toHaveText(
      "Up to 20,000 characters, with Markdown for *emphasis*, lists and headings. You may leave this empty.",
    );
    // Nothing written, nothing to read
    await expect(page.getByLabel("Story as it reads")).toHaveCount(0);
    await story.fill("Born on the *marsh*.\n\nA fisher's child, and glad to leave.");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    const reads = page.getByLabel("Story as it reads");
    await expect(reads.locator("em")).toHaveText("marsh");
    await expect(reads.locator("p")).toHaveCount(2);
    // Kept as written, lines and all
    await page.reload();
    await expect(page.locator(".wz-step h2")).toHaveText("Story");
    await expect(page.getByLabel("Story", { exact: true })).toHaveValue("Born on the *marsh*.\n\nA fisher's child, and glad to leave.");
  });

  test("a search which leaves a few keeps its field, and says what it hides which is chosen", async () => {
    // The maker's recording, 2026-12-15: typing "shortsword" left three
    // cards, and the field went with the fourteen, so the search stopped at
    // "sh" and could not be cleared, and the Dagger chosen was out of sight
    const { page } = ann;
    await makeOne(page, "Tryout");
    await page.getByLabel("Name", { exact: true }).fill("Magpie");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo(page, "Trinkets");
    await expect(page.locator(".wz-pick")).toHaveCount(14);
    await page.locator(".wz-pick").filter({ hasText: "Button" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    const search = page.getByLabel("Search Trinkets");
    await search.pressSequentially("shell");
    await expect(page.locator(".wz-pick")).toHaveCount(1);
    await expect(search).toBeVisible();
    await expect(search).toHaveValue("shell");
    await expect(page.locator(".wz-hidden-chosen")).toContainText("Button");
    // Cleared, all are back and nothing is said
    await search.fill("");
    await expect(page.locator(".wz-pick")).toHaveCount(14);
    await expect(page.locator(".wz-hidden-chosen")).toHaveCount(0);
    // What matches and is chosen is shown, and nothing is said of it
    await search.fill("butt");
    await expect(page.locator(".wz-pick")).toHaveCount(1);
    await expect(page.locator(".wz-pick")).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".wz-hidden-chosen")).toHaveCount(0);
  });

  test("a budget with nothing in it is not shown, and shown once it has something", async () => {
    // The maker's recording, 2026-12-15: "Gold 0 gp of 0 gp" before a class
    // or a background was chosen
    const { page } = ann;
    await makeOne(page, "Tryout");
    await page.getByLabel("Name", { exact: true }).fill("Pauper");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(page.locator("#wz-budgets")).toHaveCount(0);
    await page.getByLabel("Name", { exact: true }).fill("Pip");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(page.locator("#wz-budgets")).toContainText("Coin");
  });

  test("a step whose options are slow to come can be redrawn while it waits", async () => {
    const { page } = ann;
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").fill("Slow");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    let arrive;
    const held = new Promise((resolve) => {
      arrive = resolve;
    });
    let reads = 0;
    await page.route("**/options*", async (route) => {
      reads += 1;
      await held;
      await route.continue();
    });
    const asked = page.waitForRequest("**/options*");
    await next(page).click();
    await asked;
    // Pressed again, it is the same step, and does not start again.
    await next(page).click();
    await page.getByRole("button", { name: "Throw away" }).click();
    arrive();
    await expect(page.locator(".wz-step h2")).toHaveText("Calling");
    expect(reads).toBe(1);
    expect(ann.problems).toEqual([]);
    await page.unroute("**/options*");
  });

  test("a second tab finds out, and neither loses anything", async () => {
    const { page, context } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Two tabs");
    await next(page).click();
    const second = await context.newPage();
    // What a tab keeps stays in it, so this one is given it, as opening a
    // link from one signed-in tab would not
    const stored = await page.evaluate(() => JSON.stringify(sessionStorage));
    await second.goto("/");
    await second.evaluate((text) => {
      for (const [key, value] of Object.entries(JSON.parse(text))) {
        sessionStorage.setItem(key, value);
      }
    }, stored);
    await second.goto(page.url().replace("#", "?again#"));
    await expect(second.locator(".wz-step h2")).toHaveText("Attributes");
    await raise(second, "Brawn").click();
    // A pointer left on Raise previews the next one, beside what is so.
    await second.mouse.move(0, 0);
    await expect(second.locator(".wz-budgets")).toContainText("13 of 14");
    await raise(page, "Grit").click();
    await expect(page.locator(".wz-step")).toContainText("Changed elsewhere");
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-budgets")).toContainText("13 of 14");
    await second.close();
  });

  test("a draft changed elsewhere which then cannot be read says so", async () => {
    const { page, context } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Two tabs again");
    await next(page).click();
    const second = await context.newPage();
    const stored = await page.evaluate(() => JSON.stringify(sessionStorage));
    await second.goto("/");
    await second.evaluate((text) => {
      for (const [key, value] of Object.entries(JSON.parse(text))) {
        sessionStorage.setItem(key, value);
      }
    }, stored);
    await second.goto(page.url().replace("#", "?again#"));
    await expect(second.locator(".wz-step h2")).toHaveText("Attributes");
    await raise(second, "Brawn").click();
    // Away from the button, whose preview of raising again would say "13 → 12"
    await second.mouse.move(0, 0);
    await expect(second.locator(".wz-budgets")).toContainText("13 of 14");
    // Reading the draft again, after the refusal, fails too.
    const reading = /\/drafts\/[^/?]+(\?.*)?$/;
    await page.route(reading, (route) => (route.request().method() === "GET" ? route.abort() : route.continue()));
    await raise(page, "Grit").click();
    await expect(page.locator(".wz-step")).toContainText("could not be read");
    await page.unroute(reading);
    await second.close();
  });

  test("a choice saved, with its options then unread, is not taken for lost", async () => {
    // A fourth pass over the code: the save said "Not saved. Trying again" and nothing tried
    const { page } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Unread");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    const reading = "**/options*";
    await page.route(reading, (route) => route.abort());
    await raise(page, "Brawn").click();
    await expect(page.locator(".wz-step")).toContainText("could not be read");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.unroute(reading);
  });

  test("a draft is left, and carried on from the first screen", async () => {
    const { page } = ann;
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Later");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await page.getByRole("button", { name: "Leave" }).click();
    // With no finished character, the library does not say there are none
    // under the one unfinished (a play-test of a fifth edition game)
    await page.route("**/api/v1/characters", (r) => r.fulfill({ json: { systems: [] } }));
    await firstScreen(ann);
    await expect(page.getByText("No finished characters yet: carry on with an unfinished one")).toBeVisible();
    await expect(page.getByText("No characters yet")).toHaveCount(0);
    await page.unroute("**/api/v1/characters");
    // What Carry on brings back is said
    await expect(page.getByText("Carry on takes you back to the furthest step you reached")).toBeVisible();
    // A row, its name then its game and step in quieter words
    const row = page.locator(".drafts .who").filter({ hasText: "Later" }).filter({ hasText: "Dicey · at Attributes" });
    await row.getByRole("button", { name: "Carry on" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await page.getByRole("button", { name: "Leave" }).click();
    await firstScreen(ann);
    await page.locator(".who").filter({ hasText: "Later" }).getByRole("button", { name: "Throw away" }).click();
    await expect(page.locator(".who").filter({ hasText: "Later" })).toHaveCount(0);
  });

  test("a game's rules are asked for again as a draft is opened, so a design changed meanwhile is previewed by its new rules", async () => {
    const { page } = ann;
    const counts = () => {
      const worker = page.workers().find((w) => /previews\.js/.test(w.url()));
      return worker.evaluate(() => [calls.loads ?? 0, calls.same ?? 0]);
    };
    const leaveAndCarryOn = async () => {
      // Not a reload: the page, and its worker, are the same
      await page.getByRole("button", { name: "Leave" }).click();
      await expect(page.getByText("Your characters")).toBeVisible();
      const row = page.locator(".drafts .who").filter({ hasText: "Again" });
      await row.getByRole("button", { name: "Carry on" }).click();
      await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    };
    await makeOne(page, "Dicey");
    await page.getByLabel("Name").fill("Again");
    await next(page).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Attributes");
    await expect.poll(() => counts()).toEqual([1, 0]);

    // The rules as they were: the server says so, and nothing is loaded again
    await leaveAndCarryOn();
    await expect.poll(() => counts()).toEqual([2, 1]);

    // The rules changed in between, as a design's house rules may be: their
    // tag is not the one loaded, so they are loaded, and previews still work
    const rules = "**/systems/*/creation*";
    await page.route(rules, async (route) => {
      const real = await passOn(route);
      await route.fulfill({ response: real, headers: { ...real.headers(), etag: '"another"' } });
    });
    await leaveAndCarryOn();
    await expect.poll(() => counts()).toEqual([3, 1]);
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-opt").filter({ hasText: "Brawn" }).locator(".wz-why")).toContainText("Can carry");
    await page.unroute(rules);
    await page.getByRole("button", { name: "Leave" }).click();
    await expect(page.getByText("Your characters")).toBeVisible();
    await page.locator(".who").filter({ hasText: "Again" }).getByRole("button", { name: "Throw away" }).click();
  });

  test("a roll of several throws shows each, and what was rolled is handed out", async () => {
    const { page } = ann;
    await page.getByRole("button", { name: "Make a character" }).click();
    // Each game says what it is
    await expect(page.locator(".games li").filter({ hasText: "Tryout" })).toContainText("Three scores rolled");
    // Each game is a card as wide as its column lets it be, its words and
    // its button whole, not squeezed as the small cards of pictures in play
    // are (a UI review found them 88 pixels wide, a word to a line)
    for (const card of await page.locator(".games li").all()) {
      const box = await card.boundingBox();
      expect(box.width).toBeGreaterThan(200);
      const made = await card.getByRole("button", { name: /^Make a / }).boundingBox();
      expect(made.x + made.width).toBeLessThanOrEqual(box.x + box.width);
    }
    await page.getByRole("button", { name: "Make a Tryout character" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    // Exactly, as the sheet's two pages have a tab list "Pages of Unnamed's sheet"
    await page.getByLabel("Name", { exact: true }).fill("Pip");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    // Saving says that leaving is safe
    await expect(page.locator(".wz-status-note")).toHaveText("Leave at any time: it is kept.");
    // A group says where it is filled, as a button which goes there
    const scores = page.locator(".wz-wide .sheet-group").filter({ hasText: "Scores" });
    await expect(scores.locator(".sheet-open-step")).toHaveText("Go to Scores");
    // and says once what is still to choose there; the rest are quiet
    await expect(scores.locator(".to-choose")).toHaveCount(1);
    await expect(scores.locator(".to-choose-again")).toHaveCount(2);
    // A value with `opens` shows its page, as its tab would (see Sheets in
    // DSL.md), and says where it goes
    const side = page.locator(".wz-wide .sheet");
    const about = side.getByRole("button", { name: "Who they are: open About" });
    await expect(about).toHaveAttribute("title", "Open About");
    await about.click();
    await expect(side.getByRole("tab", { name: "About" })).toHaveAttribute("aria-selected", "true");
    await expect(side.locator(".sheet-row").filter({ hasText: "Name" })).toContainText("Pip");
    await side.getByRole("tab", { name: "Main" }).click();
    await onTo(page, "Roll");
    await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
    const throws = page.locator(".wz-throw");
    await expect(throws).toHaveCount(3);
    for (let i = 0; i < 3; i++) {
      // Two dice each, the lower dropped
      await expect(throws.nth(i).locator(".wz-die")).toHaveCount(2);
      await expect(throws.nth(i).locator(".wz-die.wz-dropped")).toHaveCount(1);
    }
    await expect(page.locator(".wz-step")).toContainText("from 2d4kh1, 3 times");
    const totals = await throws.locator(".wz-throw-total").allTextContents();
    const rolled = totals.map((t) => Number(t.replace("= ", ""))).sort((a, b) => b - a);
    await onTo(page, "Scores");
    // A value rolled twice is offered once
    const offered = await page.locator("#wz-pick-MIGHT option:not([disabled])").evaluateAll((os) => os.map((o) => Number(o.value)));
    expect(offered).toEqual([...new Set(rolled)]);
    // Each given what was rolled, a value rolled twice given twice
    const ids = ["MIGHT", "GRACE", "WITS"];
    for (const [i, id] of ids.entries()) {
      await page.locator(`#wz-pick-${id}`).selectOption(String(rolled[i]));
      await expect(page.locator(".wz-status")).toHaveText("Saved");
    }
    for (const [i, id] of ids.entries()) {
      await expect(page.locator(`#wz-pick-${id}`)).toHaveValue(String(rolled[i]));
    }
    // A second choice made while the page draws what the first gave is not
    // lost: the page asks for the options again after each save, so that
    // answer is held back until the second is made
    let release;
    const held = new Promise((r) => {
      release = r;
    });
    await page.route("**/steps/scores/options**", async (route) => {
      await held;
      await route.continue();
    });
    const put = () => page.waitForResponse((r) => r.request().method() === "PUT" && r.url().includes("/steps/scores"));
    const first = put();
    await page.locator("#wz-pick-MIGHT").selectOption(String(rolled[2]));
    await first;
    const second = put();
    await page.locator("#wz-pick-GRACE").selectOption(String(rolled[0]));
    release();
    expect((await second).status()).toBe(200);
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.unroute("**/steps/scores/options**");
    await page.reload();
    await expect(page.locator("#wz-pick-MIGHT")).toHaveValue(String(rolled[2]));
    await expect(page.locator("#wz-pick-GRACE")).toHaveValue(String(rolled[0]));
    await onTo(page, "Wares");
    // Only what is for sale, at its price as the game writes it
    const wares = page.locator(".wz-pick");
    await expect(wares).toHaveCount(3);
    await expect(wares.filter({ hasText: "Crown" })).toHaveCount(0);
    await expect(wares.filter({ hasText: "Rope" }).locator(".wz-cost")).toHaveText("5 pence");
    // Few to choose from, each says all it has, without pointing at it
    await page.mouse.move(0, 0);
    await expect(wares.filter({ hasText: "Rope" }).locator(".wz-more")).toHaveText("Fifty feet of it, for climbing.");
    await expect(page.getByRole("button", { name: "More about Rope" })).toHaveCount(0);
    // Cards side by side are as tall as each other, not ragged (A human QA
    // pass, 32)
    const boxes = await wares.evaluateAll((ns) => ns.map((n) => {
      const r = n.getBoundingClientRect();
      return [Math.round(r.top), Math.round(r.height)];
    }));
    for (const [top, height] of boxes) {
      for (const [other, tall] of boxes.filter(([t]) => t === top)) {
        expect(tall, `cards at ${other}`).toBe(height);
      }
    }
    await expect(page.locator(".wz-budgets")).toContainText("2 pounds of 2 pounds");
    // The module works out a sheet's `insert` as the server does
    await wares.filter({ hasText: "Rope" }).hover();
    await expect(page.getByRole("region", { name: "Gear" })).toContainText("→ 2");
    // Two clicks, one straight after the other: both are chosen, not the
    // second alone (A new GM's play-test of a fifth edition scenario: Perception, then
    // Acrobatics, and only Acrobatics stuck)
    const ropeBox = () => wares.filter({ hasText: "Rope" }).evaluate((n) => {
      const r = n.getBoundingClientRect();
      return [r.left, r.top, r.width, r.height].map(Math.round);
    });
    const unchosen = await ropeBox();
    await wares.filter({ hasText: "Rope" }).click();
    await wares.filter({ hasText: "Lamp" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(wares.filter({ hasText: "Rope" })).toHaveAttribute("aria-pressed", "true");
    await expect(wares.filter({ hasText: "Lamp" })).toHaveAttribute("aria-pressed", "true");
    // Its − 1 + comes in the card's foot, and the card is as it was, not
    // squeezed to make room for them beside it (the user: cards were
    // suddenly compressed for no reason)
    await expect(page.getByRole("button", { name: "One more Rope" })).toBeVisible();
    expect(await ropeBox()).toEqual(unchosen);
    const inside = await page.getByRole("button", { name: "One more Rope" }).evaluate((b) => {
      const card = b.closest(".wz-pick-box").querySelector(".wz-pick").getBoundingClientRect();
      const r = b.getBoundingClientRect();
      return r.left >= card.left && r.right <= card.right && r.top >= card.top && r.bottom <= card.bottom;
    });
    expect(inside).toBe(true);
    // The same, with the click made in the gap after the first is saved and
    // before the page is drawn from it, which a loaded machine makes of a
    // quick player's two clicks (the page was drawn with Rope not yet chosen,
    // so Lamp was chosen alone): the options of the step are held to widen it
    for (const name of ["Lamp", "Rope"]) {
      await page.getByRole("button", { name: `One fewer ${name}` }).click();
      await expect(page.locator(".wz-status")).toHaveText("Saved");
      await expect(wares.filter({ hasText: name })).toHaveAttribute("aria-pressed", "false");
    }
    await expect(wares.filter({ hasText: "Lamp" })).toHaveAttribute("aria-pressed", "false");
    let openOptions;
    const heldOptions = new Promise((r) => {
      openOptions = r;
    });
    await page.route("**/steps/wares/options**", async (route) => {
      await heldOptions;
      await route.continue();
    });
    const rope = page.waitForResponse((r) => r.request().method() === "PUT" && r.url().includes("/steps/wares"));
    await wares.filter({ hasText: "Rope" }).click();
    await rope;
    await wares.filter({ hasText: "Lamp" }).click();
    openOptions();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.unroute("**/steps/wares/options**");
    await expect(wares.filter({ hasText: "Rope" })).toHaveAttribute("aria-pressed", "true");
    await expect(wares.filter({ hasText: "Lamp" })).toHaveAttribute("aria-pressed", "true");
    await page.mouse.move(0, 0);
    // Two chosen fills the step: it says so once, not on the one left
    await expect(page.locator(".wz-list")).toContainText("Choose 2: 2 chosen. Take one off to choose another.");
    await expect(wares.filter({ hasText: "Candle" })).toHaveAttribute("aria-disabled", "true");
    await expect(wares.filter({ hasText: "Candle" }).locator(".wz-why-not")).toHaveCount(0);
    // What cannot be taken is plainly so, not only a dashed border (the
    // user: greyed out too faintly to tell): hatched, faded and marked ⊘,
    // where Rope, chosen and as full as Candle, is still chosen
    const look = (name) => wares.filter({ hasText: name }).evaluate((n) => [
      getComputedStyle(n).backgroundImage.startsWith("repeating-linear-gradient"),
      getComputedStyle(n.querySelector(".wz-tick"), "::before").content,
      getComputedStyle(n.querySelector("strong")).color,
      getComputedStyle(n).borderTopStyle,
    ]);
    const [hatched, mark, faded, dashed] = await look("Candle");
    expect([hatched, mark, dashed]).toEqual([true, '"⊘"', "dashed"]);
    await expect(wares.filter({ hasText: "Rope" })).toHaveAttribute("aria-pressed", "true");
    const [ropeHatched, ropeMark, ink, solid] = await look("Rope");
    expect([ropeHatched, ropeMark, solid]).toEqual([false, "none", "solid"]);
    expect(faded).not.toBe(ink);
    // Several of one (A human QA pass, 38): one fewer Lamp, and a second Rope
    await page.getByRole("button", { name: "One fewer Lamp" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(page.getByRole("button", { name: "One fewer Lamp" })).toHaveCount(0);
    await page.getByRole("button", { name: "One more Rope" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(wares.filter({ hasText: "Rope" }).locator(".wz-tick")).toHaveText("2×");
    await page.mouse.move(0, 0);
    await expect(page.locator(".wz-budgets")).toContainText("1 pounds of 2 pounds");
  });

  test("the same page makes a Lanterns character, which shares no step with Dicey", async () => {
    const { page } = ann;
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").fill("Wren");
    await next(page).click();
    await expect(page.locator(".wz-budgets")).toHaveCount(0);
    await expect(step(page, /Field kit/)).toHaveCount(0);

    await page.locator(".wz-pick").filter({ hasText: "Medic" }).click();
    await expect(step(page, /Field kit/)).toContainText("Added by your choice");
    await next(page).click();

    // Lanterns's values are modifiers, so its step writes them signed.
    await expect(page.getByLabel("Salt value").locator("option")).toHaveText(["Choose", "+2", "+1", "+0", "\u22121"]);
    await page.getByLabel("Salt value").selectOption("2");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByLabel("Shadow value").selectOption("2");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByLabel("Salt value").selectOption("1");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByLabel("Heart value").selectOption("0");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.getByLabel("Sense value").selectOption("-1");
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next(page).click();

    await page.locator(".wz-pick").filter({ hasText: "Laudanum" }).click();
    await next(page).click();

    // All 28 moves in one list which scrolls, with no pages (A human QA
    // pass, 37)
    await expect(page.locator(".wz-pager")).toHaveCount(0);
    await expect(page.locator(".wz-pick")).toHaveCount(28);
    // Text chosen while the answer is on its way stays chosen, as the next
    // key replaces it.
    await page.getByLabel("Search Moves").evaluate((input) => {
      input.focus();
      input.value = "bone";
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.select();
    });
    await expect(page.locator(".wz-pick")).toHaveCount(1);
    await expect(page.getByLabel("Search Moves")).toBeFocused();
    expect(await page.getByLabel("Search Moves").evaluate((i) => [i.selectionStart, i.selectionEnd])).toEqual([0, 4]);
    await page.locator(".wz-pick").filter({ hasText: "Set the bone" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    // A search whose answer does not come says so, and the list stays
    await page.route("**/steps/*/options**", (route) => route.abort());
    await page.getByLabel("Search Moves").fill("door");
    const unsearched = page.locator(".wz-step").getByText("The search could not be made. Check your connection.");
    await expect(unsearched).toBeVisible();
    await expect(page.locator(".wz-pick")).toHaveCount(1);
    await page.unroute("**/steps/*/options**");
    await page.getByLabel("Search Moves").fill("");
    await expect(unsearched).toHaveCount(0);
    await page.getByRole("button", { name: "Shore" }).click();
    await page.locator(".wz-pick").filter({ hasText: "Know a door" }).click();
    await expect(page.locator(".wz-step")).toContainText("Choose 2: 2 chosen. Take one off to choose another.");
    // The count says the step is full, once: the others say nothing more,
    // and nothing is flagged as a fault
    await expect(page.locator(".wz-pick[aria-disabled=true]").first()).toBeVisible();
    await expect(page.locator(".wz-pick .wz-why-not")).toHaveCount(0);
    await expect(page.locator(".wz-pick .wz-reason")).toHaveCount(0);

    // Another calling would take off the kit and the move only a Medic has,
    // and says so first; going on takes the kit's step away
    await step(page, /Calling/).click();
    await page.locator(".wz-pick").filter({ hasText: "Diver" }).click();
    const asking = page.getByRole("alertdialog", { name: "This takes off other choices" });
    await expect(asking).toContainText("Laudanum (Field kit)");
    await expect(asking).toContainText("Set the bone (Moves)");
    await asking.getByRole("button", { name: "Change anyway" }).click();
    await expect(step(page, /Field kit/)).toHaveCount(0);
    await page.locator(".wz-pick").filter({ hasText: "Medic" }).click();
    await expect(step(page, /Field kit/)).toBeVisible();

    // Both are chosen again
    await step(page, /Field kit/).click();
    await page.locator(".wz-pick").filter({ hasText: "Laudanum" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await step(page, /Moves/).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Moves");
    await page.getByRole("button", { name: "All", exact: true }).click();
    await page.getByLabel("Search Moves").fill("bone");
    await page.locator(".wz-pick").filter({ hasText: "Set the bone" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await onTo(page, "A promise");
    await onTo(page, "Review");
    await page.getByRole("button", { name: "Finish" }).click();
    await expect(page.getByText("Wren is in your library")).toBeVisible();
  });

  test("a keyboard is enough, at the width of a phone", async () => {
    const { page } = ann;
    await page.setViewportSize({ width: 390, height: 780 });
    await makeOne(page, "Lanterns");
    await page.getByLabel("Name").focus();
    await page.keyboard.type("Keys");
    await next(page).focus();
    await page.keyboard.press("Enter");
    await expect(page.locator(".wz-step h2")).toHaveText("Calling");
    await expect(page.locator(".wz-step h2")).toBeFocused();
    await page.locator(".wz-pick").first().focus();
    await page.keyboard.press("Enter");
    await expect(page.locator(".wz-pick").first()).toHaveAttribute("aria-pressed", "true");
    const sideways = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(sideways).toBeLessThanOrEqual(0);
    await expect(page.locator(".wz-narrow").first()).toContainText("Step 2:");
  });
});
