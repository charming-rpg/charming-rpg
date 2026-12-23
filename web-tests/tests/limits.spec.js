// What the page does with the server's limits for those signed in (see
// Limits for those signed in in docs/server/api-server.md): a long list read whole from its
// pages, and a refused stream's reason said. The windows keep their own
// model here, so the test sees and changes what the page asks (see The local
// model in docs/page/module.md).
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, passOn, signedIn, table, worldId } = require("./helpers");

test.describe("limits for those signed in", () => {
  let gm, player;
  const madeHere = [];

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm", { model: "window" });
    player = await signedIn(browser, "player", { model: "window" });
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
    expect(player.problems).toEqual([]);
  });

  test.afterAll(async () => {
    for (const id of madeHere) {
      await api(player, "DELETE", `/characters/${id}`);
    }
    await gm.context.close();
    await player.context.close();
  });

  test("a library the server gives in two pages is shown whole", async () => {
    const names = [];
    for (let n = 0; n < 3; n++) {
      const name = worldId("Paged");
      const made = await api(player, "POST", "/characters", { system: "duel", name, attributes: { LIF: { kind: "number", value: "9" } } });
      expect(made.status).toBe(201);
      madeHere.push(made.body.id);
      names.push(name);
    }
    const asked = [];
    await player.page.route(
      (url) => url.pathname.endsWith("/api/v1/characters") && !url.searchParams.has("system"),
      async (route) => {
        const url = new URL(route.request().url());
        asked.push(url.search);
        url.search = "";
        const whole = await (await passOn(route, { url: url.toString() })).json();
        const all = whole.systems.flatMap((s) => s.characters.map((c) => ({ ...c, system: s.system, shelf: s })));
        const half = Math.ceil(all.length / 2);
        const asking = new URL(route.request().url()).searchParams.has("after");
        const part = asking ? all.slice(half) : all.slice(0, half);
        const systems = [];
        for (const c of part) {
          const { shelf, ...character } = c;
          const last = systems[systems.length - 1];
          if (last?.system === shelf.system) {
            last.characters.push(character);
          } else {
            systems.push({ system: shelf.system, name: shelf.name, characters: [character] });
          }
        }
        await route.fulfill({ json: { systems, ...(asking ? {} : { next: "more" }) } });
      },
    );
    await firstScreen(player);
    for (const name of names) {
      await expect(player.page.getByText(name).first()).toBeVisible();
    }
    expect(asked.some((s) => s.includes("after=more"))).toBe(true);
    await player.page.unroute("**/*");
  });

  test("the GM's list of everything given in two pages is read whole", async () => {
    const id = await table(gm, "duel_night", [player]);
    const asked = [];
    await gm.page.route(
      (url) => url.pathname.endsWith(`/worlds/${id}/entities`),
      async (route) => {
        const url = new URL(route.request().url());
        asked.push(url.search);
        url.search = "";
        const whole = await (await passOn(route, { url: url.toString() })).json();
        const half = Math.ceil(whole.entities.length / 2);
        const asking = new URL(route.request().url()).searchParams.has("after");
        await route.fulfill({
          json: asking
            ? { ...whole, entities: whole.entities.slice(half) }
            : { ...whole, entities: whole.entities.slice(0, half), next: whole.entities[half - 1].id },
        });
      },
    );
    await enter(gm, id);
    await expect(gm.page.locator(".gm-tabs")).toBeVisible();
    await expect.poll(() => asked.some((s) => s.startsWith("?after="))).toBe(true);
    await gm.page.unroute("**/*");
  });

  test("a stream the server refuses is said, with its reason, and not tried again", async () => {
    const id = await table(gm, "duel_night", [player]);
    const reason = "You have 20 event streams open, the most this server allows; close a tab or a client and connect again";
    let tried = 0;
    await player.page.route(
      (url) => url.pathname.endsWith(`/worlds/${id}/events`),
      (route) => {
        tried += 1;
        return route.fulfill({ status: 429, json: { error: reason } });
      },
    );
    await enter(player, id);
    await expect(player.page.getByText(reason)).toBeVisible();
    await expect(player.page.getByText("Your characters")).toBeVisible();
    // Held for a while: no second try is made
    await player.page.waitForTimeout(3000);
    expect(tried).toBe(1);
    await player.page.unroute("**/*");
  });

  test("one in no world is told what the server keeps of them, before they meet it", async () => {
    const words = "You can keep 3 characters, with any you are making, until you join a world: ask your GM for an invitation. No pictures or sounds are kept until then.";
    // The test server holds no one to it, so its answer is stood in for
    const stands = (url) => url.pathname.endsWith("/api/v1/auth");
    const standIn = async (route) => {
      const said = await (await passOn(route)).json();
      await route.fulfill({ json: { ...said, locked_to: 3 } });
    };
    await player.page.route(stands, standIn);
    await firstScreen(player);
    await expect(player.page.getByText(words)).toBeVisible();
    await player.page.unroute(stands, standIn);
    await firstScreen(player);
    await expect(player.page.getByText("until you join a world")).toBeHidden();
  });
});
