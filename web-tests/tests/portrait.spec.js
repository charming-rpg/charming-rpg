// A portrait chosen as a character is made (see A character's portrait in
// docs/engine/characters.md, and the Picture step in Kinds of step in docs/page/making-a-character.md): a game's
// `picture` step, shown by Tryout, offers the player's own pictures, takes an
// upload, or is left for later; Review and the library's card show it, and it
// goes into a world's seat and back.
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, passOn, signedIn, table, worldId } = require("./helpers");

/** A PNG of 4 by 4, of one colour. */
function png(red) {
  const zlib = require("node:zlib");
  const chunk = (type, data) => {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(zlib.crc32(body));
    return Buffer.concat([length, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(4, 0);
  head.writeUInt32BE(4, 4);
  head[8] = 8;
  head[9] = 2;
  const row = Buffer.from([0, ...Array(4).fill([red, 40, 40]).flat()]);
  const pixels = zlib.deflateSync(Buffer.concat(Array(4).fill(row)));
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", head), chunk("IDAT", pixels), chunk("IEND", Buffer.alloc(0))]);
}

const next = (page) => page.getByRole("button", { name: "Next", exact: true });

/** Goes on to a step, and sees it. */
async function onTo(page, name) {
  await next(page).click();
  await expect(page.locator(".wz-step h2")).toHaveText(name);
}

/** A Tryout character made as far as its Portrait, by the page. */
async function toPortrait(page, name) {
  await page.getByRole("button", { name: "Make a character" }).click();
  await page.getByRole("button", { name: /^Make a Tryout/ }).click();
  await page.getByLabel("Name", { exact: true }).fill(name);
  await expect(page.locator(".wz-status")).toHaveText("Saved");
  await onTo(page, "Roll");
  await page.getByRole("button", { name: "Roll 2d4, keep the highest" }).click();
  await expect(page.locator(".wz-throw")).toHaveCount(3);
  const totals = await page.locator(".wz-throw .wz-throw-total").allTextContents();
  const rolled = totals.map((t) => t.replace("= ", "").trim());
  await onTo(page, "Scores");
  for (const [i, id] of ["MIGHT", "GRACE", "WITS"].entries()) {
    await page.locator(`#wz-pick-${id}`).selectOption(rolled[i]);
    await expect(page.locator(".wz-status")).toHaveText("Saved");
  }
  await onTo(page, "Wares");
  await onTo(page, "Portrait");
}

test.describe("a portrait chosen as a character is made", () => {
  let gm, player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
  });

  test.afterEach(() => {
    for (const who of [gm, player]) {
      expect(who.problems).toEqual([]);
    }
  });

  test.afterAll(async () => {
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  test("is chosen from the player's pictures, or uploaded, or left for later, and is the character's own in a world and back", async () => {
    const { page } = player;
    await firstScreen(player);
    // One of the player's pictures, and a second to upload as the step goes
    const keep = worldId("lilac");
    const library = page.locator(".media-library");
    await library.locator("input[type=file]").setInputFiles({ name: `${keep}.png`, mimeType: "image/png", buffer: png(200) });
    await expect(library.locator(".asset-label", { hasText: keep })).toBeVisible();

    const name = worldId("Sable");
    await toPortrait(page, name);
    const step = page.locator(".wz-portrait");
    // Their own pictures are offered, none chosen; Next is how it is left for
    // later, so there is no Later beside it, and nothing to take off
    const pick = step.getByRole("button", { name: new RegExp(`^${keep}`) });
    await expect(pick).toBeVisible();
    await expect(pick).toHaveAttribute("aria-pressed", "false");
    // The game's own picture is offered beside them, Tryout's lamp, and theirs are still theirs
    await expect(step.getByRole("list", { name: "Pictures of the game" }).getByRole("button", { name: /^Lamp/ })).toHaveAttribute("aria-pressed", "false");
    await expect(step.getByRole("list", { name: "Your pictures" }).getByRole("button", { name: new RegExp(`^${keep}`) })).toBeVisible();
    await expect(step.getByRole("button", { name: "Later" })).toHaveCount(0);
    await expect(step.getByRole("button", { name: "No portrait" })).toHaveCount(0);
    // Next goes on without one, and Review says it is for later
    await onTo(page, "Story");
    await onTo(page, "Review");
    await expect(page.locator(".wz-review-portrait")).toContainText("Portrait: for later.");
    await page.locator(".wz-review-portrait").getByRole("button", { name: "Choose one" }).click();
    await expect(page.locator(".wz-step h2")).toHaveText("Portrait");

    // Chosen, it is pressed and saved, and drawn in a circle
    await pick.click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(pick).toHaveAttribute("aria-pressed", "true");
    await expect(step.getByRole("button", { name: "No portrait" })).toBeVisible();
    const thumb = await pick.locator("img").evaluate((i) => ({ w: i.getBoundingClientRect().width, h: i.getBoundingClientRect().height, natural: i.naturalWidth }));
    expect(thumb.natural).toBeGreaterThan(0);
    expect(Math.round(thumb.w)).toBe(Math.round(thumb.h));
    // Another, uploaded here, is kept in the library and chosen
    const second = worldId("ochre");
    await step.locator("input[type=file]").setInputFiles({ name: `${second}.png`, mimeType: "image/png", buffer: png(40) });
    const uploaded = step.getByRole("button", { name: new RegExp(`^${second}`) });
    await expect(uploaded).toHaveAttribute("aria-pressed", "true");
    await expect(pick).toHaveAttribute("aria-pressed", "false");
    // Not one of the library's: refused by the server, which keeps it only if it is the player's
    const draftId = await page.evaluate(() => location.hash.match(/#draft\/([0-9a-f]+)/)[1]);
    const stranger = await api(gm, "POST", "/drafts", { system: "tryout" });
    const refused = await api(gm, "PUT", `/drafts/${stranger.body.id}/steps/portrait`, {
      revision: stranger.body.revision,
      choice: { picture: { asset: (await api(player, "GET", "/assets")).body.assets[0].id } },
    });
    expect(refused.status).toBe(400);
    await api(gm, "DELETE", `/drafts/${stranger.body.id}`);

    // Review shows it, small and round
    await onTo(page, "Story");
    await onTo(page, "Review");
    const shown = page.locator(".wz-review-portrait");
    await expect(shown).toContainText(`Portrait: ${second}.`);
    const face = await shown.locator("img").evaluate((i) => ({ w: i.getBoundingClientRect().width, h: i.getBoundingClientRect().height, natural: i.naturalWidth }));
    expect(face.natural).toBeGreaterThan(0);
    expect(face.w).toBeLessThanOrEqual(96);
    expect(Math.round(face.w)).toBe(Math.round(face.h));
    await page.getByRole("button", { name: "Finish" }).click();

    // The library's card has it by its name
    const card = page.locator(".who").filter({ hasText: name });
    await expect(card.locator("img.character-portrait")).toBeVisible();
    expect(await card.locator("img.character-portrait").evaluate((i) => i.naturalWidth)).toBeGreaterThan(0);
    const library_ = (await api(player, "GET", "/characters")).body.systems.flatMap((s) => s.characters);
    const made = library_.find((c) => c.name === name);
    madeHere.push(made.id);
    expect(made.portrait).toBe((await api(player, "GET", "/assets")).body.assets.find((a) => a.label === second).id);
    expect(draftId).toBeTruthy();

    // In a world it is the seat's portrait, and what the world last says comes back
    const id = await table(gm, "tryout_turns", [player], "tryout");
    expect((await api(player, "POST", `/worlds/${id}/seats/ash`, { library: made.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${made.id}/accept`)).status).toBe(200);
    const assets = (await api(gm, "GET", `/worlds/${id}/assets`)).body.assets;
    expect(assets.map((a) => a.label)).toEqual([second]);
    expect(assets[0].portrait_of).toHaveLength(1);
    expect((await api(player, "POST", `/worlds/${id}/seats/ash/take-back`)).status).toBe(200);
    const back = (await api(player, "GET", `/characters/${made.id}`)).body;
    expect(back.portrait).toBe(made.portrait);
  });

  test("is left alone by a character made with none, and given one by an edit", async () => {
    const { page } = player;
    await firstScreen(player);
    const name = worldId("Plain");
    await toPortrait(page, name);
    await onTo(page, "Story");
    await onTo(page, "Review");
    await page.getByRole("button", { name: "Finish" }).click();
    const card = page.locator(".who").filter({ hasText: name });
    await expect(card).toBeVisible();
    await expect(card.locator("img.character-portrait")).toHaveCount(0);
    const made = (await api(player, "GET", "/characters")).body.systems.flatMap((s) => s.characters).find((c) => c.name === name);
    madeHere.push(made.id);
    expect(made.portrait).toBeUndefined();
    // An edit of a character made before it had a portrait gives it one:
    // the step is not fixed, and Upload a picture..., pressed, opens the
    // file chooser (it did nothing in an edit, as its input was disabled)
    const edit = await api(player, "POST", `/characters/${made.id}/edit`);
    expect(edit.status).toBe(201);
    await page.goto(`/#draft/${edit.body.id}/portrait`);
    await page.reload();
    await expect(page.locator(".wz-step h2")).toHaveText("Portrait");
    await expect(page.locator(".wz-fixed")).toHaveCount(0);
    const step = page.locator(".wz-portrait");
    const label = worldId("teal");
    const chooser = page.waitForEvent("filechooser");
    await step.getByRole("button", { name: "Upload a picture..." }).click();
    await (await chooser).setFiles({ name: `${label}.png`, mimeType: "image/png", buffer: png(70) });
    const uploaded = step.getByRole("button", { name: new RegExp(`^${label}`) });
    await expect(uploaded).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".wz-note")).toHaveText(`${name} has the portrait now.`);
    const given = (await api(player, "GET", `/characters/${made.id}`)).body;
    expect(given.portrait).toBeTruthy();
    // Review shows it, and No portrait takes it off again
    await page.goto(`/#draft/${edit.body.id}/review`);
    await page.reload();
    await expect(page.locator(".wz-review-portrait img")).toBeVisible();
    await page.locator(".wz-review-portrait").getByRole("button", { name: "Change" }).click();
    await step.getByRole("button", { name: "No portrait" }).click();
    await expect(page.locator(".wz-note")).toHaveText(`${name} has no portrait now.`);
    await expect(uploaded).toHaveAttribute("aria-pressed", "false");
    expect((await api(player, "GET", `/characters/${made.id}`)).body.portrait).toBeUndefined();
    await api(player, "DELETE", `/drafts/${edit.body.id}`);
  });

  test("Upload a picture... is a real button, pressed from the keyboard, and the sheet beside the step shows the portrait chosen", async () => {
    const { page } = player;
    await firstScreen(player);
    const name = worldId("Keys");
    await toPortrait(page, name);
    const step = page.locator(".wz-portrait");
    const upload = step.getByRole("button", { name: "Upload a picture..." });
    await expect(upload).toBeVisible();
    // Its file input is not a stop of its own in the Tab order
    await expect(step.locator("input[type=file]")).toHaveAttribute("tabindex", "-1");
    await upload.focus();
    const chooser = page.waitForEvent("filechooser");
    await page.keyboard.press("Enter");
    const label = worldId("keys");
    await (await chooser).setFiles({ name: `${label}.png`, mimeType: "image/png", buffer: png(120) });
    const uploaded = step.getByRole("button", { name: new RegExp(`^${label}`) });
    await expect(uploaded).toHaveAttribute("aria-pressed", "true");
    // The sheet beside the maker's steps, where the game has one, shows it
    // beside the title
    const sheet = page.locator(".sheet .sheet-portrait:visible").first();
    if (await page.locator(".wz.with-form").count()) {
      await expect(sheet).toBeVisible();
      await expect(sheet).toHaveAttribute("src", /^files\//);
    }
    const draft = await page.evaluate(() => location.hash.match(/#draft\/([0-9a-f]+)/)[1]);
    await api(player, "DELETE", `/drafts/${draft}`);
    const mine = (await api(player, "GET", "/assets")).body.assets.find((a) => a.label === label);
    if (mine) {
      await api(player, "DELETE", `/assets/${mine.id}`);
    }
  });

  test("says before Upload that one in no world can keep no picture, and Next is plain", async ({ browser }) => {
    const who = await signedIn(browser, "player", { model: "window" });
    const { page } = who;
    // The test server holds no one to the lock, so the server's answers are stood in for
    await page.route((url) => url.pathname.endsWith("/api/v1/auth"), async (route) => {
      const said = await (await passOn(route)).json();
      await route.fulfill({ json: { ...said, locked_to: 3 } });
    });
    await page.route((url) => url.pathname.endsWith("/api/v1/assets"), (route) => (route.request().method() === "GET" ? route.fulfill({ json: { assets: [] } }) : route.continue()));
    await firstScreen(who);
    const name = worldId("Locked");
    await toPortrait(page, name);
    const step = page.locator(".wz-portrait");
    // Tryout offers pictures of its own, so the line says one of their own comes later
    await expect(step).toContainText("You can add a portrait of your own once you have joined a world, from Edit.");
    await expect(step.getByRole("button", { name: /^Lamp/ })).toBeVisible();
    await expect(step.getByRole("button", { name: "Upload a picture..." })).toHaveCount(0);
    await expect(step.locator("input[type=file]")).toHaveCount(0);
    await expect(step).not.toContainText("You have no pictures yet");
    await onTo(page, "Story");
    await onTo(page, "Review");
    const draft = await page.evaluate(() => location.hash.match(/#draft\/([0-9a-f]+)/)[1]);
    await api(who, "DELETE", `/drafts/${draft}`);
    expect(who.problems).toEqual([]);
    await who.context.close();
  });

  test("a newcomer in no world chooses one of the game's own pictures, as no file of theirs, and it is drawn on the card and the sheet", async ({ browser }) => {
    const who = await signedIn(browser, "player", { model: "window" });
    const { page } = who;
    // The test server holds no one to the lock, so the server's answers are stood in for
    await page.route((url) => url.pathname.endsWith("/api/v1/auth"), async (route) => {
      const said = await (await passOn(route)).json();
      await route.fulfill({ json: { ...said, locked_to: 3 } });
    });
    await page.route((url) => url.pathname.endsWith("/api/v1/assets"), (route) => (route.request().method() === "GET" ? route.fulfill({ json: { assets: [] } }) : route.continue()));
    await firstScreen(who);
    const name = worldId("Newcomer");
    await toPortrait(page, name);
    // A ware chosen, whose picture is offered too, which the game's own `of` reads
    const draft = await page.evaluate(() => location.hash.match(/#draft\/([0-9a-f]+)/)[1]);
    const now = await api(who, "GET", `/drafts/${draft}`);
    const picked = await api(who, "PUT", `/drafts/${draft}/steps/wares`, { revision: now.body.revision, choice: { picked: { chosen: ["rope"] } } });
    expect(picked.status).toBe(200);
    await page.reload();
    const step = page.locator(".wz-portrait");
    const game = step.getByRole("list", { name: "Pictures of the game" });
    await expect(game.getByRole("button")).toHaveText([/^Rope/, /^Lamp/]);
    await expect(step.getByRole("button", { name: "Upload a picture..." })).toHaveCount(0);
    await expect(step).toContainText("You can add a portrait of your own once you have joined a world, from Edit.");
    // Drawn in a circle, from the game's own art
    const thumb = await game.getByRole("button", { name: /^Rope/ }).locator("img").evaluate((i) => ({ w: i.getBoundingClientRect().width, h: i.getBoundingClientRect().height, natural: i.naturalWidth, src: i.getAttribute("src") }));
    expect(thumb.src).toBe("art/tryout/rope.webp");
    expect(thumb.natural).toBeGreaterThan(0);
    expect(Math.round(thumb.w)).toBe(Math.round(thumb.h));
    // A picture the draft does not offer is refused by the server
    const refused = await api(who, "PUT", `/drafts/${draft}/steps/portrait`, { revision: (await api(who, "GET", `/drafts/${draft}`)).body.revision, choice: { picture: { asset: "art:ghost.webp" } } });
    expect(refused.status).toBeGreaterThanOrEqual(400);
    await game.getByRole("button", { name: /^Rope/ }).click();
    await expect(page.locator(".wz-status")).toHaveText("Saved");
    await expect(game.getByRole("button", { name: /^Rope/ })).toHaveAttribute("aria-pressed", "true");
    await expect(step.getByRole("button", { name: "No portrait" })).toBeVisible();
    // The sheet beside the step, and Review, show it
    if (await page.locator(".wz.with-form").count()) {
      await expect(page.locator(".sheet .sheet-portrait:visible").first()).toHaveAttribute("src", "art/tryout/rope.webp");
    }
    await onTo(page, "Story");
    await onTo(page, "Review");
    await expect(page.locator(".wz-review-portrait")).toContainText("Portrait: Rope.");
    expect(await page.locator(".wz-review-portrait img").evaluate((i) => i.naturalWidth)).toBeGreaterThan(0);
    await page.getByRole("button", { name: "Finish" }).click();

    // The library's card draws it from the game's art, and it took no library room
    const card = page.locator(".who").filter({ hasText: name });
    await expect(card.locator("img.character-portrait")).toBeVisible();
    await expect(card.locator("img.character-portrait")).toHaveAttribute("src", "/art/tryout/rope.webp");
    expect(await card.locator("img.character-portrait").evaluate((i) => i.naturalWidth)).toBeGreaterThan(0);
    const made = (await api(who, "GET", "/characters")).body.systems.flatMap((s) => s.characters).find((c) => c.name === name);
    expect(made.portrait).toBe("art:rope.webp");
    expect(made.portrait_url).toBe("/art/tryout/rope.webp");
    expect((await api(who, "GET", "/assets")).body.assets.some((a) => a.label === "Rope")).toBe(false);

    // In a world it is the seat's portrait, on its sheet (as the token, People and Print draw any world picture), and comes back as the game's picture
    const id = await table(gm, "tryout_turns", [who], "tryout");
    expect((await api(who, "POST", `/worlds/${id}/seats/ash`, { library: made.id })).status).toBe(200);
    expect((await api(gm, "POST", `/worlds/${id}/offers/${made.id}/accept`)).status).toBe(200);
    const assets = (await api(gm, "GET", `/worlds/${id}/assets`)).body.assets;
    expect(assets.map((a) => [a.label, a.source])).toEqual([["Rope", "art:rope.webp"]]);
    expect(assets[0].portrait_of).toHaveLength(1);
    await enter(who, id);
    await who.page.getByRole("button", { name: "Sheet", exact: true }).click();
    const sheet = who.page.getByRole("dialog");
    await expect(sheet.locator(".sheet-head .sheet-portrait")).toBeVisible();
    expect(await sheet.locator(".sheet-head .sheet-portrait").evaluate((i) => i.naturalWidth)).toBeGreaterThan(0);
    expect((await api(who, "POST", `/worlds/${id}/seats/ash/take-back`)).status).toBe(200);
    expect((await api(who, "GET", `/characters/${made.id}`)).body.portrait).toBe("art:rope.webp");
    expect((await api(who, "GET", "/assets")).body.assets).toEqual([]);
    await api(who, "DELETE", `/characters/${made.id}`);
    expect(who.problems).toEqual([]);
    await who.context.close();
  });

  test("tells a player whose library is full what happened and the way out, and the step is still finished", async () => {
    const { page } = player;
    await firstScreen(player);
    const name = worldId("Full");
    await toPortrait(page, name);
    // Fill the library, as a player's own 200 pictures do, with distinct tiny ones
    const bytes = [];
    for (let red = 0; red < 200; red++) {
      bytes.push(png(red).toString("base64"));
    }
    const made = await page.evaluate(async (all) => {
      const ids = [];
      for (const [i, b64] of all.entries()) {
        const body = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
        const r = await fetch(`/api/v1/assets?label=fill${i}`, { method: "POST", headers: { "Charming-Page": "1", "Idempotency-Key": crypto.randomUUID() }, body });
        if (r.status !== 201 && r.status !== 200) {
          break;
        }
        ids.push((await r.json()).id);
      }
      return ids;
    }, bytes);
    const said = "as many as it can; remove one first";
    const step = page.locator(".wz-portrait");
    await step.locator("input[type=file]").setInputFiles({ name: "late.png", mimeType: "image/png", buffer: png(250) });
    const note = page.locator(".wz-note");
    await expect(note).toContainText("This picture was not kept");
    await expect(note).toContainText(said);
    await expect(note).toContainText("Remove a picture or sound under Pictures and sounds on the first screen");
    await expect(note).toContainText("press Next to go on without a portrait");
    // The step goes on, with no portrait
    await onTo(page, "Story");
    await onTo(page, "Review");
    await expect(page.locator(".wz-review-portrait")).toContainText("Portrait: for later.");
    const draft = await page.evaluate(() => location.hash.match(/#draft\/([0-9a-f]+)/)[1]);
    await api(player, "DELETE", `/drafts/${draft}`);
    for (const id of made) {
      await api(player, "DELETE", `/assets/${id}`);
    }
  });

  test("fits the screen on a phone and at a desk", async ({ browser }) => {
    for (const viewport of [{ width: 390, height: 844 }, { width: 1366, height: 768 }]) {
      const who = await signedIn(browser, "player", { viewport });
      const { page } = who;
      await firstScreen(who);
      // a long name, as a file's often is
      const label = `${worldId("Dusk")}-underbough-portrait`;
      const library = page.locator(".media-library");
      await library.locator("input[type=file]").setInputFiles({ name: `${label}.png`, mimeType: "image/png", buffer: png(90) });
      await expect(library.locator(".asset-label", { hasText: label })).toBeVisible();
      const name = worldId("Look");
      await toPortrait(page, name);
      await page.locator(".wz-portrait").getByRole("button", { name: new RegExp(`^${label}`) }).click();
      await expect(page.locator(".wz-status")).toHaveText("Saved");
      // Its name is on one line under it, cut short, not broken a few letters at a time
      // with its whole name to point at
      const named = page.locator(`.wz-portrait-label[title="${label}"]`);
      const lines = await named.evaluate((e) => e.getBoundingClientRect().height / parseFloat(getComputedStyle(e).lineHeight));
      expect(lines).toBeLessThan(1.5);
      // Nothing goes past the screen's edge
      const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(over).toBeLessThanOrEqual(0);
      const box = await page.locator(".wz-portrait").boundingBox();
      expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
      await page.screenshot({ path: `test-results/portrait-step-${viewport.width}.png` });
      await onTo(page, "Story");
      await onTo(page, "Review");
      await page.screenshot({ path: `test-results/portrait-review-${viewport.width}.png` });
      const outside = await page.locator(".wz-review-portrait").boundingBox();
      expect(outside.x + outside.width).toBeLessThanOrEqual(viewport.width);
      const mine = (await api(who, "GET", "/drafts")).body;
      for (const d of mine.drafts ?? mine) {
        if (d.id) {
          await api(who, "DELETE", `/drafts/${d.id}`);
        }
      }
      expect(who.problems).toEqual([]);
      await who.context.close();
    }
  });
});
