// Finding a token on the map (see Reading a map in docs/page/maps.md): a
// character's name over every token while its token is pointed at, chosen or
// found, and the ping which finds it, two rings spreading from it as a map
// ping does. All of it is presentation: nothing is stored or sent.
import { session } from "./app.js";
import { middle, PING_MS, radius, sizeFinds, svg } from "./mapgeometry.js";
import { state, tokens } from "./mapstate.js";

/** How long a find is held, brighter, where motion is not wanted. */
const HELD_MS = 2000;

// The tokens being found, by entity id, each with the timer which ends it
const finding = new Map();
let hovered = null;
let chosen = null;

const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Whether `id` is being found, so its token is drawn brighter. */
export const isFinding = (id) => finding.has(id);

/** The tokens the GM's map names: a seated character's. */
const named = (token) => session?.gm && token.seated && token.kind === "character";

const tokenOf = (id) => state.map?.tokens.find((t) => t.id === id && t.at);

/** Draws the names, in a layer over every token, so none is covered by
 * another: for the GM, the seated character pointed at or chosen, and
 * whatever is being found. */
export function showNames(nowChosen = chosen) {
  chosen = nowChosen;
  const layer = state.parts?.findNames;
  if (!layer) {
    return;
  }
  const ids = new Set(session?.gm ? finding.keys() : []);
  for (const id of [hovered, chosen]) {
    if (id != null && tokenOf(id) && named(tokenOf(id))) {
      ids.add(id);
    }
  }
  const tags = [...ids].filter((id) => tokenOf(id) && tokens.has(id)).map((id) => {
    const token = tokenOf(id);
    const { x, y } = middle(token);
    return svg(
      "g",
      { class: "find-name", "data-id": id, "data-r": radius(token), transform: `translate(${x} ${y})` },
      svg("rect"),
      svg("text", { "text-anchor": "middle" }, token.name),
    );
  });
  layer.replaceChildren(...tags);
  sizeFinds();
}

/** A token moved: its name goes with it. */
export function movedName(id, x, y) {
  state.parts?.findNames?.querySelector(`[data-id="${id}"]`)?.setAttribute("transform", `translate(${x} ${y})`);
}

/** Finds each token of `ids` on the map shown: a ping from it and, for the
 * GM, its name, for a moment; with motion not wanted, its ring held brighter
 * and its name for about two seconds. */
export function find(ids) {
  if (!state.parts) {
    return;
  }
  const still = reduced();
  for (const id of ids) {
    const token = tokenOf(id);
    if (!token || !tokens.has(id)) {
      continue;
    }
    clearTimeout(finding.get(id));
    state.parts.flashes.querySelector(`.map-find-ping[data-id="${id}"]`)?.remove();
    let ping = null;
    if (!still) {
      const { x, y } = middle(token);
      ping = svg("g", { class: "map-find-ping", "data-id": id, transform: `translate(${x} ${y})` }, svg("circle"), svg("circle"));
      state.parts.flashes.append(ping);
    }
    tokens.get(id).node.classList.add("token-found");
    finding.set(id, setTimeout(() => {
      finding.delete(id);
      ping?.remove();
      tokens.get(id)?.node.classList.remove("token-found");
      showNames();
    }, still ? HELD_MS : PING_MS));
  }
  showNames();
}

/** Finds those the viewer is looking for on a map just shown, or on Fit: for
 * the GM each seated character, for a player their own character. */
export function findSeated() {
  const mine = (t) => (session?.gm ? t.seated && t.kind === "character" : t.yours);
  find(state.map?.tokens.filter((t) => t.at && mine(t)).map((t) => t.id) ?? []);
}

/** Listens for a token pointed at, which is named, and for a row of the
 * page's lists which names a character (`data-find`, its id), pointed at or
 * pressed, which finds its token. */
export function watchFinds(standing) {
  const over = (event) => {
    const id = event.target.closest?.(".token")?.dataset.id;
    hovered = id == null ? null : Number(id);
    showNames();
  };
  standing.addEventListener("pointerover", over);
  standing.addEventListener("focusin", over);
  standing.addEventListener("pointerleave", () => {
    hovered = null;
    showNames();
  });
  if (!watchFinds.rows) {
    watchFinds.rows = true;
    const row = (event) => {
      const at = event.target.closest?.("[data-find]");
      if (at && !(event.type === "pointerover" && at.contains(event.relatedTarget))) {
        find([Number(at.dataset.find)]);
      }
    };
    document.addEventListener("pointerover", row);
    document.addEventListener("focusin", row);
    document.addEventListener("click", row);
  }
}
