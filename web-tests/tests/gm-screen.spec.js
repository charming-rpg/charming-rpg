const { expect, test } = require("@playwright/test");
const { answered, api, asked, choose, enter, gmTab, headerButton, play, signedIn, table, worldList } = require("./helpers");

/** The GM's bar has moved on from `tick`, its title as it was: before
 * anything has happened it has none, and gains one with the first tick. */
async function ticked(gm, tick) {
  const where = gm.page.locator(".bar .where");
  if (tick === null) await expect(where).toHaveAttribute("title", /Tick [1-9]/);
  else await expect(where).not.toHaveAttribute("title", tick);
}

test.describe("the GM's screen", () => {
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

  async function atTable(players = [player]) {
    const id = await table(gm, "duel_night", players);
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    return id;
  }

  const attribute = (name) => gm.page.locator(".detail tr").filter({ hasText: name });

  /** An attribute's Change button, its values opened if they are folded
   * behind the chosen entity's sheet, or the game does not label it. */
  async function changeButton(name) {
    for (const folded of ["details.edit-values", "details.other-values"]) {
      const fold = gm.page.locator(`.detail ${folded}`);
      if ((await fold.count()) > 0 && !(await fold.evaluate((d) => d.open)) && !(await attribute(name).count() && await attribute(name).first().isVisible())) {
        await fold.locator("> summary").click();
      }
    }
    return attribute(name).getByRole("button", { name: "Change" });
  }

  // The sheet of what is chosen, a creature's stat block, is what a GM looks
  // at, so it starts near the top of Chosen: the small map of where it stands is
  // beside the buttons, not above them
  for (const [width, height] of [[1366, 768], [1920, 1080]]) {
    test(`the chosen one's sheet starts near the top of Chosen at ${width}x${height}`, async () => {
      await gm.page.setViewportSize({ width, height });
      try {
        await enter(gm, await table(gm, "duel_traps", []));
        await choose(gm, "Ogre");
        const detail = gm.page.locator(".detail");
        await expect(detail.locator(".where-map")).toBeVisible();
        const stat = detail.locator(".sheet:not(.sheet-form):not(.sheet-embedded)").first();
        await expect(stat).toBeVisible();
        const top = (await detail.boundingBox()).y;
        const sheet = (await stat.boundingBox()).y;
        if (process.env.CHOSEN_SHOTS) {
          await gm.page.screenshot({ path: `${process.env.CHOSEN_SHOTS}-${width}.png` });
        }
        // The thumbnail sits beside the buttons, so both are in one band
        const thumb = await detail.locator(".where-map").boundingBox();
        const move = await detail.getByRole("button", { name: "Move", exact: true }).boundingBox();
        expect(move.x).toBeGreaterThan(thumb.x + thumb.width - 2);
        expect(sheet - top).toBeLessThan(height * 0.45);
      } finally {
        await gm.page.setViewportSize({ width: 1280, height: 860 });
      }
    });
  }

  // A character in no place is not a place: what it carries, or the
  // choices it was made by, are folded under it, not listed as the world's
  test("a character in no place has what it holds folded under it", async () => {
    const id = await table(gm, "tryout_road", [], "tryout");
    await enter(gm, id);
    const list = (await worldList(gm));
    await expect(list.locator(".list-label")).toContainText(["Elsewhere"]);
    await expect(list.locator(".list-label", { hasText: "Dot" })).toHaveCount(0);
    const dot = list.locator("li.pick").filter({ has: gm.page.getByRole("button", { name: /^Dot/ }) });
    const holds = dot.locator("details.holds");
    await expect(holds.locator("summary")).toHaveText("What Dot has (1)");
    await expect(holds.getByRole("button", { name: "Rope" })).toBeHidden();
    await holds.locator("summary").click();
    await expect(holds.getByRole("button", { name: "Rope" })).toBeVisible();
    // Under the slot or container it is in, by its name in words
    await expect(holds.locator(".holds-label")).toHaveText([/^[A-Z]/]);
  });

  // What is held by no place is "in no place", not "in nowhere", and a Why
  // asked on one page of its sheet is not open on another
  test("a character in no place says so, and its sheet's Why is closed as another page is opened", async () => {
    const id = await table(gm, "tryout_road", [], "tryout");
    await enter(gm, id);
    await choose(gm, "Dot");
    const detail = gm.page.locator(".detail");
    await expect(detail.locator("p.list-label").first()).toContainText("in no place");
    // Its type as words, never as the game keys it, "magic_item"
    expect(await detail.locator("p.list-label").first().textContent()).not.toContain("_");
    await expect(detail).not.toContainText("nowhere");

    const sheet = detail.locator(".sheet");
    await sheet.getByRole("button", { name: /^Why is Might / }).click();
    await expect(detail.getByRole("region", { name: /^Why Might is / })).toBeVisible();
    await sheet.getByRole("tab", { name: "About" }).click();
    await expect(sheet.getByRole("tab", { name: "About" })).toHaveAttribute("aria-selected", "true");
    await sheet.getByRole("tab", { name: "Main" }).click();
    await expect(sheet.getByRole("button", { name: /^Why is Might / })).toHaveAttribute("aria-expanded", "false");
    await expect(detail.getByRole("region", { name: /^Why Might is / })).toHaveCount(0);
  });

  // What a command said stays in view as the page scrolls, as an Attune's
  // result did not, held at the foot of the screen, over the page
  test("a message said stays at the foot of the screen while the page is scrolled", async () => {
    await atTable();
    await gm.page.evaluate(() => {
      charming.session.message = { text: "Brannoc is attuned to the ring.", error: false };
      charming.render();
      // As long as a Chosen with a full sheet makes it
      const spacer = document.createElement("div");
      spacer.id = "spacer";
      spacer.style.height = "4000px";
      document.querySelector(".notices").parentElement.append(spacer);
    });
    await gm.page.evaluate(() => window.scrollTo(0, 2000));
    const said = gm.page.locator(".notices .said");
    await expect(said).toHaveText("Brannoc is attuned to the ring.");
    await expect(said).toBeInViewport();
    const bar = await gm.page.locator(".notices").boundingBox();
    expect(Math.round(bar.y + bar.height)).toBeGreaterThan(gm.page.viewportSize().height - 20);
    await gm.page.evaluate(() => document.getElementById("spacer").remove());
  });

  // The world list says what it is for, and is one line for each thing
  // until one is chosen, or Lines shows them all, as the party does
  test("the world list is a line for each thing, and Lines shows their bars", async () => {
    await atTable();
    let list = await worldList(gm);
    await expect(list.locator(".world-purpose")).toContainText("Everything in the world, by place");
    await expect(list.locator(".sheet-form")).toHaveCount(0);
    await choose(gm, "Ogre");
    list = await worldList(gm);
    await expect(list.locator(".sheet-form")).toHaveCount(1);
    const lines = list.getByRole("button", { name: "Lines" });
    await expect(lines).toHaveAttribute("aria-pressed", "false");
    await lines.click();
    await expect(lines).toHaveAttribute("aria-pressed", "true");
    expect(await list.locator(".sheet-form").count()).toBeGreaterThan(1);
    await lines.click();
    await expect(list.locator(".sheet-form")).toHaveCount(1);
  });

  // Hit points on a line read "5 of 5" on one line, not stacked in a
  // narrow column
  test("a track on a line keeps its numbers on one line", async () => {
    await atTable();
    // The chosen one's line is in the world list
    await choose(gm, "Red");
    const of = (await worldList(gm)).locator(".sheet-of").first();
    await expect(of).toHaveText("5 of 5");
    // The value and its most stand side by side
    const apart = await of.evaluate((n) =>
      Math.abs(n.firstElementChild.getBoundingClientRect().top - n.lastElementChild.getBoundingClientRect().top));
    expect(apart).toBeLessThan(4);
  });

  test("shows the table, not a character", async () => {
    await atTable();
    const list = (await worldList(gm));
    await expect(list).toContainText("Red (character)");
    await expect(list).toContainText("Ogre");
    await expect(list).toContainText("Hidden Pit");
    await expect(gm.page.getByRole("button", { name: "Sheet" })).toHaveCount(0);
  });

  test("shows everything about what is chosen, secrets too", async () => {
    await atTable();
    await choose(gm, "Ogre");
    await expect(gm.page.locator(".detail")).toContainText("Keep the sword hidden");
    await expect(gm.page.locator(".detail")).toContainText("monster, in Arena");
  });

  test("puts a status on a character, which its player sees, and takes it off", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await choose(gm, "Red");
    // Stone Skin is no condition, so it is folded: found by its name
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await gm.page.getByRole("button", { name: "Start Stone Skin" }).click();
    // Until it is ended, as nothing is given for how long
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Stone Skin (holds LIF 50)");

    await player.page.getByRole("button", { name: "Sheet" }).click();
    await expect(player.page.locator(".status-line")).toContainText("Stone Skin");
    await expect(player.page.locator(".view-panel:not(.log)").filter({ hasText: "Stone Skin" })).toContainText("(underneath");

    await gm.page.getByRole("button", { name: "End Stone Skin" }).click();
    await expect(gm.page.locator(".detail .status-line")).toHaveCount(0);
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await expect(gm.page.getByRole("button", { name: "Start Stone Skin" })).toBeVisible();
  });

  test("a creature immune to a status says so, and the GM can start it anyway", async () => {
    await atTable();
    await choose(gm, "Ogre");
    // The helpers answer the page's question; this reads what it asked.
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await gm.page.getByRole("button", { name: "Start Stone Skin" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Stone Skin");
    const [question] = await asked(gm.page);
    expect(question.text).toContain("Ogre is immune to Stone Skin.");
    expect([question.yes, question.no]).toEqual(["Start it anyway", "Do not start"]);
  });

  test("a player keeps up a stance, sees it on the sheet, and the GM can end it", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: /^Guard$/ }).click();
    // The engine offers a way to stop it, with no cost.
    await expect(player.page.getByRole("button", { name: /Stop Focus: Guarded/ })).toBeVisible();
    await player.page.getByRole("button", { name: "Sheet" }).click();
    const line = player.page.locator(".status-line").filter({ hasText: "Guarded" });
    await expect(line).toHaveAttribute("title", "Watching for the next blow.");
    await expect(player.page.locator(".sustaining")).toContainText("Focus: Guarded");

    await choose(gm, "Red");
    await expect(gm.page.locator(".detail .sustaining")).toContainText("Focus: Guarded");
    await gm.page.locator(".detail .sustaining").getByRole("button", { name: "End" }).click();
    await expect(gm.page.locator(".detail .sustaining")).toHaveCount(0);
    // The player's open sheet follows the notice, as do their actions.
    await expect(player.page.locator(".sustaining")).toHaveCount(0);
    await expect(player.page.locator(".status-line").filter({ hasText: "Guarded" })).toHaveCount(0);
    await expect(player.page.getByRole("button", { name: /Stop Focus: Guarded/ })).toHaveCount(0);
  });

  test("a player ends what they keep up from their sheet", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: /^Guard$/ }).click();
    await player.page.getByRole("button", { name: "Sheet" }).click();
    await player.page.locator(".sustaining").getByRole("button", { name: "End" }).click();
    await expect(player.page.locator(".sustaining")).toHaveCount(0);
    await expect(player.page.locator(".status-line").filter({ hasText: "Guarded" })).toHaveCount(0);
  });

  test("the chosen entity shows its sheet, with its values folded", async () => {
    await atTable();
    await choose(gm, "Ogre");
    const detail = gm.page.locator(".detail");
    // The brute's page, with a fighter's sheet inside it
    await expect(detail.locator(".sheet .sheet-group").first()).toContainText("Huge");
    // Its size in prose: each a paragraph, its label run in
    const prose = detail.locator(".sheet-group.layout-prose");
    const size = prose.locator(".sheet-row").first();
    await expect(size).toHaveCSS("display", "block");
    const after = (l) => l.evaluate((e) => getComputedStyle(e, "::after").content);
    expect(await after(size.locator(".sheet-label"))).toBe('". "');
    await expect(prose.locator(".sheet-text")).toContainText("It swings at whoever is nearest.");
    expect(await after(prose.locator(".sheet-text .sheet-label"))).toBe('". "');
    const inside = detail.locator(".sheet-embedded");
    await expect(inside).toContainText("Life");
    await expect(inside.locator(".sheet-row")).toContainText("5");
    // Its values are behind Edit values, and stay open once opened
    const fold = detail.locator("details.edit-values");
    await expect(fold).not.toHaveAttribute("open", "");
    await fold.locator("> summary").click();
    await expect(attribute("LIF").getByRole("button", { name: "Change" })).toBeVisible();
    // Each value is named as the game labels it, and by its own name where it does not
    // A list is shown in words, "none" when empty, never as JSON
    await expect(attribute("Tricks").locator("td").first()).toHaveText("none");
    await expect(attribute("LIF").locator("th")).toHaveText("Life");
    // Changing it is titled by that label, never by the key
    await attribute("LIF").getByRole("button", { name: "Change" }).click();
    await expect(gm.page.getByRole("dialog").getByRole("heading")).toHaveText("Ogre: Life");
    await gm.page.keyboard.press("Escape");
    // What the game labels is first, and what it does not, its own workings, is folded under it
    const other = detail.locator("details.other-values");
    await expect(other.locator("summary")).toContainText(/^Other values \(\d+\)$/);
    await expect(other).not.toHaveAttribute("open", "");
    await expect(detail.locator("details.edit-values > table tr").filter({ hasText: "KIN" })).toHaveCount(0);
    await expect(attribute("KIN")).toBeHidden();
    await other.locator("summary").click();
    await expect(attribute("KIN").locator("th")).toHaveText("KIN");
    await expect(attribute("KIN").getByRole("button", { name: "Change" })).toBeVisible();
    await choose(gm, "Red");
    await choose(gm, "Ogre");
    await expect(attribute("LIF").getByRole("button", { name: "Change" })).toBeVisible();
  });

  test("a list is edited as its items, each changed, added or taken out, and it is on the Timeline", async () => {
    const id = await atTable();
    await choose(gm, "Ogre");
    await expect(attribute("Spell slots").locator("td").first()).toHaveText("3, 2");
    await (await changeButton("Spell slots")).click();
    const dialog = gm.page.getByRole("dialog");
    // Its items, each in a box of its own, not its JSON
    await expect(dialog.getByLabel("Item 1", { exact: true })).toHaveValue("3");
    await expect(dialog.getByLabel("Item 2", { exact: true })).toHaveValue("2");
    await expect(dialog).not.toContainText("{");
    await dialog.getByLabel("Item 2", { exact: true }).fill("4");
    await dialog.getByRole("button", { name: "Add an item" }).click();
    await dialog.getByLabel("Item 3", { exact: true }).fill("1");
    await dialog.getByRole("button", { name: "Remove item 1" }).click();
    // The rest are named as they now stand
    await expect(dialog.getByLabel("Item 1", { exact: true })).toHaveValue("4");
    await expect(dialog.getByLabel("Item 2", { exact: true })).toHaveValue("1");
    await expect(dialog.getByLabel("Item 3", { exact: true })).toHaveCount(0);
    await dialog.getByLabel("Reason, for the Timeline").fill("A rest");
    await dialog.getByRole("button", { name: "Set" }).click();
    await expect(attribute("Spell slots").locator("td").first()).toHaveText("4, 1");
    const page = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const edited = page.body.entries.filter((e) => e.kind === "edited").at(-1);
    expect(edited.actor).toBe("GM");
    expect(edited.reason).toBe("A rest");
    // Emptied, it can be filled again, of a kind chosen
    await (await changeButton("Spell slots")).click();
    const again = gm.page.getByRole("dialog");
    await again.getByRole("button", { name: "Remove item 2" }).click();
    await again.getByRole("button", { name: "Remove item 1" }).click();
    await expect(again.getByLabel("Kind of a new item")).toBeVisible();
    await again.getByRole("button", { name: "Add an item" }).click();
    await expect(again.getByLabel("Item 1", { exact: true })).toHaveValue("0");
    await again.getByLabel("Item 1", { exact: true }).fill("7");
    await again.getByRole("button", { name: "Set" }).click();
    await expect(attribute("Spell slots").locator("td").first()).toHaveText("7");
  });

  test("changes an attribute, and it is on the Timeline with its reason", async () => {
    const id = await atTable();
    await choose(gm, "Ogre");
    await (await changeButton("LIF")).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.locator("form input").first().fill("9");
    await dialog.getByLabel("Reason, for the Timeline").fill("It ate well");
    await dialog.getByRole("button", { name: "Set" }).click();
    await expect(attribute("LIF")).toContainText("9");

    const page = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const edited = page.body.entries.find((e) => e.kind === "edited");
    expect(edited.actor).toBe("GM");
    expect(edited.reason).toBe("It ate well");
  });

  test("only a kind of value which fits is offered, and one which does not is refused, saying why", async () => {
    await atTable();
    await choose(gm, "Ogre");
    await (await changeButton("LIF")).click();
    const dialog = gm.page.getByRole("dialog");
    // LIF is a number, so text is not offered, and nor is nothing
    await expect(dialog.getByLabel("Kind").locator("option")).toHaveText(["Number"]);
    await dialog.locator("form input").first().fill("lots");
    await dialog.getByRole("button", { name: "Set" }).click();
    await expect(gm.page.locator(".said")).toContainText("number");
    await expect(attribute("LIF")).toContainText("5");
  });

  test("shows a definition by its name, and sets another", async () => {
    await atTable();
    await choose(gm, "Ogre");
    await expect(attribute("KIN")).toContainText("troll");
    await (await changeButton("KIN")).click();
    const dialog = gm.page.getByRole("dialog");
    await expect(dialog.getByLabel("Kind")).toHaveValue("Definition");
    await dialog.locator("form input").first().fill("goblin");
    await dialog.getByRole("button", { name: "Set" }).click();
    // Only a definition of a monster goes there, so this was taken as one.
    await expect(attribute("KIN")).toContainText("goblin");
  });

  test("what the GM is typing survives someone else acting", async () => {
    const id = await atTable();
    await choose(gm, "Ogre");
    await (await changeButton("LIF")).click();
    const typed = gm.page.getByRole("dialog").locator("form input").first();
    await typed.fill("12");

    await play(player, id, "Red");
    await player.page.getByRole("button", { name: /Jab/ }).click();
    // It says who asked and what for, not a round alone
    await expect(gm.page.locator(".waits")).toContainText(/requested by Red, for Jab/);

    await expect(typed).toHaveValue("12");
    await gm.page.getByRole("dialog").getByRole("button", { name: "Set" }).click();
    await expect(attribute("LIF")).toContainText("12");
  });

  test("an empty Log says what will be in it", async () => {
    await atTable();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Nothing yet. What happens at the table is written here.");
  });

  test("a player's action shows at once, and time waits for the GM", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab!");
    // and the player is told it where they acted, not only in the Log
    await expect(player.page.locator(".said")).toContainText("Red jab!");
    await gm.page.getByRole("button", { name: "Approve" }).click();
    await expect(gm.page.locator(".where")).toContainText("1 round");
    await expect(player.page.locator(".where")).toContainText("1 round");
  });

  test("the header says time in the game's words, the exact age in a tooltip, and the tick only in the GM's", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    // Duel declares a minute of 10 rounds and an hour of 60 minutes
    await api(gm, "POST", `/worlds/${id}/time`, { kind: "advance", amount: 130, confirm: true });
    await expect(gm.page.locator(".bar .where")).toContainText("13 minutes");
    await expect(player.page.locator(".bar .where")).toContainText("13 minutes");
    await expect(gm.page.locator(".bar .where")).not.toContainText("tick");
    await expect(player.page.locator(".bar .where")).not.toContainText("tick");
    await expect(gm.page.locator(".bar .where")).toHaveAttribute("title", /^Exactly 13 minutes have passed\. Tick \d+$/);
    // A player's tooltip has the exact age, and no tick
    await expect(player.page.locator(".bar .where")).toHaveAttribute("title", "Exactly 13 minutes have passed");
  });

  test("the GM's header does not say tick 0 before anything has happened", async () => {
    await atTable();
    // The tick is the GM's, said only once there is one to say
    const title = await gm.page.locator(".bar .where").getAttribute("title");
    expect(title ?? "").not.toMatch(/Tick 0\b/);
  });

  test("with time running while exploring, a player's round passes with no Approve", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await gmTab(gm, "Time");
    await gm.page.getByRole("button", { name: "Exploring: time waits for me" }).click();
    await expect(gm.page.getByRole("button", { name: "Exploring: time runs" })).toBeVisible();
    await player.page.getByRole("button", { name: /Jab/ }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Red jab!");
    await expect(player.page.locator(".where")).toContainText("1 round");
    await expect(gm.page.getByRole("button", { name: "Approve" })).toHaveCount(0);
  });

  test("Restart is set apart as a destructive button, and asks in the page's own dialog, saying what is lost", async () => {
    await atTable();
    const restart = await headerButton(gm, "Restart");
    await expect(restart).toHaveClass(/danger/);
    // Not among the everyday buttons: the last of the header's, or of More,
    // last in the header, where the header has no room for it in one row
    const more = gm.page.locator(".bar > .buttons > .bar-more");
    if (await more.isVisible()) {
      await expect(more.locator(".bar-more-card > :last-child")).toHaveText("Restart");
      await expect(gm.page.locator(".bar > .buttons > :last-child")).toBeHidden();
      await expect(gm.page.locator(".bar > .buttons > :nth-last-child(2)")).toHaveClass(/bar-more/);
    } else {
      await expect(gm.page.locator(".bar > .buttons > :last-child")).toHaveText("Restart");
    }
    const tick = await gm.page.locator(".bar .where").innerText();
    // The browser's own confirm is not used
    let confirmed = false;
    const noConfirm = (d) => {
      confirmed = true;
      d.dismiss();
    };
    gm.page.on("dialog", noConfirm);
    await restart.click();
    const dialog = gm.page.getByRole("dialog", { name: "Start again from the beginning?" });
    await expect(dialog).toContainText("This game will be lost");
    await dialog.getByRole("button", { name: "Keep playing" }).click();
    await expect(dialog).toBeHidden();
    await expect(gm.page.locator(".bar .where")).toHaveText(tick);
    await (await headerButton(gm, "Restart")).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start again" }).click();
    await expect(gm.page.locator(".said")).toContainText("The scenario started again.");
    gm.page.off("dialog", noConfirm);
    expect(confirmed).toBe(false);
  });

  test("starts the next chapter, reads what it does, and runs its start", async () => {
    const id = await atTable();
    await (await headerButton(gm, "Next chapter")).click();
    const dialog = gm.page.getByRole("dialog");
    // It starts on the world's own scenario, not the first in the list
    await expect(dialog.getByLabel("Scenario")).toHaveValue("duel_night");
    await dialog.getByLabel("Scenario").selectOption({ label: "Duel Dawn" });
    await expect(dialog).toContainText("Seats freed");
    await expect(dialog).toContainText("blue");
    // What is carried over is told by its name, as the rest of the page does
    await expect(dialog.getByText("Hidden Pit", { exact: true })).toBeVisible();
    await expect(dialog.getByText("pit", { exact: true })).toHaveCount(0);
    await dialog.getByRole("button", { name: "Start chapter" }).click();
    await expect(gm.page.locator(".said")).toContainText("Chapter 2 has started.");
    await expect(gm.page.locator(".waits")).toContainText("Chapter 2 has something to run");

    await gm.page.getByRole("button", { name: "Run it" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Dawn breaks.");
    await expect(gm.page.locator(".waits")).toContainText("2 rounds requested");
    await expect(gm.page.getByRole("button", { name: "Run it" })).toHaveCount(0);

    const summary = await api(gm, "GET", `/worlds/${id}`);
    expect(summary.body.chapter).toBe(2);
    expect(summary.body.scenario).toBe("duel_dawn");
  });

  test("acts for a character, recorded as the GM", async () => {
    const id = await atTable();
    await (await worldList(gm)).getByRole("button", { name: /^Blue/ }).click();
    await gm.page.locator(".detail > button", { hasText: "Jab" }).click();
    await gmTab(gm, "Log");
    await expect(gm.page.locator(".log")).toContainText("Blue jab!");
    const page = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    expect(page.body.entries.find((e) => e.kind === "action").actor).toBe("GM");
  });

  test("moves something, and removes something else", async () => {
    await atTable();
    await choose(gm, "Hidden Pit");
    await gm.page.locator(".detail").getByRole("button", { name: "Remove" }).click();
    await answered(gm.page, "Remove for good");
    await expect((await worldList(gm))).not.toContainText("Hidden Pit");

    await choose(gm, "Ogre");
    await gm.page.locator(".detail").getByRole("button", { name: "Move", exact: true }).click();
    // To offers where an ogre can go, the place, not a fighter, who holds
    // no creature
    const to = gm.page.getByRole("dialog").getByLabel("To");
    await expect(to.locator("option", { hasText: "Arena" })).toHaveCount(1);
    await expect(to.locator("option", { hasText: /^(Red|Blue)$/ })).toHaveCount(0);
    await to.selectOption({ label: "Arena" });
    await gm.page.getByRole("dialog").getByRole("button", { name: "Move" }).click();
    await expect(gm.page.locator(".detail")).toContainText("in Arena");
  });

  test("a played character cannot be removed", async () => {
    await atTable();
    await (await worldList(gm)).getByRole("button", { name: /^Red/ }).click();
    await expect(gm.page.locator(".detail h3").first()).toHaveText("Red");
    await expect(gm.page.locator(".detail").getByRole("button", { name: "Remove" })).toHaveCount(0);
  });

  test("the world list is the scene, and finds things by name", async () => {
    await atTable();
    const list = (await worldList(gm));
    await expect(list.locator(".world-places > .list-label").first()).toContainText("Arena");
    const search = list.getByRole("searchbox", { name: "Find in the world" });
    await search.fill("ogr");
    await expect(list.getByRole("button", { name: "Ogre", exact: true })).toBeVisible();
    await expect(list.getByRole("button", { name: /^Red/ })).toBeHidden();
    await search.fill("");
    await expect(list.getByRole("button", { name: /^Red/ })).toBeVisible();
  });

  test("a notice keeps the GM's place: the field being typed in, and the log read back", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await gmTab(gm, "Log");
    const log = gm.page.locator(".log");
    const lines = () => log.locator("p", { hasText: "Red brag." }).count();
    const brag = async (times) => {
      const before = await lines();
      for (let i = 0; i < times; i++) {
        await player.page.getByRole("button", { name: /Brag/ }).click();
        await expect(player.page.locator(".log")).toContainText("Red brag.");
      }
      await expect.poll(lines).toBe(before + times);
    };
    await brag(12);
    expect(await log.evaluate((n) => n.scrollHeight > n.clientHeight)).toBe(true);

    // Reading back, as the player acts
    await log.evaluate((n) => { n.scrollTop = 0; });
    await brag(1);
    expect(await log.evaluate((n) => n.scrollTop)).toBe(0);

    // At the newest line, the log follows what comes.
    await log.evaluate((n) => { n.scrollTop = n.scrollHeight; });
    await brag(1);
    expect(await log.evaluate((n) => n.scrollTop + n.clientHeight >= n.scrollHeight - 2)).toBe(true);

    // Finding something by name, in The world, as the player acts: the
    // GM's screen is drawn again, by the tick in its bar
    await gmTab(gm, "The world");
    const search = gm.page.getByRole("searchbox", { name: "Find in the world" });
    await search.click();
    await gm.page.keyboard.type("Bl");
    const tick = await gm.page.locator(".bar .where").getAttribute("title");
    await player.page.getByRole("button", { name: /Brag/ }).click();
    await ticked(gm, tick);
    await expect(search).toBeFocused();
    await expect(search).toHaveValue("Bl");
    await gm.page.keyboard.type("ue");
    await expect(search).toHaveValue("Blue");
  });

  test("what the page says is read out from one place, and a dialog is named by its title", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await gmTab(gm, "The world");
    await gm.page.getByRole("checkbox", { name: "Select Red" }).check();
    await gm.page.getByRole("button", { name: "Commands..." }).click();
    const dialog = gm.page.getByRole("dialog", { name: "Run a command" });
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "Run" }).click();
    // One region, outside what is drawn again, so a screen reader hears it.
    const said = player.page.locator("body > [role=status]");
    // What was done, in the Log's words, not the kind of change
    await expect(said).toHaveText(/^Meanwhile: Red is wounded\./);
    await expect(player.page.locator("#app [role=status].said")).toHaveCount(0);
  });

  test("Add to the world draws the card of the definition pointed at, as the character maker draws an option", async () => {
    // See An option drawn by its game's card in ENGINE.md: Duel's tricks have a `card`
    await atTable();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    const what = dialog.getByRole("group", { name: "What it is" });
    const peek = what.locator(".picker-peek");
    // Nothing is drawn until one is pointed at, and a kind has no card
    await expect(peek).toHaveCount(0);
    await what.getByRole("button", { name: "Monster", exact: true }).hover();
    await expect(peek).toHaveCount(0);
    // A definition of a type with a card is drawn by it
    await what.getByRole("button", { name: /^Riposte/ }).hover();
    await expect(peek.locator(".wz-card .sheet-form")).toHaveAttribute("data-place", "option");
    await expect(peek).toContainText("Timing");
    await expect(peek).toContainText("After a parry");
    await expect(peek).toContainText("A thrust back, as the blade is turned.");
    // Another, pointed at, replaces it
    await what.getByRole("button", { name: /^Feint/ }).focus();
    await expect(peek).toContainText("Any time");
    await expect(peek).not.toContainText("After a parry");
    // Chosen, the list closes and the card stays, to be read before Add
    await what.getByRole("button", { name: /^Riposte/ }).click();
    await expect(what.locator(".picker-body")).toBeHidden();
    await expect(peek).toContainText("After a parry");
  });

  test("a second of one name is numbered by the world, and the GM renames it", async () => {
    const id = await atTable();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Name", { exact: true }).fill("Ogre");
    await dialog.getByRole("group", { name: "What it is" }).getByRole("button", { name: "Monster", exact: true }).click();
    await dialog.getByLabel("Where").selectOption({ label: "Arena" });
    await dialog.getByRole("button", { name: "Add" }).click();
    const list = (await worldList(gm));
    await expect(list.getByRole("button", { name: "Ogre", exact: true })).toBeVisible();
    await expect(list.getByRole("button", { name: "Ogre 2", exact: true })).toBeVisible();
    const names = async () =>
      (await api(gm, "GET", `/worlds/${id}/entities`)).body.entities.map((e) => e.name).filter((n) => n.startsWith("Ogre"));
    expect(await names()).toEqual(["Ogre", "Ogre 2"]);

    // Renamed, it has the GM's name and no number, on the Timeline with
    // its reason
    await choose(gm, "Ogre 2");
    await gm.page.locator(".detail").getByRole("button", { name: "Rename" }).click();
    const rename = gm.page.getByRole("dialog");
    await rename.getByLabel("Name", { exact: true }).fill("Old Gnarl");
    await rename.getByLabel("Reason, for the Timeline").fill("The ogre's brother");
    await rename.getByRole("button", { name: "Rename" }).click();
    await expect(gm.page.locator(".detail h3").first()).toHaveText("Old Gnarl");
    const page = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const renamed = page.body.entries.find((e) => e.kind === "renamed");
    expect([renamed.before, renamed.after]).toEqual(["Ogre 2", "Old Gnarl"]);

    // Two the GM names alike are numbered by the page alone
    await gm.page.locator(".detail").getByRole("button", { name: "Rename" }).click();
    await rename.getByLabel("Name", { exact: true }).fill("Ogre");
    await rename.getByRole("button", { name: "Rename" }).click();
    await expect((await worldList(gm)).getByRole("button", { name: "Ogre 1", exact: true })).toBeVisible();
    await expect((await worldList(gm)).getByRole("button", { name: "Ogre 2", exact: true })).toBeVisible();
    expect(await names()).toEqual(["Ogre", "Ogre"]);
  });

  test("Name numbers is off, saying why, while nothing is numbered, and on once two things share a name", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    for (const who of [gm, player]) {
      const button = who.page.getByRole("button", { name: "Name numbers" });
      await expect(button).toBeDisabled();
      await expect(button).toHaveAttribute("title", /Nothing here is numbered/);
    }
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "create", name: "Ogre", entity_type: "monster", location: "arena" });
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "create", name: "Ogre", entity_type: "monster", location: "arena" });
    await expect(gm.page.getByRole("button", { name: "Name numbers" })).toBeEnabled();
  });

  test("the GM and each player can hide the numbers which tell things of one name apart", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await api(gm, "POST", `/worlds/${id}/edits`, { kind: "create", name: "Ogre", entity_type: "monster", location: "arena" });
    const list = (await worldList(gm));
    await expect(list.getByRole("button", { name: "Ogre 2", exact: true })).toBeVisible();

    const numbers = (who) => who.page.getByRole("button", { name: "Name numbers" });
    // Named for what it does, and on, as two Ogres are numbered
    await expect(numbers(gm)).toBeEnabled();
    await expect(numbers(gm)).toHaveAttribute("title", /Hide the numbers/);

    // The GM hides them: every name, the Log's lines too
    await expect(numbers(gm)).toHaveAttribute("aria-pressed", "true");
    await numbers(gm).click();
    await expect(numbers(gm)).toHaveAttribute("aria-pressed", "false");
    await expect(list.getByRole("button", { name: "Ogre", exact: true })).toHaveCount(2);
    await expect(gm.page.locator("body")).not.toContainText("Ogre 2");

    // A player's choice is their own
    const look = player.page.getByRole("dialog");
    await player.page.getByRole("button", { name: "Look" }).click();
    await expect(look).toContainText("Ogre 2 (Arena)");
    await player.page.keyboard.press("Escape");
    await numbers(player).click();
    await player.page.getByRole("button", { name: "Look" }).click();
    await expect(look.getByRole("button", { name: "Ogre (Arena)" })).toHaveCount(2);
    await expect(look).not.toContainText("Ogre 2");
    await player.page.keyboard.press("Escape");

    // Shown again, as they were
    await numbers(gm).click();
    await expect(list.getByRole("button", { name: "Ogre 2", exact: true })).toBeVisible();
    await numbers(player).click();
    await expect(numbers(player)).toHaveAttribute("aria-pressed", "true");
  });

  test("actions on two things the GM named alike are two buttons, not one", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    const made = await api(gm, "POST", `/worlds/${id}/edits`, { kind: "create", name: "Ogre", key: "ogre_too", entity_type: "monster", location: "arena" });
    expect(made.status, JSON.stringify(made.body)).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/edits`, { kind: "rename", entity: "ogre_too", name: "Ogre" })).status).toBe(200);
    const taunts = player.page.locator(".actions").getByRole("button", { name: /Taunt Ogre/ });
    await expect(taunts).toHaveCount(2);
    await expect(taunts.filter({ hasText: "×" })).toHaveCount(0);
  });

  test("the party panel shows each seated character", async () => {
    await atTable();
    await gmTab(gm, "Party");
    await gmTab(gm, "Party");
    const party = gm.page.getByRole("region", { name: "The party" });
    const cards = party.locator(".party-cards > li");
    await expect(cards).toHaveCount(2);
    // duel's fighters have a line and no card, so the card is the line
    await expect(cards.filter({ hasText: "Red" }).locator(".sheet-track")).toContainText("5 of 5");
    // Open sheet opens the character in Chosen, with its whole sheet
    await party.getByRole("button", { name: "Open Red's sheet" }).click();
    await expect(gm.page.getByRole("tab", { name: "Chosen" })).toHaveAttribute("aria-selected", "true");
    await expect(gm.page.locator(".detail h3").first()).toHaveText("Red");
    // The creatures beside the party are a region of their own
    await gmTab(gm, "Party");
    const beside = gm.page.getByRole("region", { name: "Also here" });
    await expect(beside.locator(".party-others > li").filter({ hasText: "Ogre" })).toHaveCount(1);
    await expect(party.locator(".party-others")).toHaveCount(0);
  });

  test("a status is found by name, and starts for as long as the GM says", async () => {
    await atTable();
    await choose(gm, "Red");
    // The game's conditions to hand, the rest folded under them
    const picker = gm.page.locator(".status-picker");
    await expect(picker.getByRole("button", { name: "Start Guarded" })).toBeVisible();
    const start = gm.page.getByRole("button", { name: "Start Stone Skin" });
    await expect(start).toBeHidden();
    await expect(picker.locator("details.picker-group > summary")).toHaveText("Other statuses (5)");
    // A search finds in the fold, and opens it
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await expect(start).toBeVisible();
    await expect(picker.locator(".picker-option:visible")).toHaveCount(1);
    await expect(picker.getByRole("status")).toHaveText(/^Statuses: 1 of 6$/);
    await start.click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("How long, in rounds").fill("3");
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Stone Skin, 3 rounds left");
  });

  test("a status may end with its target's turn, which a game with turns offers beside rounds", async () => {
    const id = await atTable();
    await choose(gm, "Red");
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await gm.page.getByRole("button", { name: "Start Stone Skin" }).click();
    const dialog = gm.page.getByRole("dialog");
    const until = dialog.getByLabel("Or until");
    await expect(until.locator("option")).toHaveText([
      "Not at a turn",
      "At the start of its next turn",
      "At the end of its turn",
      "At the end of its next turn",
    ]);
    await until.selectOption({ label: "At the end of its next turn" });
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Stone Skin");
    // The edit the page sent says when it ends
    const page = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const edited = page.body.entries.filter((e) => e.kind === "edited").map((e) => JSON.stringify(e));
    expect(edited.some((e) => e.includes("stone_skin") && e.includes("next_turn_end"))).toBe(true);
  });

  test("a status is from nobody, or from whoever the GM says", async () => {
    const id = await atTable();
    await choose(gm, "Red");
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await gm.page.getByRole("button", { name: "Start Stone Skin" }).click();
    const dialog = gm.page.getByRole("dialog");
    const from = dialog.getByLabel("From");
    // The party first, then the creatures beside Red
    await expect(from.locator("option").first()).toHaveText("Nobody");
    await expect(from.locator("option").nth(1)).toHaveText("Red");
    await expect(from.locator("option", { hasText: "Ogre" })).toHaveCount(1);
    await expect(from).toHaveValue("");
    await from.selectOption({ label: "Ogre" });
    const ogre = Number(await from.inputValue());
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Stone Skin");
    const page = await api(gm, "GET", `/worlds/${id}/timeline?limit=1000`);
    const started = page.body.entries.map((e) => JSON.stringify(e)).filter((e) => e.includes('"start_status"') && e.includes("stone_skin"));
    expect(started.some((e) => e.includes(`"source":${ogre}`))).toBe(true);
  });

  // The time left is said in the game's larger units, as the clock is, so a
  // status of 100 rounds is not "100 rounds" to a player, who has no use of
  // them (a Short Rest's end in a fifth edition game)
  test("a status's time left is said in the game's larger units", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await choose(gm, "Red");
    await gm.page.getByRole("searchbox", { name: "Find a status" }).fill("stone");
    await gm.page.getByRole("button", { name: "Start Stone Skin" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("How long, in rounds").fill("100");
    await dialog.getByRole("button", { name: "Start", exact: true }).click();
    await expect(gm.page.locator(".detail .status-line")).toContainText("Stone Skin, 10 minutes left");
    await player.page.getByRole("button", { name: "Sheet" }).click();
    await expect(player.page.locator(".status-line").filter({ hasText: "Stone Skin" })).toContainText("Stone Skin, 10 minutes left");
    await expect(player.page.locator(".status-line").filter({ hasText: "Stone Skin" })).not.toContainText("100 rounds");
  });

  test("a status being found stays found, with the search in focus, as the world changes", async () => {
    const id = await atTable();
    await play(player, id, "Red");
    await choose(gm, "Red");
    const search = gm.page.getByRole("searchbox", { name: "Find a status" });
    await search.fill("stone");
    const start = gm.page.getByRole("button", { name: "Start Stone Skin" });
    await expect(start).toBeVisible();
    // The screen is drawn again, by the tick in its bar
    const tick = await gm.page.locator(".bar .where").getAttribute("title");
    await player.page.getByRole("button", { name: /Brag/ }).click();
    await ticked(gm, tick);
    await expect(search).toBeFocused();
    await expect(search).toHaveValue("stone");
    await expect(start).toBeVisible();
  });

  // The GM's screen assumes no game: Uugh! with a GM has no maps and no
  // turns, so no Map or Turns tab, the party first, and nothing of turns to
  // hand (see The GM's screen in tabs in docs/page/gm-screen.md)
  test("a game with no maps or turns has neither tab, and opens on the party", async () => {
    const id = await table(gm, "gm_bonk", [], "uugh");
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    const tabs = await gm.page.getByRole("tab").allInnerTexts();
    expect(tabs).not.toContain("Map");
    expect(tabs).not.toContain("Turns");
    expect(tabs).toEqual(expect.arrayContaining(["Party", "Chosen", "The world", "Log", "Time"]));
    await expect(gm.page.getByRole("tab", { name: "Party" })).toHaveAttribute("aria-selected", "true");
    await expect(gm.page.getByRole("region", { name: "The party" }).locator(".party-cards > li")).toHaveCount(2);
    await expect(gm.page.locator(".to-hand-turn")).toHaveCount(0);

    // Chosen from The world, it opens in Chosen, and is to hand on any other
    // tab, with what it can do
    await choose(gm, "Rabbit");
    await gmTab(gm, "Party");
    await expect(gm.page.locator(".to-hand-chosen")).toContainText("Rabbit");
    await expect(gm.page.locator(".to-hand-turn")).toHaveCount(0);
  });

  // A creature with a full pack does not push the map off the screen: the
  // same choice is one button, with how many, and an action with many
  // options one button which opens them over the map (see The GM's screen
  // in tabs in docs/page/gm-screen.md)
  test("the same choice is one button, and an action's many options one which opens them", async () => {
    await atTable();
    await choose(gm, "Red");
    const shown = await gm.page.evaluate(async () => {
      const { actButtons, sharedLabel } = await import("./statuses.js");
      const { nodes } = await import("./vdom.js");
      const option = (action, label, thing, same) => ({
        action,
        inputs: { thing: { kind: "entity", value: thing } },
        label,
        unavailable: null,
        ...(same === undefined ? {} : { same_as: same }),
      });
      const options = [
        { action: "jab", inputs: {}, label: "Jab", unavailable: null },
        option("wield", "Wield Javelin", 10),
        option("wield", "Wield Javelin", 11, 1),
        option("wield", "Wield Javelin", 12, 1),
        option("wield", "Wield Spear", 13),
        option("wield", "Wield Flail", 14),
        option("stash", "Put Javelin in the party's treasure", 10),
        option("stash", "Put Spear in the party's treasure", 13),
      ];
      const box = document.createElement("div");
      box.append(...nodes(...actButtons(charming.session.table.detail, options)));
      document.body.append(box);
      const words = [...box.children].map((n) => (n.tagName === "DETAILS" ? n.querySelector("summary").textContent : n.textContent));
      const inside = [...box.querySelectorAll(".act-group-list button")].map((b) => b.textContent);
      box.remove();
      const { countedLabel } = await import("./statuses.js");
      return { words, inside, counts: [countedLabel("Lunge at …", 3), countedLabel("Move (30 feet left)", 10), countedLabel("Fire Bolt at … (+5)", 4)], put: sharedLabel(["Put Javelin in the party's treasure", "Put Spear in the party's treasure", "Put Flail in the party's treasure"]), turn: sharedLabel(["Search (a Turn)", "Force something (a Turn)", "Examine a trap (a Turn)"], "major_action") };
    });
    expect(shown.words).toEqual(["Jab", "Wield …, 3 options", "Put Javelin in the party's treasure", "Put Spear in the party's treasure"]);
    expect(shown.inside).toEqual(["Wield Javelin ×3", "Wield Spear", "Wield Flail"]);
    // A count after a bracket is said in words, not a bare number
    expect(shown.counts).toEqual(["Lunge at …, 3 options", "Move (30 feet left), 10 options", "Fire Bolt at … (+5), 4 options"]);
    expect(shown.put).toBe("Put … in the party's treasure");
    // Labels which share only their end do not lose the verb: the action's name leads
    expect(shown.turn).toBe("Major action (a Turn)");
  });

  // A button which relabels itself as an attack is spent ("(+5, 2 attacks
  // left)") is never narrower than it has been, so what is beside it does
  // not move back and forth (a play-test missed its click)
  test("a group's button keeps the width it has had as its words change", async () => {
    await atTable();
    await choose(gm, "Red");
    const widths = await gm.page.evaluate(async () => {
      const { actButtons } = await import("./statuses.js");
      const { Fragment, h, render } = await import("./vdom.js");
      const flame = (suffix) => ["Ann", "Bo", "Cy"].map((who, i) => ({
        action: "flame",
        inputs: { thing: { kind: "entity", value: 10 + i } },
        label: `Radiant Flame ${who} (+5${suffix})`,
        unavailable: null,
      }));
      const width = (suffix) => {
        // Drawn as the page draws it, so the button's own ref runs
        const box = document.createElement("div");
        document.body.append(box);
        render(h(Fragment, null, ...actButtons(charming.session.table.detail, flame(suffix))), box);
        const wide = box.querySelector("summary").getBoundingClientRect().width;
        render(null, box);
        box.remove();
        return wide;
      };
      const long = width(", 2 attacks left");
      const short = width("");
      return { long, short };
    });
    expect(widths.short).toBeGreaterThanOrEqual(widths.long - 1);
  });

  // A creature's actions to hand are the same choices found in the whole
  // list, `same_as` being a place in it, and then the ones it can take
  test("the chosen one's actions to hand are drawn when some are used up before a repeated one", async () => {
    await atTable();
    await choose(gm, "Red");
    await gmTab(gm, "Log");
    await gm.page.evaluate(() => {
      const { session, render } = window.charming;
      const jab = { action: "jab", inputs: {}, label: "Jab", unavailable: null };
      session.table.detail.actions = [
        { action: "spent", inputs: {}, label: "Spent", unavailable: "Actions: needs 1, has 0" },
        jab,
        { ...jab, same_as: 1 },
      ];
      render();
    });
    await expect(gm.page.locator("#draw-error")).toHaveCount(0);
    await expect(gm.page.locator(".to-hand-acts").getByRole("button")).toHaveText(["Jab ×2"]);
  });

  test("the first window is tabs, and a window of some reads only theirs", async () => {
    await atTable();
    // Each panel a tab, in the order a GM needs them; duel_night has no map
    expect(await gm.page.getByRole("tab").allInnerTexts()).toEqual(["Turns", "Party", "Chosen", "The world", "Log", "Time", "Dice", "Pictures and sounds"]);
    const panels = async () =>
      gm.page.locator(".table-column").evaluateAll((columns) =>
        columns.map((c) => [...c.querySelectorAll(":scope > .table-panel")].map((p) => p.dataset.panel)));

    // A window of the turns and the log alone, as one opened for them is.
    await gm.page.evaluate(async () => {
      const { refresh } = await import("./actions.js");
      const { session } = charming;
      session.window = true;
      session.columns = [["turns", "log"]];
      session.panels = ["turns", "log"];
      await refresh();
    });
    expect(await panels()).toEqual([["turns", "log"]]);
    await expect(gm.page.locator("main.table")).toHaveClass(/columns-1/);
    await expect(gm.page.getByRole("region", { name: "Event Log" })).toBeVisible();
    // What only other panels show is not read.
    const read = await gm.page.evaluate(() => ({
      lines: charming.session.table.lineForms.size,
      cards: charming.session.table.cards.size,
      commands: charming.session.table.commands.length,
      map: charming.session.map,
    }));
    expect(read).toEqual({ lines: 0, cards: 0, commands: 0, map: null });
    await gm.page.getByRole("button", { name: "Start encounter" }).click();
    await gm.page.getByRole("dialog").getByRole("button", { name: "Start" }).click();
    await expect(gm.page.locator(".turns-panel ol.order > li")).toHaveCount(3);
  });

  // An address of a window pasted into a tab with a world open opens it
  // without a reload by hand, and Turns alone has the whole window
  test("a window's address typed into a tab opens it, and Turns alone fills its window", async () => {
    const id = await atTable();
    await gm.page.evaluate((world) => {
      location.hash = `#world/${world}/window/turns`;
    }, id);
    await expect(gm.page.locator(".gm-tabs")).toHaveCount(0);
    const panel = gm.page.locator(".turns-panel");
    await expect(panel).toBeVisible();
    const style = await panel.evaluate((n) => ({ max: getComputedStyle(n).maxHeight, position: getComputedStyle(n).position }));
    expect(style).toEqual({ max: "none", position: "static" });
    // Beside another panel it is still pinned, and cut short, in its column
    await gm.page.evaluate(async () => {
      const { refresh } = await import("./actions.js");
      const { session } = charming;
      session.columns = [["turns", "log"]];
      session.panels = ["turns", "log"];
      await refresh();
    });
    const pinned = await gm.page.locator(".turns-panel").evaluate((n) => getComputedStyle(n).position);
    expect(pinned).toBe("sticky");
  });

  test("adds something to the world", async () => {
    await atTable();
    await gmTab(gm, "The world");
    await gm.page.getByRole("button", { name: "Add to the world" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Name", { exact: true }).fill("Old Gnarl");
    await dialog.getByRole("group", { name: "What it is" }).getByRole("button", { name: "Monster", exact: true }).click();
    await dialog.getByLabel("Where").selectOption({ label: "Arena" });
    await dialog.getByRole("button", { name: "Add" }).click();
    await expect((await worldList(gm))).toContainText("Old Gnarl");
    await choose(gm, "Old Gnarl");
    await expect(gm.page.locator(".detail")).toContainText("Huge");
  });

  test("opens the views which fit, including its own", async () => {
    await atTable();
    await choose(gm, "Ogre");
    const views = gm.page.locator(".detail .buttons").last();
    await views.getByRole("button", { name: "GM's plans" }).click();
    await expect(gm.page.getByRole("dialog")).toContainText("The ogre has 5 Life");
    await gm.page.getByRole("button", { name: "Close" }).click();
  });
});
