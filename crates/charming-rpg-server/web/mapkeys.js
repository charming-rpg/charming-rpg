// The keyboard: aiming, and stepping a chosen token.
import { session } from "./app.js";
import { aimOn, cellShade, hovered } from "./mapaim.js";
import { chosenId, draw, placeToken } from "./mapdraw.js";
import { engine } from "./mapengine.js";
import { fromServer, middleAt } from "./mapgeometry.js";
import { canMove, clicked } from "./mapinput.js";
import { clearTools, edit, goBack, pathOptions, reachOf, showRoute, tint, walkTo } from "./mapmoving.js";
import { state, tokens } from "./mapstate.js";

// The keyboard.

/** What an arrow key does to a position: on a hex map, `q` and `r`. */
const ARROWS = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** While the map asks, the arrow keys go over it, and `Enter` chooses, so
 * nothing needs a pointer. */
function aimByKeys(event) {
  event.preventDefault();
  const at = state.aiming.cursor ?? state.aiming.token.at;
  if (event.key === "Enter") {
    return aimOn(at);
  }
  const next = state.shape.step(at, ...ARROWS[event.key]) ?? at;
  state.aiming.cursor = next;
  state.parts.flashes.querySelector(".map-cursor")?.remove();
  state.parts.flashes.append(cellShade(next, "map-cursor"));
  const { x, y } = { x: state.shape.centre(next).x, y: state.shape.centre(next).y };
  hovered({ x, y });
  state.parts.status.textContent = `(${next[0]}, ${next[1]}): Enter to choose, Esc to cancel.`;
  return null;
}

export function keyed(event) {
  if (state.aiming && (event.key in ARROWS || event.key === "Enter")) {
    aimByKeys(event);
    return;
  }
  const node = event.target.closest?.(".token");
  if (!node) {
    return;
  }
  const id = Number(node.dataset.id);
  const token = state.map.tokens.find((t) => t.id === id);
  if (!token) {
    return;
  }
  if (event.key in ARROWS && canMove(token)) {
    event.preventDefault();
    stepToken(token, event.key);
  } else if (event.key === "Enter") {
    event.preventDefault();
    if (state.stepping) {
      commitStep();
    } else {
      clicked(token);
    }
  } else if (event.key === " ") {
    event.preventDefault();
    clicked(token);
  } else if (event.key === "Escape" && state.stepping) {
    const { token: held } = state.stepping;
    state.stepping = null;
    goBack(held);
    if (state.behind) {
      state.behind = false;
      draw(false);
    }
  }
}

function stepToken(token, key) {
  if (!state.stepping || state.stepping.token.id !== token.id) {
    const options = session.gm ? [] : pathOptions(token).filter((o) => o.unavailable == null);
    state.stepping = { token, goal: token.at, options, reach: null, reached: null };
    if (options[0]) {
      state.stepping.reach = reachOf(token, options[0]).catch(() => null);
      state.stepping.reach.then((reach) => {
        if (state.stepping && reach) {
          state.stepping.reached = reach;
          tint(reach);
          showRoute(state.stepping.goal);
        }
      });
    }
  }
  const next = state.shape.step(state.stepping.goal, ...ARROWS[key]);
  if (!next) {
    return;
  }
  state.stepping.goal = next;
  const { x, y } = middleAt(token, next);
  placeToken(tokens.get(token.id).node, x, y);
  showRoute(next);
  state.parts.status.textContent = `${token.name}: Enter to go, Esc to stay.`;
}

function commitStep() {
  const { token, goal, options, reach } = state.stepping;
  state.stepping = null;
  // The move's own notice draws what the server says next
  state.behind = false;
  clearTools();
  if (session.gm) {
    return edit({ kind: "place", entity: token.id, at: goal });
  }
  return walkTo(token, goal, options, reach);
}

/** Says how far something is, for the keyboard (see Drawing the map in docs/page/maps.md). */
export async function describe(id) {
  const token = state.map?.tokens.find((t) => t.id === id);
  const from = state.map?.tokens.find((t) => t.yours) ?? state.map?.tokens.find((t) => t.id === chosenId());
  if (!token) {
    return;
  }
  state.parts.status.textContent = token.name;
  if (!from || from.id === id) {
    return;
  }
  try {
    const { text } = engine.ask("measure", [id, from.id])
      ?? await fromServer(`/maps/${state.map.id}/measure?from=${id}&to=${from.id}`);
    const said = `${token.name}, ${text} from ${from.name}`;
    tokens.get(id)?.node.setAttribute("aria-label", said);
    if (state.focused === id) {
      state.parts.status.textContent = said;
    }
  } catch {
    // The name alone will do.
  }
}
