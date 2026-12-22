// A scenario's graph, from the first screen (see The graph in MVP44.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, signedIn } = require("./helpers");

test.describe("a scenario's graph", () => {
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

  test("a GM asks what a block leads to, what can affect its rolls, and sees its states and findings", async () => {
    await firstScreen(gm);
    const page = gm.page;
    await opened(page, "A scenario's graph");
    const form = page.locator("form").filter({ hasText: "A scenario's graph" });
    await form.getByLabel("Scenario").selectOption({ label: "Morning Bonk · Uugh!" });
    await form.getByRole("button", { name: "Show its graph" }).click();
    await expect(page.getByRole("heading", { name: "Graph · Morning Bonk" })).toBeVisible();
    // Small enough to show whole at first
    await expect(page.locator(".graph-view .said")).toContainText(/\d+ blocks, \d+ wires\./);
    await expect(page.getByLabel("Question")).toHaveValue("whole");

    // What follows from Throw
    await page.getByLabel("Question").selectOption("around");
    await page.getByLabel("Block", { exact: true }).fill("action:throw");
    await page.getByLabel("Look").selectOption("down");
    await page.getByLabel("Steps").fill("2");
    await page.getByRole("button", { name: "Show", exact: true }).click();
    const throwNode = page.locator('.graph-node[data-id="action:throw"]');
    await expect(throwNode).toBeVisible();
    await expect(page.locator('.graph-node[data-id="procedure:bonk"]')).toBeVisible();
    await expect(page.locator('.graph-wire.changes').first()).toBeAttached();
    // A key to each kind of card and wire drawn, and only those
    const key = page.locator(".graph-key");
    await expect(key.locator("summary")).toHaveText("Key Press an entry to leave its kind out");
    await expect(key.getByText("An action a character takes")).toBeVisible();
    await expect(key.getByText("A procedure: effects used by others")).toBeVisible();
    await expect(key.getByText("Changes: from what changes it, to what is changed")).toBeVisible();
    await expect(key.getByText("Calls: from what uses it, to the procedure")).toBeVisible();
    await expect(key.getByText("A status, which lasts on an entity")).toHaveCount(0);

    // A wire says where in the content it comes from, its line marked
    // A curve's box is mostly not the curve, so it is chosen as the keyboard does
    await page.locator('.graph-wire-at[aria-label="action:throw calls procedure:bonk"]').focus();
    await page.keyboard.press("Enter");
    const sideNow = page.locator(".graph-side");
    await expect(sideNow.getByRole("heading", { name: "Calls" })).toBeVisible();
    await expect(sideNow.getByRole("button", { name: /^action:throw · systems\/uugh\/actions\.charmrpg:\d+$/ })).toBeVisible();
    await expect(sideNow.locator(".graph-source.marked")).toContainText('action "throw" {');

    // The key leaves a kind out, and puts it back
    await page.locator(".graph-key").getByRole("button", { name: /A procedure: effects used by others/ }).click();
    await expect(page.locator(".graph-view .said")).toContainText("Leaving out: procedure.");
    await expect(page.locator(".graph-drawing .graph-node.k-procedure")).toHaveCount(0);
    await expect(page.locator(".graph-key-item.off")).toHaveCount(1);
    await page.locator(".graph-key").getByRole("button", { name: "Show everything" }).click();
    await expect(page.locator('.graph-node[data-id="procedure:bonk"]')).toBeVisible();

    // Chosen by the keyboard, it says what it is and where it is written
    await throwNode.focus();
    await page.keyboard.press("Enter");
    const side = page.locator(".graph-side");
    await expect(side.getByRole("heading", { name: "throw" })).toBeVisible();
    await expect(side).toContainText("systems/uugh/actions.charmrpg:");
    // As it is written, with its comment
    const source = side.locator(".graph-source");
    await expect(source).toContainText('action "throw" {');
    await expect(source).toContainText("effect");
    // Nothing missing is written as "null", as a text of its own
    const stray = await side.locator(".graph-written").evaluate((section) =>
      [...section.childNodes].filter((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim() === "null").length,
    );
    expect(stray).toBe(0);
    // With what its file holds, from the file's header
    await expect(side.locator(".graph-file-header")).toHaveText(/^In this file: What a character can do/);
    // Highlighted, each piece by its kind
    await expect(source.locator(".hcl-block").first()).toHaveText("action");
    await expect(source.locator(".hcl-attr").first()).toHaveText("label");
    await expect(source.locator(".hcl-string").first()).toContainText('"');
    // The whole block, wide, in a window of its own
    await side.getByRole("button", { name: "Open in a window" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog).toHaveClass(/with-source/);
    await expect(dialog.locator(".graph-source")).toContainText('action "throw" {');
    await expect(dialog.locator(".graph-source .hcl-block").first()).toHaveText("action");
    await expect(dialog.locator(".graph-file-header")).toContainText("What a character can do");
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toBeHidden();

    // What can affect its rolls: a modifier on its tag, and a reaction
    await side.getByRole("button", { name: "What can affect its rolls" }).click();
    await expect(page.locator('.graph-node[data-id="roll_modifier:unaware"]')).toBeVisible();
    await expect(page.locator('.graph-node[data-id="reaction:duck"]')).toBeVisible();

    // The ten actions which read Awake alike are one stack, which opens
    await page.getByLabel("Question").selectOption("around");
    await page.getByLabel("Block", { exact: true }).fill("AWAKE");
    await page.getByLabel("Look").selectOption("down");
    await page.getByLabel("Steps").fill("1");
    await page.getByRole("button", { name: "Show", exact: true }).click();
    const stack = page.locator('.graph-node[data-id="stack:action:drop"]');
    await expect(stack).toBeVisible();
    await expect(stack.locator("rect.behind")).toHaveCount(2);
    await expect(key.getByText("A stack: blocks of one kind with the same wires here")).toBeVisible();
    await stack.click();
    await expect(side).toContainText("A stack of 10 action blocks with the same wires in and out");
    await side.getByRole("button", { name: "action:wait" }).click();
    await expect(page.locator('.graph-node[data-id="action:wait"]')).toBeVisible();

    // A block made from a table's row shows its row, column by column
    await page.getByLabel("Block", { exact: true }).fill("definition:stone");
    await page.getByLabel("Look").selectOption("both");
    await page.getByRole("button", { name: "Show", exact: true }).click();
    await page.locator('.graph-node[data-id="definition:stone"]').click();
    const row = side.locator(".graph-row");
    await expect(row.getByRole("row", { name: "BONK 1" })).toBeVisible();
    await side.getByRole("button", { name: "The block it is made from" }).click();
    await expect(side.locator(".graph-source")).toContainText('definition "item" {');

    // A block nothing is called is said plainly
    await page.getByLabel("Question").selectOption("around");
    await page.getByLabel("Block", { exact: true }).fill("LIFE");
    await page.getByRole("button", { name: "Show", exact: true }).click();
    await expect(page.locator(".graph-view .said")).toHaveText("nothing in the game is called `LIFE`");

    // Bonked, as states: once true, never false again
    await page.getByRole("button", { name: "States" }).click();
    await page.getByLabel("Only those named").fill("BONKED");
    const bonked = page.locator(".graph-machine").filter({ hasText: "attribute:being.BONKED" });
    await expect(bonked).toContainText("true (no way out)");
    await expect(bonked).toContainText("procedure:knock_out");

    await page.getByRole("button", { name: "Findings" }).click();
    await expect(page.getByText("Nothing found")).toBeVisible();

    await page.getByRole("button", { name: "Back" }).click();
    await expect(page.getByText("Your characters")).toBeVisible();
  });

  test("the view keeps what is typed, the chosen block and the key's fold as the drawing is zoomed and moved", async () => {
    await firstScreen(gm);
    const page = gm.page;
    await opened(page, "A scenario's graph");
    const form = page.locator("form").filter({ hasText: "A scenario's graph" });
    await form.getByLabel("Scenario").selectOption({ label: "Morning Bonk · Uugh!" });
    await form.getByRole("button", { name: "Show its graph" }).click();
    await expect(page.locator(".graph-view .said")).toContainText(/\d+ blocks, \d+ wires\./);
    const drawing = page.locator(".graph-drawing");
    const box = () => drawing.getAttribute("viewBox");
    const whole = await box();

    // A block chosen, the key shut, and a block's name half typed
    const node = page.locator('.graph-node[data-id="action:throw"]');
    await node.click();
    await expect(node).toHaveClass(/chosen/);
    await expect(page.locator(".graph-side .graph-source")).toContainText('action "throw" {');
    await page.locator(".graph-key summary").click();
    await expect(page.locator(".graph-key")).not.toHaveAttribute("open", "");
    const block = page.getByLabel("Block", { exact: true });
    await page.getByLabel("Question").selectOption("around");
    await block.focus();
    await page.keyboard.type("action:th");
    const written = page.locator(".graph-side .graph-written");
    await written.evaluate((section) => (section.dataset.same = "yes"));

    // Zoomed by its tool and by the wheel, and moved by dragging
    await page.getByRole("button", { name: "Zoom in" }).click();
    const zoomed = await box();
    expect(zoomed).not.toBe(whole);
    await block.focus();
    const at = await drawing.boundingBox();
    await page.mouse.move(at.x + 5, at.y + 5);
    await page.mouse.wheel(0, -200);
    await expect.poll(box).not.toBe(zoomed);
    const wheeled = await box();
    await page.mouse.move(at.x + 5, at.y + 5);
    await page.mouse.down();
    await page.mouse.move(at.x + 60, at.y + 40, { steps: 4 });
    await page.mouse.up();
    await expect.poll(box).not.toBe(wheeled);

    // Nothing else was drawn again: the field, the choice, the fold and the text
    await block.focus();
    await expect(block).toBeFocused();
    await expect(block).toHaveValue("action:th");
    await expect(node).toHaveClass(/chosen/);
    await expect(page.locator(".graph-key")).not.toHaveAttribute("open", "");
    await expect(written).toHaveAttribute("data-same", "yes");

    // Fit puts it back whole
    await page.getByRole("button", { name: "Fit" }).click();
    await expect.poll(box).toBe(whole);
  });

  test("a player is not offered the graph, and the server refuses it", async () => {
    await firstScreen(player);
    await expect(player.page.getByText("A scenario's graph")).toHaveCount(0);
    const said = await api(player, "GET", "/content/graph?system=uugh&scenario=morning_bonk");
    expect(said.status).toBe(403);
    expect(said.body.error).toContain("for this server's GMs");
  });
});
