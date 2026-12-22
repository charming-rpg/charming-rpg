// Small things of the workshop and the first screen (see The workshop in
// PAGE.md): the encounter wizard kept from being thrown away, and laid out
// its How it starts apart; the Party's lines, the designs' search, what a
// copy carries, and the Editor's Kinds column.
const { expect, test } = require("@playwright/test");
const { answerWith, api, firstScreen, signedIn } = require("./helpers");

test.describe("the workshop, in small things", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  /** A design copied from a scenario of a game system, opened. */
  const design = async (system, from, label = "Small") => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `${label} ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: system });
    await workshop.getByLabel("Start from").selectOption({ label: `A copy of ${from}` });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  const removed = async (name) => {
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  test("a wizard with something in it is not thrown away unasked, and How it starts is laid out apart", async () => {
    const name = await design("Duel", "Duel Square");
    const page = gm.page;
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("First");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    const build = page.getByRole("region", { name: "Encounter", exact: true });
    const next = () => build.getByRole("button", { name: "Next", exact: true }).click();
    // An empty draft is let go without a question
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Empty");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    await expect(build.getByRole("heading", { name: "Empty" })).toBeVisible();
    await next();
    await next();
    await build.getByLabel("Find a creature", { exact: true }).fill("goblin");
    await build.getByRole("button", { name: "Add Goblin" }).click();
    await expect(build.locator(".en-creatures > li")).toHaveCount(1);

    // Another begun asks first, and keeps it if the GM says so
    await answerWith(page, "no");
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Second");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    await expect(page.locator("#ask-dialog")).toBeHidden();
    await expect(build.getByRole("heading", { name: "Empty" })).toBeVisible();
    await expect(build.locator(".en-creatures > li")).toHaveCount(1);

    // How it starts: each choice on a line of its own, with the radios full size
    await build.getByRole("button", { name: "Step 6: How it starts" }).click();
    const choices = build.locator(".en-choice");
    await expect(choices).toHaveCount(3);
    const boxes = await choices.evaluateAll((labels) => labels.map((l) => l.getBoundingClientRect().toJSON()));
    expect(boxes[1].top).toBeGreaterThanOrEqual(boxes[0].bottom);
    expect(boxes[2].top).toBeGreaterThanOrEqual(boxes[1].bottom);
    for (const radio of await build.getByRole("radio").all()) {
      const box = await radio.boundingBox();
      expect(box.width).toBeGreaterThanOrEqual(16);
    }
    await build.getByRole("radio", { name: "When someone enters an area" }).check();
    const field = build.locator(".en-choice-field").first();
    const enter = (await build.locator(".en-choice").nth(1).boundingBox());
    expect((await field.boundingBox()).y).toBeGreaterThanOrEqual(enter.y + enter.height);

    // Leaving for another tab keeps it, to come back to
    await page.getByRole("button", { name: "Files", exact: true }).click();
    await page.getByRole("button", { name: "Encounters", exact: true }).click();
    await expect(build.getByRole("heading", { name: "Empty" })).toBeVisible();
    await expect(build.getByRole("radio", { name: "When someone enters an area" })).toBeChecked();

    // Yes throws it away, and the new one opens
    await answerWith(page, "yes");
    await page.getByLabel("Name of a new encounter", { exact: true }).fill("Second");
    await page.getByRole("button", { name: "New encounter", exact: true }).click();
    await expect(build.getByRole("heading", { name: "Second" })).toBeVisible();
    await removed(name);
  });

  test("the Party's lines say what a character is, the designs are found in, and a copy says what it carries", async () => {
    const name = await design("Kinetic Campus", "Campus Dash", "Party");
    const page = gm.page;
    await page.getByRole("button", { name: "Party", exact: true }).click();
    const party = page.getByRole("region", { name: "Party" });
    await party.getByRole("button", { name: "Make a character" }).click();
    await expect(page.locator(".wz-bar h1")).toContainText(`For ${name}`);
    await page.getByLabel("Name").fill("Pat");
    const next = page.getByRole("button", { name: "Next", exact: true });
    await next.click();
    await page.locator(".wz-pick").filter({ hasText: "Theatre Kid" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next.click();
    await page.locator(".wz-pick").filter({ hasText: "Debate" }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await next.click();
    await page.getByRole("button", { name: "Put in the design" }).click();
    await expect(page.getByText("Pat is in the design.")).toBeVisible();
    // Who the sheet says it is, beside the name
    const pat = party.locator(".ws-party-member").filter({ hasText: "Pat" });
    await expect(pat.locator(".ws-party-who")).toContainText("Theatre Kid · Debate");

    // The designs, found in by name or game system once there are many
    await firstScreen(gm);
    const workshop = page.locator(".workshop-panel");
    const made = [];
    const before = (await api(gm, "GET", "/designs")).body.designs.length;
    for (let i = before; i < 7; i += 1) {
      const body = { name: `Found ${i} ${Date.now().toString(36)}`, system: "duel" };
      expect((await api(gm, "POST", "/designs", body)).status).toBe(201);
      made.push(body.name);
    }
    await firstScreen(gm);
    const find = workshop.getByLabel("Find a design", { exact: true });
    await expect(find).toBeVisible();
    await find.fill(name);
    await expect(workshop.locator(".designs > li")).toHaveCount(1);
    await expect(workshop.locator(".designs > li")).toContainText(name);
    await find.fill("kinetic");
    await expect(workshop.locator(".designs > li").first()).toContainText("Kinetic Campus");
    await find.fill("no design is called this");
    await expect(workshop.locator(".designs")).toContainText("No design matches");

    // A copy says what it carries
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Game system").first().selectOption({ label: "Kinetic Campus" });
    await expect(workshop.locator(".new-design-copy")).toHaveCount(0);
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Campus Dash" });
    await expect(workshop.locator(".new-design-copy")).toContainText("A copy brings all of Campus Dash's files");
    await expect(workshop.locator(".new-design-copy")).toContainText("maps, party, encounters, endings");

    for (const n of [name, ...made]) {
      await removed(n);
    }
  });

  test("the Editor's kinds each sit with their counts on a line", async () => {
    const name = await design("Duel", "Duel Night", "Kinds");
    const page = gm.page;
    await page.setViewportSize({ width: 1010, height: 900 });
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    // The kinds, not the groups' headings or What to make
    const kinds = page.locator(".ed-kinds-list .ed-kind-row");
    await expect(kinds.first()).toBeVisible();
    const rows = await kinds.evaluateAll((items) =>
      items.map((li) => {
        const button = li.querySelector("button:not(.ed-chevron)")?.getBoundingClientRect();
        const count = li.querySelector(".hint")?.getBoundingClientRect();
        return { text: li.textContent, button: button?.toJSON(), count: count?.toJSON() };
      }),
    );
    expect(rows.length).toBeGreaterThan(3);
    // Room for "1 yours, 21" beside a name, which never breaks in two
    expect((await page.locator(".ed-kinds").boundingBox()).width).toBeGreaterThanOrEqual(170);
    expect(await kinds.first().locator(".hint").evaluate((n) => getComputedStyle(n).whiteSpace)).toBe("nowrap");
    for (const row of rows) {
      // The count is beside the name, not under it
      expect(row.count.top, row.text).toBeLessThan(row.button.bottom);
      expect(row.button.width, row.text).toBeGreaterThan(40);
    }
    await removed(name);
  });

  test("Back from the workshop goes to the first screen, not past it, and a reload stays", async () => {
    const name = await design("Duel", "Duel Square", "Back");
    const page = gm.page;
    // The workshop is an entry of its own
    await expect(page).toHaveURL(/#design\//);
    await page.reload();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.goBack();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toHaveCount(0);
    await expect(page.locator(".workshop-panel")).toBeVisible();
    await expect(page).not.toHaveURL(/#design\//);
    await expect(page).not.toHaveURL(/\/(auth|dex)/);
    await removed(name);
  });
});
