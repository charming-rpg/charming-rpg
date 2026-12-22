const { expect, test } = require("@playwright/test");
const { api, play, settled, signedIn, table } = require("./helpers");

// A player's turn at a desk, at a glance (see Playing in docs/page/playing.md): on their
// turn the first action is in sight without scrolling, with the map, though
// the GM is playing sound and the player has a large portrait, and Move is
// listed under its budget's heading, as what its walk spends. `duel_phone`
// has Red among three foes, with Sprint, which spends Feints as it walks.

/** A PNG of 4 by 4, of one colour. */
function png() {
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
  const row = Buffer.from([0, ...Array(4).fill([200, 40, 40]).flat()]);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", head),
    chunk("IDAT", zlib.deflateSync(Buffer.concat(Array(4).fill(row)))),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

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

/** Posts bytes, as whoever is signed in on this page. */
function upload({ page }, path, buffer, type) {
  return page.evaluate(
    async ([path, base64, type]) => {
      const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
      const answer = await fetch(`/api/v1${path}`, {
        method: "POST",
        headers: { "Charming-Page": "1", "Content-Type": type, "Idempotency-Key": crypto.randomUUID() },
        body: bytes,
      });
      return { status: answer.status, body: await answer.json().catch(() => null) };
    },
    [path, buffer.toString("base64"), type],
  );
}

const top = async (locator) => Math.round((await locator.boundingBox()).y);

test.describe("a player's turn at a desk", () => {
  test.describe.configure({ mode: "serial" });
  let gm, player, id;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
    player = await signedIn(browser, "player", { viewport: { width: 1366, height: 768 } });
    id = await table(gm, "duel_phone", [player]);
    await play(player, id, "Red");
    // The GM plays sound, and Red has a portrait
    const rain = await upload(gm, `/worlds/${id}/assets?label=rain`, wav(), "audio/wav");
    expect(rain.status).toBe(201);
    const played = await api(gm, "PUT", `/worlds/${id}/sound/ambience`, { asset: rain.body.id, again: true });
    expect(played.status).toBe(200);
    const kept = await upload(player, "/assets?label=face", png(), "image/png");
    expect(kept.status).toBe(201);
    const brought = await api(player, "POST", `/worlds/${id}/assets/from`, { from: kept.body.id });
    expect(brought.status).toBe(201);
    const face = await api(player, "POST", `/worlds/${id}/portrait`, { asset: brought.body.id });
    expect(face.status).toBe(200);
    const started = await api(gm, "POST", `/worlds/${id}/encounters/current`, { start: true });
    expect(started.status).toBe(200);
    for (let i = 0; i < 12; i++) {
      const { turns, time_request: waiting } = (await api(gm, "GET", `/worlds/${id}`)).body;
      if (waiting) {
        await api(gm, "POST", `/worlds/${id}/time`, { kind: "approve" });
      } else if (turns.order[turns.current] === "Red") {
        break;
      } else {
        await api(gm, "POST", `/worlds/${id}/turn`, { kind: "end" });
      }
    }
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
    await player.context.close();
  });

  for (const [width, height] of [[1366, 768], [1440, 900], [1920, 1080]]) {
    test(`the first action is in sight, with the map, at ${width}x${height}`, async () => {
      const { page } = player;
      await page.setViewportSize({ width, height });
      await expect(page.locator(".turn-order.theirs, .your-turn").first()).toBeVisible();
      await settled(page);
      // What the layout holds: sound and a portrait are on the page
      await expect(page.locator(".shown-panel .portrait-large")).toBeAttached();
      const first = page.locator(".actions .cost-group button").first();
      await expect(first).toBeVisible();
      await page.screenshot({ path: `${process.env.CHARMING_WEB_RESULTS}/turn-glance-${width}.png` });
      const y = await top(first);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y + (await first.boundingBox()).height).toBeLessThanOrEqual(height);
      // and with the map, where it can be used
      const stage = await page.locator(".map-stage").boundingBox();
      expect(stage.y).toBeGreaterThanOrEqual(0);
      expect(stage.y + Math.min(stage.height, 300)).toBeLessThanOrEqual(height);
      expect(stage.height).toBeGreaterThanOrEqual(300);
    });
  }

  test("Move is under its budget's heading, as what its walk spends", async () => {
    const { page } = player;
    await page.setViewportSize({ width: 1440, height: 900 });
    const feints = page.locator(".actions .cost-group", { has: page.getByRole("heading", { name: "Feints" }) });
    await expect(feints.getByRole("button", { name: /^Sprint/ })).toBeVisible();
    const other = page.locator(".actions .cost-group.other");
    await expect(other.getByRole("button", { name: /^Sprint/ })).toHaveCount(0);
  });
});
