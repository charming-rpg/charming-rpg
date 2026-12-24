// The GM's hands in a fight, on a laptop of 1366 by 768 and a screen of 1920
// by 1080 (see To hand in PAGE.md): the tray of what is off the map is one
// press away while a creature is chosen, the reminders are not over the
// tools beside the map, a possessive of a plural name has the apostrophe
// alone, and the turn bar says who is up and who is next whole.
const { expect, test } = require("@playwright/test");
const { api, enter, gmTab, signedIn, table } = require("./helpers");

for (const [width, height] of [[1366, 768], [1920, 1080]]) {
  test.describe(`the GM's hands at ${width} by ${height}`, () => {
    let gm;

    test.beforeAll(async ({ browser }) => {
      gm = await signedIn(browser, "gm", { viewport: { width, height } });
    });

    test.afterEach(() => {
      expect(gm.problems).toEqual([]);
    });

    test.afterAll(async () => {
      await gm.context.close();
    });

    const rect = (locator) =>
      locator.evaluate((n) => {
        const b = n.getBoundingClientRect();
        return { left: b.left, top: b.top, right: b.right, bottom: b.bottom };
      });

    /** Duel Traps in a fight: Red at the pit's foot, Blue Off Map, the Ogre
     * "Temple guards" and Blue "Cultists", as a play-test of the temple
     * named them. */
    async function inAFight({ blueOff = true } = {}) {
      const id = await table(gm, "duel_traps", []);
      const edits = (body) => api(gm, "POST", `/worlds/${id}/edits`, body);
      expect((await edits({ kind: "rename", entity: "ogre", name: "Temple guards" })).body.kind).toBe("accepted");
      expect((await edits({ kind: "rename", entity: "blue", name: "Cultists" })).body.kind).toBe("accepted");
      expect((await edits({ kind: "place", entity: "red", at: { x: "1", y: "7" } })).body.kind).toBe("accepted");
      if (blueOff) {
        expect((await edits({ kind: "move", entity: "blue", to: "off_map" })).body.kind).toBe("accepted");
      }
      expect((await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true })).status).toBe(200);
      await enter(gm, id);
      await expect(gm.page.locator(".to-hand-turn")).toBeVisible();
      return id;
    }

    async function choose(name) {
      await gmTab(gm, "Turns");
      await gm.page.locator(".turns-panel ol.order button.slot-name", { hasText: name }).click();
      await gmTab(gm, "Map");
      await expect(gm.page.locator(".to-hand-acts")).toBeVisible();
    }

    test("the tray is one press away while a creature is chosen, and a chip from it is dragged onto the map", async () => {
      await inAFight();
      const hand = gm.page.locator(".to-hand");
      await choose("Red");
      // Under To hand, or below the window, as the actions' frame comes
      const tray = gm.page.locator(".map-tray");
      const covered = await gm.page.evaluate(() => document.querySelector(".map-tray").getBoundingClientRect().bottom > document.querySelector(".to-hand").getBoundingClientRect().top);
      expect(covered, "the tray is under To hand").toBe(true);
      const press = hand.getByRole("button", { name: "Tray (1)" });
      await expect(press).toHaveAttribute("title", /Off Map or not placed/);
      // Add... is there too while the tray holds something, right of Tray (n),
      // and opens its dialog in one press
      const addNow = hand.getByRole("button", { name: "Add..." });
      await expect(addNow).toBeVisible();
      const [pr, ad, hd] = [await rect(press), await rect(addNow), await rect(hand)];
      expect(ad.top >= hd.top && ad.bottom <= hd.bottom, "Add... is in To hand with the tray full").toBe(true);
      expect(pr.right, "Tray (n) is left of Add...").toBeLessThanOrEqual(ad.left);
      await addNow.click();
      await expect(gm.page.getByRole("dialog")).toContainText("Add to the world");
      await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
      await press.click();
      await expect.poll(async () => {
        const [t, h] = [await rect(tray), await rect(hand)];
        return t.top >= 0 && t.bottom <= h.top + 1;
      }).toBe(true);
      const chip = tray.locator(".map-chip", { hasText: "Cultists" });
      await expect(chip).toBeFocused();
      // Placed by a drag from the chip, as from the tray before a creature
      // was chosen
      const from = await rect(chip);
      const stage = await rect(gm.page.locator(".map-stage"));
      const to = { x: (stage.left + stage.right) / 2, y: Math.max(stage.top, 0) + 150 };
      await gm.page.mouse.move((from.left + from.right) / 2, (from.top + from.bottom) / 2);
      await gm.page.mouse.down();
      await gm.page.mouse.move(to.x, to.y, { steps: 8 });
      await gm.page.mouse.up();
      await expect(gm.page.locator('.token[data-name="Cultists"]')).toBeVisible();
      // Nothing waits in the tray, so there is no button for it
      await expect(hand.getByRole("button", { name: /^Tray/ })).toHaveCount(0);
      // Its Add... is under To hand too, so To hand has its own, which opens
      // the same dialog (the tray's was out of reach while anyone was chosen)
      const add = hand.getByRole("button", { name: "Add..." });
      await expect(add).toBeVisible();
      const [a, h] = [await rect(add), await rect(hand)];
      expect(a.top >= h.top && a.bottom <= h.bottom, "Add... is in To hand").toBe(true);
      await add.click();
      await expect(gm.page.getByRole("dialog")).toContainText("Add to the world");
      await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
    });

    test("Escape puts the chosen creature down, as a click on empty ground does, unless a menu or a field wants it", async () => {
      await inAFight({ blueOff: false });
      await choose("Red");
      const chosen = gm.page.locator(".to-hand-chosen");
      await expect(chosen).toBeVisible();
      // An open menu of options is closed by it, and the creature stays
      const menu = gm.page.locator(".to-hand-acts details.act-group > summary").first();
      if (await menu.count()) {
        await menu.click();
        await gm.page.keyboard.press("Escape");
        await expect(chosen).toBeVisible();
      }
      await gm.page.locator("body").click({ position: { x: 2, y: 2 } });
      await gm.page.keyboard.press("Escape");
      await expect(chosen).toHaveCount(0);
    });

    test("the reminders' card is not over the tools beside the map", async () => {
      await inAFight({ blueOff: false });
      await choose("Red");
      await gm.page.evaluate(() => {
        const { session, render } = window.charming;
        session.reminders = [{ id: 1, map: 1, at: { x: "1", y: "1" }, title: "Red reached the door.", note: "The wire is taut. ".repeat(12), trigger: "door" }];
        render();
      });
      const card = gm.page.locator(".notices .map-reminders");
      await expect(card).toContainText("Red reached the door.");
      const [tools, stage, shown] = [await rect(gm.page.locator(".map-toolbar")), await rect(gm.page.locator(".map-stage")), await rect(card)];
      expect(shown.left, "the card begins where the map does").toBeGreaterThanOrEqual(stage.left - 1);
      const across = shown.left < tools.right && shown.right > tools.left && shown.top < tools.bottom && shown.bottom > tools.top;
      expect(across, `the card ${JSON.stringify(shown)} is over the tools ${JSON.stringify(tools)}`).toBe(false);
    });

    test("a message is put away by one press of Dismiss, and stays away", async () => {
      await inAFight({ blueOff: false });
      await gm.page.locator(".map-toolbar").getByRole("button", { name: "Walls", exact: true }).click();
      await gm.page.evaluate(() => {
        const { session, render } = window.charming;
        session.message = { text: "Draw the maps with the map's tools.", error: false };
        render();
      });
      const said = gm.page.locator(".notices .said");
      await expect(said).toContainText("Draw the maps");
      await gm.page.getByRole("button", { name: /^Dismiss/ }).click();
      await expect(gm.page.getByText("Draw the maps with the map's tools.")).toHaveCount(0);
      // Held for a while: a dismissed hint does not come back
      await gm.page.waitForTimeout(1500);
      await expect(gm.page.getByText("Draw the maps with the map's tools.")).toHaveCount(0);
    });

    test("whose turn it is, and who is next, is said whole, with a plural name's apostrophe alone", async () => {
      const id = await inAFight({ blueOff: false });
      const up = gm.page.locator(".to-hand-up");
      const seen = [];
      for (let i = 0; i < 4; i++) {
        // A round over waits for the time the GM approves, and the next
        // is not up until it is drawn
        await expect(up).not.toHaveText("The round is over.");
        const words = (await up.textContent()).trim();
        seen.push(words);
        expect(await up.evaluate((n) => n.scrollWidth <= n.clientWidth), `"${words}" is cut`).toBe(true);
        await expect(up).toHaveAttribute("title", words);
        await gm.page.locator(".to-hand").getByRole("button", { name: "End turn" }).click();
        await expect(up).not.toHaveText(words);
        if ((await api(gm, "GET", `/worlds/${id}`)).body.time_request) {
          await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
        }
      }
      expect(seen.some((w) => /Temple guards · next: Cultists|Cultists · next: Temple guards/.test(w)), seen.join(" | ")).toBe(true);
      // The Log says whose turn it was
      const log = (await api(gm, "GET", `/worlds/${id}/log`)).body.lines;
      expect(log.join("\n")).toContain("Temple guards' turn.");
      expect(log.join("\n")).toContain("Cultists' turn.");
      expect(log.join("\n")).not.toMatch(/s's turn/);
    });
  });
}

test("a plural name's possessive takes the apostrophe alone", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  const said = await gm.page.evaluate(async () => {
    const { possessive } = await import("/words.js");
    return ["Ovin Sallow", "Temple guards", "Cultists", "Temple guards 2"].map(possessive);
  });
  expect(said).toEqual(["Ovin Sallow's", "Temple guards'", "Cultists'", "Temple guards 2's"]);
  await gm.context.close();
});
