const { expect, test } = require("@playwright/test");
const { api, enter, headerButton, play, signedIn, table } = require("./helpers");

// Discord (see Discord in PAGE.md): the GM links the world's channels in its
// Discord setting, and everyone gets Voice beside the world's name. Posting
// to a webhook is tested against a stand-in for Discord in
// crates/charming-rpg-server/tests/discord.rs; the page's stack has no Discord.
test.describe("discord", () => {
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

  test("the GM links a voice channel, and a player sees Voice and nothing of the GMs' channel", async () => {
    const id = await table(gm, "duel_night", [player]);
    await enter(gm, id);
    const { page } = gm;
    await (await headerButton(gm, "Discord")).click();
    const setting = page.getByRole("dialog");
    await expect(setting.getByRole("heading", { name: "Players' channel" })).toBeVisible();
    await expect(setting.getByRole("heading", { name: "GMs' channel" })).toBeVisible();
    await expect(setting.getByText("Anyone who can read this channel sees everything the GM sees")).toBeVisible();
    await expect(setting.getByRole("link", { name: "Discord's help on webhooks" })).toBeVisible();

    // What is not a webhook is refused before Discord is asked, and the
    // setting says why, in that channel's place.
    await setting.getByRole("textbox", { name: "Players' channel: webhook address" }).fill("https://example.com/api/webhooks/1/x");
    await setting.getByRole("button", { name: "Link the players' channel" }).click();
    await expect(setting.getByText(/not a Discord webhook's address/)).toBeVisible();

    // A voice channel needs no Discord, only its link.
    await setting.getByRole("textbox", { name: "Voice channel: its link" }).fill("https://discord.com/channels/111/222");
    await setting.getByRole("button", { name: "Link the voice channel" }).click();
    await expect(setting.getByRole("link", { name: "The voice channel" })).toHaveAttribute("href", "https://discord.com/channels/111/222");
    await setting.getByRole("button", { name: "Close" }).click();
    const voice = page.getByRole("link", { name: /^Voice/ });
    await expect(voice).toHaveAttribute("href", "https://discord.com/channels/111/222");
    await expect(voice).toHaveAttribute("target", "_blank");

    // A player sees Voice, and no Discord setting.
    await play(player, id, "Red");
    await expect(player.page.getByRole("link", { name: /^Voice/ })).toHaveAttribute("href", "https://discord.com/channels/111/222");
    await expect(player.page.getByRole("button", { name: "Discord", exact: true })).toHaveCount(0);
    const told = await api(player, "GET", `/worlds/${id}/discord`);
    expect(told.status).toBe(200);
    expect(Object.keys(told.body).sort()).toEqual(["voice"]);

    // Unlinked, Voice goes for everyone, as they are told.
    const unlinked = await api(gm, "DELETE", `/worlds/${id}/discord/voice`);
    expect(unlinked.status).toBe(200);
    await expect(player.page.getByRole("link", { name: /^Voice/ })).toHaveCount(0);
  });

  // A restore which did not bring the server's key leaves a channel linked
  // but lost (crates/charming-rpg-server/tests/discord.rs makes that on disk;
  // the page's stack has no Discord, so its answer is given here).
  test("a channel whose webhook could not be read says so and is linked again", async ({ browser }) => {
    // Its own model, in the window, so the page's requests can be answered
    const own = await signedIn(browser, "gm", { model: "window" });
    const id = await table(own, "duel_night", []);
    const { page } = own;
    const lost = {
      players: {
        channel: "100",
        name: "Charming Table",
        link: "https://discord.com/channels/7/100",
        posted_to: 4,
        waiting: 0,
        problem: "Its webhook could not be read: the server's key is new, as after a restore. Link it again.",
        lost: true,
      },
    };
    await page.route((url) => url.pathname.endsWith(`/worlds/${id}/discord`), (route) =>
      route.request().method() === "GET" ? route.fulfill({ json: lost }) : route.continue(),
    );
    await enter(own, id);
    await (await headerButton(own, "Discord")).click();
    const setting = page.getByRole("dialog");
    await expect(setting.getByText("Its webhook could not be read: the server's key is new, as after a restore. Link it again.")).toBeVisible();
    await expect(setting.getByRole("button", { name: "Link the players' channel again" })).toBeVisible();
    await expect(setting.getByRole("button", { name: "Replace the players' channel" })).toHaveCount(0);
    await expect(setting.getByText("Linked as Charming Table")).toBeVisible();
    // The GMs' channel, not linked, is as ever
    await expect(setting.getByRole("button", { name: "Link the gms' channel" })).toBeVisible();
    await setting.getByRole("button", { name: "Close" }).click();
    expect(own.problems).toEqual([]);
    await own.context.close();
  });
});
