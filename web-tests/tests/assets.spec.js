const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, gmTab, play, signedIn, table } = require("./helpers");

// Pictures and sounds (see Assets in a world in docs/server/api-server.md): a library of your own, a picture
// shown to one player, a portrait on a token, and sound for the table.

/** A PNG of 4 by 4, of one colour. */
function png(red = 200) {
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
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", head),
    chunk("IDAT", pixels),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
const PNG = png();

/** A second of silence, as a WAV. */
function wav() {
  const data = Buffer.alloc(16000);
  const head = Buffer.alloc(44);
  head.write("RIFF", 0);
  head.writeUInt32LE(36 + data.length, 4);
  head.write("WAVEfmt ", 8);
  head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20);
  head.writeUInt16LE(1, 22);
  head.writeUInt32LE(8000, 24);
  head.writeUInt32LE(16000, 28);
  head.writeUInt16LE(2, 32);
  head.writeUInt16LE(16, 34);
  head.write("data", 36);
  head.writeUInt32LE(data.length, 40);
  return Buffer.concat([head, data]);
}

test.describe("pictures and sounds", () => {
  let gm, player, player2;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player");
    player2 = await signedIn(browser, "player2");
  });

  test.afterEach(() => {
    for (const who of [gm, player, player2]) {
      expect(who.problems).toEqual([]);
    }
  });

  test.afterAll(async () => {
    for (const who of [gm, player, player2]) {
      await who.context.close();
    }
  });

  /** Uploads a file to the GM's tab, and waits for its card. */
  async function gmUpload(name, mimeType, buffer, label) {
    await gmTab(gm, "Pictures and sounds");
    await gm.page.locator(".media-panel input[type=file]").setInputFiles({ name, mimeType, buffer });
    await expect(gm.page.locator(".media-panel .asset-label", { hasText: label })).toBeVisible();
  }

  test("a player keeps a picture in their library, and makes it their portrait", async () => {
    await firstScreen(player);
    const library = player.page.locator(".media-library");
    await expect(library.getByRole("heading", { name: "Pictures and sounds" })).toBeVisible();
    const name = `pip${Date.now()}`;
    await library.locator("input[type=file]").setInputFiles({ name: `${name}.png`, mimeType: "image/png", buffer: PNG });
    await expect(library.locator(".asset-label", { hasText: name })).toBeVisible();
    await expect(library.getByText(`${name}.png: added.`)).toBeVisible();
    // Not a picture is refused, and says why
    await library.locator("input[type=file]").setInputFiles({ name: "x.svg", mimeType: "image/svg+xml", buffer: Buffer.from("<svg/>") });
    await expect(library.getByText(/x\.svg: That is not a picture or a sound/)).toBeVisible();

    const id = await table(gm, "duel_square", [player]);
    await play(player, id, "Red");
    const shown = player.page.locator(".shown-panel");
    await shown.getByRole("button", { name: "Choose your portrait..." }).click();
    const choosing = player.page.getByRole("dialog");
    await choosing.getByRole("button", { name: `Use ${name}` }).click();
    await expect(choosing).toBeHidden();
    await expect(shown.locator(".portrait-large")).toBeVisible();
    // On Red's token, cut to its circle
    await expect(player.page.locator(".token image.token-portrait")).toHaveCount(1);

    // The GM sees it, sent by Red, and Red's face on the token
    await enter(gm, id);
    await gmTab(gm, "Pictures and sounds");
    await expect(gm.page.locator(".media-panel .asset-card", { hasText: name })).toContainText("Portrait of Red");
    // A portrait is offered for who could have a face, not a map
    await gm.page.getByRole("button", { name: `Make ${name} a portrait` }).click();
    const offered = await gm.page.getByRole("dialog").getByLabel("Portrait of").locator("option").allInnerTexts();
    expect(offered).toContain("Red");
    expect(offered.some((o) => /square/i.test(o))).toBe(false);
    await gm.page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  });

  test("a character's sheet shows its portrait at its head, and Portrait... sets it", async () => {
    await firstScreen(player);
    const library = player.page.locator(".media-library");
    const name = `ash${Date.now()}`;
    await library.locator("input[type=file]").setInputFiles({ name: `${name}.png`, mimeType: "image/png", buffer: PNG });
    await expect(library.locator(".asset-label", { hasText: name })).toBeVisible();
    const id = await table(gm, "vigil_night", [player], "vigil");
    await play(player, id, "Ash");
    await player.page.getByRole("button", { name: "Sheet", exact: true }).click();
    const sheet = player.page.getByRole("dialog");
    // None yet: its player may set one, beside the title
    await expect(sheet.locator(".sheet-head").getByRole("button", { name: "Portrait..." })).toBeVisible();
    await expect(sheet.locator(".sheet-head .sheet-portrait")).toHaveCount(0);
    await sheet.getByRole("button", { name: "Portrait..." }).click();
    await sheet.getByRole("button", { name: `Use ${name}` }).click();
    // Back on the sheet, with the portrait at its head
    await expect(sheet.locator(".sheet-head .sheet-portrait")).toBeVisible();
    await expect(sheet.locator(".sheet-tabs, .sheet-body").first()).toBeVisible();
    await sheet.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/sheet-portrait.png` });
    const head = await sheet.locator(".sheet-head").boundingBox();
    expect(head.height).toBeLessThan(80);
    await player.page.setViewportSize({ width: 390, height: 800 });
    await sheet.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/sheet-portrait-phone.png` });
    await player.page.setViewportSize({ width: 1280, height: 720 });
    // Taken off again, from the same place
    await sheet.getByRole("button", { name: "Portrait..." }).click();
    await sheet.getByRole("button", { name: "No portrait" }).click();
    await expect(sheet.locator(".sheet-head .sheet-portrait")).toHaveCount(0);
    await expect(sheet.locator(".sheet-tabs, .sheet-body").first()).toBeVisible();
  });

  /** A site of the test's own, serving a picture, which the server reaches as
   * host.docker.internal (web-tests/links.yml). */
  async function pictureSite() {
    const http = require("node:http");
    const site = http.createServer((request, response) => {
      response.writeHead(200, { "content-type": "image/png" });
      response.end(request.url.startsWith("/red") ? png(220) : png(30));
    });
    await new Promise((done) => site.listen(0, "0.0.0.0", done));
    const at = (name) => `http://host.docker.internal:${site.address().port}/${name}`;
    return { at, close: () => site.close() };
  }

  test("the GM adds a picture by its address from inside the world", async () => {
    const site = await pictureSite();
    try {
      const id = await table(gm, "duel_square", []);
      await enter(gm, id);
      await gmTab(gm, "Pictures and sounds");
      await gm.page.getByRole("button", { name: "Add by address..." }).click();
      const dialog = gm.page.getByRole("dialog");
      // Named for its file when no label is given
      await dialog.getByLabel("Address").fill(site.at("fen-map.png"));
      await dialog.getByRole("button", { name: "Fetch it" }).click();
      await expect(gm.page.locator(".media-panel .asset-label", { hasText: "fen-map" })).toBeVisible();
      await expect(dialog).toBeHidden();
      // With a label of its own
      await gm.page.getByRole("button", { name: "Add by address..." }).click();
      await dialog.getByLabel("Address").fill(site.at("red.png"));
      await dialog.getByLabel("Label").fill("Map of the fen");
      await dialog.getByRole("button", { name: "Fetch it" }).click();
      await expect(gm.page.locator(".media-panel .asset-label", { hasText: "Map of the fen" })).toBeVisible();
      // One which is no good says why, and stays to be mended
      await gm.page.getByRole("button", { name: "Add by address..." }).click();
      await dialog.getByLabel("Address").fill("ftp://example.org/x.png");
      await dialog.getByRole("button", { name: "Fetch it" }).click();
      await expect(dialog).toContainText("https: and http:");
      await dialog.getByRole("button", { name: "Cancel" }).click();
    } finally {
      site.close();
    }
  });

  test("a layer's picture is chosen from the world, by address or by file, in the page's own control", async () => {
    const site = await pictureSite();
    try {
      const id = await table(gm, "duel_square", []);
      const { maps } = (await api(gm, "GET", `/worlds/${id}/maps`)).body;
      const map = maps[0].id;
      await api(gm, "POST", `/worlds/${id}/edits`, { kind: "layer", map, name: "plan", add: { label: "Plan" } });
      await enter(gm, id);
      await gmUpload("rain.png", "image/png", PNG, "rain");
      const { page } = gm;
      await gmTab(gm, "Map");
      await page.locator(".map-toolbar").getByRole("button", { name: "Layers", exact: true }).click();
      // No bare file input on the row: a button opens the chooser
      await expect(page.locator(".map-layer-row input[type=file]")).toHaveCount(0);
      const painted = (locator) => locator.evaluate((c) => c.getContext("2d").getImageData(0, 0, c.width, c.height).data.some((v, i) => i % 4 === 3 && v > 0));
      const layer = page.locator('.map-layer[data-layer="plan"] canvas');

      // One of the world's
      await page.getByRole("button", { name: "Picture for Plan" }).click();
      const dialog = page.getByRole("dialog");
      await dialog.getByRole("button", { name: "Use rain" }).click();
      await expect(dialog).toBeHidden();
      await expect.poll(() => painted(layer)).toBe(true);

      // One by its address, kept in the world too
      await page.getByRole("button", { name: "Picture for Plan" }).click();
      await dialog.getByLabel("Address").fill(site.at("red.png"));
      await dialog.getByLabel("Label").fill("Plan of the hold");
      await dialog.getByRole("button", { name: "Fetch it" }).click();
      await expect(dialog).toBeHidden();
      const held = (await api(gm, "GET", `/worlds/${id}/assets`)).body.assets;
      const plan = held.find((a) => a.label === "Plan of the hold");
      expect(plan).toBeTruthy();
      const layers = (await api(gm, "GET", `/worlds/${id}/maps/${map}`)).body.layers;
      expect(layers.find((l) => l.name === "plan").picture.asset).toBe(plan.id);
    } finally {
      site.close();
    }
  });

  test("a picture shown to one player reaches them, and not the other", async () => {
    const id = await table(gm, "duel_night", [player, player2]);
    await play(player, id, "Red");
    await play(player2, id, "Blue");
    await enter(gm, id);
    await gmUpload("plan.png", "image/png", PNG, "plan");
    await gm.page.getByRole("button", { name: "Show plan to..." }).click();
    const dialog = gm.page.getByRole("dialog");
    // The secret way is the main one, and wants someone ticked
    const ticked = dialog.getByRole("button", { name: "Show to those ticked" });
    await expect(ticked).toHaveClass(/main/);
    await expect(ticked).toBeDisabled();
    await dialog.getByLabel("Red").check();
    await dialog.getByRole("button", { name: "Show to those ticked" }).click();
    await expect(gm.page.locator(".media-panel .asset-card", { hasText: "plan" })).toContainText("Shown to Red");

    await expect(player.page.getByRole("dialog", { name: "The GM shows you: plan" })).toBeVisible();
    await player.page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
    await expect(player.page.locator(".shown-panel figcaption", { hasText: "plan" })).toBeVisible();
    // The picture itself comes, from the files' own origin where the server
    // has one (CHARMING_WEB_TEST_FILES=s3 in scripts/test-web.sh)
    const picture = player.page.locator(".shown-panel figure", { hasText: "plan" }).locator("img");
    await expect.poll(() => picture.evaluate((img) => img.complete && img.naturalWidth)).toBe(4);
    const src = await picture.evaluate((img) => img.currentSrc);
    const origin = process.env.CHARMING_WEB_FILES_ORIGIN;
    expect(new URL(src).origin).toBe(new URL(origin || process.env.CHARMING_WEB_URL).origin);
    await expect(player.page.locator(".log")).toContainText("The GM shows a picture: plan.");
    // Blue has none of it
    await expect(player2.page.locator(".shown-panel")).toContainText("Nothing yet");
    await expect(player2.page.getByRole("dialog")).toBeHidden();
    await expect(player2.page.locator(".log")).not.toContainText("plan");

    // Hidden again, it goes from Red's Shown
    await gm.page.getByRole("button", { name: "Hide plan" }).click();
    await expect(player.page.locator(".shown-panel")).toContainText("Nothing yet");
  });

  test("a picture shown to a player fills their Shown box below Actions, at a desktop width and a phone's", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmUpload("note.png", "image/png", PNG, "note");
    const actions = player.page.locator("section.actions");
    const shown = player.page.locator(".shown-panel");
    const place = async () => ({ actions: (await actions.boundingBox()).y, shown: (await shown.boundingBox()).y });
    await expect(shown).toContainText("Nothing yet");
    for (const size of [{ width: 1280, height: 800 }, { width: 390, height: 844 }]) {
      await player.page.setViewportSize(size);
      const before = await place();
      expect(before.actions).toBeLessThan(before.shown);
    }
    await gm.page.getByRole("button", { name: "Show note to..." }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("Red").check();
    await dialog.getByRole("button", { name: "Show to those ticked" }).click();
    await player.page.getByRole("dialog", { name: "The GM shows you: note" }).getByRole("button", { name: "Close" }).click();
    await expect(shown.locator("figcaption", { hasText: "note" })).toBeVisible();
    for (const size of [{ width: 1280, height: 800 }, { width: 390, height: 844 }]) {
      await player.page.setViewportSize(size);
      const after = await place();
      // Still below the actions, which have not moved down for it
      expect(after.actions).toBeLessThan(after.shown);
    }
  });

  test("the GM removes a picture, unless it is still in use, and is told what uses it", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmUpload("scrap.png", "image/png", PNG, "scrap");
    const card = gm.page.locator(".media-panel .asset-card", { hasText: "scrap" });
    const dialog = gm.page.getByRole("dialog");

    // Shown to Red, it is in use, and the page says what to do first
    await gm.page.getByRole("button", { name: "Show scrap to..." }).click();
    await dialog.getByLabel("Red").check();
    await dialog.getByRole("button", { name: "Show to those ticked" }).click();
    await expect(card).toContainText("Shown to Red");
    await gm.page.getByRole("button", { name: "Remove scrap" }).click();
    await dialog.getByRole("button", { name: "Remove it" }).click();
    await expect(dialog).toContainText("it is shown to players (hide it first)");
    await dialog.getByRole("button", { name: "Keep it" }).click();
    await expect(card).toBeVisible();

    // Hidden, it goes, and everyone reads their pictures again
    await gm.page.getByRole("button", { name: "Hide scrap" }).click();
    await expect(card).not.toContainText("Shown to");
    await gm.page.getByRole("button", { name: "Remove scrap" }).click();
    await dialog.getByRole("button", { name: "Remove it" }).click();
    await expect(dialog).toBeHidden();
    await expect(card).toHaveCount(0);
  });

  test("the GM plays a sound, and sees who has their sound on", async () => {
    const id = await table(gm, "duel_night", [player]);
    await play(player, id, "Red");
    await enter(gm, id);
    await gmUpload("rain.wav", "audio/wav", wav(), "rain");
    await gm.page.getByRole("button", { name: "Play rain" }).click();
    const dialog = gm.page.getByRole("dialog");
    await dialog.getByLabel("On").selectOption("ambience");
    await dialog.getByRole("button", { name: "Play for the table" }).click();
    await expect(gm.page.locator(".sound-channel", { hasText: "Ambience" })).toContainText("rain, again and again");

    // The player is asked to turn it on, and the GM sees they have
    await player.page.getByRole("button", { name: "Turn sound on" }).first().click();
    await expect(player.page.locator(".sound-bar")).toHaveCount(0);
    await expect(player.page.getByLabel("Your volume for Ambience")).toBeVisible();
    // Told as it changes, with no reload (a play-test found it stale)
    await expect(gm.page.locator(".sound-listening")).toContainText(/Sound on: (?!nobody)/);

    // A sound played once stops showing as it ends
    await gm.page.getByRole("button", { name: "Play rain" }).click();
    await dialog.getByLabel("On").selectOption("effects");
    await dialog.getByLabel("Again and again").uncheck();
    await dialog.getByRole("button", { name: "Play for the table" }).click();
    await expect(gm.page.locator(".sound-channel", { hasText: "Effects" })).toContainText("rain, once");
    await expect(gm.page.locator(".sound-channel", { hasText: "Effects" })).toContainText("nothing", { timeout: 5000 });

    await gm.page.getByRole("button", { name: "Stop Ambience" }).click();
    await expect(gm.page.locator(".sound-channel", { hasText: "Ambience" })).toContainText("nothing");
    await expect(player.page.locator(".shown-panel")).toContainText("No sound is playing.");
  });
});
