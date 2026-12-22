// Pictures and sounds (see Assets in a world in docs/server/api-server.md): your library on the first screen, a
// world's on the GM's Pictures and sounds tab, what was shown to a player
// on their Shown tab and over the page as it comes, portraits on tokens and
// cards, and the table's sound, kept in step by how far in the server says
// each sound is. Every file comes by an address the server signed, so an
// <img> or an <audio> loads it with no token. Text is only ever set as
// text.
import { refresh } from "./actions.js";
import { setPictures } from "./markdown.js";
import { api, button, dialog, el, named, session } from "./app.js";
import { closeThen, show } from "./dialogs.js";
import { field, nameOf, select } from "./entities.js";
import { handOver } from "./fights.js";
import { sentence } from "./library.js";
import { render } from "./play.js";
import { account } from "./signin.js";
import { shownName } from "./table.js";
import { info, problem, request } from "./world.js";
import { Dom, h, hbutton, hnamed, nodes } from "./vdom.js";

export const Media = (() => {
  const CHANNELS = [
    ["music", "Music"],
    ["ambience", "Ambience"],
    ["effects", "Effects"],
  ];
  // How often a page says whether its sound is on, within the two minutes
  // the server holds it.
  const LISTENING_MS = 60_000;
  // A sound started again by the GM is told apart from one going on by when
  // it started, which a request's time blurs by about this much.
  const SAME_START_MS = 2000;

  // Each channel's <audio>, and what it plays.
  const players = new Map();
  // Whether this page's sound is on, which a browser allows only once the
  // page has been used.
  let soundOn = false;
  let blocked = false;
  let listening = null;
  let listeningFor = null;

  /** A number kept in the browser for this viewer, e.g. a channel's volume. */
  function kept(name, fallback) {
    try {
      const v = localStorage.getItem(`charming.${name}`);
      return v == null ? fallback : JSON.parse(v);
    } catch {
      return fallback;
    }
  }

  function keep(name, value) {
    try {
      localStorage.setItem(`charming.${name}`, JSON.stringify(value));
    } catch {
      // Kept for this page alone, then
    }
  }

  /** How big a file is, in words. */
  function size(bytes) {
    const plain = (n) => (Number.isInteger(n) ? String(n) : n.toFixed(1));
    if (bytes >= 1024 * 1024 * 1024) {
      return `${plain(Math.round((bytes / 1024 / 1024 / 1024) * 10) / 10)} GB`;
    }
    if (bytes >= 1024 * 1024) {
      return `${plain(Math.round((bytes / 1024 / 1024) * 10) / 10)} MB`;
    }
    return bytes === 0 ? "nothing" : `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }

  function length(ms) {
    if (ms == null || ms === undefined) {
      return "";
    }
    const s = Math.round(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  /** A picture, its description its alternative text. */
  function picture(asset, className = "asset-picture") {
    return h("img", {
      className,
      src: asset.url,
      alt: asset.description || asset.label,
      loading: "lazy",
      decoding: "async",
    });
  }

  /** A picture as an element, for a dialog or a part of the page drawn by `el`. */
  function pictureElement(asset, className) {
    return nodes(picture(asset, className))[0];
  }

  /** A sound to try, played only here, never to the table. */
  function preview(asset) {
    return h("audio", {
      className: "asset-sound",
      controls: true,
      preload: "none",
      src: asset.url,
      "aria-label": `Listen to ${asset.label}, here alone`,
    });
  }

  /** A sound to try as an element, for a part of the page drawn by `el`. */
  function previewElement(asset) {
    return nodes(preview(asset))[0];
  }

  /** What a file is, in a line: "Picture, 800 by 600, 48 KB". */
  function facts(asset) {
    const parts = asset.kind === "picture"
      ? ["Picture", asset.width ? `${asset.width} by ${asset.height}` : null]
      : ["Sound", length(asset.length_ms) || null];
    parts.push(size(asset.size));
    return parts.filter(Boolean).join(", ");
  }

  /** Its licence and credit, as shown with it. */
  function credit(asset) {
    const said = [asset.licence, asset.credit].filter(Boolean).join(", ");
    return said ? el("p", { className: "asset-credit" }, said) : null;
  }

  // ---- The world's, read with the rest of the world ----

  /** Reads the world's pictures and sounds, what is shown, and what plays,
   * as the world is read; then shows what is newly shown, and keeps the
   * sound in step. */
  async function read(reading) {
    try {
      const [listed, sound] = await Promise.all([request("/assets"), request("/sound")]);
      reading.media = { assets: listed.assets, shown: listed.shown, sound };
    } catch {
      reading.media ??= { assets: [], shown: [], sound: null };
      return;
    }
    if (!reading.gm) {
      newlyShown(reading);
    }
    keepInStep(reading);
    sayListening(reading);
  }

  function assetsOf(reading = session) {
    return reading?.media?.assets ?? [];
  }

  // A note's Markdown pictures are the world's own assets, by id
  setPictures((id) => assetsOf().find((a) => a.id === id && a.kind === "picture")?.url ?? null);

  /** The address of an entity's portrait this viewer may see, or null. */
  function portraitUrl(entity) {
    return assetsOf().find((a) => a.portrait_of?.includes(entity))?.url ?? null;
  }

  /** What the portraits are, to tell when they change. */
  function portraitsKey() {
    return assetsOf()
      .filter((a) => a.portrait_of?.length)
      .map((a) => [a.id, a.portrait_of, a.url]);
  }

  /** A small portrait for a card or a line, or null. */
  function portraitOf(entity, className = "portrait-small") {
    const asset = assetsOf().find((a) => a.portrait_of?.includes(entity));
    return asset ? picture(asset, className) : null;
  }

  /** Opens what the GM has just shown over the page, once each (see Shown
   * to players in Assets in a world in docs/server/api-server.md). What was shown before the page opened is in
   * the Shown tab, and is not opened. */
  function newlyShown(reading) {
    const shown = reading.media.shown;
    if (reading.shownSeen === undefined) {
      reading.shownSeen = new Set(shown);
      return;
    }
    const fresh = shown.filter((id) => !reading.shownSeen.has(id));
    for (const id of shown) {
      reading.shownSeen.add(id);
    }
    const asset = assetsOf(reading).find((a) => a.id === fresh[0]);
    if (!asset || reading !== session) {
      return;
    }
    if (dialog.open) {
      info(`The GM shows you: ${asset.label}. It is in your Shown panel.`);
      return;
    }
    show(
      `The GM shows you: ${asset.label}`,
      el("figure", { className: "shown-figure" }, pictureElement(asset, "shown-picture"), asset.description ? el("figcaption", {}, asset.description) : null),
      credit(asset),
      el("p", { className: "hint" }, "It stays in your Shown panel."),
    );
  }

  // ---- Sound ----

  function playerFor(channel) {
    let held = players.get(channel);
    if (!held) {
      const audio = new Audio();
      audio.preload = "auto";
      held = { audio, key: null, entry: null };
      players.set(channel, held);
    }
    return held;
  }

  /** This viewer's own volume for a channel, 0 to 100, and whether it is
   * muted, kept in this browser. */
  function own(channel) {
    return { volume: kept(`volume.${channel}`, 100), muted: kept(`muted.${channel}`, false) };
  }

  function loudness(channel, entry) {
    const mine = own(channel);
    return mine.muted ? 0 : (entry.volume / 100) * (mine.volume / 100);
  }

  /** Plays what each channel plays, from where it has got to, and stops
   * what has stopped. A sound goes on as it is while the server says the
   * same: started again, it starts again. */
  function keepInStep(reading) {
    const playing = reading.media.sound?.playing ?? [];
    for (const [channel] of CHANNELS) {
      const entry = playing.find((p) => p.channel === channel);
      const held = playerFor(channel);
      if (!entry || !entry.url) {
        held.audio.pause();
        held.key = null;
        held.entry = null;
        continue;
      }
      const started = Date.now() - entry.at;
      const same = held.entry && held.entry.asset === entry.asset && held.entry.again === entry.again &&
        Math.abs(held.started - started) < SAME_START_MS;
      held.audio.volume = loudness(channel, entry);
      if (same) {
        held.entry = entry;
        continue;
      }
      held.entry = entry;
      held.started = started;
      held.audio.src = entry.url;
      held.audio.loop = entry.again;
      const at = entry.again && entry.length_ms ? entry.at % entry.length_ms : entry.at;
      held.audio.currentTime = at / 1000;
      if (soundOn) {
        start(held);
      }
    }
    if (!playing.length) {
      blocked = false;
    }
    // A sound played once is read again as it ends, so it stops showing
    clearTimeout(reading.soundEnds);
    const ends = playing
      .filter((p) => !p.again && p.length_ms)
      .map((p) => p.length_ms - p.at);
    if (ends.length) {
      reading.soundEnds = setTimeout(() => {
        if (session === reading) {
          refresh();
        }
      }, Math.max(0, Math.min(...ends)) + 500);
    }
  }

  function start(held) {
    // Where it has got to now, not when it was read
    const entry = held.entry;
    const at = Date.now() - held.started;
    held.audio.currentTime = (entry.again && entry.length_ms ? at % entry.length_ms : at) / 1000;
    held.audio.play().then(
      () => {
        blocked = false;
      },
      () => {
        blocked = true;
        if (session) {
          render();
        }
      },
    );
  }

  /** Turns this page's sound on, as the page is used, and says so. */
  function turnOn() {
    soundOn = true;
    blocked = false;
    for (const held of players.values()) {
      if (held.entry) {
        start(held);
      }
    }
    sayListening(session, true);
    render();
  }

  function turnOff() {
    soundOn = false;
    for (const held of players.values()) {
      held.audio.pause();
    }
    sayListening(session, true);
    render();
  }

  /** Tells the server whether this page's sound is on, now and each minute,
   * so the GM sees who hears it. */
  function sayListening(reading, now = false) {
    if (!reading) {
      return;
    }
    const send = () => {
      if (session === reading) {
        request("/sound/listening", { method: "POST", body: { on: soundOn && !blocked } }).catch(() => {});
      }
    };
    if (listeningFor !== reading) {
      clearInterval(listening);
      listeningFor = reading;
      listening = setInterval(() => (session === reading ? send() : clearInterval(listening)), LISTENING_MS);
      send();
    } else if (now) {
      send();
    }
  }

  /** For a player, above the page while the GM plays sound and this page
   * has none: Turn it on. */
  function soundBar() {
    const playing = session?.media?.sound?.playing ?? [];
    if (!playing.length || (soundOn && !blocked)) {
      return null;
    }
    return h(
      "div",
      { className: "sound-bar", role: "status" },
      h("span", {}, "The GM is playing sound. "),
      hbutton("Turn sound on", turnOn, "main small"),
    );
  }

  /** A player's own volume for each channel playing, and a mute. */
  function ownVolumes() {
    const playing = session?.media?.sound?.playing ?? [];
    if (!playing.length) {
      return h("p", { className: "hint" }, "No sound is playing.");
    }
    return h(
      "div",
      { className: "own-volumes" },
      h("p", { className: "hint" }, "Your own volume: it changes what you hear, and nobody else's."),
      ...playing.map((p) => {
        const label = CHANNELS.find(([c]) => c === p.channel)?.[1] ?? p.channel;
        const mine = own(p.channel);
        return h(
          "div",
          { className: "own-volume", key: p.channel },
          h("span", {}, `${label}: ${p.label}`),
          h("input", {
            type: "range",
            min: 0,
            max: 100,
            value: mine.volume,
            "aria-label": `Your volume for ${label}`,
            oninput: (event) => {
              keep(`volume.${p.channel}`, Number(event.currentTarget.value));
              playerFor(p.channel).audio.volume = loudness(p.channel, p);
            },
          }),
          h(
            "label",
            { className: "choice" },
            h("input", {
              type: "checkbox",
              checked: mine.muted,
              onchange: (event) => {
                keep(`muted.${p.channel}`, event.currentTarget.checked);
                playerFor(p.channel).audio.volume = loudness(p.channel, p);
              },
            }),
            " Mute",
          ),
        );
      }),
      soundOn && !blocked ? hbutton("Turn sound off", turnOff, "small") : hbutton("Turn sound on", turnOn, "small"),
    );
  }

  // ---- A player's Shown tab ----

  /** What the GM has shown this player, the newest first, and their
   * character's portrait. */
  function shownPanel() {
    const media = session.media ?? { assets: [], shown: [] };
    const byId = new Map(media.assets.map((a) => [a.id, a]));
    const shown = media.shown.map((id) => byId.get(id)).filter((a) => a && a.kind === "picture");
    const me = session.summary.player;
    const pictured = (asset, className) =>
      h("img", { className, src: asset.url, alt: asset.description || asset.label, loading: "lazy", decoding: "async" });
    const credited = (asset) => {
      const said = [asset.licence, asset.credit].filter(Boolean).join(", ");
      return said ? h("p", { className: "asset-credit" }, said) : null;
    };
    const portrait = assetsOf().find((a) => a.portrait_of?.includes(me));
    return h(
      "section",
      { className: "view-panel shown-panel" },
      h("h3", {}, "Shown"),
      shown.length
        ? h(
          "div",
          { className: "shown-list" },
          ...shown.map((a) =>
            h(
              "figure",
              { className: "shown-figure", key: a.id },
              h("a", { href: a.url, target: "_blank", rel: "noopener noreferrer" }, pictured(a, "shown-picture")),
              h("figcaption", {}, a.label),
              credited(a),
            )
          ),
        )
        : h("p", { className: "hint" }, "Nothing yet. What the GM shows you is kept here."),
      h("h3", {}, "Sound"),
      ownVolumes(),
      me == null || me === undefined
        ? null
        : h(
          "div",
          { className: "your-portrait" },
          h("h3", {}, "Your portrait"),
          portrait
            ? pictured(portrait, "portrait-large")
            : h("p", { className: "hint" }, "None yet. It shows on your token and your card, to whoever sees you."),
          hbutton("Choose your portrait...", () => choosePortrait(me), "small"),
        ),
    );
  }

  /** The pictures of the account's library, but for those brought into the
   * world already, which are offered there alone. */
  async function libraryPictures() {
    if (!account) {
      return [];
    }
    const inWorld = new Set(assetsOf().map((a) => a.hash));
    const { assets } = await api("/assets").catch(() => ({ assets: [] }));
    return assets.filter((a) => a.kind === "picture" && !inWorld.has(a.hash));
  }

  /** Pictures to choose from, under a heading, each given to `pick`; nothing
   * where there are none. */
  const pictureChoices = (heading, assets, pick) => assets.length === 0 ? [] : [
    el("h3", {}, heading),
    el("ul", { className: "asset-choices" }, ...assets.map((asset) =>
      el(
        "li",
        { className: "asset-choice" },
        pictureElement(asset, "asset-thumb"),
        el("span", {}, asset.label),
        named(button("Use this", () => pick(asset), "small"), `Use ${asset.label}`),
      ))),
  ];

  /** Brings a picture of a library's into the world and gives its id there
   * to `use`, or has `said` say why not. */
  const bringing = (said, use) => async (asset) => {
    try {
      const added = await request("/assets/from", { method: "POST", body: { from: asset.id } });
      await use(added.id);
    } catch (e) {
      said.textContent = sentence(e.message);
    }
  };

  /** Chooses a portrait for `entity`: one of the world's pictures this viewer
   * may have, one of their library's, brought into the world, or a file,
   * kept in their library too. */
  async function choosePortrait(entity, name = "your character", back = null) {
    const said = el("p", { className: "said error", role: "alert" });
    const set = async (asset) => {
      try {
        const body = session.gm ? { kind: "portrait", entity, asset } : { entity, asset };
        const outcome = await request(session.gm ? "/edits" : "/portrait", { method: "POST", body });
        if (outcome.kind && outcome.kind !== "accepted") {
          said.textContent = outcome.reason;
          return;
        }
        dialog.close();
        await refresh();
        // Back to the sheet it was asked from
        back?.();
      } catch (e) {
        said.textContent = sentence(e.message);
      }
    };
    // Not another's face, for a player's own character
    const pictures = assetsOf().filter((a) =>
      a.kind === "picture" && (session.gm || (a.portrait_of ?? []).every((id) => id === entity)));
    const mine = await libraryPictures();
    const bring = bringing(said, set);
    const file = el("input", { type: "file", accept: "image/png,image/jpeg,image/webp" });
    file.onchange = async () => {
      const chosen = file.files[0];
      if (!chosen) {
        return;
      }
      said.textContent = "Sending the picture...";
      try {
        const added = account
          ? await api(`/assets?label=${encodeURIComponent(labelOf(chosen))}`, undefined, { method: "POST", bytes: chosen })
          : null;
        if (added) {
          said.textContent = "";
          await bring(added);
        } else {
          said.textContent = "Sign in to bring a picture of your own.";
        }
      } catch (e) {
        said.textContent = sentence(e.message);
      }
    };
    show(
      `A portrait for ${name}`,
      el("p", { className: "hint" }, "It shows on the token, the card and the sheet, to whoever sees them."),
      ...pictureChoices("In this world", pictures, (a) => set(a.id)),
      ...pictureChoices("From your library", mine, bring),
      account ? field("Or a picture of your own", file) : null,
      said,
      el(
        "div",
        { className: "buttons" },
        portraitUrl(entity) ? button("No portrait", () => set(0)) : null,
        button("Cancel", () => (back ? back() : dialog.close())),
      ),
    );
  }

  /** A file's name as a label: plain, and not too long. */
  function labelOf(file) {
    return file.name.replace(/\.[a-z0-9]+$/i, "").replace(/[<>\p{Cc}]/gu, "").slice(0, 100) || "A picture";
  }

  /** Fetches an address into the user's library, as the first screen does,
   * and brings it into the world. The world's asset is answered. */
  async function addAddress(address, label) {
    const body = label ? { link: address, label } : { link: address };
    const added = await api("/assets/links", undefined, { method: "POST", body });
    const brought = await request("/assets/from", { method: "POST", body: { from: added.id } });
    return { ...brought, kind: added.kind, label: added.label };
  }

  /** The form for an address, with an optional label, which says how it went. */
  function addressForm(said, added, picturesOnly) {
    const address = el("input", { type: "text", placeholder: "https://example.org/map.png" });
    address.setAttribute("aria-label", picturesOnly ? "Address of a picture" : "Address of a picture or a sound");
    const label = el("input", { type: "text", placeholder: "A label (or its file name)", maxLength: "100" });
    label.setAttribute("aria-label", "Label");
    const go = button("Fetch it", async () => {
      const text = address.value.trim();
      if (!text) {
        said.textContent = "Give an address first.";
        return;
      }
      go.disabled = true;
      said.textContent = "Fetching...";
      try {
        const got = await addAddress(text, label.value.trim());
        if (picturesOnly && got.kind !== "picture") {
          said.textContent = `${got.label} is a sound, not a picture. It is in the world and your library.`;
        } else {
          said.textContent = "";
          address.value = "";
          label.value = "";
          await added(got);
        }
      } catch (e) {
        said.textContent = sentence(e.message);
      }
      go.disabled = false;
    }, "small");
    return el(
      "div",
      { className: "add-by-address" },
      el("p", { className: "hint" }, "The server fetches it and keeps it, so it works when the site is down."),
      field("Address", address),
      field("Label", label),
      go,
    );
  }

  /** Chooses a picture for something which takes one, as a layer: one of the
   * world's, one of the library's, one by its address, or a file. `use`
   * is given the world's id of it. */
  async function choosePicture(title, use, { has = false } = {}) {
    const said = el("p", { className: "said error", role: "alert" });
    const take = async (id) => {
      try {
        await use(id);
        dialog.close();
      } catch (e) {
        said.textContent = sentence(e.message);
      }
    };
    const pictures = assetsOf().filter((a) => a.kind === "picture");
    const mine = await libraryPictures();
    const file = el("input", { type: "file", accept: "image/png,image/jpeg,image/webp", className: "visually-hidden" });
    file.setAttribute("aria-label", "A picture file");
    file.onchange = async () => {
      const chosen = file.files[0];
      if (!chosen) {
        return;
      }
      said.textContent = "Sending the picture...";
      try {
        const { id } = await request(`/assets?kind=picture&label=${encodeURIComponent(labelOf(chosen))}`, { method: "POST", bytes: chosen });
        await take(id);
      } catch (e) {
        said.textContent = sentence(e.message);
      }
    };
    show(
      title,
      ...pictureChoices("In this world", pictures, (a) => take(a.id)),
      ...pictureChoices("From your library", mine, bringing(said, take)),
      el("h3", {}, "Or a picture of your own"),
      el("div", { className: "buttons" }, el("label", { className: "button-like" }, "Upload a file...", file)),
      account ? addressForm(said, (got) => take(got.id), true) : null,
      said,
      el(
        "div",
        { className: "buttons" },
        has ? button("No picture", () => take(0)) : null,
        button("Cancel", () => dialog.close()),
      ),
    );
  }

  /** Asks for an address to add to the world, for the GM's tab. */
  function addByAddress() {
    const said = el("p", { className: "said error", role: "alert" });
    show(
      "Add by address",
      addressForm(said, async (got) => {
        dialog.close();
        session.mediaSaid.textContent = `${got.label} is in the world.`;
        await refresh();
      }, false),
      said,
      el("div", { className: "buttons" }, button("Cancel", () => dialog.close())),
    );
  }

  // ---- The GM's tab ----

  /** The world's pictures and sounds, for the GM: each with what can be
   * done with it, and what each channel plays (see Assets in a world in docs/server/api-server.md). */
  function worldPanel() {
    const media = session.media ?? { assets: [], shown: [], sound: null };
    // Kept across redraws, so what an upload says stays while it goes on
    session.mediaSaid ??= el("p", { className: "said", role: "status" });
    const said = session.mediaSaid;
    const upload = h(
      "label",
      { className: "button-like" },
      "Upload...",
      h("input", {
        type: "file",
        multiple: true,
        accept: "image/png,image/jpeg,image/webp,audio/*",
        className: "visually-hidden",
        onchange: (event) =>
          uploadAll([...event.currentTarget.files], said, (f) => request(`/assets?label=${encodeURIComponent(labelOf(f))}`, { method: "POST", bytes: f })),
      }),
    );
    return h(
      "section",
      { className: "view-panel media-panel" },
      h("h3", {}, "Sound"),
      soundControls(media.sound),
      h("h3", {}, "Pictures and sounds"),
      h(
        "div",
        { className: "buttons" },
        upload,
        account ? hbutton("From your library...", fromLibrary) : null,
        account ? hbutton("Add by address...", addByAddress) : null,
      ),
      h(Dom, { node: said }),
      media.assets.length
        ? h("ul", { className: "asset-list" }, ...media.assets.map((a) => worldCard(a)))
        : h("p", { className: "hint" }, "None yet. Upload a picture or a sound, or bring one from your library, to show it, make it a portrait, or play it."),
    );
  }

  /** Who a picture is shown to, in words. */
  function shownWords(asset) {
    if (asset.shown_to === "everyone") {
      return "Shown to everyone";
    }
    if (Array.isArray(asset.shown_to)) {
      return `Shown to ${asset.shown_to.map((id) => nameOf(session.table, id)).join(", ")}`;
    }
    return null;
  }

  function worldCard(asset) {
    const portraits = (asset.portrait_of ?? []).map((id) => nameOf(session.table, id));
    const sentBy = asset.seat ? `Sent by ${nameOf(session.table, asset.seat)}` : null;
    const lines = [facts(asset), shownWords(asset), portraits.length ? `Portrait of ${portraits.join(", ")}` : null, sentBy]
      .filter(Boolean);
    const picture_ = asset.kind === "picture";
    const small = (text, onclick, label) => hnamed(hbutton(text, onclick, "small"), label);
    return h(
      "li",
      { className: "asset-card", key: asset.id },
      picture_ ? picture(asset, "asset-thumb") : preview(asset),
      h(
        "div",
        { className: "asset-body" },
        h("p", { className: "asset-label" }, asset.label),
        h("p", { className: "hint" }, lines.join(" · ")),
        h(
          "div",
          { className: "buttons" },
          picture_ ? small("Show to...", () => showTo(asset), `Show ${asset.label} to...`) : null,
          picture_ && asset.shown_to ? small("Hide", () => handOver({ kind: "hide", asset: asset.id }), `Hide ${asset.label}`) : null,
          picture_ ? small("Portrait of...", () => portraitFor(asset), `Make ${asset.label} a portrait`) : null,
          picture_ ? null : small("Play on...", () => playOn(asset), `Play ${asset.label}`),
          small("Rename", () => renameAsset(asset), `Rename ${asset.label}`),
          small("Remove", () => removeAsset(asset), `Remove ${asset.label}`),
        ),
      ),
    );
  }

  /** Shows a picture to everyone, or to the seats ticked. */
  function showTo(asset) {
    const seats = session.table.entities.filter((r) => r.seat);
    const ticks = seats.map((r) => {
      const box = el("input", { type: "checkbox", value: String(r.id) });
      return { box, row: r };
    });
    const said = el("p", { className: "said error", role: "alert" });
    const ticked = button("Show to those ticked", () => {
      const to = ticks.filter((t) => t.box.checked).map((t) => t.row.id);
      closeThen(() => handOver({ kind: "show", asset: asset.id, to }));
    }, "main");
    ticked.disabled = true;
    for (const { box } of ticks) {
      box.onchange = () => {
        ticked.disabled = !ticks.some((t) => t.box.checked);
      };
    }
    show(
      `Show ${asset.label}`,
      pictureElement(asset, "shown-picture"),
      el("p", { className: "hint" }, "Each player it is shown to sees it at once, and keeps it in their Shown tab."),
      el("div", { className: "choices" }, ...ticks.map(({ box, row }) => el("label", { className: "choice" }, box, ` ${shownName(session.table, row)}`))),
      said,
      el(
        "div",
        { className: "buttons" },
        // The secret one first: showing everyone is the slip to make hard
        ticked,
        button("Show to everyone", () => closeThen(() => handOver({ kind: "show", asset: asset.id }))),
        button("Cancel", () => dialog.close()),
      ),
    );
  }

  /** Makes a picture the portrait of a character or a creature. */
  function portraitFor(asset) {
    // Characters and what stands on a map, not maps, items or skills
    const table = session.table;
    const placed = new Set(table.scene.placed.map((r) => r.id));
    const who = table.entities
      .filter((r) => r.seat || placed.has(r.id))
      .map((r) => [String(r.id), shownName(table, r)])
      .sort((a, b) => a[1].localeCompare(b[1]));
    const picker = select([["", "Choose who..."], ...who], "");
    const make = button("Make it their portrait", () =>
      closeThen(() => handOver({ kind: "portrait", entity: Number(picker.value), asset: asset.id })), "main");
    make.disabled = true;
    picker.onchange = () => {
      make.disabled = picker.value === "";
    };
    show(
      `${asset.label} as a portrait`,
      pictureElement(asset, "asset-thumb"),
      field("Portrait of", picker),
      el("p", { className: "hint" }, "A character, or a creature or thing on a map. It shows on its token and card, to whoever sees it."),
      el("div", { className: "buttons" }, make, button("Cancel", () => dialog.close())),
    );
  }

  /** Plays a sound for the table on a channel. */
  function playOn(asset) {
    const channel = select(CHANNELS, "music");
    const again = el("input", { type: "checkbox", checked: true });
    const volume = el("input", { type: "range", min: 0, max: 100, value: 80 });
    volume.setAttribute("aria-label", "Volume");
    const said = el("p", { className: "said error", role: "alert" });
    show(
      `Play ${asset.label}`,
      field("On", channel),
      el("label", { className: "choice" }, again, " Again and again"),
      field("Volume", volume),
      said,
      el(
        "div",
        { className: "buttons" },
        button("Play for the table", async () => {
          try {
            await request(`/sound/${channel.value}`, { method: "PUT", body: { asset: asset.id, again: again.checked, volume: Number(volume.value) } });
            dialog.close();
            await refresh();
          } catch (e) {
            said.textContent = sentence(e.message);
          }
        }, "main"),
        button("Cancel", () => dialog.close()),
      ),
    );
  }

  /** Takes a picture or sound out of the world, once nothing uses it: the server says what does, if something does. */
  function removeAsset(asset) {
    const said = el("p", { className: "said error", role: "alert" });
    show(
      `Remove ${asset.label}`,
      el("p", { className: "hint" }, "It leaves the world, and its room under the world's limit is free again. Your library, and other worlds, keep their own copies. This cannot be undone."),
      said,
      el(
        "div",
        { className: "buttons" },
        button("Remove it", async () => {
          try {
            await request(`/assets/${asset.id}`, { method: "DELETE" });
            dialog.close();
            await refresh();
          } catch (e) {
            said.textContent = sentence(e.message);
          }
        }, "main"),
        button("Keep it", () => dialog.close()),
      ),
    );
  }

  function renameAsset(asset) {
    const label = el("input", { value: asset.label, maxLength: 100 });
    const description = el("textarea", { value: asset.description ?? "", maxLength: 2000, rows: 3 });
    const said = el("p", { className: "said error", role: "alert" });
    show(
      `Rename ${asset.label}`,
      field("Label", label),
      field("Description, read out to those who cannot see it", description),
      said,
      el(
        "div",
        { className: "buttons" },
        button("Keep it", async () => {
          try {
            await request(`/assets/${asset.id}`, { method: "PATCH", body: { label: label.value, description: description.value.replace(/\s+/g, " ") } });
            dialog.close();
            await refresh();
          } catch (e) {
            said.textContent = sentence(e.message);
          }
        }, "main"),
        button("Cancel", () => dialog.close()),
      ),
    );
  }

  /** What each channel plays, with Stop, and who hears it. */
  function soundControls(sound) {
    if (!sound) {
      return h("p", { className: "hint" }, "Reading the sound...");
    }
    const rows = sound.channels.map((c) => {
      const playing = sound.playing.find((p) => p.channel === c.channel);
      return h(
        "p",
        { className: "sound-channel", key: c.channel },
        h("strong", {}, `${c.label}: `),
        playing
          ? `${playing.label}${playing.again ? ", again and again" : ", once"}, at ${playing.volume}% `
          : "nothing ",
        playing ? hnamed(hbutton("Stop", () => stopSound(c.channel), "small"), `Stop ${c.label}`) : null,
      );
    });
    const heard = sound.listening ?? [];
    return h(
      "div",
      {},
      ...rows,
      sound.playing.length ? hbutton("Stop all", () => stopSound(null), "small") : null,
      h(
        "p",
        { className: "hint sound-listening" },
        heard.length
          ? `Sound on: ${heard.filter((ear) => ear.on).map((ear) => ear.who).join(", ") || "nobody"}. Off: ${heard.filter((ear) => !ear.on).map((ear) => ear.who).join(", ") || "nobody"}.`
          : "Nobody has said yet whether their sound is on.",
      ),
      ownVolumes(),
    );
  }

  async function stopSound(channel) {
    try {
      await request(channel ? `/sound/${channel}` : "/sound", { method: "DELETE" });
      await refresh();
    } catch (e) {
      problem(e.message);
      render();
    }
  }

  /** Brings pictures and sounds from the GM's library into the world. */
  async function fromLibrary() {
    const said = el("p", { className: "said", role: "status" });
    const mine = (await api("/assets").catch(() => ({ assets: [] }))).assets;
    show(
      "From your library",
      mine.length
        ? el(
          "ul",
          { className: "asset-choices" },
          ...mine.map((a) =>
            el(
              "li",
              { className: "asset-choice" },
              a.kind === "picture" ? pictureElement(a, "asset-thumb") : el("span", { className: "asset-sound-mark" }, "♪"),
              el("span", {}, a.label),
              named(button("Bring it", async (event) => {
                try {
                  await request("/assets/from", { method: "POST", body: { from: a.id } });
                  event.target.disabled = true;
                  event.target.textContent = "Brought";
                  said.textContent = `${a.label} is in the world.`;
                  await refresh();
                } catch (e) {
                  said.textContent = sentence(e.message);
                }
              }, "small"), `Bring ${a.label}`),
            )
          ),
        )
        : el("p", { className: "hint" }, "Your library has none yet. Add some on the first screen, under Pictures and sounds."),
      said,
      el("div", { className: "buttons" }, button("Done", () => dialog.close(), "main")),
    );
  }

  /** Sends files one at a time, saying how each went; one refused does not
   * stop the rest. */
  async function uploadAll(files, said, send) {
    const lines = [];
    const tell = () => {
      said.replaceChildren(...lines.map((l) => el("span", { className: l.error ? "error" : "" }, l.text, el("br"))));
    };
    for (const f of files) {
      const line = { text: `${f.name}: sending...`, error: false };
      lines.push(line);
      tell();
      try {
        await send(f);
        line.text = `${f.name}: added.`;
      } catch (e) {
        line.text = `${f.name}: ${sentence(e.message)}`;
        line.error = true;
      }
      tell();
    }
    if (session) {
      await refresh();
    }
  }

  // ---- Your library, on the first screen ----

  /** Your pictures and sounds, on the first screen: added by choosing files,
   * dropping them, or giving their addresses (see A library of your own in
   * Assets in a world in docs/server/api-server.md). */
  function librarySection() {
    const list = el("div", {}, el("p", { className: "hint" }, "Reading your pictures and sounds..."));
    const said = el("p", { className: "said", role: "status" });
    const held = el("p", { className: "hint" });
    const load = async () => {
      try {
        const got = await api("/assets");
        const h = got.held;
        held.textContent = `Holds ${h.count} of ${h.most} pictures and sounds, ${size(h.bytes)} of ${size(h.most_bytes)}.`;
        list.replaceChildren(
          got.assets.length
            ? el("ul", { className: "asset-list" }, ...got.assets.map((a) => libraryCard(a, load, said)))
            : el("p", { className: "hint" }, "None yet. A portrait for your character, a map, a handout or a sound: add one, and use it in any world."),
        );
      } catch (e) {
        list.replaceChildren(el("p", { className: "said error" }, sentence(e.message)));
      }
    };
    const sendAll = (files) =>
      uploadAll(files, said, (f) => api(`/assets?label=${encodeURIComponent(labelOf(f))}`, undefined, { method: "POST", bytes: f })).then(load);
    const file = el("input", { type: "file", multiple: true, accept: "image/png,image/jpeg,image/webp,audio/*", className: "visually-hidden" });
    file.onchange = () => sendAll([...file.files]);
    const links = el("textarea", { rows: 2, placeholder: "https://example.org/map.png, one a line" });
    links.setAttribute("aria-label", "Addresses of pictures or sounds, one a line");
    const byAddress = el(
      "details",
      { className: "add-by-address" },
      el("summary", {}, "Add by address"),
      el("p", { className: "hint" }, "The server fetches each and keeps it, so it works when the site is down."),
      links,
      button("Fetch them", () => {
        const addresses = links.value.split("\n").map((l) => l.trim()).filter(Boolean);
        uploadAll(addresses.map((a) => ({ name: a, address: a })), said, (a) => api("/assets/links", undefined, { method: "POST", body: { link: a.address } }))
          .then(() => {
            links.value = "";
            return load();
          });
      }, "small"),
    );
    const section = el(
      "section",
      { className: "panel media-library" },
      el("h2", {}, "Pictures and sounds"),
      el("p", { className: "hint" }, "Yours alone, for any world: choose files, or drop them here."),
      el("div", { className: "buttons" }, el("label", { className: "button-like" }, "Add pictures or sounds...", file)),
      byAddress,
      said,
      held,
      list,
    );
    section.ondragover = (event) => {
      event.preventDefault();
      section.classList.add("dropping");
    };
    section.ondragleave = () => section.classList.remove("dropping");
    section.ondrop = (event) => {
      event.preventDefault();
      section.classList.remove("dropping");
      sendAll([...event.dataTransfer.files]);
    };
    load();
    return section;
  }

  function libraryCard(asset, load, said) {
    const fetched = asset.fetched ? new Date(asset.fetched).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" }) : null;
    const lines = [
      facts(asset),
      asset.link ? `From ${asset.link}` : null,
      fetched ? `fetched ${fetched}` : null,
      asset.problem ? `Last fetch: ${asset.problem}` : null,
    ].filter(Boolean);
    return el(
      "li",
      { className: "asset-card" },
      asset.kind === "picture" ? pictureElement(asset, "asset-thumb") : previewElement(asset),
      el(
        "div",
        { className: "asset-body" },
        el("p", { className: "asset-label" }, asset.label),
        el("p", { className: "hint" }, lines.join(" · ")),
        credit(asset),
        el(
          "div",
          { className: "buttons" },
          named(button("Change", () => changeInLibrary(asset, load), "small"), `Change ${asset.label}`),
          asset.link ? named(button("Fetch again", async () => {
            try {
              const got = await api(`/assets/${asset.id}/fetch`, undefined, { method: "POST" });
              said.textContent = got.problem ? `${asset.label}: ${sentence(got.problem)}` : `${asset.label} fetched again.`;
            } catch (e) {
              said.textContent = sentence(e.message);
            }
            load();
          }, "small"), `Fetch ${asset.label} again`) : null,
          named(button("Remove", () => removeFromLibrary(asset, load), "small danger"), `Remove ${asset.label}`),
        ),
      ),
    );
  }

  function changeInLibrary(asset, load) {
    const fields = {
      label: el("input", { value: asset.label, maxLength: 100 }),
      description: el("textarea", { value: asset.description, maxLength: 2000, rows: 3 }),
      licence: el("input", { value: asset.licence, maxLength: 200, placeholder: "e.g. CC BY 4.0" }),
      credit: el("input", { value: asset.credit, maxLength: 200, placeholder: "e.g. Drawn by A. Painter" }),
    };
    const said = el("p", { className: "said error", role: "alert" });
    show(
      `Change ${asset.label}`,
      field("Label", fields.label),
      field("Description, read out to those who cannot see it", fields.description),
      field("Licence", fields.licence),
      field("Credit", fields.credit),
      said,
      el(
        "div",
        { className: "buttons" },
        button("Keep it", async () => {
          try {
            const body = Object.fromEntries(Object.entries(fields).map(([k, f]) => [k, f.value.replace(/\s+/g, " ").trim()]));
            await api(`/assets/${asset.id}`, undefined, { method: "PATCH", body });
            dialog.close();
            load();
          } catch (e) {
            said.textContent = sentence(e.message);
          }
        }, "main"),
        button("Cancel", () => dialog.close()),
      ),
    );
  }

  function removeFromLibrary(asset, load) {
    show(
      `Remove ${asset.label}?`,
      el("p", {}, "It goes from your library. Worlds which have it keep their copy."),
      el(
        "div",
        { className: "buttons" },
        button("Remove it", async () => {
          await api(`/assets/${asset.id}`, undefined, { method: "DELETE" }).catch(() => {});
          dialog.close();
          load();
        }, "danger"),
        button("Cancel", () => dialog.close(), "main"),
      ),
    );
  }

  return {
    read,
    portraitUrl,
    portraitsKey,
    portraitOf,
    choosePortrait,
    choosePicture,
    shownPanel,
    worldPanel,
    soundBar,
    librarySection,
  };
})();
