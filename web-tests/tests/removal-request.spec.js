// Asking the operator to remove an account (see Asking the operator to
// remove an account in docs/server/signing-in.md): a user asks from their
// first screen, the operator sees it on Operator functions and removes the
// user or turns it down, the user is told, and the operator's contact is
// shown where the first sign-in page says to ask them.
const { expect, test } = require("@playwright/test");
const { api, signedIn } = require("./helpers");

test("a user asks the operator to remove their account, who removes it or turns it down", async ({ browser }) => {
  test.setTimeout(120_000);
  const admin = await signedIn(browser, "admin");
  // The contact is Charming's own words again afterwards: none given
  await api(admin, "PUT", "/welcome/words", {});
  const asker = await signedIn(browser, "newcomer");
  const other = await signedIn(browser, "newgm");
  const idOf = async (who) => (await api(who, "GET", "/me")).body.user.id;
  const [askerId, otherId] = [await idOf(asker), await idOf(other)];
  // Nothing waits from an earlier try
  for (const [who, id] of [[asker, askerId], [other, otherId]]) {
    await api(who, "DELETE", `/users/${id}/removal-request`);
    await who.page.reload();
  }
  try {
    // Confirmed once, and says what goes
    for (const who of [asker, other]) {
      await who.page.getByRole("button", { name: "Remove my account", exact: true }).click();
      await expect(who.page.locator("#dialog")).toContainText("This asks the server's operator to remove your account");
      await expect(who.page.locator("#dialog")).toContainText("your characters, unfinished characters, designs, saved dice pools, pictures and sounds");
      await expect(who.page.locator("#dialog")).toContainText("a character of yours seated in a world stays there for its GM");
    }
    // Cancelled, nothing is asked
    await asker.page.locator("#dialog").getByRole("button", { name: "Cancel" }).click();
    await expect(asker.page.locator(".removal-status")).toBeEmpty();
    await other.page.locator("#dialog").getByRole("button", { name: "Cancel" }).click();

    // Asked: the first screen says so, and a second press keeps the one request
    for (const who of [asker, other]) {
      await who.page.getByRole("button", { name: "Remove my account", exact: true }).click();
      await who.page.locator("#dialog").getByRole("button", { name: "Ask the operator" }).click();
      await expect(who.page.getByText("You have asked the server's operator to remove your account")).toBeVisible();
      await expect(who.page.locator(".removal-status")).toContainText("You asked the operator to remove your account on");
    }
    const asked = (await api(asker, "GET", `/users/${askerId}/removal-request`)).body.asked;
    await asker.page.getByRole("button", { name: "Remove my account", exact: true }).click();
    await asker.page.locator("#dialog").getByRole("button", { name: "Ask the operator" }).click();
    expect((await api(asker, "GET", `/users/${askerId}/removal-request`)).body.asked).toBe(asked);

    // Another user's request is theirs alone
    for (const method of ["GET", "PUT", "DELETE"]) {
      expect((await api(asker, method, `/users/${otherId}/removal-request`)).status).toBe(403);
    }
    expect((await api(other, "GET", `/users/${otherId}/removal-request`)).status).toBe(200);

    // The operator sees both, marked with when, and turns one down
    await admin.page.getByRole("button", { name: "Operator functions" }).click();
    const row = (email) => admin.page.locator(".users-list tbody tr").filter({ has: admin.page.getByRole("cell", { name: email, exact: true }) });
    await expect(row("newcomer@example.org")).toContainText("Asked to be removed");
    await expect(row("newgm@example.org")).toContainText("Asked to be removed");
    await expect(row("admin@example.org")).not.toContainText("Asked to be removed");
    await admin.page.getByLabel("Search").fill("Asked to be removed");
    await expect(admin.page.locator(".users-list tbody tr")).toHaveCount(2);
    await admin.page.getByLabel("Search").fill("");
    const said = admin.page.locator(".users-page .said");
    await admin.page.getByRole("button", { name: "Turn down the request of newgm@example.org", exact: true }).click();
    await expect(said).toContainText("You turned down the request of newgm@example.org");
    await expect(row("newgm@example.org")).not.toContainText("Asked to be removed");
    await expect(admin.page.locator(".operator-acts li").first()).toContainText("Turned down newgm@example.org's request to remove their account");

    // Turned down, they are told on their first screen, and may dismiss it
    await other.page.reload();
    await expect(other.page.locator(".removal-status")).toContainText("The operator turned down your request to remove your account on");
    await other.page.getByRole("button", { name: "Dismiss" }).click();
    await expect(other.page.locator(".removal-status")).toBeEmpty();

    // Taken back while it waits
    await asker.page.reload();
    await asker.page.getByRole("button", { name: "Take the request back" }).click();
    await expect(asker.page.locator(".removal-status")).toContainText("You took the request back.");
    // A reload comes back to Operator functions
    await admin.page.reload();
    await expect(row("newcomer@example.org")).not.toContainText("Asked to be removed");

    // Asked again, the operator removes them, which clears the request
    await asker.page.reload();
    await asker.page.getByRole("button", { name: "Remove my account", exact: true }).click();
    await asker.page.locator("#dialog").getByRole("button", { name: "Ask the operator" }).click();
    // A reload comes back to Operator functions
    await admin.page.reload();
    await admin.page.getByRole("button", { name: "Remove newcomer@example.org", exact: true }).click();
    await admin.page.locator("#dialog").getByRole("button", { name: "Remove newcomer@example.org", exact: true }).click();
    await expect(admin.page.locator(".users-page .said")).toContainText("newcomer@example.org is removed.");
    await expect(row("newcomer@example.org")).toHaveCount(0);
    expect(admin.problems).toEqual([]);
  } finally {
    await api(other, "DELETE", `/users/${otherId}/removal-request`).catch(() => {});
    await asker.context.close();
    await other.context.close();
    await admin.context.close();
  }
});

test("the operator's contact is shown where the page says to ask them, and it says when there is none", async ({ browser }) => {
  test.setTimeout(90_000);
  const admin = await signedIn(browser, "admin");
  await api(admin, "PUT", "/welcome/words", {});
  const reader = await signedIn(browser, "player");
  try {
    const kept = async () => {
      await reader.page.getByRole("button", { name: "Safety and privacy" }).click();
      return reader.page.locator("#welcome-kept");
    };
    // None given: said plainly, with the button that still reaches them
    let section = await kept();
    await expect(section).toContainText("press Remove my account… on your first screen");
    await expect(section).toContainText("The operator has given no contact here, but that button still reaches them.");

    // The operator gives one, and the page is shown again, with it
    await admin.page.getByRole("button", { name: "Operator functions" }).click();
    await admin.page.getByLabel("Your contact").fill("ask Sam on the group's Discord");
    await admin.page.getByRole("button", { name: "Save the page" }).click();
    await expect(admin.page.locator("#welcome-words")).toContainText("Saved.");
    await reader.page.getByRole("button", { name: "Back to your worlds" }).click();
    await reader.page.reload();
    await reader.page.getByRole("button", { name: "I have read this" }).click();
    section = await kept();
    await expect(section).toContainText("You can also reach them at ask Sam on the group's Discord.");
    await expect(section).not.toContainText("has given no contact");
    expect(admin.problems).toEqual([]);
  } finally {
    await api(admin, "PUT", "/welcome/words", {});
    await reader.context.close();
    await admin.context.close();
  }
});
