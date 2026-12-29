// @ts-check
// What gives a status of the design's own, and how to give it, under its
// form (see What gives a status in PAGE.md): nothing at first, then an
// item and a rule, each opened from there, and neither once taken away.

const { expect, test } = require("@playwright/test");
const { api, asForm, firstScreen, getAs, showText, signedIn } = require("./helpers");

test.describe("what gives a status", () => {
  let gm;
  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });
  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });
  test.afterAll(async () => {
    await gm?.context.close();
  });

  const shot = async (page, name) => {
    if (process.env.CHARMING_WEB_RESULTS) {
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/${name}.png` });
    }
  };

  /** A new design on `system`, with a status "Marsh-sick" just made in the
   * Editor, on `on`. */
  async function withStatus(system, on) {
    await firstScreen(gm);
    const page = gm.page;
    await page.setViewportSize({ width: 1366, height: 768 });
    const name = `Marsh ${system} ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: system });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Statuses" }).click();
    await page.getByRole("button", { name: "New status" }).click();
    await page.getByLabel("Name of the new status").fill("Marsh-sick");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    const form = page.getByRole("region", { name: "Form" });
    await expect(form.getByRole("heading", { name: "Marsh-sick" })).toBeVisible();
    await asForm(form);
    if (on) {
      await form.getByLabel("On", { exact: true }).selectOption(on);
      await form.getByRole("button", { name: "Save", exact: true }).click();
      await expect(page.locator(".kept")).toContainText("Saved");
    }
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    return { page, form, id: made.id, given: form.getByRole("region", { name: "What gives it" }) };
  }

  /** A file of the design changed in the Files tab, as a GM types it. */
  async function write(page, id, file, text) {
    const design = (await api(gm, "GET", `/designs/${id}`)).body;
    expect((await api(gm, "PUT", `/designs/${id}/files/${file}`, { text, revision: design.revision })).status).toBe(200);
    await page.reload();
    await page.getByRole("button", { name: "Editor" }).click();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Statuses" }).click();
    await page.getByRole("button", { name: "Edit Marsh-sick (marsh_sick)" }).click();
  }

  test("says nothing does yet, how to, and then each which does, to open", async () => {
    test.setTimeout(90_000);
    const { page, form, id, given } = await withStatus("Duel", "fighter");
    await expect(given).toContainText("Nothing in the design gives it yet.");
    await expect(given).toContainText("In play, you can start it yourself: on the GM's screen, choose a fighter");
    await expect(given.getByRole("link", { name: "Help on statuses" })).toHaveAttribute("href", "help/language#statuses");
    await given.scrollIntoViewIfNeeded();
    await shot(page, "status-given-nothing");
    // The guide it names has that heading
    const guide = await getAs(page, new URL("help/language", page.url()).href);
    expect(await guide.text()).toContain('id="statuses"');

    // Under the blocks too, which a status is first shown in
    const shownAs = form.getByRole("group", { name: "Show Marsh-sick as" });
    await shownAs.getByRole("button", { name: "Blocks" }).click();
    await expect(given).toContainText("Nothing in the design gives it yet.");

    // By an item's What it gives: a new charm of the design's
    await given.getByRole("button", { name: "Charm", exact: true }).click();
    await page.getByRole("button", { name: "New charm" }).click();
    await page.getByLabel("Name of the new charm").fill("Bog charm");
    await page.getByRole("button", { name: "Make it", exact: true }).click();
    await expect(form.getByRole("heading", { name: "Bog charm" })).toBeVisible();
    await asForm(form);
    const gives = form.locator("fieldset.gives");
    await gives.getByRole("button", { name: "Add what it gives" }).click();
    await gives.getByRole("searchbox", { name: "Find what it gives" }).fill("marsh");
    await gives.getByRole("button", { name: "Marsh-sick marsh_sick", exact: true }).click();
    await gives.getByRole("button", { name: "Add it" }).click();
    await expect(page.locator(".kept")).toContainText("Saved");
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Statuses" }).click();
    await page.getByRole("button", { name: "Edit Marsh-sick (marsh_sick)" }).click();
    await expect(given.getByRole("listitem").filter({ hasText: "by what it gives" })).toHaveText("Bog charm by what it gives");
    await given.getByRole("button", { name: "Open Bog charm" }).click();
    await expect(form.getByRole("heading", { name: "Bog charm" })).toBeVisible();

    // And by a rule written in the blocks, and another status's own, while
    // one which only asks of it is no giver
    await write(page, id, "things.charmrpg", [
      'rule "bog_air" {',
      "  applies_to = fighter",
      "  on         = event.round_passes",
      "  when       = !has_status(self, status.marsh_sick)",
      '  effect "status" {',
      "    status = marsh_sick",
      "    target = self",
      "  }",
      "}",
      "",
      'rule "bog_tick" {',
      "  applies_to = fighter",
      "  on         = event.round_passes",
      "  when       = has_status(self, status.marsh_sick)",
      '  effect "end_status" {',
      "    status = marsh_sick",
      "    target = self",
      "  }",
      "}",
      "",
    ].join("\n"));
    await expect(given.locator(".status-givers li")).toHaveText(["Bog charm by what it gives", "bog_air rule, in things.charmrpg"]);
    await expect(given).not.toContainText("Also named");
    await given.scrollIntoViewIfNeeded();
    await shot(page, "status-given-two");

    // To the charm and back, then the rule taken away in the Files tab: the
    // status's form, as it was left, no longer names it
    await given.getByRole("button", { name: "Open Bog charm" }).click();
    await expect(form.getByRole("heading", { name: "Bog charm" })).toBeVisible();
    await page.getByRole("navigation", { name: "Kinds" }).getByRole("button", { name: "Statuses" }).click();
    await page.getByRole("button", { name: "Edit Marsh-sick (marsh_sick)" }).click();
    await given.getByRole("button", { name: "Open bog_air" }).click();
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("bog_air");
    await page.getByRole("button", { name: "Open things.charmrpg" }).click();
    await showText(page);
    await page.getByLabel("Text of things.charmrpg").fill("# Nothing now\n");
    await expect(page.locator(".kept")).toContainText("Saved");
    await page.locator(".ws-tabs").getByRole("button", { name: "Editor", exact: true }).click();
    await expect(given.locator(".status-givers li")).toHaveText(["Bog charm by what it gives"]);
    await write(page, id, "gives.charmrpg", "# Nothing now\n");
    await expect(given).toContainText("Nothing in the design gives it yet.");
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  });

  test("names a map's trigger and a zone which give it, and apart, what only passes it on", async () => {
    const { page, id, given } = await withStatus("Duel", "fighter");
    await write(page, id, "herbs.csv", "id,name,STATUS\nbogwort,Bogwort,marsh_sick\nmint,Mint,\n");
    await write(page, id, "things.charmrpg", [
      'map "bog" {',
      '  trigger "reeds" {',
      '    label = "The reeds"',
      '    on    = "enter"',
      '    effect "status" {',
      "      status = marsh_sick",
      "      target = trigger.entity",
      "    }",
      "  }",
      "}",
      "",
      'status "bog_cloud" {',
      '  label      = "Bog cloud"',
      "  applies_to = fighter",
      "  zone {",
      "    area   = circle(self, 5)",
      "    status = marsh_sick",
      "  }",
      "}",
      "",
      'rule "bog_wind" {',
      "  applies_to = fighter",
      "  on         = event.round_passes",
      '  effect "call" {',
      "    procedure = spread",
      "    args {",
      "      what = status.marsh_sick",
      "    }",
      "  }",
      "}",
      "",
    ].join("\n"));
    const lists = given.locator(".status-givers");
    await expect(lists.first().locator("li")).toHaveText(["The reeds trigger, in things.charmrpg", "Bog cloud status, in things.charmrpg"]);
    await expect(given).toContainText("Also named here, which may be how it is given:");
    await expect(lists.last().locator("li")).toHaveText(["bogwort a row in herbs.csv", "bog_wind rule, in things.charmrpg"]);
    await given.scrollIntoViewIfNeeded();
    await shot(page, "status-given-apart");
    await given.getByRole("button", { name: "Open The reeds" }).click();
    await expect(page.locator(".ws-pane-blocks .blk-found")).toContainText("reeds");
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  });

  test("on another game, names its own kind which gives, and opens the blocks", async () => {
    const { page, id, given } = await withStatus("Pocket");
    await expect(given).toContainText("Nothing in the design gives it yet.");
    await expect(given).toContainText("choose a traveller and find it under Statuses");
    await expect(given.getByRole("button", { name: "Trinket", exact: true })).toBeVisible();
    await given.scrollIntoViewIfNeeded();
    await shot(page, "status-given-pocket");
    await given.getByRole("button", { name: "Write it in the blocks" }).click();
    await expect(page.locator(".ws-tabs").getByRole("button", { name: "Files", exact: true })).toHaveAttribute("aria-pressed", "true");
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  });
});
