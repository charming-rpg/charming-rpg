const { expect, test } = require("@playwright/test");
const { answerWith, api, asked, enter, gmTab, play, signedIn, table, worldList } = require("./helpers");

test.describe("turns", () => {
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
  });

  test.beforeEach(async () => {
    id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(gm.page.getByRole("button", { name: "End encounter" })).toBeVisible();
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  const summary = async () => (await api(gm, "GET", `/worlds/${id}`)).body;

  /** Waits until the GM's page itself has read whether free move is on: its
   * dialogs go by that, which may come after the server's answer to a test. */
  const pageReadsFreeMove = (on) =>
    expect.poll(() => gm.page.evaluate(() => window.charming.session.summary.free_move.on)).toBe(on);

  const names = async () => {
    const list = await api(gm, "GET", `/worlds/${id}/entities`);
    return new Map(list.body.entities.map((e) => [e.id, e.name]));
  };

  /** Puts away what the end of a fight offered, if it is still open. */
  async function putAway() {
    const dialog = gm.page.getByRole("dialog");
    if (await dialog.isVisible()) {
      await dialog.getByRole("button", { name: "Close" }).click();
    }
  }

  /** Moves the turn on until it is this character's. */
  async function turnOf(name) {
    const known = await names();
    for (let i = 0; i < 8; i++) {
      const who = (await summary()).turns.who.map((w) => known.get(w));
      if (who.includes(name)) {
        return;
      }
      await gm.page.getByRole("button", { name: "End turn" }).click();
      await gm.page.waitForTimeout(250);
      const request = gm.page.getByRole("button", { name: "Approve" });
      if (await request.isVisible()) {
        await request.click();
        await gm.page.waitForTimeout(250);
      }
    }
    throw new Error(`it never became ${name}'s turn`);
  }

  test("the GM's order is one line to a creature at 1366 by 768, so a fight of eight fits", async () => {
    // See The GM's table on the page in docs/page/gm-screen.md: a row's controls and its line
    // (hit points, AC, commands) share a line where there is room
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    const rows = gm.page.locator(".turns-panel ol.order > li");
    await expect(rows.first().locator(".sheet-form.form-line")).toBeVisible();
    const boxes = await rows.evaluateAll((list) =>
      list.map((li) => {
        const head = li.querySelector(".slot-head").getBoundingClientRect();
        const line = li.querySelector(".sheet-form.form-line").getBoundingClientRect();
        return { height: li.getBoundingClientRect().height, sameLine: line.top < head.bottom && line.left >= head.right };
      }));
    expect(boxes.length).toBeGreaterThan(1);
    for (const box of boxes) {
      expect(box.sameLine).toBe(true);
      // Eight of them in 300 pixels
      expect(box.height).toBeLessThan(40);
    }
  });

  test("a player's tracker draws each slot by its line, as they may see it", async () => {
    await enter(player, id);
    const slots = player.page.locator(".turn-order ol.order > li");
    await expect(slots).toHaveCount(3);
    await expect(slots.first().locator(".slot-mark.up")).toHaveText("Up");
    await expect(slots.nth(1).locator(".slot-mark.deck")).toHaveText("On deck");
    await expect(slots.first().locator(".slot-initiative")).toHaveText(/^\d+$/);
    // Folded to one line of who is up and who is next, so a fight does not
    // push the actions off the screen, and opened to read the rest
    const fold = player.page.locator("details.turn-order-fold");
    await expect(fold.locator("summary")).toContainText(/Up: .*, on deck: /);
    await expect(fold).toHaveJSProperty("open", false);
    await fold.locator("summary").click();
    await expect(slots.first()).toBeVisible();
    const red = slots.filter({ hasText: "(you)" });
    await expect(red.locator(".sheet-form.form-line .sheet-track")).toContainText("5 of 5");
    // Without the GM's controls
    await expect(player.page.locator(".turn-order").getByRole("button", { name: /^(Now|Up|Down|Earlier|Later|Remove)$/ })).toHaveCount(0);
  });

  test("a player sees what is left of their turn, and the GM whoever's turn it is", async () => {
    // Duel's Feints fill again as each fighter's turn starts
    const mine = player.page.locator(".turn-order").getByRole("region", { name: "Left this turn" });
    await expect(mine).toContainText("Feints 1 of 1");
    await gmTab(gm, "Turns");
    const gms = gm.page.locator(".turns-panel").getByRole("region", { name: "Left this turn" });
    await expect(gms).toContainText("Feints 1 of 1");
  });

  test("the GM's tracker draws each slot by its line", async () => {
    await gmTab(gm, "Turns");
    const slots = gm.page.locator(".turns-panel ol.order > li");
    await expect(slots).toHaveCount(3);
    await expect(slots.first().locator(".slot-mark.up")).toHaveText("Up");
    await expect(slots.nth(1).locator(".slot-mark.deck")).toHaveText("On deck");
    await expect(slots.first().locator(".slot-initiative")).toHaveText(/^\d+$/);
    const red = slots.filter({ has: gm.page.getByRole("button", { name: "Red", exact: true }) });
    await expect(red.locator(".sheet-form.form-line .sheet-track")).toContainText("5 of 5");
    // Choosing from the tracker chooses it, and the tracker stays shown,
    // the one chosen to hand above it
    await red.getByRole("button", { name: "Red", exact: true }).click();
    await expect(red.locator("button.slot-name")).toHaveAttribute("aria-current", "true");
    await expect(gm.page.getByRole("tab", { name: "Turns" })).toHaveAttribute("aria-selected", "true");
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Red");
  });

  test("as the turns start, the GM has the first creature up chosen, not nobody or the last chosen", async () => {
    await gmTab(gm, "Turns");
    const up = (await gm.page.locator(".turns-panel ol.order > li.now button.slot-name").textContent()).trim();
    await expect(gm.page.locator(".to-hand-chosen")).toContainText(up);
  });

  test("as a creature's turn comes, the GM has it chosen", async () => {
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel");
    // Whose turn, and End turn, come before the order
    const end = panel.getByRole("button", { name: "End turn" });
    const order = panel.locator("ol.order");
    expect((await end.boundingBox()).y).toBeLessThan((await order.boundingBox()).y);
    const next = (await panel.locator("ol.order > li.on-deck .slot-name").textContent()).trim();
    await end.click();
    const approve = gm.page.getByRole("button", { name: "Approve" });
    await gm.page.waitForTimeout(250);
    if (await approve.isVisible()) {
      await approve.click();
    }
    const now = panel.locator("ol.order > li.now button.slot-name");
    await expect(now).toHaveText(next);
    await expect(now).toHaveAttribute("aria-current", "true");
    await expect(gm.page.locator(".to-hand-chosen")).toContainText(next);
  });

  test("when the round ends, the creature chosen as its turn came is let go, with its actions", async () => {
    await gmTab(gm, "Log");
    const hand = gm.page.locator(".to-hand-turn");
    await hand.getByRole("button", { name: "End turn" }).click();
    await expect(gm.page.locator(".to-hand-chosen")).toBeVisible();
    for (let i = 0; i < 6 && !(await hand.textContent()).includes("The round is over."); i++) {
      await hand.getByRole("button", { name: "End turn" }).click();
      await gm.page.waitForTimeout(300);
    }
    await expect(hand).toContainText("The round is over.");
    // No turn is left to end or have the rules take
    await expect(hand.getByRole("button", { name: "End turn" })).toHaveCount(0);
    await expect(hand.getByRole("button", { name: "Rules take it" })).toHaveCount(0);
    await expect(gm.page.locator(".to-hand-chosen")).toHaveCount(0);
    await expect(gm.page.locator(".to-hand-acts")).toHaveCount(0);
  });

  test("the next turn named is one somebody can take, not a creature which cannot act", async () => {
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel");
    const deck = panel.locator("ol.order > li.on-deck .slot-name");
    const first = (await deck.textContent()).trim();
    const list = (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities;
    const dazed = list.find((e) => e.name === first).id;
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: dazed, attribute: "DAZED", value: { kind: "bool", value: true } });
    // On deck moves past the dazed one, and To hand names the same one
    await expect(deck).not.toHaveText(first);
    const next = (await deck.textContent()).trim();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".to-hand-up")).toHaveText(new RegExp(`next: ${next}$`));
    await expect(gm.page.locator(".to-hand-up")).not.toContainText(`next: ${first}`);
  });

  test("an automatic GM is said beside the turn, with the switch back to manual", async () => {
    await gmTab(gm, "Turns");
    await expect(gm.page.locator(".auto-gm")).toHaveCount(0);
    await gmTab(gm, "Time");
    await expect(gm.page.getByText(/^You answer what is asked of the GM/)).toBeVisible();
    await gm.page.getByRole("button", { name: "GM: manual" }).click();
    await expect(gm.page.getByRole("button", { name: "GM: automatic" })).toBeVisible();
    await expect(gm.page.getByText(/^The rules answer for you/)).toBeVisible();
    // To hand, on every tab but Turns, and on Turns above the order
    const note = gm.page.locator(".to-hand .auto-gm");
    await expect(note).toContainText("Automatic GM: the rules take every turn no player has");
    await gmTab(gm, "Turns");
    const panel = gm.page.locator(".turns-panel .auto-gm");
    await expect(panel).toBeVisible();
    expect((await panel.boundingBox()).y).toBeLessThan((await gm.page.locator(".turns-panel ol.order").boundingBox()).y);
    await panel.getByRole("button", { name: /^Run them myself/ }).click();
    await expect.poll(async () => (await summary()).gm).toBe("manual");
    await expect(gm.page.locator(".auto-gm")).toHaveCount(0);
  });

  test("the GM runs a command from a slot's line, on that fighter alone", async () => {
    await gmTab(gm, "Turns");
    const slots = gm.page.locator(".turns-panel ol.order > li");
    const red = slots.filter({ has: gm.page.getByRole("button", { name: "Red", exact: true }) });
    await red.getByRole("button", { name: "Wound: Red" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(gm.page.locator("#dialog-title")).toHaveText("Wound: Red");
    // The sheet's default, 2, is filled in.
    await expect(dialog.getByLabel("How much")).toHaveValue(JSON.stringify({ kind: "number", value: "2" }));
    await dialog.getByRole("button", { name: "Wound", exact: true }).click();
    await expect(red.locator(".sheet-form.form-line .sheet-track")).toContainText("3 of 5");
    const blue = slots.filter({ has: gm.page.getByRole("button", { name: "Blue", exact: true }) });
    await expect(blue.locator(".sheet-form.form-line .sheet-track")).toContainText("5 of 5");
  });

  test("the order shows, to the GM and the player", async () => {
    await gmTab(gm, "Turns");
    await expect(gm.page.locator("ol li")).toHaveCount(3);
    await expect(gm.page.getByText(/^Up: /)).toBeVisible();
    await enter(player, id);
    await expect(player.page.locator(".where")).toContainText("turn:");
    // The player has the order too, with their own slot marked
    const order = player.page.getByRole("region", { name: "Turn order" }).locator("ol.order > li");
    await expect(order).toHaveCount(3);
    await expect(order.filter({ hasText: "(you)" })).toContainText("Red");
    await expect(player.page.locator('.turn-order li[aria-current="step"]')).toHaveCount(1);
  });

  test("a player's own turn cannot be missed, and End turn is only theirs", async () => {
    await turnOf("Blue");
    await enter(player, id);
    await expect(player.page.locator(".turn-order li.now")).toContainText("Blue");
    await expect(player.page.locator(".your-turn")).toHaveCount(0);
    await expect(player.page.getByRole("button", { name: "End turn" })).toHaveCount(0);
    await turnOf("Red");
    await expect(player.page.locator(".your-turn")).toHaveText("Your turn.");
    await expect(player.page.locator("#announced")).toHaveText("Your turn.");
    await expect(player.page.getByRole("button", { name: "End turn" })).toBeVisible();
  });

  test("a player acting out of turn is told whose it is", async () => {
    await turnOf("Blue");
    await enter(player, id);
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(player.page.locator(".said")).toContainText("It is not your turn. It is Blue's");
  });

  test("a player acts in their turn, and it moves on", async () => {
    await turnOf("Red");
    await enter(player, id);
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab!");
    const known = await names();
    const who = (await summary()).turns.who.map((w) => known.get(w));
    expect(who).not.toContain("Red");
  });

  test("a free action leaves the turn with its player", async () => {
    await turnOf("Red");
    await enter(player, id);
    await player.page.getByRole("button", { name: /Brag/ }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red brag.");
    const known = await names();
    expect((await summary()).turns.who.map((w) => known.get(w))).toEqual(["Red"]);
  });

  test("a player ends their own turn", async () => {
    await turnOf("Red");
    await enter(player, id);
    await player.page.getByRole("button", { name: "End turn" }).click();
    await expect.poll(async () => {
      const known = await names();
      return (await summary()).turns.who.map((w) => known.get(w));
    }).not.toContain("Red");
  });

  test("the GM has the rules take a turn nobody plays", async () => {
    await turnOf("Ogre");
    await gm.page.getByRole("button", { name: "Rules take it" }).click();
    // The Ogre's detail is read as it is chosen, so it is chosen once the
    // rules have had its turn, and the turn has passed
    const known = await names();
    await expect.poll(async () => (await summary()).turns.who.map((w) => known.get(w))).not.toContain("Ogre");
    await (await worldList(gm)).getByRole("button", { name: "Ogre", exact: true }).click();
    await expect(gm.page.locator(".detail tr").filter({ hasText: "LIF" })).toContainText("6");
  });

  test("a monster's line has its Life, Bloodied, and the GM's Wound", async () => {
    await gmTab(gm, "Turns");
    const slots = gm.page.locator(".turns-panel ol.order > li");
    const ogre = slots.filter({ has: gm.page.getByRole("button", { name: "Ogre", exact: true }) });
    const track = ogre.locator(".sheet-form.form-line .sheet-track");
    await expect(track).toContainText("5 of 5");
    const bloodied = ogre.locator(".sheet-chip", { hasText: "Bloodied" });
    await expect(bloodied).toHaveCount(0);
    for (const left of ["3 of 5", "1 of 5"]) {
      await ogre.getByRole("button", { name: "Wound: Ogre" }).click();
      await gm.page.getByRole("dialog").getByRole("button", { name: "Wound", exact: true }).click();
      await expect(track).toContainText(left);
    }
    await expect(bloodied).toHaveCount(1);
  });

  test("what the rules did is said, with Undo beside it", async () => {
    await turnOf("Ogre");
    await gm.page.getByRole("button", { name: "Rules take it" }).click();
    // duel's rule on the turn event heals, and Life is logged.
    await gmTab(gm, "Log");
    const did = gm.page.getByRole("region", { name: "What the rules did" });
    await expect(did.locator(".rules-turn")).toHaveCount(1);
    await expect(did.locator(".rules-turn-head")).toContainText("Ogre");
    await expect(did.locator(".rules-turn .lines")).toHaveText("Ogre's life went from 5 to 6.");
    const undo = did.getByRole("button", { name: "Undo Ogre's turn" });
    await expect(undo).toHaveAttribute("title", "Undo the rules taking a turn, and everything after it");

    // Undone, it is the Ogre's turn again, at the Life it had.
    await undo.click();
    await expect(did).toHaveCount(0);
    const known = await names();
    await expect.poll(async () => (await summary()).turns.who.map((w) => known.get(w))).toEqual(["Ogre"]);
  });

  test("the GM acts out of turn, using up nobody's", async () => {
    await turnOf("Red");
    await (await worldList(gm)).getByRole("button", { name: /^Blue/ }).click();
    await gm.page.locator(".detail > button", { hasText: "Jab" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Blue jab!");
    const known = await names();
    expect((await summary()).turns.who.map((w) => known.get(w))).toEqual(["Red"]);
  });

  test("the GM moves a slot, and a player delays", async () => {
    const order = async () => (await summary()).turns.slots;
    const before = await order();
    await gmTab(gm, "Turns");
    await gm.page.locator("ol.order li").nth(2).getByRole("button", { name: /earlier in the order/ }).click();
    await expect.poll(order).toEqual([before[0], before[2], before[1]]);

    await turnOf("Red");
    await enter(player, id);
    const slots = await order();
    const current = (await summary()).turns.current;
    if (current < slots.length - 1) {
      await player.page.getByRole("button", { name: "Delay..." }).click();
      await player.page.getByRole("dialog").getByRole("button", { name: "Delay" }).click();
      await expect.poll(async () => (await order()).indexOf(slots[current])).toBeGreaterThan(current);
    }
  });

  test("the GM gives the turn now to one later in the order", async () => {
    const turns = async () => (await summary()).turns;
    const before = await turns();
    const later = before.slots.findIndex((s, i) => i !== before.current && s !== null);
    const who = before.slots[later];
    const known = await names();
    await gmTab(gm, "Turns");
    await gm.page.getByRole("button", { name: `Give the turn now to ${known.get(who)}` }).click();
    await expect.poll(async () => {
      const now = await turns();
      return now.slots[now.current];
    }).toBe(who);
  });

  test("the GM gives a forgotten action back, and allows one refused", async () => {
    await turnOf("Blue");
    await enter(player, id);
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(player.page.locator(".said")).toContainText("It is not your turn");
    await expect(player.page.locator(".said")).toContainText("The GM is asked to allow it.");
    const allow = gm.page.locator(".waits").getByRole("button", { name: "Allow" });
    await expect(allow).toBeVisible();
    await allow.click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab!");

    await (await worldList(gm)).getByRole("button", { name: /^Red/ }).click();
    await gm.page.getByRole("button", { name: "Give an action" }).click();
    await expect(gm.page.getByRole("button", { name: "Take back the action" })).toBeVisible();
    await player.page.getByRole("button", { name: /Brag/ }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red brag.");
  });

  test("the GM refuses an action asked out of turn, its player is told, and an unanswered one goes with the turn", async () => {
    await turnOf("Blue");
    await enter(player, id);
    // Offered as what it is, a request, before it is taken (not an error after)
    await expect(player.page.getByText("Not your turn: the GM is asked to allow it").first()).toBeVisible();
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(player.page.locator(".said")).toContainText("The GM is asked to allow it.");
    const line = gm.page.locator(".waits").filter({ hasText: "Out of turn" });
    await expect(line).toBeVisible();
    await line.getByRole("button", { name: "Refuse" }).click();
    await expect(gm.page.locator(".waits").filter({ hasText: "Out of turn" })).toHaveCount(0);
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).not.toContainText("Red jab!");
    await expect(gm.page.locator(".log")).toContainText("The GM did not allow Red's Jab.");
    const told = (await api(player, "GET", `/worlds/${id}/log`)).body;
    expect(JSON.stringify(told)).toContain("The GM did not allow Red's Jab.");

    // One not answered is taken away when the turn ends.
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await expect(gm.page.locator(".waits").filter({ hasText: "Out of turn" })).toBeVisible();
    await gm.page.getByRole("button", { name: "End turn" }).click();
    await expect(gm.page.locator(".waits").filter({ hasText: "Out of turn" })).toHaveCount(0);
  });

  test("starting an Encounter with free move on says so, and can turn it off", async () => {
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    // What the fight's end calls for is offered (see The whole party in PAGE.md); put away
    await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
    await expect(gm.page.getByRole("button", { name: "Start encounter" })).toBeVisible();
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "free_move", on: true });
    await pageReadsFreeMove(true);
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText("Free move is on, so moving in the fight will not use the rules");
    await dialog.getByLabel("Turn free move off as it starts").check();
    await dialog.getByRole("button", { name: "Start" }).click();
    await expect(gm.page.getByRole("button", { name: "End encounter" })).toBeVisible();
    await expect(async () => expect((await summary()).free_move.on).toBe(false)).toPass();
  });

  test("a player readies an action, and takes it when another makes their move", async () => {
    // Red first, so another's slot comes after Red's in the same round.
    const known = await names();
    const red = [...known].find(([, name]) => name === "Red")[0];
    await api(gm, "POST", `/worlds/${id}/turn`, { kind: "move", slot: red });
    await turnOf("Red");
    await enter(player, id);
    await player.page.getByRole("button", { name: "Ready..." }).click();
    const dialog = player.page.getByRole("dialog");
    await expect(dialog.getByLabel("Action")).toBeVisible();
    // Opening it is no action: nothing is said to have gone wrong
    await expect(player.page.locator(".said.error")).toHaveCount(0);
    await expect(player.page.getByText("Cannot read properties")).toHaveCount(0);
    await dialog.getByLabel("Action").selectOption({ label: "Jab" });
    await expect(dialog.getByLabel("Take it")).toHaveValue("their_move");
    await dialog.getByRole("button", { name: "Ready" }).click();
    await expect(player.page.locator(".waits")).toContainText("Ready: Jab. When another makes their move.");
    await gmTab(gm, "Turns");
    await expect(gm.page.locator("ol.order")).toContainText("Ready: Jab");

    await gm.page.getByRole("button", { name: "Rules take it" }).click();
    const yes = player.page.locator(".waits").getByRole("button", { name: "Yes" });
    await expect(player.page.locator(".waits")).toContainText("Jab now? (When another makes their move)");
    await yes.click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab!");
    expect((await summary()).turns.held).toEqual([]);
  });

  test("the GM fires a held action", async () => {
    await turnOf("Red");
    await enter(player, id);
    await player.page.getByRole("button", { name: "Ready..." }).click();
    await player.page.getByRole("dialog").getByLabel("Action").selectOption({ label: "Jab" });
    await player.page.getByRole("dialog").getByRole("button", { name: "Ready" }).click();
    await gmTab(gm, "Turns");
    const line = gm.page.locator("ol.order li").filter({ hasText: "Ready: Jab" });
    await line.getByRole("button", { name: "Fire" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab!");
    await gmTab(gm, "Turns");
    await expect(gm.page.locator("ol.order")).not.toContainText("Ready: Jab");
  });

  test("ending the encounter asks while creatures of the GM's stand, and Keep fighting keeps it", async () => {
    await gmTab(gm, "Turns");
    await answerWith(gm.page, "no");
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect.poll(async () => (await asked(gm.page)).length).toBe(1);
    const [question] = await asked(gm.page);
    expect(question.text).toMatch(/^End the encounter\? .+ (is|are) still in the fight\.$/);
    expect([question.yes, question.no]).toEqual(["End the encounter", "Keep fighting"]);
    // Nothing ended: the turns go on
    await expect(gm.page.getByRole("button", { name: "End encounter" })).toBeVisible();
    expect((await summary()).turns).toBeDefined();
    await answerWith(gm.page, "yes");
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect(gm.page.getByRole("button", { name: "Start encounter" })).toBeVisible();
    expect((await summary()).turns).toBeUndefined();
  });

  test("ending the encounter does not ask of creatures already down", async () => {
    await putAway();
    await gmTab(gm, "Turns");
    const known = await names();
    // Everyone of the GM's goes down, as the duel's token reads LIF 0
    for (const slot of (await summary()).turns.slots) {
      if (known.get(slot) !== "Red") {
        await api(gm, "POST", `/worlds/${id}/edits`, { kind: "set", entity: slot, attribute: "LIF", value: { kind: "number", value: "0" } });
      }
    }
    await expect.poll(async () => (await summary()).turns.down.length).toBe((await summary()).turns.slots.length - 1);
    // The page asks by what it has read itself, which may come after the server's answer above
    await expect(gm.page.locator("ol.order .slot-mark.down")).toHaveCount((await summary()).turns.slots.length - 1);
    await answerWith(gm.page, "no");
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect(gm.page.getByRole("button", { name: "Start encounter" })).toBeVisible();
    expect(await asked(gm.page)).toEqual([]);
    expect((await summary()).turns).toBeUndefined();
  });

  test("ending the encounter ends the turns, and says free move is off, with one press to turn it back on", async () => {
    await putAway();
    await gmTab(gm, "Turns");
    // The GM has turned free move off, as the fight above does as it starts
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "free_move", on: false });
    await pageReadsFreeMove(false);
    if (!(await gm.page.getByRole("button", { name: "End encounter" }).isVisible())) {
      await gm.page.getByRole("button", { name: "Start encounter" }).click();
      await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    }
    await gm.page.getByRole("button", { name: "End encounter" }).click();
    await expect(gm.page.getByRole("button", { name: "Start encounter" })).toBeVisible();
    expect((await summary()).turns).toBeUndefined();
    // Not turned on by itself, and the ended fight's dialog offers it
    expect((await summary()).free_move.on).toBe(false);
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog).toContainText("Free move is off, so players move only by the game's actions.");
    await dialog.getByRole("button", { name: "Turn free move back on" }).click();
    await expect(async () => expect((await summary()).free_move.on).toBe(true)).toPass();
  });
});
