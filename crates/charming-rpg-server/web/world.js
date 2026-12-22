// Opening a world: reading it, leaving it, and the requests a world's page makes.
import { plain } from "./authorplace.js";
import { refresh } from "./actions.js";
import { api, apiAll, forget, joinShelves, save, session, setSession } from "./app.js";
import { readDiscord } from "./discord.js";
import { readSafety } from "./safety.js";
import { drawingIn, leaveTo, setLeaveTo, showStart } from "./library.js";
import { overlayWhileDrawing } from "./mapstate.js";
import { listen } from "./listen.js";
import { MapPanel } from "./map.js";
import { begin } from "./measure.js";
import { people } from "./people.js";
import { firstPanels, panelsFor, render } from "./play.js";
import { account } from "./signin.js";
import { keptLayout } from "./windows.js";

/** Opens a world: all of it, or, for the GM, a window's own panels, in its
 * columns, and its map (see Windows in docs/page/gm-screen.md). */
export async function enter(world, token, said, view = null) {
  const done = begin("world");
  const path = `/worlds/${encodeURIComponent(world)}`;
  let summary;
  try {
    summary = await api(path, token);
  } catch (e) {
    if (said) {
      said.textContent = e.message;
    } else {
      forget();
      showStart(e.message);
    }
    return;
  }
  const gm = summary.role === "gm";
  overlayWhileDrawing(gm && drawingIn(world));
  const known = panelsFor(gm);
  const columns = view
    ? view.columns.map((c) => c.filter((name) => known[name])).filter((c) => c.length > 0)
    : [];
  const alone = columns.length ? columns : null;
  save(world, token);
  setSession({
    world,
    token,
    path,
    gm,
    keeper: summary.keeper,
    summary,
    play: { panels: [], errors: [] },
    // The last Timeline entry shown, so a notice of it is not news.
    shown: 0,
    live: false,
    busy: false,
    message: null,
    refreshes: 0,
    // What the player is doing, and the reading it was chosen during (see
    // `nowDoing`)
    doing: null,
    doingFrom: 0,
    streams: new AbortController(),
    // The panels this window shows, the GM's or a player's: in the first,
    // all but those out in windows of their own.
    panels: alone ? alone.flat() : firstPanels(gm),
    // Its columns, if it says, as a window of its own or a layout kept does.
    columns: alone,
    // Whether this is a window of some panels alone.
    window: alone != null,
    // The map it shows, as a window of its own may say.
    mapId: alone ? view.map ?? null : null,
    // The character a table display sees as.
    display: alone && alone.join() === "map" ? view.as ?? null : null,
    // The windows the GM keeps (see Where a layout is kept in docs/page/gm-screen.md).
    kept: null,
  });
  MapPanel.pointerInHand();
  if (gm && !alone) {
    await keptLayout(session);
  }
  if (session.display != null) {
    MapPanel.lookAs(session.display);
  }
  // Voice and Table chat, beside the world's name (see Discord in PAGE.md).
  await readDiscord(session);
  // Its lines and veils, and for the GM, a signal not yet seen
  await readSafety(session);
  // A world token holder in a world of several seats chooses who to play
  // before anything is played as the first free one
  const holdsToken = !gm && Boolean(token) && !alone;
  if (holdsToken) {
    const seats = await request("/seats").catch(() => []);
    if (seats.length > 1) {
      // What they chose before in this window, if it is still a seat
      const kept = sessionStorage.getItem(`charming.seat.${world}`);
      session.seatKey = seats.some((s) => s.character === kept) ? kept : null;
      if (session.seatKey) {
        session.summary = await request("");
      }
    }
  }
  if (summary.player == null || (holdsToken && session.seatKey === null)) {
    // A player with no character yet chooses one first.
    render();
    atTop();
    done();
    listen(session);
    await people();
    return;
  }
  await refresh();
  atTop();
  done();
  listen(session);
  if (await hasACharacterToBring()) {
    await people();
  } else {
    await sayWhereCharactersAre();
  }
}

/** A world opens at its top, with its header and tabs in sight, wherever
 * the page it was opened from was scrolled to, as the list of worlds may be
 * long. */
function atTop() {
  window.scrollTo(0, 0);
}

/** Why nobody was offered, for someone with a character in another world. */
async function sayWhereCharactersAre() {
  if (!account || session.token || session.gm) {
    return;
  }
  const system = encodeURIComponent(session.summary.system);
  const { systems } = await apiAll(`/characters?system=${system}`, undefined, joinShelves).catch(() => ({ systems: [] }));
  const elsewhere = systems
    .flatMap((s) => s.characters)
    .filter((c) => c.world != null && c.world !== session.world);
  const seats = await request("/seats").catch(() => []);
  if (elsewhere.length > 0 && seats.some((s) => !s.taken)) {
    const where = elsewhere.map((c) => `${c.name} is in ${c.world}`).join(", ");
    info(`${where}. Take them back there to bring them here.`);
    render();
  }
}

/** Whether someone in a one-seat world could bring their own character. A
 * world with several seats asks in any case, as the player has none yet. */
async function hasACharacterToBring() {
  if (!account || session.token || session.gm) {
    return false;
  }
  const seats = await request("/seats").catch(() => []);
  return seats.length === 1 && !seats[0].taken && (await ownCharacters()).length > 0;
}

/** The player's own characters of this game system, which are not elsewhere. */
export async function ownCharacters() {
  return (await libraryCharacters()).filter((c) => c.world == null);
}

/** Every character of this game system in the player's library, wherever it is. */
export async function libraryCharacters() {
  if (!account || session.token || session.gm) {
    return [];
  }
  const system = encodeURIComponent(session.summary.system);
  const { systems } = await apiAll(`/characters?system=${system}`, undefined, joinShelves);
  return systems.flatMap((s) => s.characters);
}

export function leave() {
  session?.streams.abort();
  forget();
  // A test world goes back to its design
  const to = leaveTo;
  setLeaveTo(null);
  if (to) {
    setSession(null);
    to();
  } else {
    showStart();
  }
}

/** The world was removed, or the token stopped working. */
export function shutOut(error) {
  // Says which world it was, by the name its GM gave it, where the server's
  // words say "this world": it is not there to ask
  const name = session?.summary?.name;
  const said = name ? error.message.replace(/^this world\b/i, `The world ${name}`) : error.message;
  setLeaveTo(null);
  session?.streams.abort();
  forget();
  showStart(said);
}

export const request = (path, options) => api(session.path + path, session.token, options);

/** A list of the world's, read whole from its pages (see `apiAll`). */
export const requestAll = (path, join, options) => apiAll(session.path + path, session.token, join, options);

// A world shut out while something it asked was still on its way has no
// session to say it in. A new message is shown in the card's short form: More
// opens what was shown when it was pressed, not what comes after (see What
// waits and what was said in docs/page/maps.md)
export function info(text) {
  if (session) {
    session.message = { text, error: false };
    session.noticesOpen = false;
  }
}

export function problem(text) {
  if (session) {
    session.message = { text: plain(text), error: true };
    session.noticesOpen = false;
  }
}
