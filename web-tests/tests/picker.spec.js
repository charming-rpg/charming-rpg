// The page's picker, for every long list on the page (see Pickers in
// docs/page/module.md), tested by itself: made on the first screen, as every script of
// the page is loaded there, with spells as its items.
const { expect, test } = require("@playwright/test");

const SPELLS = [
  { id: "fire_bolt", label: "Fire Bolt", group: "cantrip", facets: { school: "Evocation", level: "0" } },
  { id: "fireball", label: "Fireball", group: "levelled", hint: "Level 3, Evocation", facets: { school: "Evocation", level: "3" } },
  { id: "wall_of_fire", label: "Wall of Fire", group: "levelled", facets: { school: "Evocation", level: "4" } },
  { id: "spitfire", label: "Spitfire", group: "levelled", facets: { school: "Conjuration", level: "2" } },
  { id: "hellish_rebuke", label: "Hellish Rebuke", group: "levelled", words: ["fire"], facets: { school: "Evocation", level: "1" } },
  { id: "cure_wounds", label: "Cure Wounds", group: "levelled", words: ["heal"], facets: { school: "Abjuration", level: "1" } },
  { id: "detect_magic", label: "Detect Magic", group: "levelled", facets: { school: "Divination", level: "1", tags: ["ritual", "concentration"] } },
  { id: "feu", label: "Feu Élémentaire", group: "levelled", facets: { school: "Evocation", level: "2" } },
  { id: "wish", label: "Wish", group: "levelled", unavailable: "Needs a 9th-level slot", facets: { school: "Conjuration", level: "9" } },
];

/** Makes a picker of `options` on the page, its picks and changes kept in
 * `window.picked` and `window.changed`. */
async function mount(page, options) {
  await page.evaluate(async (o) => {
    const { Picker } = await import("./picker.js");
    window.picked = [];
    window.changed = [];
    document.querySelector("#pick-test")?.remove();
    const host = document.createElement("main");
    host.id = "pick-test";
    document.body.prepend(host);
    const { h } = await import("./vdom.js");
    window.offered = [];
    const made = Picker.picker({
      ...o,
      nothing: o.nothing ? (typed) => h("button", { type: "button", onclick: () => window.offered.push(typed) }, `Make ${typed}`) : undefined,
      onPick: (item) => window.picked.push(item.id),
      onChange: (ids) => window.changed.push(ids),
    });
    window.handle = made;
    host.append(made.node);
  }, options);
  return page.locator("#pick-test");
}

const labels = (host) => host.locator(".picker-option:visible .picker-label").allTextContents();

test.describe("the picker", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => typeof charming === "object");
  });

  test("finds by every word, without case, accents or underscores, the best first", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, groups: [] });
    const search = host.getByRole("searchbox", { name: "Find spells" });
    await expect(host.getByRole("status")).toHaveText("Spells: 9 of 9");
    // Nothing missing is written as "null"
    await expect(host).not.toContainText("null");
    // Its label first, then one whose label starts with it, then a word of
    // its label, then within its label, then by its other words
    await search.fill("fire");
    expect(await labels(host)).toEqual(["Fire Bolt", "Fireball", "Wall of Fire", "Spitfire", "Hellish Rebuke"]);
    await expect(host.getByRole("status")).toHaveText("Spells: 5 of 9");
    await search.fill("ELEMENTAIRE");
    expect(await labels(host)).toEqual(["Feu Élémentaire"]);
    await search.fill("wall fire");
    expect(await labels(host)).toEqual(["Wall of Fire"]);
    // By its key, written with underscores
    await search.fill("cure_wou");
    expect(await labels(host)).toEqual(["Cure Wounds"]);
    await search.fill("heal");
    expect(await labels(host)).toEqual(["Cure Wounds"]);
    await search.fill("zzz");
    await expect(host).toContainText("Nothing is called “zzz”.");
    await expect(host.getByRole("button", { name: "Make zzz" })).toHaveCount(0);
    await host.getByRole("button", { name: "Clear" }).click();
    await expect(search).toHaveValue("");
    await expect(host.getByRole("button", { name: "Clear" })).toBeHidden();
  });

  test("filters by values, each saying how many it finds", async ({ page }) => {
    const host = await mount(page, {
      label: "Spells",
      items: SPELLS,
      facets: [{ name: "school", label: "School" }, { name: "level", label: "Level" }],
    });
    const school = host.getByRole("group", { name: "School" });
    // In order, numbers by size
    await expect(host.getByRole("group", { name: "Level" }).getByRole("button")).toHaveText(["0 1", "1 3", "2 2", "3 1", "4 1", "9 1"]);
    await school.getByRole("button", { name: /^Evocation/ }).click();
    await expect(host.getByRole("status")).toHaveText("Spells: School Evocation: 5 of 9");
    // Drawn again, it keeps the focus
    await expect(school.getByRole("button", { name: /^Evocation/ })).toBeFocused();
    // A second value of one filter is either; another filter is both
    await school.getByRole("button", { name: /^Abjuration/ }).click();
    await expect(host.getByRole("status")).toHaveText("Spells: School Evocation or Abjuration: 6 of 9");
    // A value which would find nothing with the rest cannot be pressed
    await expect(host.getByRole("group", { name: "Level" }).getByRole("button", { name: "9 0" })).toBeDisabled();
    await host.getByRole("group", { name: "Level" }).getByRole("button", { name: /^1 / }).click();
    expect(await labels(host)).toEqual(["Hellish Rebuke", "Cure Wounds"]);
    await host.getByRole("button", { name: "Clear" }).click();
    await expect(host.getByRole("status")).toHaveText("Spells: 9 of 9");
  });

  test("folds more than two filters, saying how many are chosen, and lists more than ten values", async ({ page }) => {
    const many = Array.from({ length: 12 }, (_, i) => ({ id: `s${i}`, label: `Spell ${i}`, facets: { level: String(i), school: "Evocation", tags: "ritual" } }));
    const host = await mount(page, {
      label: "Spells",
      items: many,
      facets: [{ name: "level", label: "Level" }, { name: "school", label: "School" }, { name: "tags", label: "Tags" }],
    });
    const folded = host.locator("details.picker-filters");
    await expect(folded.locator("summary")).toHaveText("Filters");
    await expect(host.getByLabel("Level")).toBeHidden();
    await folded.locator("summary").click();
    await host.getByLabel("Level").selectOption("10");
    await expect(folded.locator("summary")).toHaveText("Filters: 1 chosen");
    expect(await labels(host)).toEqual(["Spell 10"]);
  });

  test("reads in groups, a folded one opening for what a search finds in it", async ({ page }) => {
    const host = await mount(page, {
      label: "Spells",
      items: SPELLS,
      groups: [{ name: "cantrip", label: "Cantrips" }, { name: "levelled", label: "Spells", folded: true }],
    });
    await expect(host.locator(".picker-group > h4")).toHaveText("Cantrips (1)");
    await expect(host.locator("details.picker-group > summary")).toHaveText("Spells (8)");
    await expect(host.getByRole("button", { name: "Fireball" })).toBeHidden();
    await host.getByRole("searchbox").fill("fireb");
    await expect(host.getByRole("button", { name: /^Fireball/ })).toBeVisible();
    await expect(host.locator("details.picker-group > summary")).toHaveText("Spells (1)");
  });

  test("draws so many, then more as asked", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, limit: 4 });
    await expect(host.locator(".picker-option")).toHaveCount(4);
    await host.getByRole("button", { name: "Show 4 more of 5" }).click();
    await expect(host.locator(".picker-option")).toHaveCount(8);
    await host.getByRole("button", { name: "Show 1 more of 1" }).click();
    await expect(host.locator(".picker-option")).toHaveCount(9);
  });

  test("answers the keyboard", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, verb: "Cast" });
    const search = host.getByRole("searchbox");
    await search.fill("fire");
    // Enter chooses the first found, and changes nothing else
    await search.press("Enter");
    expect(await page.evaluate(() => window.picked)).toEqual(["fire_bolt"]);
    await expect(host.getByRole("button", { name: "Cast Fire Bolt" })).toHaveAttribute("aria-pressed", "true");
    // Down from the search into the list, and up and down in it
    await search.press("ArrowDown");
    await expect(host.getByRole("button", { name: "Cast Fire Bolt" })).toBeFocused();
    await page.keyboard.press("ArrowDown");
    await expect(host.getByRole("button", { name: "Cast Fireball" })).toBeFocused();
    await page.keyboard.press("End");
    await expect(host.getByRole("button", { name: "Cast Hellish Rebuke" })).toBeFocused();
    await page.keyboard.press("Home");
    await page.keyboard.press("ArrowUp");
    await expect(search).toBeFocused();
    // A letter typed in the list goes to the search
    await search.press("ArrowDown");
    await page.keyboard.type("b");
    await expect(search).toBeFocused();
    await expect(search).toHaveValue("fireb");
    // Escape empties the search, before anything else hears it
    await search.press("Escape");
    await expect(search).toHaveValue("");
    // One which cannot be chosen says why, and is not chosen
    await host.getByRole("button", { name: "Cast Wish" }).click({ force: true });
    await expect(host.getByRole("button", { name: "Cast Wish" })).toContainText("Needs a 9th-level slot");
    expect(await page.evaluate(() => window.picked)).toEqual(["fire_bolt"]);
  });

  test("chooses several, as many as are wanted, those a filter hides still chosen", async ({ page }) => {
    const host = await mount(page, {
      label: "Spells",
      items: SPELLS,
      choose: { min: 1, max: 2 },
      facets: [{ name: "school", label: "School" }],
    });
    await expect(host.locator(".picker-picks")).toHaveText("0 of 1 to 2 chosen");
    await host.getByRole("checkbox", { name: /^Fireball/ }).check();
    await host.getByRole("checkbox", { name: /^Cure Wounds/ }).check();
    await expect(host.getByRole("checkbox", { name: /^Cure Wounds/ })).toBeFocused();
    await expect(host.locator(".picker-picks")).toContainText("2 of 1 to 2 chosen");
    // No more than the most
    await expect(host.getByRole("checkbox", { name: /^Spitfire/ })).toBeDisabled();
    expect(await page.evaluate(() => window.changed.at(-1))).toEqual(["fireball", "cure_wounds"]);
    // Hidden by a filter, still chosen, and taken off by its ×
    await host.getByRole("group", { name: "School" }).getByRole("button", { name: /^Evocation/ }).click();
    await expect(host.getByRole("checkbox", { name: /^Cure Wounds/ })).toHaveCount(0);
    await host.getByRole("button", { name: "Take off Cure Wounds" }).click();
    await expect(host.locator(".picker-picks")).toContainText("1 of 1 to 2 chosen");
    expect(await page.evaluate(() => window.changed.at(-1))).toEqual(["fireball"]);
  });

  test("chooses one more than once, by a number", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, choose: { min: 0, max: 3, repeat: true } });
    await host.getByRole("spinbutton", { name: "Fireball" }).fill("2");
    await host.getByRole("spinbutton", { name: "Fireball" }).blur();
    await expect(host.getByRole("button", { name: "Take off Fireball" })).toHaveText("Fireball ×2 ×");
    expect(await page.evaluate(() => window.changed.at(-1))).toEqual(["fireball", "fireball"]);
  });

  test("as a form's field, says what is chosen, and opens to change it", async ({ page }) => {
    const host = await mount(page, { label: "Spell", items: SPELLS, compact: true });
    await expect(host.locator(".picker-current-label")).toHaveText("Nothing chosen");
    // Nothing chosen, it is open
    await expect(host.getByRole("searchbox")).toBeVisible();
    await host.getByRole("button", { name: /^Fireball/ }).click();
    await expect(host.locator(".picker-current-label")).toHaveText("Fireball");
    await expect(host.getByRole("searchbox")).toBeHidden();
    await expect(host.getByRole("button", { name: "Change spell" })).toBeFocused();
    await host.getByRole("button", { name: "Change spell" }).click();
    await expect(host.getByRole("searchbox")).toBeFocused();
    // Its way to fold up is not called Close, as the dialog around it is
    await expect(host.getByRole("button", { name: "Done spell" })).toHaveText("Done");
    await expect(host.getByRole("button", { name: /Close/ })).toHaveCount(0);
    await expect(host.getByRole("button", { name: /^Fireball/ })).toHaveAttribute("aria-pressed", "true");
  });

  test("kept, a redraw keeps its search, filters and focus", async ({ page }) => {
    const options = { label: "Spells", items: SPELLS, keep: "test-spells", facets: [{ name: "school", label: "School" }] };
    const host = await mount(page, options);
    await host.getByRole("group", { name: "School" }).getByRole("button", { name: /^Evocation/ }).click();
    await host.getByRole("searchbox").fill("fire");
    // Made again while its search has the focus, as a redraw does
    await page.evaluate(async (o) => {
      const { Picker } = await import("./picker.js");
      const again = Picker.picker(o);
      document.querySelector("#pick-test").replaceChildren(again.node);
    }, options);
    await expect(host.getByRole("searchbox")).toHaveValue("fire");
    await expect(host.getByRole("searchbox")).toBeFocused();
    await expect(host.getByRole("status")).toHaveText("Spells: School Evocation: 4 of 9");
  });

  test("given new items, it stays the same element, with its search focused and its caret", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, searchFrom: 0, keep: "test-update" });
    await page.evaluate(() => {
      window.first = document.querySelector("#pick-test .picker");
    });
    const search = host.getByRole("searchbox");
    await search.fill("fire");
    await search.press("ArrowLeft");
    await search.press("ArrowLeft");
    // The picker's handle is given fewer items, as the editor does
    await page.evaluate(async (items) => {
      const { Picker } = await import("./picker.js");
      const made = Picker.picker({ label: "Spells", items, searchFrom: 0 });
      document.querySelector("#pick-test").replaceChildren(made.node);
      window.handle = made;
      window.first = made.node;
      made.search.focus();
      made.search.value = "fire";
      made.search.dispatchEvent(new Event("input"));
      made.search.setSelectionRange(2, 2);
    }, SPELLS);
    await page.evaluate((items) => window.handle.update(items.slice(0, 5)), SPELLS);
    await expect(host.getByRole("status")).toHaveText("Spells: 5 of 5");
    await expect(search).toBeFocused();
    await expect(search).toHaveValue("fire");
    expect(await page.evaluate(() => document.activeElement.selectionStart)).toBe(2);
    expect(await page.evaluate(() => window.handle.node === window.first && window.first === document.querySelector("#pick-test .picker"))).toBe(true);
  });

  test("described for a screen drawn by Preact, it keeps what its reader did as the screen is drawn again", async ({ page }) => {
    await page.evaluate(async (items) => {
      const { Picker } = await import("./picker.js");
      const { h, render } = await import("./vdom.js");
      document.querySelector("#pick-test")?.remove();
      const host = document.createElement("main");
      host.id = "pick-test";
      document.body.prepend(host);
      window.drawn = (more) =>
        render(
          h("div", {}, Picker.view({
            key: "one",
            label: "Spells",
            items: items.slice(0, more),
            searchFrom: 0,
            groups: [{ name: "cantrip", label: "Cantrips", folded: true }, { name: "levelled", label: "Levelled" }],
            onPick: (item) => window.picked?.push(item.id),
          })),
          host,
        );
      window.picked = [];
      window.drawn(6);
    }, SPELLS);
    const host = page.locator("#pick-test");
    await host.locator("details.picker-group > summary").click();
    await expect(host.locator("details.picker-group")).toHaveJSProperty("open", true);
    // Its toggle is told before the next frame
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => done())));
    const search = host.getByRole("searchbox");
    await search.fill("xq");
    await search.press("Home");
    await search.press("ArrowRight");
    await page.evaluate(() => window.drawn(8));
    await expect(host.getByRole("status")).toHaveText("Spells: 0 of 8");
    await expect(search).toBeFocused();
    expect(await page.evaluate(() => document.activeElement.selectionStart)).toBe(1);
    await search.fill("");
    // The fold the reader opened stays open
    await expect(host.locator("details.picker-group")).toHaveJSProperty("open", true);
    await host.getByRole("button", { name: /^Fireball/ }).click();
    expect(await page.evaluate(() => window.picked)).toEqual(["fireball"]);
  });

  test("its handle focuses the search, opening a compact one, and says what is chosen", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, compact: true, chosen: ["fireball"] });
    await expect(host.getByRole("searchbox")).toBeHidden();
    await page.evaluate(() => window.handle.focus());
    await expect(host.getByRole("searchbox")).toBeFocused();
    const several = await mount(page, { label: "Spells", items: SPELLS, choose: { min: 0, max: 4 }, chosen: ["wish", "wish", "fireball"] });
    expect(await page.evaluate(() => window.handle.chosen())).toEqual(["wish", "wish", "fireball"]);
    await several.getByRole("checkbox", { name: /^Fire Bolt/ }).check();
    expect(await page.evaluate(() => window.handle.chosen())).toEqual(["wish", "wish", "fireball", "fire_bolt"]);
  });

  test("a search which finds nothing offers what its owner gives, with what was typed", async ({ page }) => {
    const host = await mount(page, { label: "Spells", items: SPELLS, nothing: true });
    await expect(host.getByRole("button", { name: "Make zzz" })).toHaveCount(0);
    await host.getByRole("searchbox", { name: "Find spells" }).fill("zzz");
    await host.getByRole("button", { name: "Make zzz" }).click();
    expect(await page.evaluate(() => window.offered)).toEqual(["zzz"]);
  });
});
