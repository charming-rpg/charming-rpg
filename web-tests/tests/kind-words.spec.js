// What a kind of place says of itself where a new place's Kind is chosen
// (see Adding a place in docs/page/gm-screen.md and Entity types and attributes in docs/dsl/entity-types.md):
// its label in the select, its short line under it, its help on request, and
// the general hint only for a kind which says nothing. Pocket has three
// kinds of place: `place` and `land` which say their words, `land` its own
// label and short line and its parent's help, and `ruin` which says none.
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("what a kind of place says of itself", () => {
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

  test("a design's Add a place names each kind, says its short line, and its help on request", async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Kinds ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Pocket" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    await page.locator(".ws-tabs").getByRole("button", { name: "Places and maps" }).click();
    const view = page.locator(".pl-view");
    const kind = view.getByLabel("Kind");
    // Each kind by its label, a kind which says none by its key in words
    await expect(kind.locator("option")).toHaveText(["Stopping place", "Whole land", "Ruin"]);
    const short = view.locator(".kind-short");
    const more = view.locator(".kind-help");
    const general = view.getByText("The usual kind is somewhere the party can be");
    // The first kind: its short line and its help, and not the general hint
    await expect(short).toHaveText("Somewhere the party stops, such as an inn or a camp.");
    await expect(general).toBeHidden();
    await expect(more).toBeVisible();
    await expect(more.getByText("a fight is played out on", { exact: false })).toBeHidden();
    await more.getByText("More about this kind").click();
    await expect(more.getByText("A stopping place has a map of its own, which a fight is played out on.")).toBeVisible();
    // A kind with its own short line and its parent's help
    await kind.selectOption({ label: "Whole land" });
    await expect(short).toHaveText("A country to cross, a hex at a time.");
    await expect(more).toBeVisible();
    await expect(more.getByText("A stopping place has a map of its own")).toBeHidden();
    // A kind which says nothing leaves the general hint
    await kind.selectOption({ label: "Ruin" });
    await expect(short).toBeHidden();
    await expect(more).toBeHidden();
    await expect(general).toBeVisible();
    await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/kind-words.png` });
    // The kind chosen is the type written
    await view.getByLabel("Name").fill("The Old Keep");
    await view.getByRole("button", { name: "Add a place" }).click();
    await expect(view.getByRole("listitem").filter({ hasText: "The Old Keep" })).toBeVisible();
    // The server says it too, in the guide, for the page and any client
    const id = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name).id;
    const guide = (await api(gm, "GET", `/designs/${id}/guide`)).body;
    expect(guide.place_types).toEqual(["place", "land", "ruin"]);
    expect(guide.type_words.land).toEqual({
      label: "Whole land",
      short: "A country to cross, a hex at a time.",
      help: "A stopping place has a map of its own, which a fight is played out on.",
    });
    // The workshop's blocks offer each kind by its label in "Who"
    const blocks = (await api(gm, "GET", `/designs/${id}/blocks`)).body;
    expect(blocks.types.land.words.label).toBe("Whole land");
    expect((await api(gm, "DELETE", `/designs/${id}`)).status).toBe(200);
  });
});
