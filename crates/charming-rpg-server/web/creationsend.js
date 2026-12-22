// What the character maker sends and reads: choices, options and pictures, and
// going from one step, or one draft, to another.
import { accepted, api, app, lockedTo, session } from "./app.js";
import { render } from "./creation.js";
import { loadForm, preview } from "./creationpreview.js";
import { RETRY_MS, current, designOf, handedOn, path, renderBar, ui } from "./creationstate.js";
import { showStart } from "./library.js";
import { timed } from "./measure.js";
import { render as drawWorld } from "./play.js";
import { h } from "./vdom.js";
import { possessive } from "./words.js";
import { enter, info } from "./world.js";

// Talking to the server.

/** Sends a change. One goes at a time, as each is made from the revision
 * the last one gave, and the page says when it is saved. Choices made
 * meanwhile wait in `ui.queue`, and each goes from the revision the one
 * before it gave, so none is lost and none is told "Changed elsewhere". */
export function send(job) {
  ui.sending = attempt(job).finally(() => {
    ui.sending = null;
    // A choice made while the page was drawing what the last one gave,
    // after the queue was emptied, goes now. One which waits on a lost
    // connection goes when the retry does.
    if (ui.queue.length && ui.status !== "lost") {
      send(ui.queue.shift());
    }
  });
  return ui.sending;
}

async function attempt(job) {
  ui.pending = job;
  ui.status = "saving";
  ui.pointing = null;
  renderBar();
  try {
    let answer = await job();
    ui.draft = answer;
    // The page is drawn once, when the last waiting choice is saved, so
    // a list does not flick back to its old value in between.
    while (ui.queue.length) {
      ui.pending = ui.queue.shift();
      answer = await ui.pending();
      ui.draft = answer;
    }
    ui.pending = null;
    ui.picking = null;
    ui.status = "saved";
    ui.draft = answer;
    ui.preview = null;
    // The choice is saved. Reading again what it changed is not the save:
    // a failure there says so, and does not take the save for lost.
    try {
      await loadOptions();
      await loadForm();
    } catch (again) {
      ui.note = `Saved, but what it changed could not be read (${again.message}). Reload the page to carry on.`;
    }
    render();
    return answer;
  } catch (e) {
    ui.picking = null;
    if (e.status) {
      // Refused: what waits was chosen from what the page showed, which
      // the refusal may change, so it is not sent.
      ui.queue = [];
    }
    if (e.status === 409 && e.body?.takes_off && ui.pending?.confirmed) {
      // The choice would take others off: nothing is changed until the
      // player says to go on (see Changing your mind in docs/engine/characters.md)
      ui.asking = { takes: e.body.takes_off, job: ui.pending.confirmed };
      ui.pending = null;
      ui.status = "saved";
      ui.preview = null;
      render();
    } else if (e.status === 409) {
      ui.pending = null;
      ui.status = "saved";
      try {
        ui.draft = await api(path());
        ui.note = "Changed elsewhere, so this shows the latest. Make your choice again.";
        await loadOptions();
      } catch (again) {
        ui.note = `Changed elsewhere, and the latest could not be read (${again.message}). Reload the page to carry on.`;
      }
      render();
    } else if (e.status) {
      ui.pending = null;
      ui.status = "saved";
      ui.preview = null;
      ui.note = e.message;
      render();
    } else {
      ui.status = "lost";
      render();
      setTimeout(() => {
        if (ui.status === "lost" && ui.pending && !ui.sending) {
          send(ui.pending);
        }
      }, RETRY_MS);
    }
    return null;
  }
}

export function choose(request) {
  const url = path(`/steps/${ui.step}`);
  // The revision is read when the choice is sent, not when it is made.
  const job = () => api(url, null, { method: "PUT", body: { revision: ui.draft.revision, choice: request } });
  // The same choice, once the player has been told what it takes off
  job.confirmed = () => api(url, null, { method: "PUT", body: { revision: ui.draft.revision, choice: request, confirm: true } });
  ui.note = null;
  ui.asking = null;
  if (ui.sending || ui.pending) {
    ui.queue.push(job); // The choice before this is not saved yet.
    return timed("maker.choice", ui.sending);
  }
  // Begun before it is sent, so it is sent within it, with its trace
  return timed("maker.choice", () => send(job));
}

/** The options of a step, or `null` if it has none. */
async function optionsOf(s) {
  if (s.kind !== "assign" && s.kind !== "choose") {
    return null;
  }
  const { group, q, page } = ui.query[s.id] ?? {};
  const query = new URLSearchParams();
  if (group) {
    query.set("group", group);
  }
  if (q) {
    query.set("q", q);
  }
  if (page) {
    query.set("page", page);
  }
  // Every page, as one list which scrolls: pages inside a step which
  // scrolls were two ways to move at once (A human QA pass, 37)
  query.delete("page");
  const ask = (n) => {
    const q = new URLSearchParams(query);
    if (n > 1) {
      q.set("page", n);
    }
    const text = q.toString();
    return api(path(`/steps/${s.id}/options${text ? `?${text}` : ""}`));
  };
  const first = await ask(1);
  if (!first || !(first.pages > 1)) {
    return first;
  }
  const rest = await Promise.all(Array.from({ length: first.pages - 1 }, (_, i) => ask(i + 2)));
  return { ...first, options: [...first.options, ...rest.flatMap((r) => r.options)], page: 1, pages: 1 };
}

/** Reads the options of the step shown. An answer which a later one has
 * overtaken, or for a step since left, is dropped. */
export async function loadOptions() {
  const s = current();
  const asked = ++ui.optionsAsked;
  const options = await optionsOf(s);
  if (asked === ui.optionsAsked && current().id === s.id) {
    ui.options = options;
    // The names of what a step offers, kept for saying what a search
    // hides, which is chosen
    for (const o of options?.options ?? []) {
      ui.names[`${s.id}\n${o.id}`] = o.label;
    }
  }
  if (needsPictures(s)) {
    await loadPictures();
  }
}

/** Whether a step draws the player's pictures: a portrait is chosen from
 * them, and drawn from them on Review, the edited character's too. */
const needsPictures = (s) =>
  s?.kind === "picture" ||
  (s?.kind === "review" && (ui.draft.steps.some((x) => x.picture) || editsPortrait())) ||
  // The sheet beside any step shows the portrait chosen
  (ui.form && ui.pictures == null && ui.draft.steps.some((x) => x.picture));

/** The player's own pictures, in their library (see A character's portrait
 * in docs/engine/characters.md), which a `picture` step chooses from. A library which
 * cannot be read is none: the step says so, and may be left for later. */
async function loadPictures() {
  try {
    const got = await api("/assets");
    ui.pictures = got.assets.filter((a) => a.kind === "picture");
  } catch {
    ui.pictures ??= [];
  }
  // One in no world yet can keep no picture, so Upload would be refused
  // (see Limits for those signed in in docs/server/api-server.md)
  ui.keepsNone = (await lockedTo()) > 0;
  if (editsPortrait() && ui.editedPortrait?.character !== ui.draft.editing.character) {
    await loadEditedPortrait();
  }
}

/** An edit of a library character, whose portrait is its own, not its
 * draft's: its `picture` step gives it one there and then, by the
 * character, as an edit keeps no portrait in its choices. In a world its
 * portrait is the world's, changed by Portrait... beside the sheet's title
 * (see A character's portrait in docs/engine/characters.md). */
export const editsPortrait = () => ui.draft?.editing?.place === "library";

/** The edited character's portrait, read from the library with the
 * pictures, so its step and Review show it. */
async function loadEditedPortrait() {
  try {
    const c = await api(`/characters/${ui.draft.editing.character}`);
    ui.editedPortrait = { character: ui.draft.editing.character, picture: c.portrait ?? null };
  } catch {
    ui.editedPortrait = null;
  }
}

/** Goes to a step, which the server must agree can be reached. */
export async function go(step, { push = true, focus = true } = {}) {
  // Pressing Next twice is going there once.
  if (ui.going === step) {
    return;
  }
  ui.going = step;
  const going = ++ui.goes;
  try {
    // A choice still being saved moves the draft's revision on, and a step
    // reached meanwhile would be made from the old one, and told "changed
    // elsewhere" though nothing was
    while (ui.sending) {
      await ui.sending;
    }
    if (going !== ui.goes) {
      return;
    }
    if (step !== ui.step) {
      const reached = await api(path(`/steps/${step}/reach`), null, { method: "POST" });
      if (going !== ui.goes) {
        return;
      }
      ui.draft = reached;
    }
    const options = await optionsOf(ui.draft.steps.find((s) => s.id === step) ?? ui.draft.steps[0]);
    if (going !== ui.goes) {
      return; // Somewhere else was asked for meanwhile.
    }
    // Together, as a step is drawn from its options, and anything can
    // draw the page while they are on their way.
    ui.optionsAsked += 1;
    ui.going = null;
    ui.step = step;
    ui.options = options;
    const shown = ui.draft.steps.find((x) => x.id === step);
    if (needsPictures(shown)) {
      await loadPictures();
    }
    await loadForm();
  } catch (e) {
    if (going !== ui.goes) {
      return;
    }
    ui.going = null;
    ui.note = e.status ? e.message : "That step could not be reached. Check your connection.";
    render();
    return;
  }
  ui.preview = null;
  ui.pointing = null;
  ui.helpOpen = null;
  ui.note = null;
  if (push) {
    history.pushState(null, "", `#draft/${ui.draft.id}/${step}`);
  }
  render();
  if (focus) {
    app.querySelector(".wz-step h2")?.focus();
  }
}

export function leave(message, id) {
  const design = designOf();
  const drafted = ui.draft?.id ?? null;
  handedOn.made = id ?? null;
  ui.goes += 1;
  ui.going = null;
  ui.optionsAsked += 1;
  ui.draft = null;
  ui.step = null;
  ui.options = null;
  ui.status = "saved";
  ui.confirming = false;
  handedOn.news = message ?? null;
  history.pushState(null, "", location.pathname);
  const from = drafted ? worldOf(drafted, null) : null;
  if (!design && from) {
    // Back to the world it was opened from, which says what was done
    worldOf(drafted, false);
    handedOn.news = null;
    session?.streams.abort();
    enter(from.world, from.token, null).then(() => {
      if (message && session?.world === from.world) {
        info(message);
        // An offer the GM has not answered: the message goes when they do
        if (offerMade?.said === message) {
          session.message.offer = offerMade;
        }
        drawWorld();
      }
    });
    return;
  }
  if (design && handedOn.toDesign) {
    // Back to the design, which says what was done
    handedOn.news = null;
    handedOn.toDesign(design, message ?? "", drafted);
    return;
  }
  showStart();
}

// The world a draft was opened from, by its id, kept as the seats are, so
// finishing goes back to it (see The first screen in docs/page/playing.md).
const WORLDS_KEY = "charming.draftWorlds";
/** Reads, with `set` null, the world a draft came from, or, with `set` a
 * world, keeps it, or, with `set` false, forgets it. */
function worldOf(id, set) {
  let all = {};
  try {
    all = JSON.parse(sessionStorage.getItem(WORLDS_KEY) ?? "{}");
  } catch {
    // None known
  }
  if (set === null) {
    return all[id] ?? null;
  }
  if (set) {
    all[id] = set;
  } else {
    delete all[id];
  }
  try {
    sessionStorage.setItem(WORLDS_KEY, JSON.stringify(all));
  } catch {
    // Without storage, a reload goes to the first screen
  }
  return null;
}

// The seat a draft is made for, by its id, kept for the browser's session so a
// reload keeps it (see Making a character for a seat in PAGE.md).
const SEATS_KEY = "charming.draftSeats";
export const seatsFor = () => {
  try {
    return JSON.parse(sessionStorage.getItem(SEATS_KEY) ?? "{}");
  } catch {
    return {};
  }
};
export const keepSeat = (id, seat) => {
  const all = seatsFor();
  if (seat) {
    all[id] = seat;
  } else {
    delete all[id];
  }
  try {
    sessionStorage.setItem(SEATS_KEY, JSON.stringify(all));
  } catch {
    // Without storage, the seat is still known until the page is left.
  }
};

/** What the maker says of the seat it is for: the world's name, the seat's
 * own character as the scenario made it, and whether the GM must say yes
 * (a world with an automatic GM takes it at once). Whatever cannot be read
 * is left out. */
async function seatInfoOf(seat, token) {
  const world = `/worlds/${encodeURIComponent(seat.world)}`;
  const [summary, seats, safety] = await Promise.all([
    api(world, token).catch(() => null),
    api(`${world}/seats`, token).catch(() => []),
    api(`${world}/safety`, token).catch(() => null),
  ]);
  return {
    ...seat,
    worldName: summary?.name ?? null,
    about: seats.find((s) => s.character === seat.seat)?.summary ?? null,
    automatic: safety?.automatic === true,
  };
}

/** The maker's line for a seat: where the character is for, and that the
 * GM says yes, from its first step. */
export function seatNote() {
  const info = ui.seatInfo;
  if (!info || designOf() || ui.draft?.editing) {
    return null;
  }
  const where = info.worldName ? ` in ${info.worldName}` : "";
  return h(
    "p",
    { className: "wz-seat-note", id: "wz-seat-note" },
    `Made for ${possessive(info.name)} seat${where}. `,
    info.about ? `The scenario's own ${info.name} is ${info.about}; this character starts as you make it. ` : "",
    info.automatic ? "It takes the seat as you finish." : "The GM is asked when you finish: it waits for their yes before it plays.",
  );
}

// What was just offered for a seat, with the words said of it
let offerMade = null;

/** Brings what was just made into the seat it was made for, and says so. */
export async function bringMade(made, seat) {
  offerMade = null;
  const path = `/worlds/${encodeURIComponent(seat.world)}/seats/${encodeURIComponent(seat.seat)}`;
  try {
    const brought = accepted(await api(path, null, { method: "POST", body: { library: made.id } }));
    if (brought.offered) {
      const said = `${made.name} is in your library, and offered for ${possessive(seat.name)} seat. The GM will say.`;
      offerMade = { id: made.id, name: made.name, seat: seat.name, said };
      return said;
    }
    return `${made.name} is in your library, and plays in ${possessive(seat.name)} seat.`;
  } catch (e) {
    return `${made.name} is in your library, but could not be brought into ${possessive(seat.name)} seat: ${e.message}`;
  }
}

export async function open(id, step, seat = null) {
  if (seat) {
    keepSeat(id, seat);
  }
  if (session?.world && !worldOf(id, null)) {
    worldOf(id, { world: session.world, token: session.token ?? null });
  }
  ui.status = "saved";
  ui.note = null;
  ui.confirming = false;
  ui.preview = null;
  ui.query = {};
  ui.names = {};
  ui.pictures = null;
  ui.said = "";
  ui.seatInfo = null;
  try {
    ui.draft = await api(`/drafts/${id}`);
  } catch (e) {
    history.replaceState(null, "", location.pathname);
    showStart(e.message);
    return;
  }
  preview.load(ui.draft.system, ui.draft.state?.layers ?? [], ui.draft.state?.world ?? null);
  // For a seat in a world: what the world and the seat are, said from the start
  ui.seatInfo = seatsFor()[id] ? await seatInfoOf(seatsFor()[id], worldOf(id, null)?.token ?? session?.token ?? null) : null;
  handedOn.designName = null;
  if (designOf()) {
    handedOn.designName = await api(`/designs/${designOf()}`).then((d) => d.name).catch(() => null);
  }
  const furthest = ui.draft.steps.filter((s) => s.reached).pop();
  ui.step = null;
  await go(step ?? furthest.id);
  if (ui.step == null) {
    // The address named a step which cannot be reached yet.
    await go(furthest.id);
  }
}
