const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, passOn, play, signedIn, table, worldId } = require("./helpers");

// Sheets (see Sheets in docs/dsl/sheets.md): Vigil's fighter, from `content/`, in groups, each
// value pointing to how it was worked out.
test.describe("a sheet", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { model: "window", viewport: { width: 1400, height: 900 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const shot = (who, name) =>
    who.page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/sheet-${name}.png` });

  test("shows groups of components, and explains a value by its path", async () => {
    const id = await table(gm, "vigil_night", [player], "vigil");
    await play(player, id, "Ash");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const sheet = page.locator(".sheet:not(.form-line)");
    await expect(sheet.getByRole("region", { name: "In a fight" })).toBeVisible();
    await expect(sheet.locator(".sheet-stat").filter({ hasText: "Guard" })).toContainText("13");
    await expect(sheet.locator(".sheet-track").filter({ hasText: "Life" })).toContainText("10 of 10");
    await expect(sheet.locator(".sheet-track.pips .pip.full")).toHaveCount(3);
    await expect(sheet.locator(".sheet-chip")).toHaveText(["Vex", "Cut"]);
    await expect(sheet.locator(".sheet-abilities")).toContainText("Flare");
    // What a rite does, and where it came from, open from its name, as an
    // explanation does, not written beside it (A human QA pass, 15)
    const flare = sheet.locator(".sheet-ability").filter({ hasText: "Flare" });
    await expect(flare.locator(".sheet-from")).toHaveCount(0);
    await expect(flare.getByText("From Lantern")).toBeHidden();
    await flare.locator("summary").click();
    await expect(flare.getByText("The lantern's light, thrown in a foe's eyes.")).toBeVisible();
    await expect(flare.getByText("From Lantern")).toBeVisible();
    // What is in hand is on the figure, at its place, which lights.
    const hand = sheet.locator(".sheet-slot").filter({ hasText: "In hand" });
    await expect(hand).toContainText("Lantern");
    await expect(hand).toHaveClass(/filled/);
    await hand.hover();
    await expect(sheet.locator(".sheet-anchor.lit")).toHaveCount(1);
    // The figure faces the viewer, so its right hand, and the callout for
    // it, are on the viewer's left.
    await expect(sheet.locator(".sheet-figure-side.left .sheet-slot")).toContainText("In hand");
    const picture = await sheet.locator(".sheet-figure-picture").boundingBox();
    const lit = await sheet.locator(".sheet-anchor.lit").boundingBox();
    expect(lit.x + lit.width / 2).toBeLessThan(picture.x + picture.width / 2);
    // In a narrow column the picture gives way, and the callouts stay in
    // it, rather than running under the next column, as a fifth edition game's Shield and
    // Gold did while a character was made.
    const over = await sheet.locator(".sheet-figure").evaluate((f) => {
      f.style.width = "9rem";
      const spill = f.scrollWidth - f.clientWidth;
      f.style.width = "";
      return spill;
    });
    expect(over).toBeLessThanOrEqual(0);
    // A tooltip says what a value is.
    await expect(sheet.locator(".sheet-stat").filter({ hasText: "Attack" })).toHaveAttribute(
      "title",
      "Added to every attack roll.",
    );
    await expect(sheet).not.toContainText("null");
    // Vigil names the shared parchment theme, whose stylesheet applies to
    // the sheet, and only to it.
    await expect(sheet).toHaveAttribute("data-themes", "parchment");
    await expect(page.locator("link[data-theme=parchment]")).toHaveCount(1);
    const group = sheet.locator(".sheet-group").first();
    await expect(group).toHaveCSS("clip-path", /polygon/);
    await expect(page.locator(".view-panel").first()).not.toHaveCSS("clip-path", /polygon/);
    await expect(sheet.locator(".sheet-stat.shaped img.sheet-shape")).toHaveAttribute(
      "src",
      "api/v1/themes/parchment/shield.svg",
    );
    // The shape keeps its proportions, and its number is inside it, not on
    // its edge (A human QA pass, 30)
    const fits = await sheet.locator(".sheet-stat.shaped").first().evaluate((st) => {
      const img = st.querySelector("img.sheet-shape");
      const a = img.getBoundingClientRect();
      const text = st.querySelector(".sheet-big button, .sheet-big span") ?? st.querySelector(".sheet-big");
      const b = text.getBoundingClientRect();
      return {
        fit: getComputedStyle(img).objectFit,
        inside: b.left >= a.left && b.right <= a.right && b.top >= a.top && b.bottom <= a.bottom,
      };
    });
    expect(fits).toEqual({ fit: "contain", inside: true });
    await shot(player, "1-vigil");

    // A stat's label is under its value, shaped or not, so it does not
    // cross the shape's edges.
    for (const stat of await sheet.locator(".sheet-stat").all()) {
      const label = await stat.locator(":scope > .sheet-label").boundingBox();
      const big = await stat.locator(":scope > .sheet-big").boundingBox();
      expect(label.y).toBeGreaterThanOrEqual(big.y + big.height - 1);
    }

    // While a character is made, "13 → 16" stays inside it too, the old
    // value above the new, as a draft's preview draws it
    const moved = await sheet.locator(".sheet-stat.shaped").first().evaluate((st) => {
      const big = st.querySelector(".sheet-big");
      // Built as the page builds it, as its policy takes no HTML
      const span = (className, ...children) => {
        const node = document.createElement("span");
        node.className = className;
        node.append(...children);
        return node;
      };
      big.replaceChildren(span("sheet-value moved", span("was", "13"), " → ", span("becomes", "16")));
      const a = st.querySelector("img.sheet-shape").getBoundingClientRect();
      const b = big.querySelector(".sheet-value").getBoundingClientRect();
      return b.left >= a.left && b.right <= a.right && b.top >= a.top && b.bottom <= a.bottom;
    });
    expect(moved).toBe(true);

    // Notes are the player's to write, and say who sees them.
    const notes = sheet.locator(".sheet-text").filter({ hasText: "Notes" });
    await expect(notes).toContainText("Seen by some, and the GM");
    await notes.getByRole("textbox", { name: "Notes" }).fill("Watch the ghoul's left.");
    await notes.getByRole("button", { name: "Save" }).click();
    await expect(notes).toContainText("Saved.");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Sheet" }).click();
    await expect(page.locator(".sheet").getByRole("textbox", { name: "Notes" })).toHaveValue("Watch the ghoul's left.");

    // Attack is one attribute, so it is explained as the attribute is.
    await sheet.getByRole("button", { name: "Why is Attack +4?" }).click();
    await expect(page.getByRole("region", { name: "Why Attack is 4" })).toContainText("4, as it started");
    // Life's most is worked out, so it is explained by its path.
    await sheet.getByRole("button", { name: "Why is Life (most) 10?" }).click();
    const most = page.getByRole("region", { name: "Why Life (most) is 10" });
    // The larger of two: which it took, and what gave way
    await expect(most).toContainText("10, the largest of:");
    // A player is told the parts, not the author's formula
    await expect(most.locator("details.why-formula")).toHaveCount(0);
    await expect(most.locator(".why-terms li")).toHaveText(["10 Ash's Life (taken)", "10 (gives way)"]);
  });

  // The same ability twice, from two sources, is two abilities, e.g. a
  // spell a feat gives always prepared beside the class's own: each says
  // where it came from beside its name, which it does not alone (a play-test of a fifth edition game)
  // A note is Markdown (see Markdown in notes in docs/page/module.md): paragraphs,
  // emphasis, lists, code and links, built as elements, never from HTML.
  test("a note is drawn as Markdown, and what is not safe is shown as written", async () => {
    const id = await table(gm, "vigil_night", [player], "vigil");
    await play(player, id, "Ash");
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const notes = page.locator(".sheet-text").filter({ hasText: "Notes" });
    const reads = notes.locator(".sheet-notes-read");
    await notes.getByRole("textbox", { name: "Notes" }).fill(
      [
        "# Plan",
        "",
        "Watch the **ghoul** and *its left*, `HP < 5`.",
        "A [guide](https://example.org/guide) and [mail](mailto:gm@example.org).",
        "",
        "- first",
        "- second",
        "",
        "1. one",
        "2. two",
        "",
        "> a quote",
        "",
        "```",
        "let x = <b>1</b>;",
        "```",
      ].join("\n"),
    );
    await expect(reads.locator("h4")).toHaveText("Plan");
    await expect(reads.locator("strong")).toHaveText("ghoul");
    await expect(reads.locator("em")).toHaveText("its left");
    await expect(reads.locator("p code")).toHaveText("HP < 5");
    await expect(reads.locator("ul li")).toHaveText(["first", "second"]);
    await expect(reads.locator("ol li")).toHaveText(["one", "two"]);
    await expect(reads.locator("blockquote")).toHaveText("a quote");
    await expect(reads.locator("pre code")).toHaveText("let x = <b>1</b>;");
    const links = reads.locator("a");
    await expect(links).toHaveCount(2);
    for (const link of await links.all()) {
      await expect(link).toHaveAttribute("rel", "noopener noreferrer");
    }
    await expect(links.first()).toHaveAttribute("href", "https://example.org/guide");
    await expect(links.last()).toHaveAttribute("href", "mailto:gm@example.org");
    // Raw HTML is text, a script link is not a link, and a picture from
    // anywhere but the world's own assets is not fetched
    await notes.getByRole("textbox", { name: "Notes" }).fill(
      [
        "<b>bold</b> <img src=x onerror=alert(1)>",
        "[bad](javascript:alert(1)) [data](data:text/html,x) [rel](/etc)",
        "![outside](https://example.org/x.png) ![nope](asset:missing)",
      ].join("\n"),
    );
    await expect(reads).toContainText("<b>bold</b> <img src=x onerror=alert(1)>");
    await expect(reads).toContainText("[bad](javascript:alert(1))");
    await expect(reads).toContainText("![outside](https://example.org/x.png)");
    await expect(reads.locator("a, img, b, script")).toHaveCount(0);
    // The engine still refuses to keep the markup, saying why
    await notes.getByRole("button", { name: "Save" }).click();
    await expect(notes).toContainText("Not saved");
  });

  test("an ability listed twice says where each came from", async () => {
    const id = await table(gm, "vigil_night", [player], "vigil");
    const { page } = player;
    const twice = (v) => {
      if (Array.isArray(v)) {
        v.forEach(twice);
      } else if (v && typeof v === "object") {
        const flare = Array.isArray(v.abilities) && v.abilities.find((a) => a.name === "Flare");
        if (flare) {
          v.abilities.push({ ...flare, ready: false, source: "A gift" });
        } else {
          Object.values(v).forEach(twice);
        }
      }
    };
    // The sheet comes with the character's view, and its pages from the
    // sheet's own path
    const sheetRead = (url) => url.pathname.endsWith("/views/character_sheet") || url.pathname.includes("/sheet/");
    await page.route(sheetRead, async (route) => {
      const response = await passOn(route);
      const body = await response.json();
      twice(body);
      await route.fulfill({ response, json: body });
    });
    await play(player, id, "Ash");
    await page.getByRole("button", { name: "Sheet" }).click();
    const flares = page.locator(".sheet .sheet-ability").filter({ hasText: "Flare" });
    await expect(flares).toHaveCount(2);
    await expect(flares.nth(0).locator(".sheet-ability-from")).toHaveText(", from Lantern");
    await expect(flares.nth(1).locator(".sheet-ability-from")).toHaveText(", from A gift");
    await page.unroute(sheetRead);
  });

  test("another game has the same components with its own look", async () => {
    const id = await table(gm, "campus_dash", [player], "kinetic_campus");
    await enter(player, id);
    const { page } = player;
    await page.getByRole("button", { name: "Sheet" }).click();
    const sheet = page.locator(".sheet:not(.form-line)");
    await expect(sheet).toHaveAttribute("data-themes", "campus");
    await expect(page.locator("link[data-theme=campus]")).toHaveAttribute(
      "href",
      "api/v1/systems/kinetic_campus/theme/campus.css",
    );
    await expect(sheet.locator(".sheet-track").filter({ hasText: "Cool" })).toContainText("5 of 10");
    await expect(sheet.getByRole("region", { name: "Hand" })).toContainText("Stunts");
    // A group which can be compact says so, and switches.
    await sheet.getByRole("button", { name: "Compact" }).click();
    await expect(sheet.getByRole("region", { name: "Hand" })).toHaveClass(/compact/);

    // A group with no row marked has no column for marks, so its labels
    // start where its other parts do, not inset by an empty column, as
    // A fifth edition game's Class and Species were (the user, 2026-12-02); in a group
    // with one, every label starts after the column, in line
    const inset = (row) => row.evaluate((r) => r.querySelector(".sheet-label").getBoundingClientRect().left - r.getBoundingClientRect().left);
    const piles = sheet.locator(".sheet-group-body").filter({ has: page.locator(".sheet-row") }).last().locator(".sheet-row");
    expect(await piles.count()).toBeGreaterThan(1);
    for (const row of await sheet.locator(".sheet-row").all()) {
      expect(await inset(row)).toBeLessThan(1);
    }
    await piles.first().evaluate((r) => r.classList.add("marked"));
    expect(await inset(piles.nth(1))).toBeGreaterThan(10);
    expect(await inset(piles.first())).toBeCloseTo(await inset(piles.nth(1)), 0);
    await piles.first().evaluate((r) => r.classList.remove("marked"));

    // A source too long for its row gives way, and runs over neither the
    // label nor the value. No game here has a source on a row, so one is
    // put on Campus's.
    const boxes = await sheet.locator(".sheet-row").first().evaluate((row) => {
      const chip = document.createElement("span");
      chip.className = "sheet-from";
      chip.textContent = "A source with a very long name indeed, longer than any row";
      row.querySelector(".sheet-label").after(chip);
      // Where the label's text ends, which is past its box if it overflows.
      // The chip hides what does not fit, so its box is where it ends.
      const label = row.querySelector(".sheet-label");
      const range = document.createRange();
      range.selectNodeContents(label);
      const text = { left: label.getBoundingClientRect().left, right: range.getBoundingClientRect().right };
      const value = row.querySelector(".sheet-label ~ :not(.sheet-from):not(.why-box)");
      const box = (e) => e.getBoundingClientRect();
      return [text, box(chip), box(value), box(row)];
    });
    const [label, chip, value, row] = boxes;
    expect(chip.left).toBeGreaterThanOrEqual(label.right);
    expect(value.left).toBeGreaterThanOrEqual(chip.right);
    expect(value.right).toBeLessThanOrEqual(row.right + 1);

    await shot(player, "2-campus");

    // Nothing is not offered to explain, as all it would say is that it is
    // empty. No value here is nothing, so the server's answer is made to
    // have one: the first value which explains itself.
    await page.getByRole("button", { name: "Close" }).click();
    await page.route("**/api/v1/**", async (route) => {
      const response = await passOn(route);
      const body = (response.headers()["content-type"] ?? "").includes("json") ? await response.json() : null;
      const model = body?.sheet ?? (body?.pages ? body : null);
      if (route.request().method() !== "GET" || !model) {
        await route.fulfill({ response });
        return;
      }
      const empty = (node) => {
        if (Array.isArray(node)) {
          return node.some(empty);
        }
        if (node && typeof node === "object") {
          if (typeof node.text === "string" && (node.attribute || node.explains)) {
            node.text = "—";
            return true;
          }
          return Object.values(node).some(empty);
        }
        return false;
      };
      empty(model);
      await route.fulfill({ response, json: body });
    });
    await page.getByRole("button", { name: "Sheet" }).click();
    await expect(page.locator(".sheet .sheet-value", { hasText: /^—$/ }).first()).toBeVisible();
    await expect(page.locator(".sheet button.sheet-value", { hasText: /^—$/ })).toHaveCount(0);
    await page.unroute("**/api/v1/**");
  });

  test("making a character shows the step, what a choice changes, then play's sheet", async () => {
    const { page } = player;
    await firstScreen(player);
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Kinetic Campus/ }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Name");
    const form = page.locator(".wz-wide .sheet");
    await expect(form.getByRole("region", { name: "Standing" })).toBeVisible();
    await page.getByLabel("Name").fill("Lee");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");

    // The step on screen lights the group it fills.
    const cool = form.getByRole("region", { name: "Cool" });
    await expect(cool).toHaveClass(/filled-now/);
    await expect(cool).toContainText("Filled by In-Group");

    // In a narrow column a short heading is not broken over two lines beside
    // its tag: the tag goes under it
    const title = cool.locator(".sheet-group-title");
    await title.evaluate((el) => {
      el.textContent = "In a fight";
      el.closest(".sheet-group").style.width = "13rem";
    });
    const head = await title.boundingBox();
    const lineHeight = await title.evaluate((el) => parseFloat(getComputedStyle(el).lineHeight) || el.getBoundingClientRect().height);
    expect(head.height).toBeLessThan(lineHeight * 1.6);
    const tag = await cool.locator(".sheet-filled-by").boundingBox();
    expect(tag.y + 1).toBeGreaterThanOrEqual(head.y + head.height);

    // Pointing at an option shows what it would change, by value, worked
    // out by the module in the browser, not the server.
    const asked = [];
    const ask = (request) => {
      if (request.url().includes("/sheet/preview")) {
        asked.push(request.url());
      }
    };
    page.on("request", ask);
    const changes = page.getByRole("region", { name: "What this changes" });
    await expect(changes).toContainText("Point at a choice");
    await page.locator(".wz-pick").filter({ hasText: "Theatre Kid" }).hover();
    await expect(cool.locator(".sheet-value.moved .becomes")).toHaveText("Theatre Kid");
    // and says so under the step, however far down the sheet the value is
    await expect(changes).toContainText("This changes:");
    await expect(changes).toContainText("Theatre Kid");
    page.off("request", ask);
    expect(asked).toEqual([]);
    await shot(player, "3-creation");
    await page.mouse.move(0, 0);
    await expect(cool.locator(".sheet-value.moved")).toHaveCount(0);
    await expect(changes).toContainText("Point at a choice");

    // Pointing at one option after another moves nothing (the user: the
    // page shook as the pointer crossed a list): what it changes keeps its
    // height, drawn over the sheet when it says more, and an option's long
    // help covers the options under it rather than growing its card
    await expect(changes).toBeVisible();
    const still = () => page.evaluate(() => {
      const box = (n) => n.getBoundingClientRect();
      return {
        strip: Math.round(box(document.getElementById("wz-changes")).height),
        sheet: Math.round(box(document.getElementById("wz-side")).top),
        options: [...document.querySelectorAll(".wz-pick")].map((p) => `${Math.round(box(p).top)}/${Math.round(box(p).height)}`).join(" "),
      };
    });
    const before = await still();
    const picks = page.locator(".wz-pick");
    for (let i = 0; i < await picks.count(); i++) {
      await picks.nth(i).hover();
      await expect(changes).not.toContainText("Point at a choice");
      expect(await still(), `pointing at option ${i + 1}`).toEqual(before);
    }
    await page.mouse.move(0, 0);
    await expect(changes).toContainText("Point at a choice");

    // One column beside the steps: the step, what a choice changes, then
    // the sheet, with the whole width. The page does not scroll; the column
    // does, and the step and its Next are in sight at the top of it.
    const laid = await page.evaluate(() => {
      const box = (id) => document.getElementById(id).getBoundingClientRect();
      return {
        page: document.documentElement.scrollHeight - innerHeight,
        step: box("wz-step").bottom - innerHeight,
        order: box("wz-step").bottom <= box("wz-changes").top && box("wz-changes").bottom <= box("wz-side").top,
        width: Math.abs(box("wz-step").width - box("wz-side").width),
      };
    });
    expect(laid.page).toBeLessThanOrEqual(0);
    expect(laid.step).toBeLessThanOrEqual(0);
    expect(laid.order).toBe(true);
    expect(laid.width).toBeLessThan(2);

    // A step longer than half the screen, with room for it above what a
    // choice changes, is whole, not cut at its foot (a fifth edition game's six abilities
    // at 1080 high lost Charisma at half the screen)
    const tall = await page.evaluate(() => document.getElementById("wz-step").scrollHeight);
    const high = tall + 266; // 16rem and a little
    expect(high * 0.55, "the step is longer than half this screen").toBeLessThan(tall);
    await page.setViewportSize({ width: 1400, height: high });
    const whole = await page.evaluate(() => {
      const step = document.getElementById("wz-step");
      return { cut: step.scrollHeight - step.clientHeight, strip: document.getElementById("wz-changes").getBoundingClientRect().bottom - innerHeight };
    });
    expect(whole.cut, `a step ${tall}px high`).toBeLessThanOrEqual(1);
    expect(whole.strip).toBeLessThanOrEqual(0);
    await page.setViewportSize({ width: 1400, height: 900 });

    // The step keeps to the top of its pane, Next just under its options,
    // rather than spread down it
    const gap = await page.evaluate(() => {
      const picks = [...document.querySelectorAll("#wz-step .wz-pick")];
      const nav = document.querySelector("#wz-step .wz-nav");
      return nav.getBoundingClientRect().top - picks[picks.length - 1].getBoundingClientRect().bottom;
    });
    expect(gap).toBeLessThan(40);

    // Pointing at the one choice made shows nothing, as choosing it again
    // changes nothing
    await page.locator(".wz-pick").filter({ hasText: "Theatre Kid" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await page.locator(".wz-pick").filter({ hasText: "Theatre Kid" }).hover();
    await expect(changes).toContainText("Point at a choice");

    await page.getByRole("button", { name: "Throw away" }).click();
    await page.getByRole("button", { name: "Yes, throw away" }).click();
  });

  test("with a sheet of the game's own, the budgets are in the bar", async () => {
    // Kinetic Campus has no budget, so one is added to the draft as the
    // server gives it
    const { page } = player;
    const draft = (await api(player, "POST", "/drafts", { system: "kinetic_campus" })).body;
    const route = `**/api/v1/drafts/${draft.id}**`;
    await page.route(route, async (r) => {
      const response = await passOn(r);
      const body = await response.json().catch(() => null);
      if (body && Array.isArray(body.budgets)) {
        body.budgets = [{ id: "coin", label: "Coin", short: "For gear.", left: "5", total: "10", unspent: "lost" }];
        await r.fulfill({ response, json: body });
      } else {
        await r.fulfill({ response });
      }
    });
    await firstScreen(player);
    await page.evaluate((id) => {
      location.hash = `#draft/${id}`;
    }, draft.id);
    const bar = page.locator("#wz-bar");
    await expect(bar.getByRole("region", { name: "Budgets" })).toContainText("Coin");
    await expect(bar).toContainText("5 of 10");
    await expect(page.locator("#wz-side .wz-budgets")).toHaveCount(0);
    await page.unroute(route);
    await api(player, "DELETE", `/drafts/${draft.id}`);
  });

  test("a character in the library opens on its sheet, to read", async () => {
    // Made through the API, as making is tested above
    const name = worldId("Lee");
    let draft = (await api(player, "POST", "/drafts", { system: "kinetic_campus" })).body;
    for (const [step, choice] of [
      ["name", { text: { text: name } }],
      ["group", { picked: { chosen: ["jock"] } }],
      ["skill", { picked: { chosen: ["pick_track"] } }],
    ]) {
      const said = await api(player, "PUT", `/drafts/${draft.id}/steps/${step}`, { revision: draft.revision, choice });
      expect(said.status, JSON.stringify(said.body)).toBe(200);
      draft = said.body;
    }
    const done = await api(player, "POST", `/drafts/${draft.id}/finish`, {});
    expect(done.status, JSON.stringify(done.body)).toBe(201);

    const { page } = player;
    await firstScreen(player);
    // Its sheet's summary says who it is, under its name
    const row = page.locator("p.who").filter({ hasText: name });
    await expect(row.locator(".summary")).toHaveText("Jock · Track and Field");
    // Each row's buttons are named by their character
    await row.getByRole("button", { name: `View ${name}`, exact: true }).click();
    await expect(page.locator("#dialog-title")).toHaveText(name);
    const sheet = page.locator("#dialog-body .sheet");
    await expect(sheet.getByRole("region", { name: "Standing" })).toBeVisible();
    // To read: nothing on it explains itself, is written, or is taken.
    await expect(sheet.locator("button.sheet-value")).toHaveCount(0);
    await expect(sheet).not.toContainText("Ask how it was worked out");
    await expect(sheet.locator("textarea")).toHaveCount(0);
    await expect(sheet.locator(".sheet-act")).toHaveCount(0);
    // Its other pages open too
    const tabs = sheet.getByRole("tab");
    if ((await tabs.count()) > 1) {
      await tabs.nth(1).click();
      await expect(tabs.nth(1)).toHaveAttribute("aria-selected", "true");
    }
    await page.getByRole("button", { name: "Close" }).click();
    // Opening it left no draft behind, as Edit would
    const { body } = await api(player, "GET", "/drafts");
    expect(body.drafts.filter((d) => d.editing === name)).toEqual([]);
    await api(player, "DELETE", `/characters/${done.body.id}`);
  });

  test("Review lists what finishing changes, under the step", async () => {
    // Made through the API up to Review, as the steps are tested above
    let draft = (await api(player, "POST", "/drafts", { system: "kinetic_campus" })).body;
    for (const [step, choice] of [
      ["name", { text: { text: "Lee" } }],
      ["group", { picked: { chosen: ["jock"] } }],
      ["skill", { picked: { chosen: ["pick_track"] } }],
    ]) {
      const said = await api(player, "PUT", `/drafts/${draft.id}/steps/${step}`, { revision: draft.revision, choice });
      expect(said.status, JSON.stringify(said.body)).toBe(200);
      draft = said.body;
    }
    const { page } = player;
    await firstScreen(player);
    await page.evaluate((id) => {
      location.hash = `#draft/${id}/review`;
    }, draft.id);
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    // Nothing is pointed at on Review, so the strip says what Finish does,
    // and the sheet is below the step, not beside it
    const changes = page.getByRole("region", { name: "What this changes" });
    await expect(changes).toContainText("Finishing changes");
    await expect(changes).not.toContainText("Point at a choice");
    await expect(page.locator(".wz-step")).toContainText("The whole sheet is below.");
    await api(player, "DELETE", `/drafts/${draft.id}`);
  });

  test("Review says what a step started with, which the player took off", async () => {
    // No system here has a step with a `default`, so the server's answer
    // is given the `taken_off` the engine gives one (tested in
    // a test of its own repository), and what is drawn is looked at
    let draft = (await api(player, "POST", "/drafts", { system: "kinetic_campus" })).body;
    for (const [step, choice] of [
      ["name", { text: { text: "Lee" } }],
      ["group", { picked: { chosen: ["jock"] } }],
      ["skill", { picked: { chosen: ["pick_track"] } }],
    ]) {
      draft = (await api(player, "PUT", `/drafts/${draft.id}/steps/${step}`, { revision: draft.revision, choice })).body;
    }
    const { page } = player;
    // The draft as read, and as answered when a step is reached
    const asked = new RegExp(`/drafts/${draft.id}(/steps/[^/]+/reach)?$`);
    await page.route(asked, async (route) => {
      const answer = await passOn(route);
      const body = await answer.json();
      body.steps.find((s) => s.id === "skill").taken_off = ["Chain mail"];
      body.steps.find((s) => s.id === "group").taken_off = ["Shield", "Spear"];
      await route.fulfill({ response: answer, json: body });
    });
    await firstScreen(player);
    await page.evaluate((id) => {
      location.hash = `#draft/${id}/review`;
    }, draft.id);
    await expect(page.locator(".wz-step h2")).toHaveText("Review");
    const off = page.locator(".wz-taken-off");
    await expect(off).toHaveCount(2);
    await expect(off.filter({ hasText: "Chain mail" })).toContainText("is taken off");
    await expect(off.filter({ hasText: "Shield, Spear" })).toContainText("are taken off");
    // Each goes to its step
    await off.filter({ hasText: "Chain mail" }).getByRole("button").click();
    await expect(page.locator(".wz-step h2")).not.toHaveText("Review");
    await page.unroute(asked);
    await api(player, "DELETE", `/drafts/${draft.id}`);
  });

  test("with no module, the server works out a draft's sheet", async () => {
    const { page } = player;
    await page.route("**/creation.wasm*", (route) => route.abort());
    await firstScreen(player);
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Kinetic Campus/ }).click();
    await page.getByLabel("Name").fill("Sol");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
    const cool = page.locator(".wz-wide .sheet").getByRole("region", { name: "Cool" });
    await page.locator(".wz-pick").filter({ hasText: "Jock" }).hover();
    await expect(cool.locator(".sheet-value.moved .becomes")).toHaveText("Jock");
    await page.mouse.move(0, 0);
    await page.getByRole("button", { name: "Throw away" }).click();
    await page.getByRole("button", { name: "Yes, throw away" }).click();
    await page.unroute("**/creation.wasm*");
  });

  test("what a choice changes lists chips which come, as a race's resistance", async () => {
    // Kinetic Campus gives no chip while drafting, so the server's preview
    // is given one, as a fifth edition game's race gives a resistance. With no module, the
    // preview comes from the server.
    const { page } = player;
    await page.route("**/creation.wasm*", (route) => route.abort());
    await page.route("**/sheet/preview", async (r) => {
      const response = await passOn(r);
      const body = await response.json();
      const parts = body.columns.flatMap((c) => c.groups).flatMap((g) => g.parts);
      const skills = parts.find((p) => p.kind === "chips" && p.label === "Skills");
      skills.chips.push({ path: `${skills.path}/parkour`, text: "Parkour" });
      await r.fulfill({ response, json: body });
    });
    await firstScreen(player);
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Kinetic Campus/ }).click();
    await page.getByLabel("Name").fill("Kit");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
    await page.locator(".wz-pick").filter({ hasText: "Jock" }).hover();
    const changes = page.getByRole("region", { name: "What this changes" });
    await expect(changes.locator("li").filter({ hasText: "Skills" })).toContainText("+Parkour");
    await page.mouse.move(0, 0);
    await page.getByRole("button", { name: "Throw away" }).click();
    await page.getByRole("button", { name: "Yes, throw away" }).click();
    await page.unroute("**/sheet/preview");
    await page.unroute("**/creation.wasm*");
  });

  test("what a choice changes strikes out only the chips which go", async () => {
    // The sheet has Climbing and Parkour, and the choice pointed at would
    // have Parkour and Vaulting: Climbing is struck out and Vaulting comes,
    // and Parkour, which stays, is not listed (A human QA pass, 10)
    const { page } = player;
    const skills = (body, chips) => {
      const parts = body.columns.flatMap((c) => c.groups).flatMap((g) => g.parts);
      const part = parts.find((p) => p.kind === "chips" && p.label === "Skills");
      part.chips = chips.map((text) => ({ path: `${part.path}/${text.toLowerCase()}`, text }));
    };
    await page.route("**/creation.wasm*", (route) => route.abort());
    // The draft's sheet and its preview, not the page's own sheet.js
    const draftSheet = (url) => /\/drafts\/[^/]+\/sheet(\/[^/]+)?$/.test(url.pathname);
    await page.route(draftSheet, async (r) => {
      const response = await passOn(r);
      const body = await response.json();
      if (!body.columns) {
        await r.fulfill({ response });
        return;
      }
      skills(body, r.request().method() === "POST" ? ["Parkour", "Vaulting"] : ["Climbing", "Parkour"]);
      await r.fulfill({ response, json: body });
    });
    await firstScreen(player);
    await page.getByRole("button", { name: "Make a character" }).click();
    await page.getByRole("button", { name: /Kinetic Campus/ }).click();
    await page.getByLabel("Name").fill("Pip");
    await page.getByRole("button", { name: "Next", exact: true }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("In-Group");
    await page.locator(".wz-pick").filter({ hasText: "Jock" }).hover();
    const line = page.getByRole("region", { name: "What this changes" }).locator("li").filter({ hasText: "Skills" });
    await expect(line.locator(".wz-was")).toHaveText("loses Climbing");
    await expect(line.locator("strong")).toHaveText("+Vaulting");
    await expect(line).not.toContainText("Parkour");
    await page.mouse.move(0, 0);
    await page.getByRole("button", { name: "Throw away" }).click();
    await page.getByRole("button", { name: "Yes, throw away" }).click();
    await page.unroute(draftSheet);
    await page.unroute("**/creation.wasm*");
  });
});
