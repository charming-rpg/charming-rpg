// Discord: the world's players', GMs' and voice channels, linked by the GM in
// the world's settings, and the links to them beside the world's name (see
// Discord in PAGE.md).
import { api, button, dialog, el, named, session } from "./app.js";
import { show } from "./dialogs.js";
import { render } from "./play.js";
import { request } from "./world.js";
import { h } from "./vdom.js";

/** What each text channel's last link said was wrong, shown in its place
 * until it is linked or the setting is opened again. */
let discordSaid = {};

/** Reads what the world is linked to, kept on the world for the title bar.
 * A world which cannot say is linked to nothing. */
export async function readDiscord(world) {
  try {
    world.discord = await api(`${world.path}/discord`, world.token);
  } catch {
    world.discord = null;
  }
}

/** Reads the links again when they change, or posting to one goes wrong or
 * right again, and shows them. */
export async function discordChanged(world) {
  await readDiscord(world);
  if (session !== world) {
    return;
  }
  render();
  if (dialog.open && document.getElementById("dialog-title").textContent === "Discord") {
    showDiscord();
  }
}

/** Links beside the world's name to its channels in Discord, for everyone:
 * Voice, and Table chat, the players' channel. Each opens Discord, in its
 * app if it is installed. */
export function discordLinks() {
  const linked = session.discord;
  const open = (text, href, label) =>
    h("a", { className: "bar-link", href, target: "_blank", rel: "noopener noreferrer", "aria-label": label }, text);
  // When the group next meets, in its own calendar (see When the group
  // next meets in PAGE.md)
  const next = session.summary?.next_session;
  return [
    next ? open("Next session", next, "Next session: when the group next meets, in its calendar") : null,
    linked?.voice ? open("Voice", linked.voice.link, "Voice: the table's voice channel, in Discord") : null,
    linked?.players ? open("Table chat", linked.players.link, "Table chat: the players' channel, in Discord") : null,
  ];
}

/** The Discord setting, for the GM: what each channel is linked to, what is
 * wrong with it, and how to link it. */
export async function discordSettings() {
  discordSaid = {};
  await readDiscord(session);
  showDiscord();
}

function showDiscord() {
  const linked = session.discord ?? {};
  const parts = [];
  if (linked.unavailable) {
    parts.push(el("p", { className: "said warning" }, `${linked.unavailable}. Links are kept, and nothing is posted.`));
  }
  parts.push(
    el(
      "p",
      { className: "hint" },
      "Charming posts the Event Log to Discord as it happens. To link a channel, make a webhook in Discord: in the channel's settings, Integrations, Webhooks, New Webhook, then Copy Webhook URL, and paste it here. ",
      el("a", { href: "https://support.discord.com/hc/en-us/articles/228383668", target: "_blank", rel: "noopener noreferrer" }, "Discord's help on webhooks"),
    ),
    // Discord holds everyone who uses it to its own terms (see Age in MVP62.md)
    el("p", { className: "hint discord-age" }, "Discord is for 13 and older in most countries, and older in some, so everyone at your table who uses it must be. Linked, this world says so in its Safety."),
    textChannel("players", "Players' channel", "What everyone at the table may know: no secret, and nothing a player cannot see.", linked.players),
  );
  // The GMs' channel tells every secret, so only a GM links it, and nobody
  // else is told of it.
  if (session.gm) {
    parts.push(textChannel("gms", "GMs' channel", "Anyone who can read this channel sees everything the GM sees, secrets too.", linked.gms));
  }
  parts.push(voiceChannel(linked.voice));
  show("Discord", ...parts);
}

/** When lines began to wait, as the time of day here, e.g. "20:14". */
function waitingSince(ms) {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

/** A text channel: what it posts as and to, how posting goes, and a box for
 * a webhook. A webhook's address is never shown again once linked. */
function textChannel(name, title, about, linked) {
  const box = el("input", { type: "url", placeholder: "https://discord.com/api/webhooks/...", autocomplete: "off" });
  named(box, `${title}: webhook address`);
  const parts = [el("h3", {}, title), el("p", { className: "hint" }, about)];
  if (linked) {
    parts.push(
      el(
        "p",
        {},
        `${linked.lost ? "Linked as" : "Posts as"} ${linked.name}, to `,
        el("a", { href: linked.link, target: "_blank", rel: "noopener noreferrer" }, "this channel"),
        ".",
      ),
    );
    if (linked.problem) {
      parts.push(el("p", { className: "said warning" }, linked.problem));
    }
    if (linked.waiting > 0) {
      const since = linked.since ? ` since ${waitingSince(linked.since)}` : "";
      parts.push(el("p", { className: "said warning" }, `Discord: ${linked.waiting} ${linked.waiting === 1 ? "line" : "lines"} waiting${since}.`));
    }
  }
  if (discordSaid[name]) {
    parts.push(el("p", { className: "said warning" }, discordSaid[name]));
  }
  const save = () => linkDiscord(name, { webhook: box.value.trim() });
  // A webhook the server could not read, as after a restore, is linked again
  const label = linked?.lost ? "Link again" : linked ? "Replace" : "Link";
  box.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      save();
    }
  });
  parts.push(
    el(
      "div",
      { className: "buttons" },
      box,
      named(button(label, save), linked?.lost ? `Link the ${title.toLowerCase()} again` : `${label} the ${title.toLowerCase()}`),
      linked ? named(button("Unlink", () => unlinkDiscord(name)), `Unlink the ${title.toLowerCase()}`) : null,
    ),
  );
  return el("section", { className: "discord-channel" }, ...parts);
}

/** The voice channel: its link, which everyone sees as Voice. */
function voiceChannel(linked) {
  const box = el("input", { type: "url", placeholder: "https://discord.com/channels/111/222", autocomplete: "off" });
  named(box, "Voice channel: its link");
  const save = () => linkDiscord("voice", { link: box.value.trim() });
  return el(
    "section",
    { className: "discord-channel" },
    el("h3", {}, "Voice channel"),
    el("p", { className: "hint" }, "Its link, from Copy Link on the voice channel in Discord. Everyone sees Voice beside the world's name, which opens it. Charming does not join it."),
    linked ? el("p", {}, el("a", { href: linked.link, target: "_blank", rel: "noopener noreferrer" }, "The voice channel"), " is linked.") : null,
    discordSaid.voice ? el("p", { className: "said warning" }, discordSaid.voice) : null,
    el(
      "div",
      { className: "buttons" },
      box,
      named(button(linked ? "Replace" : "Link", save), `${linked ? "Replace" : "Link"} the voice channel`),
      linked ? named(button("Unlink", () => unlinkDiscord("voice")), "Unlink the voice channel") : null,
    ),
  );
}

/** Links a channel, and shows the setting again, with what went wrong in
 * that channel's place if it did. */
async function linkDiscord(name, body) {
  discordSaid = {};
  try {
    session.discord = await request(`/discord/${name}`, { method: "PUT", body });
  } catch (e) {
    discordSaid[name] = e.message;
  }
  showDiscord();
  render();
}

async function unlinkDiscord(name) {
  discordSaid = {};
  try {
    session.discord = await request(`/discord/${name}`, { method: "DELETE" });
  } catch (e) {
    discordSaid[name] = e.message;
  }
  showDiscord();
  render();
}
