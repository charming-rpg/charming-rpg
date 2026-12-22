// Operator functions: the server's users and worlds, for its operators (see
// Operator functions in docs/page/playing.md).
const { expect, test } = require("@playwright/test");
const { signedIn, table } = require("./helpers");

test("an operator makes a GM, blocks and unblocks, and is told what removing takes", async ({ browser }) => {
  // Someone to manage, signed in once so the server has them
  const them = await signedIn(browser, "player2");
  const gm = await signedIn(browser, "gm");
  await gm.context.close();
  await expect(them.page.getByRole("button", { name: "Operator functions" })).toHaveCount(0);

  const admin = await signedIn(browser, "admin");
  const page = admin.page;
  await page.getByRole("button", { name: "Operator functions" }).click();
  await expect(page.getByRole("heading", { name: "Operator functions", level: 1 })).toBeVisible();
  await expect(page).toHaveURL(/#users$/);
  // The users' table alone: the worlds' table below it has the same class,
  // and holds every world earlier tests left on the server
  const row = (email) => page.locator(".users-list tbody tr").filter({ has: page.getByRole("cell", { name: email, exact: true }) });
  await expect(row("player2@example.org")).toBeVisible();
  // What the server's settings say cannot be changed here
  await expect(row("gm@example.org")).toContainText("GM by the server's settings");
  await expect(row("gm@example.org").getByRole("button")).toHaveCount(0);
  await expect(row("admin@example.org")).toContainText("You");

  // Searching and sorting
  await page.getByLabel("Search").fill("player2");
  await expect(page.locator(".users-list tbody tr")).toHaveCount(1);
  await page.getByLabel("Search").fill("");
  await page.getByRole("button", { name: /^Email/ }).click();
  await expect(page.locator("th[aria-sort=ascending]")).toContainText("Email");

  const said = page.locator(".users-page .said");
  await page.getByRole("button", { name: "Make a GM of player2@example.org", exact: true }).click();
  await expect(said).toContainText("player2@example.org is a GM");
  await expect(row("player2@example.org")).toContainText("GM, made");
  await page.getByRole("button", { name: "Take GM away from player2@example.org", exact: true }).click();
  await expect(said).toContainText("is no longer a GM");
  await expect(row("player2@example.org").locator(".user-role")).toHaveCount(0);

  // Blocked, their session ends: reading again finds them signed out
  await page.getByRole("button", { name: "Block player2@example.org", exact: true }).click();
  await expect(said).toContainText("player2@example.org is blocked");
  await expect(row("player2@example.org")).toContainText("Blocked");
  const answer = await them.page.evaluate(async () => (await fetch("api/v1/me")).status);
  expect(answer).toBe(401);
  await page.getByRole("button", { name: "Unblock player2@example.org", exact: true }).click();
  await expect(said).toContainText("can sign in again");
  await expect(row("player2@example.org").locator(".user-role")).toHaveCount(0);

  // Each change is listed, newest first, with who made it
  const acts = page.locator(".operator-acts li");
  await expect(acts.first()).toContainText("admin@example.org: Unblocked player2@example.org");
  await expect(acts.nth(1)).toContainText("Blocked player2@example.org");

  // Removing says first what it takes; cancelled, nothing is removed
  await page.getByRole("button", { name: "Remove player2@example.org", exact: true }).click();
  await expect(page.locator("#dialog")).toContainText("Removing player2@example.org takes away for good");
  await expect(page.locator("#dialog")).toContainText("their library");
  await page.locator("#dialog").getByRole("button", { name: "Cancel" }).click();
  await expect(row("player2@example.org")).toBeVisible();

  // A reload comes back to the list, and Back goes to the first screen
  await page.reload();
  await expect(page.getByRole("heading", { name: "Operator functions", level: 1 })).toBeVisible();
  await page.getByRole("button", { name: "Back to your worlds" }).click();
  await expect(page.getByText("Your characters")).toBeVisible();
  expect(admin.problems).toEqual([]);
  await them.context.close();
  await admin.context.close();
});

test("an operator sees every world, whoever made it, and removes one", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  const id = await table(gm, "duel_square");
  const admin = await signedIn(browser, "admin");
  const page = admin.page;
  await page.getByRole("button", { name: "Operator functions" }).click();
  await expect(page.getByRole("heading", { name: "The server's worlds" })).toBeVisible();
  const row = page.locator(".users-page .world-table tbody tr").filter({ has: page.getByRole("cell", { name: id, exact: true }) });
  await expect(row).toContainText("gm@example.org (GM)");

  // Removing asks first; cancelled, nothing is removed
  await page.getByRole("button", { name: `Remove the world ${id}`, exact: true }).click();
  await expect(page.locator("#dialog")).toContainText(`Removing ${id} takes away for good`);
  await page.locator("#dialog").getByRole("button", { name: "Cancel" }).click();
  await expect(row).toBeVisible();

  await page.getByRole("button", { name: `Remove the world ${id}`, exact: true }).click();
  await page.locator("#dialog").getByRole("button", { name: `Remove ${id}`, exact: true }).click();
  await expect(page.locator(".users-page .said")).toContainText(`${id} is removed.`);
  await expect(row).toHaveCount(0);
  await expect(page.locator(".operator-acts li").first()).toContainText(`Removed the world ${id}`);
  // Its GM no longer has it
  const listed = await gm.page.evaluate(async () => (await (await fetch("api/v1/me")).json()).worlds.map((w) => w.id));
  expect(listed).not.toContain(id);
  expect(admin.problems).toEqual([]);
  await gm.context.close();
  await admin.context.close();
});
