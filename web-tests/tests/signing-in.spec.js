const { expect, test } = require("@playwright/test");
const { api, getAs, passOn, signedIn, worldId } = require("./helpers");

test("nobody is signed in to begin with", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
  await expect(page.getByText("Your characters")).toBeHidden();
});

test("signing in looks like Charming, in its words", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Sign in" }).click();
  await page.waitForURL(/dex/);
  await expect(page.getByRole("heading", { name: "Sign in to Charming" })).toBeVisible();
  await expect(page.getByLabel("Email Address")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
  await expect(page).toHaveTitle("Charming");
  // Parchment on the slate of the first screen's picture
  const body = await page.locator("body").evaluate((b) => getComputedStyle(b).backgroundColor);
  expect(body).toBe("rgb(44, 59, 71)");
  const panel = await page.locator(".theme-panel").evaluate((p) => getComputedStyle(p).backgroundColor);
  expect(panel).toBe("rgb(251, 245, 230)");
  const src = await page.locator(".theme-navbar__logo").getAttribute("src");
  const logo = await getAs(page, new URL(src, page.url()).href);
  expect(logo.ok()).toBe(true);
  // The logo is named, and the Sign in button shows where the focus is
  await expect(page.locator(".theme-navbar__logo")).toHaveAttribute("alt", "Charming");
  await page.getByLabel("Password").focus();
  await page.keyboard.press("Tab");
  const ring = await page.locator("#submit-login").evaluate((b) => {
    const s = getComputedStyle(b);
    return [s.outlineStyle, s.outlineWidth, s.outlineColor, s.backgroundColor];
  });
  expect(ring.slice(0, 2)).toEqual(["solid", "3px"]);
  expect(ring[2]).not.toBe(ring[3]);
});

test("the picture is behind the first screen, signed in or not", async ({ page, browser }) => {
  const behind = (on) =>
    on.locator(".start").evaluate((start) => getComputedStyle(start, "::before").backgroundImage);
  await page.goto("/");
  expect(await behind(page)).toContain("/backdrop.webp");
  const picture = await getAs(page, "/backdrop.webp");
  expect(picture.ok()).toBe(true);
  expect(picture.headers()["content-type"]).toBe("image/webp");

  const person = await signedIn(browser, "player");
  expect(await behind(person.page)).toContain("/backdrop.webp");
  await person.context.close();
});

test("a player who is not a GM is not offered a new world, and cannot make one", async ({ browser }) => {
  const person = await signedIn(browser, "player");
  await expect(person.page.getByRole("button", { name: "Join a world", exact: true })).toBeVisible();
  await expect(person.page.getByRole("button", { name: "New world", exact: true })).toHaveCount(0);
  await expect(person.page.getByRole("heading", { name: "New world" })).toHaveCount(0);
  const made = await api(person, "POST", "/worlds", { id: worldId("nope"), system: "duel", scenario: "duel_night" });
  expect(made.status).toBe(403);
  expect(made.body.error).toContain("making worlds is for this server's GMs");
  await person.context.close();
});

test("a GM's worlds take the wide column, New world above them, their characters then the Workshop below, and pictures and sounds beside", async ({ browser }) => {
  const person = await signedIn(browser, "gm", { viewport: { width: 1280, height: 800 } });
  const { page } = person;
  // Two worlds at least, whatever ran before, so the worlds are a table
  const made = [worldId("layout"), worldId("layout-two")];
  for (const id of made) {
    expect((await api(person, "POST", "/worlds", { id, name: id, system: "duel", scenario: "duel_night" })).status).toBe(201);
  }
  // And one they play in, whose row has no Remove, so Open must still line up
  const host = await signedIn(browser, "admin");
  const theirs = worldId("layout-played");
  expect((await api(host, "POST", "/worlds", { id: theirs, name: theirs, system: "duel", scenario: "duel_night" })).status).toBe(201);
  const invited = await api(host, "POST", `/worlds/${theirs}/invites`, { role: "player" });
  expect((await api(person, "POST", `/worlds/${theirs}/join`, { code: invited.body.code })).status).toBe(200);
  await host.context.close();
  await page.reload();
  const box = async (name) => (await page.getByRole("heading", { name, level: 2 }).locator("..").boundingBox());
  const [worlds, workshop, characters, media] = await Promise.all(["Your worlds", "Workshop", "Your characters", "Pictures and sounds"].map(box));
  // What a GM comes for first, wide, with their pictures and sounds beside it,
  // on its left
  expect(Math.abs(media.y - worlds.y)).toBeLessThan(2);
  expect(media.x + media.width).toBeLessThan(worlds.x);
  expect(worlds.width).toBeGreaterThan(media.width * 1.5);
  // Their characters straight under the worlds, in the same wide column (in
  // the narrow one beside, a shelf of cards was one card wide), then the
  // Workshop under them
  expect(characters.x).toBe(worlds.x);
  expect(characters.width).toBe(worlds.width);
  expect(characters.y - (worlds.y + worlds.height)).toBeLessThan(24);
  expect(characters.y).toBeGreaterThan(worlds.y + worlds.height - 1);
  expect(workshop.x).toBe(worlds.x);
  expect(workshop.y - (characters.y + characters.height)).toBeLessThan(24);
  expect(workshop.y).toBeGreaterThan(characters.y + characters.height - 1);
  // New world and Join a world are buttons at the head of the worlds, in
  // sight however many worlds there are; each unfolds its form there
  const newWorld = page.getByRole("button", { name: "New world", exact: true });
  const button = await newWorld.boundingBox();
  expect(button.y + button.height).toBeLessThan(800);
  // Folded till pressed
  await expect(newWorld).toHaveAttribute("aria-expanded", "false");
  await expect(page.getByRole("heading", { name: "New world" })).toBeHidden();
  // New world is the one filled button in sight, not Make a character
  await expect(newWorld).toHaveClass(/main/);
  await expect(page.getByRole("button", { name: "Make a character" })).not.toHaveClass(/main/);
  await newWorld.click();
  await expect(newWorld).toHaveAttribute("aria-expanded", "true");
  const form = await page.locator("form").filter({ hasText: "New world" }).boundingBox();
  expect(form.y).toBeGreaterThan(button.y);
  expect(form.y).toBeLessThan(800);
  // One at a time
  await page.getByRole("button", { name: "Join a world", exact: true }).click();
  await expect(page.getByRole("heading", { name: "New world" })).toBeHidden();
  await expect(page.getByRole("heading", { name: "Join a world" })).toBeVisible();
  // Each world a row, with Open in the same place down the list, then Remove
  const opens = page.locator(".world-table tbody tr td:last-child").getByRole("button", { name: /\(/ });
  const xs = await opens.evaluateAll((buttons) => buttons.map((b) => Math.round(b.getBoundingClientRect().left)));
  expect(new Set(xs).size).toBe(1);
  // The Workshop's tools are folded too, the graph among them
  await expect(page.getByRole("button", { name: "New design", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "A scenario's graph", exact: true })).toBeVisible();
  await expect(page.locator(".workshop-panel").getByLabel("Game system").first()).toBeHidden();

  // On a phone, which a GM seldom uses, the panels stack, each as wide as
  // the screen, none over another
  await page.setViewportSize({ width: 390, height: 844 });
  const [narrowWorlds, narrowWorkshop, narrowCharacters, narrowMedia] = await Promise.all(["Your worlds", "Workshop", "Your characters", "Pictures and sounds"].map(box));
  for (const b of [narrowWorlds, narrowWorkshop, narrowCharacters, narrowMedia]) {
    expect(b.width).toBeGreaterThan(330);
  }
  expect(narrowCharacters.y).toBeGreaterThanOrEqual(narrowWorlds.y + narrowWorlds.height);
  expect(narrowWorkshop.y).toBeGreaterThanOrEqual(narrowCharacters.y + narrowCharacters.height);
  expect(narrowMedia.y).toBeGreaterThanOrEqual(narrowWorkshop.y + narrowWorkshop.height);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);

  // A large screen is used: the page is wider than it was, 72rem
  await page.setViewportSize({ width: 2560, height: 1440 });
  const wide = await page.locator(".start-gm").boundingBox();
  expect(wide.width).toBeGreaterThan(1500);
  for (const id of made) {
    expect((await api(person, "DELETE", `/worlds/${id}`)).status).toBe(200);
  }
  expect(person.problems).toEqual([]);
  await person.context.close();
});

test("a GM with no world yet is told how to start one, join one or design one, with New design in sight", async ({ browser }) => {
  // The page's own requests, which a shared worker's are not
  const person = await signedIn(browser, "gm", { model: "window", viewport: { width: 1440, height: 900 } });
  const { page } = person;
  await page.route("**/api/v1/me", async (route) => {
    const answer = await passOn(route);
    route.fulfill({ response: answer, json: { ...(await answer.json()), worlds: [] } });
  });
  await page.reload();
  const worlds = page.locator(".worlds");
  await expect(worlds).toContainText("None yet. New world starts one from one of this server's scenarios");
  await expect(worlds).toContainText("To write a scenario of your own, start a New design in the Workshop below.");
  // Nothing open of itself, so New design is in sight on a laptop's
  // screen (three reviews found New world, open, pushed it below)
  const newWorld = page.getByRole("button", { name: "New world", exact: true });
  await expect(newWorld).toHaveAttribute("aria-expanded", "false");
  const design = await page.getByRole("button", { name: "New design", exact: true }).boundingBox();
  expect(design.y + design.height).toBeLessThan(900);
  // Their characters under the Workshop until there is a world, as above
  // it they pushed New design out of sight; after it in the Tab order too
  const box = async (name) => (await page.getByRole("heading", { name, level: 2 }).locator("..").boundingBox());
  const [workshop, characters] = await Promise.all(["Workshop", "Your characters"].map(box));
  expect(characters.x).toBe(workshop.x);
  expect(characters.y).toBeGreaterThan(workshop.y + workshop.height - 1);
  expect(await page.evaluate(() => document.querySelector(".start-main > .characters") === document.querySelector(".start-main").lastElementChild)).toBe(true);
  // One way to each: the sentence says it, the buttons do it
  await expect(worlds.locator(".world-lead button")).toHaveCount(0);
  await page.getByRole("button", { name: "Join a world", exact: true }).click();
  await expect(page.getByLabel("Invitation code")).toBeFocused();
  await newWorld.click();
  await expect(worlds.getByLabel("Game system (optional)")).toBeFocused();
  expect(person.problems).toEqual([]);
  await person.context.close();
});

test("a player's worlds come first, Join a world at their head, then their characters, on any screen", async ({ browser }) => {
  const person = await signedIn(browser, "player", { viewport: { width: 1280, height: 800 } });
  const { page } = person;
  const box = async (name) => (await page.getByRole("heading", { name, level: 2 }).locator("..").boundingBox());
  const join = page.getByRole("button", { name: "Join a world", exact: true });
  for (const [width, height] of [[1280, 800], [390, 844]]) {
    await page.setViewportSize({ width, height });
    const [worlds, characters] = await Promise.all(["Your worlds", "Your characters"].map(box));
    // One column, the worlds first, as wide as the screen lets it be (a
    // review found it 34 pixels wide on a phone, beside the header's column)
    expect(characters.x).toBe(worlds.x);
    expect(characters.width).toBe(worlds.width);
    expect(worlds.width).toBeGreaterThan(Math.min(width, 960) - 80);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
    expect(characters.y).toBeGreaterThan(worlds.y + worlds.height - 1);
    // Join a world at the worlds' head, in sight
    const button = await join.boundingBox();
    expect(button.y).toBeGreaterThan(worlds.y);
    expect(button.y + button.height).toBeLessThan(height);
  }
  // Join is the filled button; Make a character is not
  await expect(join).toHaveClass(/main/);
  await expect(page.getByRole("button", { name: "Make a character" })).not.toHaveClass(/main/);
  expect(person.problems).toEqual([]);
  await person.context.close();
});

test("a player with no world yet is shown how to join one, its form open", async ({ browser }) => {
  // The page's own requests, which a shared worker's are not
  const person = await signedIn(browser, "player", { model: "window", viewport: { width: 1280, height: 800 } });
  const { page } = person;
  await page.route("**/api/v1/me", async (route) => {
    const answer = await passOn(route);
    route.fulfill({ response: answer, json: { ...(await answer.json()), worlds: [] } });
  });
  await page.reload();
  const worlds = page.locator(".worlds");
  await expect(worlds).toContainText("A world is a game your GM runs here.");
  await expect(page.getByRole("button", { name: "Join a world", exact: true })).toHaveAttribute("aria-expanded", "true");
  await expect(worlds.getByRole("button", { name: "Join", exact: true })).toHaveClass(/main/);
  await expect(page.getByLabel("Invitation code")).toBeFocused();
  // On a phone the page stays at its top: the form opened by the page does
  // not scroll to its field
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload();
  await expect(page.getByRole("button", { name: "Join a world", exact: true })).toHaveAttribute("aria-expanded", "true");
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
  // The first press of the button shows the form open already, and does not
  // shut it; the second shuts it
  const join = page.getByRole("button", { name: "Join a world", exact: true });
  await join.click();
  await expect(join).toHaveAttribute("aria-expanded", "true");
  await expect(page.getByLabel("Invitation code")).toBeFocused();
  await expect(page.getByLabel("Invitation code")).toBeInViewport();
  await join.click();
  await expect(join).toHaveAttribute("aria-expanded", "false");
  expect(person.problems).toEqual([]);
  await person.context.close();
});

test("the first screen says how to sign in, and that it is by invitation", async ({ page }) => {
  // The page's own requests, which a shared worker's are not.
  await page.addInitScript(() => localStorage.setItem("charming.model", "window"));
  await page.route("**/api/v1/auth", (route) =>
    route.fulfill({
      json: {
        sign_in: true,
        ways: [
          { id: "google", label: "Google" },
          { id: "local", label: "Email" },
        ],
        by_invitation: true,
      },
    }),
  );
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Sign in with Google" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in with Email" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeHidden();
  await expect(page.getByText("By invitation only.")).toBeVisible();
  await expect(page.getByText("A world is joined by an invitation from its GM.")).toBeVisible();

  const going = page.waitForRequest(/\/auth\/login/);
  await page.getByRole("button", { name: "Sign in with Email" }).click();
  expect(new URL((await going).url()).searchParams.get("connector")).toBe("local");
});

test("the first screen says anyone with an account may sign in, and a world is joined by invitation", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("charming.model", "window"));
  await page.route("**/api/v1/auth", (route) =>
    route.fulfill({
      json: {
        sign_in: true,
        ways: [
          { id: "google", label: "Google" },
          { id: "discord", label: "Discord" },
        ],
        by_invitation: false,
      },
    }),
  );
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Sign in with Google" })).toHaveClass(/main/);
  await expect(page.getByRole("button", { name: "Sign in with Discord" })).toBeVisible();
  await expect(page.getByText("Anyone with a Google or Discord account may sign in.")).toBeVisible();
  await expect(page.getByText("A world is joined by an invitation from its GM.")).toBeVisible();
  await expect(page.getByText("By invitation only.")).toBeHidden();
  const going = page.waitForRequest(/\/auth\/login/);
  await page.getByRole("button", { name: "Sign in with Discord" }).click();
  expect(new URL((await going).url()).searchParams.get("connector")).toBe("discord");
});

test("Dex's own page wears Charming's look, dark too, and has a way back", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /Sign in/ }).first().click();
  await page.waitForURL(/dex/);
  const back = page.getByRole("link", { name: "Back to Charming" });
  await expect(back).toBeVisible();
  // On the first screen's picture, not a plain colour of Dex's own
  expect(await page.locator("body").evaluate((e) => getComputedStyle(e).backgroundImage)).toContain("backdrop.webp");
  const theme = await page.locator('link[rel="stylesheet"][href*="styles.css"]').evaluate((l) => l.href);
  const picture = await getAs(page, new URL("backdrop.webp", theme).href);
  expect(picture.ok()).toBe(true);
  const panel = page.locator(".theme-panel");
  const paper = () => panel.evaluate((e) => getComputedStyle(e).backgroundColor);
  await page.emulateMedia({ colorScheme: "light" });
  expect(await paper()).toBe("rgb(251, 245, 230)");
  await page.emulateMedia({ colorScheme: "dark" });
  expect(await paper()).toBe("rgb(39, 33, 26)");
  // The way back reaches the first screen
  await back.click();
  await expect(page).not.toHaveURL(/dex/);
  await expect(page.getByRole("button", { name: /Sign in/ }).first()).toBeVisible();
});

test("a wrong password does not sign anyone in", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Sign in" }).click();
  await page.waitForURL(/dex/);
  await page.fill("input[name=login]", "player@example.org");
  await page.fill("input[name=password]", "not the password");
  await page.click("button[type=submit]");
  await expect(page.getByText("That email address and password do not match")).toBeVisible();
  await expect(page).toHaveURL(/dex/);
});

test("signing in lasts a reload, and signing out ends it on every device", async ({ browser }) => {
  // A user of its own, as signing out ends every session they have, which
  // would sign out other tests signed in as them at the same time
  const laptop = await signedIn(browser, "leaver");
  const phone = await signedIn(browser, "leaver");
  await expect(laptop.page.getByText("Signed in as")).toBeVisible();

  // The session is in cookies the page's script cannot read (see Sessions
  // in cookies in docs/server/signing-in.md): not in its storage, nor `document.cookie`,
  // nor what the page holds of the account
  const kept = async ({ context }) =>
    Object.fromEntries((await context.cookies()).filter((c) => c.name.startsWith("charming_")).map((c) => [c.name, c]));
  const { charming_session: session, charming_refresh: refresh } = await kept(laptop);
  expect(session).toMatchObject({ httpOnly: true, sameSite: "Strict", path: "/api/" });
  expect(refresh).toMatchObject({ httpOnly: true, sameSite: "Strict", path: "/api/v1/auth" });
  const readable = (page = laptop.page) =>
    page.evaluate(() =>
      JSON.stringify({ session: { ...sessionStorage }, local: { ...localStorage }, cookie: document.cookie, account: charming.account }),
    );
  for (const token of [session.value, refresh.value]) {
    expect(await readable()).not.toContain(token);
  }
  expect(await laptop.page.evaluate(() => document.cookie)).not.toContain("charming_");

  await laptop.page.reload();
  await expect(laptop.page.getByText("Signed in as")).toBeVisible();
  expect((await api(phone, "GET", "/me")).status).toBe(200);
  // A second window is signed in already, and so is one opened after every
  // window has gone, as the browser keeps the cookie
  const second = await laptop.context.newPage();
  await second.goto("/");
  await expect(second.getByText("Signed in as")).toBeVisible();
  await laptop.page.close();
  await second.close();
  laptop.page = await laptop.context.newPage();
  laptop.page.on("pageerror", (e) => laptop.problems.push(e.message));
  laptop.page.on("dialog", (d) => d.accept());
  await laptop.page.goto("/");
  await expect(laptop.page.getByText("Signed in as")).toBeVisible();
  // As is one whose session has run out, by its refresh token, used once:
  // the phone's, as the provider keeps one refresh token for each user of
  // a client, the last signed in
  const was = await kept(phone);
  await phone.context.clearCookies({ name: "charming_session" });
  await phone.page.reload();
  await expect(phone.page.getByText("Signed in as")).toBeVisible();
  // The page's model, in a shared worker which may outlive the reload,
  // still holds the account, so the page may show it without asking the
  // server; its next request finds the session gone and renews it
  await phone.page.evaluate(() => charming.api("/me"));
  // The session cookie is back, which only a renewal sets: its token may be
  // the one before, as a session's claims are in whole seconds and a renewal
  // in the second it was signed in makes the same one, but the refresh
  // token is new, used once
  await expect.poll(async () => Boolean((await kept(phone)).charming_session)).toBe(true);
  const renewed = await kept(phone);
  expect(renewed.charming_refresh.value).not.toBe(was.charming_refresh.value);
  expect(await readable(phone.page)).not.toContain(renewed.charming_session.value);

  // The page waits for the server before it shows the first screen
  await laptop.page.getByRole("button", { name: "Sign out" }).click();
  await expect(laptop.page.getByRole("button", { name: "Sign in" })).toBeVisible();
  // The cookies are gone with it
  expect(await kept(laptop)).toEqual({});
  await laptop.page.reload();
  await expect(laptop.page.getByRole("button", { name: "Sign in" })).toBeVisible();
  // The other device's session is ended too, and cannot be refreshed
  expect((await api(phone, "GET", "/me")).status).toBe(401);
  await phone.page.reload();
  await expect(phone.page.getByRole("button", { name: "Sign in" })).toBeVisible();
  expect(await kept(phone)).toEqual({});
  expect(laptop.problems).toEqual([]);
  expect(phone.problems).toEqual([]);
  await laptop.context.close();
  await phone.context.close();
});

test("signing out in one tab signs out the browser's other tabs at once", async ({ browser }) => {
  // A user of its own, as signing out ends every session they have
  const first = await signedIn(browser, "tabber");
  const second = await first.context.newPage();
  second.on("pageerror", (e) => first.problems.push(e.message));
  await second.goto("/");
  await expect(second.getByText("Signed in as")).toBeVisible();
  await expect(first.page.getByText("Signed in as")).toBeVisible();
  await second.getByRole("button", { name: "Sign out" }).click();
  await expect(second.getByRole("button", { name: "Sign in" })).toBeVisible();
  // The other tab, which asked for nothing, says so and is signed out
  await expect(first.page.getByRole("button", { name: "Sign in" })).toBeVisible();
  await expect(first.page.getByText("You signed out in another window")).toBeVisible();
  await expect(first.page.getByText("Signed in as")).toHaveCount(0);
  expect(first.problems).toEqual([]);
  await first.context.close();
});

test("a sign-in the server no longer renews is said as run out, in every tab", async ({ browser }) => {
  const first = await signedIn(browser, "tabber");
  const second = await first.context.newPage();
  second.on("pageerror", (e) => first.problems.push(e.message));
  await second.goto("/");
  await expect(second.getByText("Signed in as")).toBeVisible();
  // Neither the session nor its refresh token is any good, and nobody signed out
  const cookies = await first.context.cookies();
  await first.context.addCookies(
    cookies.filter((c) => /^charming_(session|refresh)$/.test(c.name)).map((c) => ({ ...c, value: "run-out" })),
  );
  await first.page.evaluate(() => charming.api("/worlds").catch(() => null));
  for (const page of [first.page, second]) {
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
    await expect(page.getByText("Your sign-in has run out. Sign in again.")).toBeVisible();
    await expect(page.getByText("You signed out in another window")).toHaveCount(0);
  }
  expect(first.problems).toEqual([]);
  await first.context.close();
});

test("a sign-in the provider will not renew is said before it runs out, and a change refused for it is said not to be done", async ({ browser }) => {
  const person = await signedIn(browser, "leaver", {
    model: "window",
    beforeSignIn: (page) => page.addInitScript(() => (window.charmingModelLimits = { renewMs: 600 })),
  });
  const { page } = person;
  await expect(page.getByText("Signed in as")).toBeVisible();
  // The provider refuses to renew, though the session still holds
  await page.route(/\/api\/v1\/auth\/refresh$/, (route) =>
    route.fulfill({ status: 401, contentType: "application/json", body: JSON.stringify({ error: "refused" }) }),
  );
  await expect(page.getByText("Your sign-in is running out and cannot be renewed.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in again" })).toBeVisible();
  // Still signed in: nothing was cut off
  await expect(page.getByText("Signed in as")).toBeVisible();
  // The session then goes: a change is refused, and said not to be done
  await page.route(/\/api\/v1\/pools$/, (route) =>
    route.fulfill({ status: 401, contentType: "application/json", body: JSON.stringify({ error: "run out" }) }),
  );
  const said = await page.evaluate(() =>
    charming.api("/pools", null, { method: "POST", body: {} }).then(
      () => "done",
      (e) => e.message,
    ),
  );
  expect(said).toContain("so that was not done");
  await expect(page.getByRole("button", { name: "Sign in", exact: true })).toBeVisible();
  await expect(page.getByText("Your sign-in has run out, so what you just did was not done.")).toBeVisible();
  expect(person.problems).toEqual([]);
  await person.context.close();
});

test("someone signed in on two devices is kept signed in on both", async ({ browser }) => {
  const renewing = {
    model: "window",
    beforeSignIn: (page) => page.addInitScript(() => (window.charmingModelLimits = { renewMs: 3000 })),
  };
  const laptop = await signedIn(browser, "leaver", renewing);
  // Dex keeps one refresh token for each user, so this ends the laptop's own
  const phone = await signedIn(browser, "leaver", renewing);
  // Each is renewed by itself, more than once, so each after the other was
  const renewals = async ({ page }) => {
    const answers = [];
    for (let n = 0; n < 3; n += 1) {
      const response = await page.waitForResponse((r) => r.url().endsWith("/api/v1/auth/refresh"));
      answers.push(response.status());
    }
    return answers;
  };
  expect(await Promise.all([renewals(laptop), renewals(phone)])).toEqual([[200, 200, 200], [200, 200, 200]]);
  for (const { page, problems, context } of [laptop, phone]) {
    await expect(page.getByText("Your sign-in is running out")).toHaveCount(0);
    await page.reload();
    await expect(page.getByText("Signed in as")).toBeVisible();
    expect(problems).toEqual([]);
    await context.close();
  }
});

test("a request signed in by the cookie, but not from the page, is refused", async ({ browser }) => {
  const gm = await signedIn(browser, "gm");
  // A form on another site cannot send `Charming-Page`; a script on this
  // origin without it is refused all the same, and with it, let through
  const status = (headers) =>
    gm.page.evaluate(
      async (headers) => (await fetch("api/v1/pools", { method: "POST", headers: { "Content-Type": "application/json", ...headers }, body: "{}" })).status,
      headers,
    );
  expect(await status({})).toBe(403);
  expect(await status({ "Charming-Page": "1" })).not.toBe(403);
  expect(gm.problems).toEqual([]);
  await gm.context.close();
});

test("a forged return from the provider signs nobody in", async ({ page }) => {
  await page.goto("/auth/callback?code=forged&state=forged");
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
  await expect(page.getByText("Your characters")).toBeHidden();
});

test("the tab wears Charming's icon, on the first screen, in a guide and on Dex's page", async ({ page }) => {
  const icons = (on) =>
    on.locator('link[rel~="icon"], link[rel="apple-touch-icon"]').evaluateAll((links) =>
      links.map((l) => ({ rel: l.rel, href: l.href, type: l.getAttribute("type") })),
    );
  const served = async (links) => {
    expect(links.length).toBeGreaterThanOrEqual(2);
    for (const { href, type } of links) {
      expect(href).not.toMatch(/^data:/);
      const got = await getAs(page, href);
      expect(got.status(), href).toBe(200);
      expect(got.headers()["content-type"], href).toMatch(/^image\/(svg\+xml|png)/);
      if (type) {
        expect(got.headers()["content-type"]).toContain(type);
      }
    }
  };
  // The first screen: an SVG, a PNG, and the home screen's
  await page.goto("/");
  const first = await icons(page);
  expect(first.map((l) => l.rel).sort()).toEqual(["apple-touch-icon", "icon", "icon"]);
  await served(first);
  // The same files in a guide
  await page.goto("/help/start");
  await served(await icons(page));
  // Dex's page, so the tab does not change as one signs in: a real SVG which
  // draws, light or dark, and a PNG
  await page.goto("/");
  await page.getByRole("button", { name: /Sign in/ }).first().click();
  await page.waitForURL(/dex/);
  const dex = await icons(page);
  expect(dex.map((l) => l.type).sort()).toEqual(["image/png", "image/svg+xml"]);
  await served(dex);
  // The mark carries its own ground, so one drawing reads on either tab bar
  const svg = await (await getAs(page, dex.find((l) => l.type === "image/svg+xml").href)).text();
  expect(svg).toContain('<rect width="64" height="64"');
});

test("the first screen says Email is for the accounts the operator made", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("charming.model", "window"));
  const ways = (list) =>
    page.route("**/api/v1/auth", (route) => route.fulfill({ json: { sign_in: true, ways: list, by_invitation: false } }));
  const email = { id: "local", label: "Email" };
  // Beside the providers, so Email is not taken for one of them
  await ways([{ id: "google", label: "Google" }, email]);
  await page.goto("/");
  const line = page.locator(".who-may");
  await expect(line).toHaveText(
    "Anyone with a Google account may sign in. Email is for accounts whoever runs this server has made. " +
      "Charming keeps your name and email, and no password.",
  );
  // On its own, it is said too
  await page.unroute("**/api/v1/auth");
  await ways([email]);
  await page.reload();
  await expect(line).toHaveText(
    "Email is for accounts whoever runs this server has made. Charming keeps your name and email, and no password.",
  );
  // No Email, and it is not mentioned
  await page.unroute("**/api/v1/auth");
  await ways([{ id: "google", label: "Google" }]);
  await page.reload();
  await expect(line).not.toContainText("Email is for");
});

test("Join a world is headed once for a player with no world, as the button's words", async ({ browser }) => {
  const person = await signedIn(browser, "player", { model: "window", viewport: { width: 1280, height: 800 } });
  const { page } = person;
  await page.route("**/api/v1/me", async (route) => {
    const answer = await passOn(route);
    route.fulfill({ response: answer, json: { ...(await answer.json()), worlds: [] } });
  });
  await page.reload();
  const join = page.getByRole("button", { name: "Join a world", exact: true });
  await expect(join).toHaveAttribute("aria-expanded", "true");
  // The form's own heading is there for a screen reader, but one pixel
  // across: the words are seen once, on the button
  const heading = page.getByRole("heading", { name: "Join a world" });
  await expect(heading).toHaveCount(1);
  const box = await heading.boundingBox();
  expect(box.width).toBeLessThanOrEqual(1);
  expect(box.height).toBeLessThanOrEqual(1);
  expect(await join.boundingBox()).toMatchObject({ height: expect.any(Number) });
  await expect(page.getByLabel("Invitation code")).toBeVisible();
  expect(person.problems).toEqual([]);
  await person.context.close();
});
