// A creature newly in the party's sight, off the part of the map shown (see
// Newcomers in docs/page/maps.md): the GM's map says so at the frame's edge,
// with a small button pointing to it, which brings it into view when pressed.
// The map never moves by itself. It is presentation: nothing is stored or
// sent, and it reads what the GM's overlay says the party knows.
import { session } from "./app.js";
import { partyKnows } from "./mapfog.js";
import { state, view } from "./mapstate.js";
import { showView } from "./mapview.js";

/** Arrows for the eight ways round, from the right, clockwise. */
const ARROWS = ["→", "↘", "↓", "↙", "←", "↖", "↑", "↗"];
/** How far inside the frame's edge a mark is kept, across and down. */
const SIDE = 70;
const EDGE = 24;

// The creatures the party knew of on the map shown, to tell what is new, and
// those newly known which the GM has not yet seen come into view or pressed
const known = { map: null, ids: new Set() };
const arrived = new Map();

/** The creatures to tell of: not scenery, nor a character of the party,
 * standing where the party knows. */
function sighted() {
  const ids = new Set();
  for (const t of state.map?.tokens ?? []) {
    if (t.at && t.kind !== "scenery" && !(t.seated && t.kind === "character") && partyKnows(t.at) === true) {
      ids.add(t.id);
    }
  }
  return ids;
}

/** Notes who has come into the party's knowledge since the map was last
 * read, as it is drawn. A map just opened, or the GM looking as a character
 * or with no fog, tells of none. */
export function noteNewcomers() {
  const here = session?.gm && state.map && state.seeAs == null && session.overlay?.known ? `${session.path}:${state.map.id}` : null;
  const now = here ? sighted() : new Set();
  if (here !== known.map) {
    known.map = here;
    arrived.clear();
  } else {
    for (const id of now) {
      if (!known.ids.has(id)) {
        arrived.set(id, true);
      }
    }
    for (const id of [...arrived.keys()]) {
      if (!now.has(id)) {
        arrived.delete(id);
      }
    }
  }
  known.ids = now;
  showMarks();
}

/** Brings the creature into view, centred, as Show on map does. */
function bring(token) {
  const { x, y } = state.shape.centre(token.at);
  const { clientWidth, clientHeight } = state.parts.stage;
  view.x = clientWidth / 2 - x * view.k;
  view.y = clientHeight / 2 - y * view.k;
  view.adjusted = true;
  arrived.delete(token.id);
  showView();
}

/** Draws a mark at the frame's edge for each newcomer off the part shown;
 * one which is in view needs none, and is forgotten. */
export function showMarks() {
  const stage = state.parts?.stage;
  if (!stage || !state.shape) {
    return;
  }
  let layer = stage.querySelector(".map-newcomers");
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "map-newcomers";
    stage.append(layer);
  }
  const { clientWidth: width, clientHeight: height } = stage;
  const marks = [];
  for (const id of [...arrived.keys()]) {
    const token = state.map?.tokens.find((t) => t.id === id && t.at);
    if (!token) {
      arrived.delete(id);
      continue;
    }
    const { x, y } = state.shape.centre(token.at);
    const sx = view.x + x * view.k;
    const sy = view.y + y * view.k;
    if (sx >= 0 && sx <= width && sy >= 0 && sy <= height) {
      arrived.delete(id);
      continue;
    }
    const angle = Math.atan2(sy - height / 2, sx - width / 2);
    const way = ARROWS[(Math.round(angle / (Math.PI / 4)) + 8) % 8];
    const button = document.createElement("button");
    button.type = "button";
    button.className = "map-newcomer small";
    button.dataset.id = id;
    button.style.left = `${Math.min(Math.max(sx, SIDE), width - SIDE)}px`;
    button.style.top = `${Math.min(Math.max(sy, EDGE), height - EDGE)}px`;
    button.textContent = `${way} ${token.name}`;
    button.title = `${token.name} has come into the party's sight, off the part of the map shown: press to bring it into view`;
    // A press is not a pan of the map under it
    button.addEventListener("pointerdown", (event) => event.stopPropagation());
    button.addEventListener("click", () => bring(token));
    marks.push(button);
  }
  layer.replaceChildren(...marks);
  apart(layer, marks);
}

/** Moves the marks off one another, and off the card of what waits over the
 * page, in the direction of the frame's middle, as they are all kept at its
 * edge: two creatures come in at one corner as often as not. */
function apart(layer, marks) {
  const stage = layer.getBoundingClientRect();
  const taken = [...document.querySelectorAll(".notices > *")].map((n) => n.getBoundingClientRect()).filter((r) => r.width > 0);
  const meets = (a, b) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  const placed = [];
  for (const mark of marks) {
    const down = parseFloat(mark.style.top) > stage.height / 2 ? -1 : 1;
    for (let tries = 0; tries < 40; tries++) {
      const box = mark.getBoundingClientRect();
      if (![...taken, ...placed].some((other) => meets(box, other))) {
        break;
      }
      const was = mark.style.top;
      mark.style.top = `${parseFloat(was) + down * (box.height + 4)}px`;
      const now = mark.getBoundingClientRect();
      // Not out of the frame: the mark stays where it was, over another
      if (now.top < stage.top || now.bottom > stage.bottom) {
        mark.style.top = was;
        break;
      }
    }
    placed.push(mark.getBoundingClientRect());
  }
}
