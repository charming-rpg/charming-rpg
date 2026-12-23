// A table's agreements (see Agreements recorded and signed in MVP62.md):
// the GM adds one from Charming's example, a player is asked to sign it,
// makes a key in their browser to, and signs; the GM countersigns, and
// retires it. A key is removed from Your keys, on the first screen.
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, passOn, play, signedIn, table } = require("./helpers");

test("a player signs the table's agreement with a key made in their browser, and the GM countersigns it", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  const player = await signedIn(browser, "player");
  const id = await table(gm, "duel_night", [player]);

  // The GM adds one, from Charming's example
  await enter(gm, id);
  await gm.page.getByRole("button", { name: "Safety", exact: true }).click();
  const setting = gm.page.getByRole("dialog");
  const section = setting.locator(".safety-agreements");
  await expect(section.getByRole("heading", { name: "Agreements" })).toBeVisible();
  await expect(section).toContainText("It is not a contract");
  await section.getByText("Add an agreement").click();
  await section.getByRole("button", { name: "Start from Charming's example" }).click();
  await expect(section.getByLabel("The agreement's title")).toHaveValue("Our table agreement");
  await section.getByRole("button", { name: "Add the agreement" }).click();
  await expect(section.locator("li.agreement")).toContainText("Our table agreement");
  await expect(section.locator("li.agreement")).toContainText("Nobody has signed it yet.");
  await setting.getByRole("button", { name: "Close" }).click();

  // The player is asked as they come in, and reads and signs it, making a
  // key in their browser first
  await play(player, id, "Red");
  await expect(player.page.locator("#app .said", { hasText: "Your GM asks you to read and sign: Our table agreement" })).toBeVisible();
  await player.page.getByRole("button", { name: "Safety", exact: true }).click();
  const theirs = player.page.getByRole("dialog");
  await theirs.getByRole("button", { name: "Read and sign Our table agreement" }).click();
  await expect(theirs.getByRole("heading", { name: "Our table agreement" })).toBeVisible();
  await expect(theirs).toContainText("Its words' SHA-256:");
  await theirs.getByRole("button", { name: "Sign Our table agreement" }).click();
  await expect(player.page.locator("#dialog-title")).toHaveText("Your keys");
  await expect(theirs).toContainText("To sign, make a key in this browser first.");
  await theirs.getByLabel("A name for this browser's key").fill("Test browser");
  await theirs.getByRole("button", { name: "Make a key in this browser" }).click();
  await expect(player.page.locator("#dialog-title")).toHaveText("Our table agreement");
  await expect(theirs).toContainText("You signed it, waiting for the GM.");
  await theirs.getByRole("button", { name: "Back to Safety" }).click();
  await theirs.getByRole("button", { name: "Close" }).click();

  // The GM countersigns it, and retires it
  await gm.page.getByRole("button", { name: "Safety", exact: true }).click();
  await expect(setting.locator("li.agreement")).toContainText("waiting for the GM");
  // The GM is a member too, asked to sign it as one
  await setting.getByRole("button", { name: "Read and sign Our table agreement" }).click();
  await setting.getByRole("button", { name: /^Countersign .*'s signature of Our table agreement$/ }).click();
  await expect(gm.page.locator("#dialog-title")).toHaveText("Your keys");
  await setting.getByRole("button", { name: "Make a key in this browser" }).click();
  await expect(setting).toContainText(", countersigned");
  await setting.getByRole("button", { name: "Retire Our table agreement" }).click();
  await expect(setting.locator(".safety-agreements")).toContainText("Retired (1)");
  await setting.getByRole("button", { name: "Close" }).click();

  // Your keys, on the first screen: removed, it signs no more
  await firstScreen(player);
  await player.page.getByRole("button", { name: "Your keys" }).click();
  const keys = player.page.getByRole("dialog");
  await expect(keys).toContainText("Test browser");
  await expect(keys).toContainText("(this browser)");
  await keys.getByRole("button", { name: "Remove Test browser" }).click();
  await expect(keys).toContainText("removed");
  await expect(keys.getByRole("button", { name: "Make a key in this browser" })).toBeVisible();

  expect(gm.problems).toEqual([]);
  expect(player.problems).toEqual([]);
  await gm.context.close();
  await player.context.close();
});

test("a player is shown their own signature and a count, never another's name; the GM is shown who signed", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  const one = await signedIn(browser, "player");
  const two = await signedIn(browser, "player2");
  const id = await table(gm, "duel_night", [one, two]);
  const added = await api(gm, "POST", `/worlds/${id}/agreements`, { title: "Our table", text: "We play nicely." });
  expect(added.status).toBe(200);

  // The second player signs it, making a key in their browser
  await play(two, id, "Red");
  await two.page.getByRole("button", { name: "Safety", exact: true }).click();
  const theirs = two.page.getByRole("dialog");
  await theirs.getByRole("button", { name: "Read and sign Our table" }).click();
  await theirs.getByRole("button", { name: "Sign Our table" }).click();
  await theirs.getByLabel("A name for this browser's key").fill("Other browser");
  await theirs.getByRole("button", { name: "Make a key in this browser" }).click();
  await expect(theirs).toContainText("You signed it, waiting for the GM.");
  await theirs.getByRole("button", { name: "Back to Safety" }).click();
  await theirs.getByRole("button", { name: "Close" }).click();

  // The GM is told who, by name
  const signed = await api(gm, "GET", `/worlds/${id}/agreements`);
  const name = signed.body.agreements[0].signatures[0].by;
  await enter(gm, id);
  await gm.page.getByRole("button", { name: "Safety", exact: true }).click();
  await expect(gm.page.getByRole("dialog").locator("li.agreement")).toContainText(`Signed by ${name}`);
  await gm.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();

  // The first player, who has not signed, is told they have not, and a count
  await play(one, id, "Blue");
  await one.page.getByRole("button", { name: "Safety", exact: true }).click();
  const mine = one.page.getByRole("dialog").locator("li.agreement");
  await expect(mine).toContainText("You have not signed it. 1 of 3 signed.");
  await expect(one.page.getByRole("dialog")).not.toContainText(name);
  await expect(one.page.getByRole("dialog")).not.toContainText("Not yet");
  const theirsToo = await api(one, "GET", `/worlds/${id}/agreements`);
  expect(theirsToo.body.agreements[0].signatures).toEqual([]);
  expect(theirsToo.body.agreements[0].unsigned).toBeUndefined();

  expect(gm.problems).toEqual([]);
  expect(one.problems).toEqual([]);
  expect(two.problems).toEqual([]);
  await gm.context.close();
  await one.context.close();
  await two.context.close();
});

test("a signature sent again after a lost answer is refused as signed already, and the page takes it as signed", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  // Its own window keeps its own model, as the test changes what it is answered
  const player = await signedIn(browser, "player", { model: "window" });
  const id = await table(gm, "duel_night", [player]);
  const added = await api(gm, "POST", `/worlds/${id}/agreements`, { title: "Our table", text: "We play nicely." });
  expect(added.status).toBe(200);

  await play(player, id, "Red");
  await player.page.getByRole("button", { name: "Safety", exact: true }).click();
  const dialog = player.page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Read and sign Our table" }).click();
  await dialog.getByRole("button", { name: "Sign Our table" }).click();
  await dialog.getByLabel("A name for this browser's key").fill("Test browser");
  await dialog.getByRole("button", { name: "Make a key in this browser" }).click();
  await expect(dialog).toContainText("You signed it, waiting for the GM.");
  await dialog.getByRole("button", { name: "Back to Safety" }).click();
  await dialog.getByRole("button", { name: "Close" }).click();

  // The GM adds another; the player signs it, the server keeps the signature,
  // and the answer is lost: what the page sees is the refusal of a second
  // sending, as it would be if the first got through
  const second = await api(gm, "POST", `/worlds/${id}/agreements`, { title: "Our breaks", text: "We stop for a break each hour." });
  expect(second.status).toBe(200);
  const signatures = (url) => url.pathname.endsWith("/signatures") && url.pathname.includes("/agreements/");
  let reaches = true;
  await player.page.route(signatures, async (route) => {
    if (reaches) {
      await passOn(route);
    }
    await route.fulfill({ status: 409, json: { error: "you have signed this agreement already" } });
  });
  await player.page.getByRole("button", { name: "Safety", exact: true }).click();
  await dialog.getByRole("button", { name: "Read and sign Our breaks" }).click();
  await dialog.getByRole("button", { name: "Sign Our breaks" }).click();
  await expect(dialog).toContainText("You signed it, waiting for the GM.");
  await expect(dialog.locator(".said.error")).toHaveCount(0);

  // A refusal while it is not signed is still told
  const third = await api(gm, "POST", `/worlds/${id}/agreements`, { title: "Our words", text: "We keep it kind." });
  expect(third.status).toBe(200);
  reaches = false;
  await dialog.getByRole("button", { name: "Back to Safety" }).click();
  await dialog.getByRole("button", { name: "Close" }).click();
  await player.page.getByRole("button", { name: "Safety", exact: true }).click();
  await dialog.getByRole("button", { name: "Read and sign Our words" }).click();
  await dialog.getByRole("button", { name: "Sign Our words" }).click();
  await expect(dialog.locator(".said.error")).toContainText("you have signed this agreement already");
  await expect(dialog).not.toContainText("You signed it, waiting for the GM.");

  expect(gm.problems).toEqual([]);
  await gm.context.close();
  await player.context.close();
});
