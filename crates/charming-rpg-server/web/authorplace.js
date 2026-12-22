// A rule of the game which failed says where it is, "(at systems/x.charmrpg:433:14)": for the
// author who mends it, not the sentence a GM or a player reads. The sentence is plain, and the GM
// has the place in a small fold under it, "For the author"; a player has it nowhere. The server's
// log and the Timeline keep it whole (see Errors in actions in docs/engine/worlds.md).
import { session } from "./app.js";
import { h } from "./vdom.js";

const PLACE = /\s*\(at ([^()\s]+):(\d+):\d+\)/g;
/** The places of the sentences made plain, by sentence, as a screen draws them from the sentence. */
const places = new Map();
/** The keys of an answer which hold what a GM or player reads of a failure. */
const WORDS = new Set(["unavailable", "reason", "error", "errors"]);

/** The file as the content has it, not as the server's disk does. */
function relative(path) {
  return path.replace(/^.*\/content\//, "").replace(/^\/+/, "");
}

/** `text` without the place of a rule which failed, remembered for the GM's fold. */
export function plain(text) {
  if (typeof text !== "string" || !text.includes("(at ")) {
    return text;
  }
  let first = null;
  const said = text.replace(PLACE, (_, path, line) => {
    first ??= `${relative(path)}, line ${line}`;
    return "";
  });
  if (first && session?.gm) {
    if (places.size > 200) {
      places.clear();
    }
    places.set(said, first);
  }
  return said;
}

/** The place of a sentence made plain, for the GM alone: "systems/x.charmrpg, line 433". */
export function placeOf(sentence) {
  return session?.gm ? places.get(sentence) ?? null : null;
}

/** The fold under a sentence, as the page draws it, or `null` where it has no place or the viewer is no GM. */
export function foldOf(sentence) {
  const place = placeOf(sentence);
  return place
    ? h("details", { className: "for-author" }, h("summary", {}, "For the author"), h("small", {}, place))
    : null;
}

/** The same, as an element, for what is drawn by hand. */
export function foldElement(sentence, el) {
  const place = placeOf(sentence);
  return place ? el("details", { className: "for-author" }, el("summary", {}, "For the author"), el("small", {}, place)) : null;
}

/** An answer with the places taken out of what is said of a failure, wherever it is. */
export function tidy(value, key = null) {
  if (typeof value === "string") {
    return WORDS.has(key) ? plain(value) : value;
  }
  if (Array.isArray(value)) {
    return value.map((v) => tidy(v, key));
  }
  if (value && typeof value === "object") {
    for (const k of Object.keys(value)) {
      value[k] = tidy(value[k], k);
    }
  }
  return value;
}
