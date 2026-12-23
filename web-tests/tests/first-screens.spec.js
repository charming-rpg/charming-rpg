const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, passOn, signedIn, table, worldId } = require("./helpers");

// The first screens' small things: what is first in Tab order, what looks
// heavy, and what a control says before it is used (see The first screen in
// docs/page/playing.md)
test.describe("the first screens", () => {
  let gm, player;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  test("Open comes before Remove, and Remove is the lighter", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(gm);
    const row = gm.page.locator(".world-table tr").filter({ hasText: id });
    const buttons = row.locator(".world-do button");
    await expect(buttons).toHaveText(["Open", "Remove"]);
    const [open, remove] = await buttons.evaluateAll((bs) => bs.map((b) => getComputedStyle(b).backgroundColor));
    expect(remove).toBe("rgba(0, 0, 0, 0)");
    expect(open).not.toBe("rgba(0, 0, 0, 0)");
  });

  test("every world in Your worlds is named by its own name, with Made from its scenario", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(gm);
    const table_ = gm.page.locator(".world-table");
    await expect(table_.locator("th", { hasText: "Made from" })).toHaveCount(1);
    const row = table_.locator("tbody tr").filter({ hasText: id });
    await expect(row.locator(".world-id")).toContainText(id);
    await expect(row.locator("td").nth(2)).not.toHaveText("");
    await expect(row.locator(".world-scenario")).not.toHaveText(id);
    // Every row has the same cells
    for (const r of await table_.locator("tbody tr").all()) {
      await expect(r.locator("td")).toHaveCount(4);
    }
  });

  test("Your worlds names the game system each world is played on, beside its scenario", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(gm);
    const row = gm.page.locator(".world-table tbody tr").filter({ hasText: id });
    await expect(row.locator(".world-scenario")).toHaveText("Duel Night, on Duel");
  });

  test("a world's Open and Remove sit beside its words, in a row made taller by Last played", async () => {
    const id = await table(gm, "duel_night", [player]);
    await firstScreen(gm);
    const row = gm.page.locator(".world-table tbody tr").filter({ hasText: id });
    await expect(row.locator(".world-id")).toContainText("Last played");
    const cell = await row.locator(".world-do").boundingBox();
    const words = await row.locator(".world-id").boundingBox();
    const open = await row.locator(".world-do button").first().boundingBox();
    // The cell spans the whole row, as its others do, not only the top
    expect(Math.abs(cell.y - words.y)).toBeLessThan(1);
    expect(Math.abs(cell.height - words.height)).toBeLessThan(1);
    // And its buttons are on the row's middle line
    const middle = (b) => b.y + b.height / 2;
    expect(Math.abs(middle(open) - middle(words))).toBeLessThan(3);
  });

  test("a character's Remove is lighter than its View and Edit", async () => {
    const made = await api(player, "POST", "/characters", { system: "duel", name: "Card Tester", attributes: {} });
    expect(made.status).toBe(201);
    await firstScreen(player);
    const card = player.page.locator(".shelf .who").filter({ hasText: "Card Tester" }).first();
    const open = await card.getByRole("button", { name: /^View/ }).evaluate((b) => getComputedStyle(b).backgroundColor);
    const remove = await card.getByRole("button", { name: /^Remove/ }).evaluate((b) => getComputedStyle(b).backgroundColor);
    expect(remove).toBe("rgba(0, 0, 0, 0)");
    expect(open).not.toBe("rgba(0, 0, 0, 0)");
  });

  test("a character's card has its buttons on one line, Remove at its end, and it has no Details popup", async () => {
    await player.page.setViewportSize({ width: 1280, height: 800 });
    const name = worldId("Row Tester");
    const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: {} });
    expect(made.status).toBe(201);
    try {
      await firstScreen(player);
      const card = player.page.locator(".shelf > .who").filter({ hasText: name });
      // View, Download, Edit and Remove on one line, Remove at its end,
      // apart from View (a review found Remove on a line of its own)
      const tops = await card.locator(".who-acts button").evaluateAll((bs) => bs.map((b) => Math.round(b.getBoundingClientRect().top)));
      expect(new Set(tops).size).toBe(1);
      const remove = await card.getByRole("button", { name: `Remove ${name}` }).boundingBox();
      const whole = await card.boundingBox();
      expect(whole.x + whole.width - (remove.x + remove.width)).toBeLessThan(24);
      // Make a character and Import a character apart, not touching
      const make = await player.page.getByRole("button", { name: "Make a character" }).boundingBox();
      const bring = await player.page.getByRole("button", { name: "Import a character" }).boundingBox();
      expect(bring.x - (make.x + make.width)).toBeGreaterThanOrEqual(6);
      // No Details, and no popup on pointing at its words
      await expect(card.getByRole("button", { name: /^Details/ })).toHaveCount(0);
      await card.locator(".who-what").hover();
      // Held for a while: the card is not opened by the pointer resting on it
      await player.page.waitForTimeout(900);
      await expect(player.page.locator(".card-full")).toHaveCount(0);
      await expect(card.getByRole("button", { name: `View ${name}` })).toBeVisible();
      await expect(card.getByRole("button", { name: `Open ${name}` })).toHaveCount(0);
    } finally {
      await api(player, "DELETE", `/characters/${made.body.id}`);
      await player.page.setViewportSize({ width: 1280, height: 860 });
    }
  });

  test("Your characters says it is loading until the library is read", async ({ browser }) => {
    // Its own window's requests, which this test holds: a shared worker's
    // are not seen (see signedIn)
    const person = await signedIn(browser, "player", { model: "window" });
    const made = await api(person, "POST", "/characters", { system: "duel", name: worldId("Slow Card"), attributes: {} });
    expect(made.status).toBe(201);
    try {
      const { page } = person;
      await firstScreen(person);
      // Held until the test lets it go
      let release;
      const held = new Promise((done) => {
        release = done;
      });
      await page.route("**/api/v1/characters*", async (route) => {
        await held;
        await route.continue();
      });
      await page.evaluate(() => {
        sessionStorage.removeItem("charming.session");
        history.replaceState(null, "", "/");
      });
      await page.reload();
      // Said as a status, which a screen reader is told
      const loading = page.locator(".characters [role=status]").filter({ hasText: "Loading characters…" });
      await expect(loading).toBeVisible();
      release();
      await expect(page.locator(".shelf > .who").first()).toBeVisible();
      await expect(loading).toHaveCount(0);
    } finally {
      await person.page.unroute("**/api/v1/characters*").catch(() => {});
      await api(person, "DELETE", `/characters/${made.body.id}`);
      await person.context.close();
    }
  });

  test("a game system's shelf shows six characters until Show all, which this browser keeps", async ({ browser }) => {
    const person = await signedIn(browser, "player", { wholeShelves: false });
    const { page } = person;
    const ids = [];
    try {
      for (let i = 0; i < 7; i += 1) {
        const made = await api(person, "POST", "/characters", { system: "duel", name: worldId(`Shelf ${i}`), attributes: {} });
        expect(made.status).toBe(201);
        ids.push(made.body.id);
      }
      await firstScreen(person);
      const heading = page.getByRole("heading", { name: /^Duel \(\d+\)$/ });
      const group = heading.locator("..");
      const cards = group.locator(".shelf > .who");
      const whole = () => cards.evaluateAll((all) => all.every((c) => !c.hidden));
      await expect(group.locator(".shelf > .who:visible")).toHaveCount(6);
      expect(await whole()).toBe(false);
      const all = group.getByRole("button", { name: /^Show all \d+ Duel characters$/ });
      await expect(all).toHaveAttribute("aria-expanded", "false");
      await all.click();
      expect(await whole()).toBe(true);
      // Kept in this browser, read again
      await firstScreen(person);
      await expect(group.getByRole("button", { name: "Show the first 6" })).toBeVisible();
      expect(await whole()).toBe(true);
      await group.getByRole("button", { name: "Show the first 6" }).click();
      await expect(group.locator(".shelf > .who:visible")).toHaveCount(6);
      expect(person.problems).toEqual([]);
    } finally {
      for (const id of ids) {
        await api(person, "DELETE", `/characters/${id}`);
      }
      await person.context.close();
    }
  });

  test("Sign out is last in the Tab order, and first on the screen", async () => {
    await firstScreen(player);
    const last = await player.page.evaluate(() => {
      const who = document.querySelector(".start > .who");
      return who === document.querySelector(".start").lastElementChild;
    });
    expect(last).toBe(true);
    // The first stop is not Sign out
    await player.page.evaluate(() => document.activeElement?.blur());
    await player.page.keyboard.press("Tab");
    const first = await player.page.evaluate(() => document.activeElement?.textContent);
    expect(first).not.toBe("Sign out");
    // By sight, it is still above the rest
    const who = await player.page.locator(".start > .who").boundingBox();
    const worlds = await player.page.locator(".start .worlds").boundingBox();
    expect(who.y).toBeLessThan(worlds.y);
  });

  test("the name is never under who is signed in, however many buttons that has", async () => {
    for (const person of [player, gm]) {
      for (const [width, height] of [[1366, 768], [1920, 1080]]) {
        await person.page.setViewportSize({ width, height });
        await firstScreen(person);
        const [name, who, cut] = await person.page.evaluate(() => {
          const r = (e) => e.getBoundingClientRect();
          const h = document.querySelector(".start > h1");
          const w = document.querySelector(".start > .who");
          // The name's own text: a GM's h1 spans the header, the box over its empty end
          const words = document.createRange();
          words.selectNodeContents(h);
          const t = words.getBoundingClientRect();
          return [{ right: t.right, top: t.top, bottom: t.bottom }, { left: r(w).left, top: r(w).top, bottom: r(w).bottom }, h.scrollWidth > h.clientWidth + 1];
        });
        expect(cut).toBe(false);
        // Beside it, it starts after the name ends; or it is below it
        if (who.top < name.bottom && who.bottom > name.top) expect(who.left).toBeGreaterThanOrEqual(name.right);
      }
    }
  });

  test("New world's form takes its panel, with its fields at a width to read", async () => {
    await gm.page.setViewportSize({ width: 1920, height: 1080 });
    await firstScreen(gm);
    await opened(gm.page, "New world");
    const form = gm.page.locator(".drawer > form.new-world");
    await expect(form).toBeVisible();
    const [formWidth, drawerWidth, widest] = await form.evaluate((f) => [
      f.getBoundingClientRect().width,
      f.parentElement.getBoundingClientRect().width,
      Math.max(...[...f.querySelectorAll("select, input[type=text]")].map((e) => e.getBoundingClientRect().width)),
    ]);
    expect(formWidth).toBeGreaterThan(drawerWidth - 2);
    expect(widest).toBeLessThanOrEqual(640);
  });

  test("a GM's pictures and sounds are on the left of Your worlds on a desktop, and last on a phone", async () => {
    for (const [width, height] of [[1366, 768], [1920, 1080]]) {
      await gm.page.setViewportSize({ width, height });
      await firstScreen(gm);
      const [side, main, head] = await gm.page.evaluate(() => {
        const box = (q) => {
          const r = document.querySelector(q).getBoundingClientRect();
          return { left: r.left, right: r.right, top: r.top + scrollY };
        };
        return [box(".start-side"), box(".start-main"), box(".start-gm > .who")];
      });
      expect(side.right, `${width}: side left of main`).toBeLessThanOrEqual(main.left + 1);
      expect(Math.abs(side.top - main.top), `${width}: level`).toBeLessThan(2);
      expect(head.left, `${width}: who is signed in over the wide column`).toBeGreaterThanOrEqual(side.right - 1);
      // The narrow column is the narrow one
      expect(side.right - side.left).toBeLessThan(main.right - main.left);
    }
    await gm.page.setViewportSize({ width: 390, height: 800 });
    await firstScreen(gm);
    const [side, main] = await gm.page.evaluate(() => {
      const top = (q) => document.querySelector(q).getBoundingClientRect().top + scrollY;
      return [top(".start-side"), top(".start-main")];
    });
    expect(side, "on a phone the main things come first").toBeGreaterThan(main);
  });

  test("New world and the graph say their words where they are first met", async () => {
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await firstScreen(gm);
    await opened(gm.page, "New world");
    const form = gm.page.locator(".drawer > form.new-world");
    await expect(form.locator("p.hint", { hasText: "The world id is the short name" })).toBeVisible();
    await form.locator("summary", { hasText: "More options" }).click();
    await expect(form.locator("p.hint", { hasText: "The seed is the number the dice start from" })).toBeVisible();
    await opened(gm.page, "A scenario's graph");
    await expect(gm.page.locator("form.graph-of p.hint", { hasText: "A scenario's graph is a map of how its parts connect" })).toBeVisible();
  });

  test("a GM's Tab order follows the page: the main column from its top to its foot", async () => {
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    await firstScreen(gm);
    const tops = await gm.page.evaluate(() =>
      [...document.querySelectorAll(".start-main button, .start-main input, .start-main select, .start-main summary")]
        .filter((e) => e.offsetParent && !e.disabled && e.tabIndex >= 0)
        .map((e) => [e.textContent.trim().slice(0, 20), e.getBoundingClientRect().top + scrollY]),
    );
    const make = tops.findIndex(([name]) => name === "Make a character");
    expect(make).toBeGreaterThan(0);
    for (let i = 1; i < tops.length; i++) {
      expect(tops[i][1], `${tops[i][0]} after ${tops[i - 1][0]}`).toBeGreaterThanOrEqual(tops[i - 1][1] - 1);
    }
  });

  test("Signed in as is a box the size of its words, not its column", async () => {
    await player.page.setViewportSize({ width: 1366, height: 768 });
    await firstScreen(player);
    const [box, used] = await player.page.locator(".start > .who").evaluate((who) => {
      const kids = [...who.children].map((k) => k.getBoundingClientRect());
      const style = getComputedStyle(who);
      const text = document.createRange();
      text.selectNodeContents(who);
      // The box's width less its padding is what its row of words and buttons fills
      return [
        who.getBoundingClientRect().width - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - 2,
        Math.max(...kids.map((k) => k.right)) - text.getBoundingClientRect().left,
      ];
    });
    expect(box - used).toBeLessThan(24);
  });

  for (const [who, name] of [["gm", "a GM's"], ["player", "a player's"]]) {
    test(`${name} buttons and fields are 44 pixels high on a phone, and nothing runs off the side`, async ({ browser }) => {
      const person = await signedIn(browser, who, { viewport: { width: 390, height: 844 } });
      await firstScreen(person);
      if (who === "gm") {
        await opened(person.page, "New world");
        await opened(person.page, "Join a world");
      } else {
        await opened(person.page, "Join a world");
      }
      const small = await person.page.evaluate(() =>
        [...document.querySelectorAll(".start button, .start input, .start select")]
          .filter((e) => e.offsetParent && !["checkbox", "radio", "file", "hidden"].includes(e.type))
          .map((e) => [e.tagName, e.textContent.trim() || e.id || e.type, Math.round(e.getBoundingClientRect().height)])
          .filter(([, , height]) => height < 44),
      );
      expect(small).toEqual([]);
      const wide = await person.page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(wide).toBeLessThanOrEqual(0);
      expect(person.problems).toEqual([]);
      await person.context.close();
    });
  }

  test("a filled button's focus ring is not its own colour", async () => {
    await firstScreen(gm);
    const main = gm.page.getByRole("button", { name: "New world" });
    await main.focus();
    await gm.page.keyboard.press("Shift+Tab");
    await gm.page.keyboard.press("Tab");
    const [ring, fill] = await main.evaluate((b) => {
      const s = getComputedStyle(b);
      return [s.outlineColor, s.backgroundColor];
    });
    expect(ring).not.toBe(fill);
  });

  test("a world's id says it is a slug before Create fails", async () => {
    await opened(gm.page, "New world");
    const form = gm.page.locator("form").filter({ hasText: "New world" });
    await expect(form).toContainText("small letters, digits, - and _");
    await expect(form.getByLabel("World id")).toHaveAttribute("pattern", /a-z0-9/);
  });

  test("a world is told by its scenario's name, the character played there and when it was last played", async () => {
    const id = await table(gm, "duel_night", [player]);
    expect((await api(player, "POST", `/worlds/${id}/seats/blue`, {})).status).toBe(200);
    await firstScreen(player);
    const row = player.page.locator(".world-table tbody tr").filter({ hasText: id });
    await expect(row).toContainText("Duel Night");
    await expect(row).toContainText("Player: Blue");
    await expect(row).toContainText(/Last played \d{1,2} \w{3} \d{4}/);
    // The GM's, with no character
    await firstScreen(gm);
    const theirs = gm.page.locator(".world-table tbody tr").filter({ hasText: id });
    await expect(theirs).toContainText("Duel Night");
    await expect(theirs).not.toContainText("Blue");
  });

  test("a world which will not open says so, and its GM can remove it", async ({ browser }) => {
    // Its own window's requests, which this test changes the answer to
    const own = await signedIn(browser, "gm", { model: "window" });
    const other = await signedIn(browser, "player", { model: "window" });
    const id = await table(own, "duel_night", [other]);
    for (const who of [own, other]) {
      await who.page.route("**/api/v1/me", async (route) => {
        const response = await passOn(route);
        const body = await response.json();
        for (const w of body.worlds) {
          w.opens = false;
        }
        await route.fulfill({ response, json: body });
      });
      await firstScreen(who);
    }
    const mine = own.page.locator(".world-table tbody tr").filter({ hasText: id });
    await expect(mine).toContainText("This world will not open. Remove it");
    await expect(mine.getByRole("button", { name: /^Remove/ })).toBeVisible();
    const theirs = other.page.locator(".world-table tbody tr").filter({ hasText: id });
    await expect(theirs).toContainText("This world will not open. Tell its GM.");
    await expect(theirs.getByRole("button", { name: /^Remove/ })).toHaveCount(0);
    expect((await api(own, "DELETE", `/worlds/${id}`)).status).toBe(200);
    for (const who of [own, other]) {
      expect(who.problems).toEqual([]);
      await who.context.close();
    }
  });

  test("signing in while the identity provider is down lands on the page, saying so", async ({ browser }) => {
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.route("**/api/v1/auth/login*", (route) =>
      route.fulfill({
        status: 303,
        headers: {
          location: "/auth/callback?error=temporarily_unavailable&error_description=Signing+in+is+not+working+now.+Try+again+in+a+moment.",
        },
      }),
    );
    await page.goto("/");
    await page.getByRole("button", { name: "Sign in" }).click();
    await expect(page.getByText("Signing in is not working now. Try again in a moment.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
    await context.close();
  });

  test("the code exchange, whose answer is lost, is sent once, as its code is used by the first", async ({ browser }) => {
    let tries = 0;
    // The window's own model, so the page's routes see its requests
    const own = await signedIn(browser, "gm", {
      model: "window",
      welcome: "leave",
      beforeSignIn: (page) =>
        page.route("**/api/v1/auth/exchange", (route) => {
          tries += 1;
          return route.abort();
        }),
    });
    // Longer than the page's three tries over two seconds would take
    // Held for a while: no fourth try is made
    await own.page.waitForTimeout(3000);
    expect(tries).toBe(1);
    await expect(own.page.getByRole("button", { name: "Sign in" })).toBeVisible();
    await own.context.close();
  });

  // The server takes no world tokens (tests/world-tokens.spec.js has the form
  // where it does), so the sign-in page has only signing in
  test("the sign-in page offers no world token, on a phone", async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: 390, height: 800 } });
    const page = await context.newPage();
    await page.goto("/");
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
    await expect(page.getByText("Have a world token?")).toHaveCount(0);
    await expect(page.getByLabel("Token")).toHaveCount(0);
    await context.close();
  });
});
