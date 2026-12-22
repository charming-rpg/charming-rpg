// A definition drawn by its game's card, for the GM's pickers of definitions
// (Give an item, Add to the world and an ending's rewards): what the picker
// shows below its list of the one pointed at or chosen, so the GM reads what
// an item does before giving it (see An option drawn by its game's card in
// ENGINE.md). A type with no card shows nothing.

import { Sheet } from "./sheet.js";
import { h } from "./vdom.js";

// The page's own box is round it, as in the character maker
const CARD = { title: false, act: null, ask: null, why: null };

/** `peek` for a picker: `get(name)` asks the server for the definition's
 * `card`, kept for as long as this is, so pointing back at one asks nothing. */
export function definitionPeek(get) {
  const kept = new Map();
  return (name, label = null) => {
    if (!kept.has(name)) {
      kept.set(name, Promise.resolve(get(name)).catch(() => null));
    }
    // Drawn anew each time, as a description is not kept
    return kept.get(name).then((answer) =>
      answer?.card
        ? h("div", { className: "wz-card picker-card" }, label ? h("h4", { className: "picker-card-name" }, label) : null, Sheet.form(answer.card, CARD))
        : null
    );
  };
}
