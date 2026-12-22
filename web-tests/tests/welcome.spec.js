// Safety and privacy, the first sign-in page (see The first sign-in page in
// MVP62.md): shown before anything else to one who has not read it as it is
// now, its operator's words marked, its least age confirmed, and read again
// from Safety and privacy beside Sign out.
const { expect, test } = require("@playwright/test");
const { api, readWelcome, signedIn } = require("./helpers");

test("a first sign-in reads Safety and privacy, and an operator's change is read again", async ({ browser }) => {
  // Charming's own words, as the page has them for every other test
  const admin = await signedIn(browser, "admin");
  await api(admin, "PUT", "/welcome/words", {});
  try {
    // The first time, before anything else
    const reader = await signedIn(browser, "reader", { welcome: "leave" });
    const page = reader.page;
    await expect(page.getByRole("heading", { name: "Safety and privacy", level: 1 })).toBeVisible();
    await expect(page.getByText("Before you play, please read")).toBeVisible();
    for (const heading of ["Safety at the table", "What your GM sees", "What other players see", "What the server's operator sees", "What is kept about you", "Where your group talks"]) {
      await expect(page.getByRole("heading", { name: heading, level: 2 })).toBeVisible();
    }
    await expect(page.locator("#welcome-table")).toContainText("X-card");
    await expect(page.locator(".welcome-by")).toHaveCount(0);
    await page.getByRole("button", { name: "I have read this" }).click();
    await expect(page.getByRole("heading", { name: "Your characters" })).toBeVisible();

    // Read, a reload goes straight on
    await page.reload();
    await expect(page.getByRole("heading", { name: "Your characters" })).toBeVisible();
    await expect(page.locator(".welcome-read")).toHaveCount(0);

    // The operator gives words of their own, and a least age
    await admin.page.getByRole("button", { name: "Operator functions" }).click();
    const words = admin.page.locator("#welcome-words");
    await words.getByRole("button", { name: "Use my own words for What your GM sees" }).click();
    await words.getByLabel("Your words for What your GM sees").fill("Our GMs see everything, as at a real table.");
    await words.getByRole("button", { name: "Start from Charming's example" }).click();
    await expect(words.getByLabel("Your words for From the people who run this server")).toHaveValue(/Be kind\./);
    await words.getByLabel("Least age, from 1 to 99").fill("16");
    await words.getByRole("button", { name: "Save the page" }).click();
    await expect(words).toContainText("Everyone is shown the page again the next time they sign in");
    await expect(admin.page.locator(".operator-acts li").first()).toContainText("Changed Safety and privacy: What your GM sees, From the people who run this server, the least age, 16");
    const row = admin.page.locator(".users-list tbody tr").filter({ has: admin.page.getByRole("cell", { name: "reader@example.org", exact: true }) });
    await expect(row).toContainText("An older version");

    // Changed, it is shown again, with what changed marked and the age asked
    await page.reload();
    await expect(page.getByText("This page has changed since you read it")).toBeVisible();
    const gm = page.locator("#welcome-gm");
    await expect(gm).toContainText("From this server's operator");
    await expect(gm).toContainText("Changed since you last read this");
    await expect(gm).toContainText("Our GMs see everything");
    await expect(page.locator("#welcome-table .welcome-mark")).toHaveCount(0);
    await expect(page.locator("#welcome-age")).toContainText("aged 16 and older");
    await expect(page.locator("#welcome-own")).toContainText("Be kind.");
    await page.getByRole("button", { name: "I have read this" }).click();
    await expect(page.locator(".welcome-read")).toContainText("This server is for people aged 16 and older. Tick the box");
    await page.getByRole("checkbox", { name: "I am 16 or older" }).check();
    await page.getByRole("button", { name: "I have read this" }).click();
    await expect(page.getByRole("heading", { name: "Your characters" })).toBeVisible();
    // The operator who changed it reads it again too, and goes on to where
    // they were
    await admin.page.reload();
    await readWelcome(admin.page);
    await expect(admin.page.locator("#welcome-words")).toBeVisible();
    await expect(row).toContainText("Current");

    // Read again from beside Sign out, with Back
    await page.getByRole("button", { name: "Safety and privacy" }).click();
    await expect(page).toHaveURL(/#welcome$/);
    await expect(page.getByText(/You read this on/)).toBeVisible();
    await expect(page.locator(".welcome-read")).toHaveCount(0);
    await page.reload();
    await expect(page.getByRole("heading", { name: "Safety and privacy", level: 1 })).toBeVisible();
    await page.getByRole("button", { name: "Back to your worlds" }).click();
    await expect(page.getByRole("heading", { name: "Your characters" })).toBeVisible();
    expect(reader.problems).toEqual([]);
    await reader.context.close();
  } finally {
    // Charming's words again: the page every other test has read
    await api(admin, "PUT", "/welcome/words", {});
  }
  expect(admin.problems).toEqual([]);
  await admin.context.close();
});

test("an operator's change made from words since changed by another is refused, and theirs are shown", async ({ browser }) => {
  const admin = await signedIn(browser, "admin");
  await api(admin, "PUT", "/welcome/words", {});
  try {
    await admin.page.getByRole("button", { name: "Operator functions" }).click();
    const words = admin.page.locator("#welcome-words");
    await words.getByRole("button", { name: "Use my own words for What your GM sees" }).click();
    await words.getByLabel("Your words for What your GM sees").fill("My words, from the old reading.");
    // Another operator changes them meanwhile
    await api(admin, "PUT", "/welcome/words", { words: { gm: "The other operator's words." } });
    await words.getByRole("button", { name: "Save the page" }).click();
    await expect(words.locator(".welcome-said")).toContainText("Another operator changed Safety and privacy since you read it");
    await expect(words.getByLabel("Your words for What your GM sees")).toHaveValue("The other operator's words.");
    // Made again on theirs, it is kept
    await words.getByLabel("Your words for What your GM sees").fill("Both of ours.");
    await words.getByRole("button", { name: "Save the page" }).click();
    await expect(words.locator(".welcome-said")).toContainText("Saved.");
    const now = await api(admin, "GET", "/welcome/words");
    expect(now.body.sections.find((s) => s.id === "gm").theirs).toBe("Both of ours.");
  } finally {
    await api(admin, "PUT", "/welcome/words", {});
  }
  expect(admin.problems.filter((p) => !/409/.test(p))).toEqual([]);
  await admin.context.close();
});
