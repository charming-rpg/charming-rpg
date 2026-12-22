// A design played for real (see Endings in the workshop and Test worlds and
// publishing in docs/page/gm-screen.md): an ending which an automatic GM can reach, made
// from forms; the Endings tab saying where one is not reached; Publish
// telling a design's warnings; and Add a trigger ending the scenario.
const { expect, test } = require("@playwright/test");
const { answerWith, api, firstScreen, signedIn } = require("./helpers");

test.describe("a design played for real", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** A copy of Duel Traps, its GM automatic or not, as a design. */
  async function made(gmMode) {
    const name = `Real ${Date.now().toString(36)}`;
    const created = await api(gm, "POST", "/designs", { name, system: "duel", from: "duel_traps" });
    expect(created.status).toBe(201);
    const id = created.body.id;
    const got = (await api(gm, "GET", `/designs/${id}`)).body;
    const text = got.files["scenario.charmrpg"].replace('gm                 = "manual"', `gm                 = "${gmMode}"`);
    const put = await api(gm, "PUT", `/designs/${id}/files/scenario.charmrpg`, { text, revision: got.revision });
    expect(put.status).toBe(200);
    return { id, name };
  }

  const removed = async ({ id }) => {
    for (const w of (await api(gm, "GET", `/designs/${id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  };

  const open = async ({ id }, tab) => {
    await firstScreen(gm);
    await gm.page.goto(`/#design/${encodeURIComponent(id)}/${tab}`);
    await gm.page.reload();
  };

  const fileOf = async ({ id }, path) => (await api(gm, "GET", `/designs/${id}`)).body.files[path];

  /** The ending made in the Endings tab, by its form. */
  async function makeEnding(label) {
    const { page } = gm;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "New ending" }).click();
    await form.getByLabel("Name", { exact: true }).fill(label);
    await form.getByLabel("Read aloud").fill("They climb out of the pit.");
    await form.getByRole("button", { name: "Done", exact: true }).click();
    await expect(list.getByRole("button", { name: `Open ${label}` })).toBeVisible();
    return { list, form };
  }

  test("with an automatic GM an ending nothing reaches is warned of, a trigger made from the warning ends the scenario, and playing it does", async () => {
    const design = await made("auto");
    await open(design, "endings");
    const { page } = gm;
    const { list, form } = await makeEnding("Out of the pit");
    await list.getByRole("button", { name: "Open Out of the pit" }).click();
    // Said in the GM's words, with the way to make the trigger
    const warned = form.locator(".ending-unreached");
    await expect(warned).toContainText("Nothing ends the scenario with this ending");
    await expect(warned).toContainText("the GM here is automatic");
    await expect(list).toContainText("Nothing ends the scenario with it");
    // A card, as the page's other warnings are, which holds its button, at
    // both sizes of screen a GM works on
    for (const [width, height] of [[1366, 768], [1920, 1080]]) {
      await page.setViewportSize({ width, height });
      const card = await warned.evaluate((el) => {
        const style = getComputedStyle(el);
        const at = el.getBoundingClientRect();
        const button = el.querySelector("button").getBoundingClientRect();
        return {
          border: style.borderTopWidth,
          shaded: style.backgroundColor !== "rgba(0, 0, 0, 0)",
          holds: button.top >= at.top && button.bottom <= at.bottom && button.left >= at.left && button.right <= at.right,
          shown: at.right <= window.innerWidth && at.bottom <= window.innerHeight,
        };
      });
      expect(card, `${width}x${height}`).toEqual({ border: "1px", shaded: true, holds: true, shown: true });
    }
    await page.setViewportSize({ width: 1366, height: 768 });

    // The way leads to Add a trigger, with End the scenario chosen
    await warned.getByRole("button", { name: "Make the trigger" }).click();
    await expect(page.locator(".map-ground")).toBeVisible();
    await page.waitForTimeout(800);
    const ground = await page.locator(".map-ground").boundingBox();
    // The cell (3, 1) of the pit, 12 across and 8 down
    await page.mouse.click(ground.x + ground.width * (3.5 / 12), ground.y + ground.height * (1.5 / 8), { button: "right" });
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Add a trigger" })).toBeVisible();
    await expect(dialog.getByRole("radio", { name: "End the scenario with" })).toBeChecked();
    await expect(dialog.getByLabel("Ending")).toHaveValue("out_of_the_pit");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
    // The pit has its own tripwire, and now this
    await expect(page.locator(".map-trigger-pin")).toHaveCount(2);
    // And the trigger's list says what it does
    await expect(page.locator(".map-trigger-does").last()).toContainText("Ends the scenario: Out of the pit");

    // Back to the design, taking the trigger
    answerWith(page, "yes");
    await page.getByRole("button", { name: "Back to the design" }).click();
    await expect(page.getByRole("button", { name: "Endings", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect.poll(() => fileOf(design, "scenario.charmrpg")).toContain("ending = ending.out_of_the_pit");
    const text = await fileOf(design, "scenario.charmrpg");
    expect(text).toContain('effect "end_scenario" {');
    // Nothing is left to warn of
    await page.getByRole("region", { name: "Endings", exact: true }).getByRole("button", { name: "Open Out of the pit" }).click();
    await expect(page.locator(".ending-unreached")).toHaveCount(0);
    await expect(page.getByRole("region", { name: "Endings", exact: true })).not.toContainText("Nothing ends the scenario with it");

    // Played: Red walks onto the cell, and the scenario ends with the ending
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(/-test-\d+$/);
    const world = (await api(gm, "GET", `/designs/${design.id}`)).body.worlds.at(-1).world;
    const walk = await api(
      gm,
      "POST",
      `/worlds/${world}/actions`,
      { action: "walk", inputs: { route: { kind: "path", points: [{ x: "2", y: "1" }, { x: "3", y: "1" }] } } },
      { "Charming-Character": "red" },
    );
    expect(walk.body.kind, JSON.stringify(walk.body)).toBe("accepted");
    await expect(page.locator(".waits")).toContainText("The scenario has ended: Out of the pit.");
    await removed(design);
  });

  test("with a GM who is a person, an ending nothing reaches is not warned of", async () => {
    const design = await made("manual");
    await open(design, "endings");
    const { list, form } = await makeEnding("Out of the pit");
    await list.getByRole("button", { name: "Open Out of the pit" }).click();
    await expect(form.getByLabel("Name", { exact: true })).toHaveValue("Out of the pit");
    await expect(gm.page.locator(".ending-unreached")).toHaveCount(0);
    await expect(list).not.toContainText("Nothing ends the scenario with it");
    await removed(design);
  });

  test("Remove asks about a trigger which ends the scenario with the ending, found by its block and not by a comment", async () => {
    const design = await made("auto");
    const got = (await api(gm, "GET", `/designs/${design.id}`)).body;
    // The ending, and a comment which names it, but no rule
    const put = async (path, text) => {
      const now = (await api(gm, "GET", `/designs/${design.id}`)).body;
      const done = await api(gm, "PUT", `/designs/${design.id}/files/${path}`, { text, revision: now.revision });
      expect(done.status).toBe(200);
    };
    await put("endings.charmrpg", 'ending "out" {\n  label = "Out of the pit"\n}\n\n# effect "end_scenario" { ending = ending.out }\n');
    expect(got.files["scenario.charmrpg"]).toContain('map "pit"');
    await open(design, "endings");
    const { page } = gm;
    const list = page.getByRole("region", { name: "Endings", exact: true });
    const form = page.getByRole("region", { name: "Ending", exact: true });
    await list.getByRole("button", { name: "Open Out of the pit" }).click();
    await expect(form.getByRole("button", { name: "Make the trigger" })).toBeVisible();
    // A trigger on the pit's far corner, written in the map's block
    const scenario = await fileOf(design, "scenario.charmrpg");
    await put("scenario.charmrpg", scenario.replace('  region "corner" {', '  trigger "exit" {\n    where = region.corner\n    on    = "enter"\n\n    effect "end_scenario" {\n      ending = ending.out\n    }\n  }\n\n  region "corner" {'));
    await page.reload();
    await list.getByRole("button", { name: "Open Out of the pit" }).click();
    await expect(page.locator(".ending-unreached")).toHaveCount(0);
    const asks = [];
    await page.exposeFunction("sawAsk", (q) => asks.push(q)).catch(() => {});
    answerWith(page, "no");
    await form.getByRole("button", { name: "Remove", exact: true }).click();
    await expect.poll(() => page.evaluate(() => window.__asked.at(-1)?.text ?? "")).toContain("A rule ends the scenario with Out of the pit, in scenario.charmrpg");
    await expect(list).toContainText("Out of the pit");
    await removed(design);
  });

  test("Publish tells the design's warnings, Cancel publishes nothing, and Publish anyway does", async () => {
    // An automatic GM and an ending which nothing reaches: one warning
    const design = await made("auto");
    const now = (await api(gm, "GET", `/designs/${design.id}`)).body;
    const done = await api(gm, "PUT", `/designs/${design.id}/files/endings.charmrpg`, { text: 'ending "out" {\n  label = "Out of the pit"\n}\n', revision: now.revision });
    expect(done.status).toBe(200);
    await open(design, "files");
    const { page } = gm;
    await page.getByRole("button", { name: "Publish", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("heading", { name: "Publish with warnings?" })).toBeVisible();
    await expect(dialog).toContainText("1 warning");
    await expect(dialog).toContainText("Out of the pit is never reached");
    // Each leads to its place
    await expect(dialog.getByRole("button", { name: /endings\.charmrpg/ })).toBeVisible();
    await dialog.getByRole("button", { name: "Cancel" }).click();
    await expect(dialog).toBeHidden();
    expect((await api(gm, "GET", `/designs/${design.id}`)).body.published).toBeFalsy();
    await expect(page.getByRole("button", { name: "Publish", exact: true })).toBeVisible();

    await page.getByRole("button", { name: "Publish", exact: true }).click();
    await dialog.getByRole("button", { name: "Publish anyway" }).click();
    await expect(page.getByRole("button", { name: "Publish again" })).toBeVisible();
    expect((await api(gm, "GET", `/designs/${design.id}`)).body.published).toBeTruthy();

    // Going to a warning's place leaves the question
    await page.getByRole("button", { name: "Publish again" }).click();
    await dialog.getByRole("button", { name: /endings\.charmrpg/ }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole("button", { name: "Open endings.charmrpg" })).toHaveAttribute("aria-current", "true");
    expect((await api(gm, "DELETE", `/designs/${design.id}/publish`)).status).toBe(200);
    await removed(design);
  });

  test("a design with no warning is published at once", async () => {
    const design = await made("manual");
    await open(design, "files");
    const { page } = gm;
    await page.getByRole("button", { name: "Publish", exact: true }).click();
    await expect(page.getByRole("button", { name: "Publish again" })).toBeVisible();
    await expect(page.getByRole("dialog")).toBeHidden();
    expect((await api(gm, "DELETE", `/designs/${design.id}/publish`)).status).toBe(200);
    await removed(design);
  });
});
