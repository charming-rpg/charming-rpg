// Measuring, which is the game's own distance along a ruler's corners, and pings, which everyone sees.
import { session, trying } from "./app.js";
import { engine } from "./mapengine.js";
import { fromServer, PING_MS, points, svg } from "./mapgeometry.js";
import { pointIn } from "./mapinput.js";
import { routeLabel } from "./mapmoving.js";
import { state, view } from "./mapstate.js";
import { showView } from "./mapview.js";

// Measuring. A ruler is the game's own distance, along its corners.

export async function measured(points) {
  const said = engine.ask("measure", points);
  if (said) {
    return said;
  }
  const text = points.map((p) => p.join(","));
  const via = text.slice(1, -1).join(";");
  const middle_ = via ? `&via=${encodeURIComponent(via)}` : "";
  return fromServer(`/maps/${state.map.id}/measure?from=${text[0]}&to=${text[text.length - 1]}${middle_}`);
}

export function clearRuler() {
  state.ruler = null;
  if (state.parts && !state.aiming && !state.press?.dragging) {
    state.parts.tools.replaceChildren();
  }
}

export function rulerDown(at) {
  if (!at) {
    return;
  }
  state.ruler ??= { points: [], goal: null, text: "" };
  if (state.ruler.goal == null || !same(at, state.ruler.points[state.ruler.points.length - 1])) {
    state.ruler.points.push(at);
  }
  state.ruler.goal = at;
  drawRuler();
}

export const same = (a, b) => a && b && a[0] === b[0] && a[1] === b[1];

export function rulerTo(at) {
  if (!state.ruler || !at || same(at, state.ruler.goal)) {
    return;
  }
  state.ruler.goal = at;
  drawRuler();
  measureRuler();
}

/** The end of a drag is a corner, so the next click carries on from it. */
export function rulerUp(dragged) {
  if (state.ruler && dragged && !same(state.ruler.goal, state.ruler.points[state.ruler.points.length - 1])) {
    state.ruler.points.push(state.ruler.goal);
  }
  measureRuler();
}

async function measureRuler() {
  if (!state.ruler) {
    return;
  }
  const held = state.ruler;
  const points = same(held.goal, held.points[held.points.length - 1])
    ? held.points
    : [...held.points, held.goal];
  if (points.length < 2) {
    return;
  }
  const asked = JSON.stringify(points);
  held.asked = asked;
  try {
    const { text } = await measured(points);
    if (held === state.ruler && held.asked === asked) {
      held.text = text;
      drawRuler();
      state.parts.status.textContent = `Measured: ${text}`;
    }
  } catch {
    // The line still shows.
  }
}

function drawRuler() {
  const spots = [...state.ruler.points, state.ruler.goal].map(state.shape.centre);
  const end = spots[spots.length - 1];
  state.parts.tools.replaceChildren(svg(
    "g",
    { class: "map-route map-ruler" },
    svg("polyline", { points: spots.map((p) => `${p.x},${p.y}`).join(" ") }),
    ...spots.slice(0, -1).map((p) => svg("circle", { cx: p.x, cy: p.y, r: 4 })),
    ...(state.ruler.text ? [routeLabel(end, state.ruler.text)] : []),
  ));
}

// Pings, which everyone sees.

export async function pingAt(point, moveViews) {
  const at = pointIn(point);
  if (!at) {
    return;
  }
  await trying(state.parts.status, async () => {
    await fromServer(`/maps/${state.map.id}/pings`, {
      method: "POST",
      body: { at, view: Boolean(moveViews && session.gm) },
    });
  });
}

/** Someone pinged: a flash, and for the GM's `Shift`, the view goes there. */
export function pinged(ping) {
  ping = points(ping);
  if (!state.map || ping.map !== state.map.id) {
    return;
  }
  const { x, y } = state.shape.centre(ping.at);
  const flash = svg("g", { class: "map-ping", transform: `translate(${x} ${y})` }, svg("circle", { r: 18 }), svg("circle", { r: 18 }));
  state.parts.flashes.append(flash);
  setTimeout(() => flash.remove(), PING_MS);
  if (ping.view) {
    const { clientWidth, clientHeight } = state.parts.stage;
    view.x = clientWidth / 2 - x * view.k;
    view.y = clientHeight / 2 - y * view.k;
    view.adjusted = true;
    showView();
  }
}
