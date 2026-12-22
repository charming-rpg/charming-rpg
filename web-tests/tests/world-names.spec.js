const { expect, test } = require("@playwright/test");
const { api, firstScreen, opened, signedIn, worldId } = require("./helpers");

// A world's name, which its GM chooses, shown where its id was (see A
// world's name in docs/page/world-name.md): the id stays what its address holds.
test.describe("a world's name", () => {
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

  /** Opens a world from the first screen by its name, as its row says. */
  async function open(person, name) {
    await firstScreen(person);
    await person.page.getByRole("button", { name: new RegExp(`^${name} \\(`) }).click();
  }

  /** A world named `name`, with `player` in it. */
  async function named(name, scenario = "duel_night") {
    const id = worldId("named");
    const made = await api(gm, "POST", "/worlds", { id, name, system: "duel", scenario, seed: 1 });
    expect(made.status).toBe(201);
    const invited = await api(gm, "POST", `/worlds/${id}/invites`, { role: "player" });
    expect((await api(player, "POST", `/worlds/${id}/join`, { code: invited.body.code })).status).toBe(200);
    return id;
  }

  test("a world is named as it is made, and Your worlds, the header and the title say so, not its id", async () => {
    const name = `Friday at the Field ${Date.now().toString(36)}`;
    await firstScreen(gm);
    await opened(gm.page, "New world");
    const form = gm.page.locator("form").filter({ hasText: "New world" });
    await form.getByLabel("Scenario").selectOption({ label: "Duel Night · Duel" });
    // Empty, it is the scenario's name, which the field says
    await expect(form.getByLabel("World name")).toHaveAttribute("placeholder", "Duel Night");
    const id = worldId("fresh");
    await form.getByLabel("World id").fill(id);
    await form.getByLabel("World name").fill(name);
    await form.getByRole("button", { name: "Create" }).click();
    await expect(gm.page.getByRole("heading", { name: `World ${name} created` })).toBeVisible();
    await gm.page.getByRole("button", { name: "Open", exact: true }).click();
    await expect(gm.page.getByRole("heading", { name: `Charming · ${name}` })).toBeVisible();
    await expect(gm.page.getByRole("heading", { name: new RegExp(id) })).toHaveCount(0);
    // The list of worlds names it, and its buttons are named by it
    await firstScreen(gm);
    const row = gm.page.locator(".world-table tbody tr").filter({ hasText: name });
    await expect(row.locator(".world-id")).toContainText(name);
    await expect(row.locator(".world-id")).not.toContainText(id);
    await expect(gm.page.getByRole("button", { name: `${name} (GM)` })).toBeVisible();
    await expect(gm.page.getByRole("button", { name: `Remove ${name}` })).toBeVisible();
    // The address still holds the id
    expect((await api(gm, "GET", `/worlds/${id}`)).body.name).toBe(name);
  });

  test("a world with no name given is named for its scenario", async () => {
    const id = worldId("plain");
    expect((await api(gm, "POST", "/worlds", { id, system: "duel", scenario: "duel_night", seed: 1 })).status).toBe(201);
    const listed = (await api(gm, "GET", "/me")).body.worlds.find((w) => w.id === id);
    expect(listed.name).toBe("Duel Night");
    expect((await api(gm, "GET", `/worlds/${id}`)).body.name).toBe("Duel Night");
    // Nothing else of that name to tell it from, so the row is found by its id's world
    await firstScreen(gm);
    await expect(gm.page.locator(".world-table .world-id", { hasText: "Duel Night" }).first()).toBeVisible();
  });

  test("its GM renames it in People, and the player reads the new name in the header and Your worlds", async () => {
    const id = await named("Before the rename");
    await open(player, "Before the rename");
    await expect(player.page.getByRole("heading", { name: "Charming · Before the rename" })).toBeVisible();
    await open(gm, "Before the rename");
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    const field = people.getByLabel("World name");
    await expect(field).toHaveValue("Before the rename");
    // What cannot be kept is said, and the name stays
    await field.fill("");
    await people.getByRole("button", { name: "Save the name" }).click();
    await expect(people.locator(".world-name .said.error")).toContainText("cannot be empty");
    await expect(field).toHaveAttribute("maxlength", "60");
    // A line break cannot be typed in a field, but can be sent
    const lines = await api(gm, "PUT", `/worlds/${id}`, { name: "After\nthe rename" });
    expect(lines.status).toBe(400);
    expect(lines.body.error).toContain("a world's name is one line");
    await expect(gm.page.getByRole("heading", { name: "Charming · Before the rename" })).toBeVisible();
    await field.fill("  After the rename ");
    await people.getByRole("button", { name: "Save the name" }).click();
    // Its own line, as Next session beside it has one too
    await expect(people.locator(".world-name .said")).toContainText("Named After the rename.");
    await people.getByRole("button", { name: "Close" }).click();
    await expect(gm.page.getByRole("heading", { name: "Charming · After the rename" })).toBeVisible();
    // The player's page reads it again as the world changes, or as it is opened again
    await firstScreen(player);
    await expect(player.page.getByRole("button", { name: "After the rename (player)" })).toBeVisible();
    await expect(player.page.getByRole("button", { name: /^Before the rename/ })).toHaveCount(0);
    // A player cannot, by the API either
    expect((await api(player, "PUT", `/worlds/${id}`, { name: "Mine" })).status).toBe(403);
    expect((await api(gm, "PUT", `/worlds/${id}`, { name: "y".repeat(61) })).status).toBe(400);
  });

  // When the group next meets is its calendar's: the GM keeps a link, which
  // everyone opens from the world and from Your worlds (see When the group
  // next meets in PAGE.md)
  test("its GM keeps a link to the next session, which the player opens from the header and Your worlds", async () => {
    const id = await named("Next Thursday");
    await open(gm, "Next Thursday");
    await gm.page.setViewportSize({ width: 1366, height: 768 });
    const header = gm.page.locator("header.bar");
    const tall = (await header.boundingBox()).height;
    await gm.page.getByRole("button", { name: "People", exact: true }).click();
    const people = gm.page.getByRole("dialog");
    const field = people.getByLabel("Next session link");
    // Only https is kept, and it says why
    await field.fill("http://calendar.example.org/thursday");
    await people.getByRole("button", { name: "Keep the link" }).click();
    await expect(people.locator(".next-session .said.error")).toContainText("only an https: link");
    const link = "https://calendar.example.org/our-group/thursday";
    await field.fill(link);
    await people.getByRole("button", { name: "Keep the link" }).click();
    await expect(people.locator(".next-session .said")).toContainText("Everyone in the world sees Next session");
    await people.getByRole("button", { name: "Close" }).click();
    // Beside the world's name, and the GM's header still one row high
    const gmLink = gm.page.getByRole("link", { name: /^Next session/ });
    await expect(gmLink).toHaveAttribute("href", link);
    expect((await header.boundingBox()).height).toBe(tall);

    // The player opens it from the world, and from Your worlds, in a new
    // tab with nothing of Charming's passed to it
    await open(player, "Next Thursday");
    const inWorld = player.page.getByRole("link", { name: /^Next session/ });
    await expect(inWorld).toHaveAttribute("href", link);
    await expect(inWorld).toHaveAttribute("target", "_blank");
    await expect(inWorld).toHaveAttribute("rel", "noopener noreferrer");
    await firstScreen(player);
    const listed = player.page.getByRole("link", { name: "Next session of Next Thursday" });
    await expect(listed).toHaveAttribute("href", link);
    await expect(listed).toHaveAttribute("rel", "noopener noreferrer");

    // Taken off, it is gone; a player cannot keep one
    expect((await api(player, "PUT", `/worlds/${id}/next-session`, { link })).status).toBe(403);
    expect((await api(gm, "DELETE", `/worlds/${id}/next-session`)).status).toBe(200);
    await firstScreen(player);
    await expect(player.page.getByRole("link", { name: "Next session of Next Thursday" })).toHaveCount(0);
  });

  test("a player whose world is removed is told which one, by its name", async () => {
    const id = await named("The Last Night");
    await open(player, "The Last Night");
    await expect(player.page.getByRole("heading", { name: "Charming · The Last Night" })).toBeVisible();
    expect((await api(gm, "DELETE", `/worlds/${id}`)).status).toBe(200);
    // Told as its stream ends and it asks again, not "this world", which
    // it cannot say: the world is gone, and its name with it
    await expect(player.page.locator(".said.error").first()).toContainText("The world The Last Night is not here any more", { timeout: 30000 });
  });
});
