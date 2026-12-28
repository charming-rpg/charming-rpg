// An action which asks for a point, path or area: the map asks for one, with the rules' own offers.
import { ask, button, el, session, trying } from "./app.js";
import { askDialog } from "./asks.js";
import { commandsFor } from "./entities.js";
import { startEncounter } from "./fights.js";
import { draw } from "./mapdraw.js";
import { fromServer, sendable, svg } from "./mapgeometry.js";
import { pointIn, whyNot } from "./mapinput.js";
import { asking, clearTools, earlier, finish, reachOf, routeIn, routeLabel, showRoute, tint, worked } from "./mapmoving.js";
import { showRun } from "./mappaint.js";
import { clearPicked, moveToMap, pickedHere } from "./mappicked.js";
import { clearRuler, measured, rulerTo, same } from "./mapruler.js";
import { drawing, state } from "./mapstate.js";

// An action which asks for a point, path or area: the map asks for one, with
// everything which can be chosen lit, until it is given or cancelled.

/** What takes an action on the map: the GM's chosen token, or the one the
 * action is for, the player's own unless it is what they command. */
function moverOf(option) {
  const id = session.gm ? session.chosen : (option?.actor ?? state.map?.tokens.find((t) => t.yours)?.id);
  return state.map?.tokens.find((t) => t.id === id) ?? null;
}

/** Puts the map into asking for an action's input. False if it cannot. */
export function aim(option, character) {
  const token = moverOf(option);
  if (!state.map || !token) {
    return false;
  }
  stopAiming();
  clearRuler();
  const [input, wanted] = Object.entries(option.wants)[0];
  const held = { option, character, input, kind: wanted.kind, token, corners: [], cells: [], reach: null, over: null };
  state.aiming = held;
  showAsks();
  const words = {
    path: state.map.grid.kind === "measured"
      ? "click each corner of the way, then Go."
      : "click where to go, or drag your token.",
    point: "click a lit place.",
    area: "move over the map to see what it covers, then click.",
  };
  say(`${option.label}: ${words[wanted.kind]}`);
  lightChoices(held);
  state.parts.stage.tabIndex = -1;
  state.parts.stage.focus({ preventScroll: true });
  return true;
}

async function lightChoices(held) {
  const { token, option, kind } = held;
  await trying(state.parts.status, async () => {
    if (kind === "path") {
      const reach = await reachOf(token, option);
      if (held === state.aiming) {
        held.reach = reach;
        tint(reach);
      }
      return;
    }
    const { cells } = worked("choices", token, option)
      ?? await fromServer(`/maps/${state.map.id}/choices?${asking(token, option)}`);
    if (held === state.aiming) {
      held.cells = cells;
      state.parts.reach.replaceChildren(...cells.map((at) => cellShade(at, "map-reach map-choice")));
    }
  });
}

export function cellShade(at, kind, shape = state.shape) {
  return svg("polygon", { class: kind, points: shape.outline(at).map((p) => p.join(",")).join(" ") });
}

export function showAsks() {
  const buttons_ = [];
  // Start a fight…, where the GM is looking as one breaks out, with those
  // chosen on the map ticked; not while one is running
  const fight = session?.gm && session.table?.turns && !session.summary?.turns;
  const picked = pickedHere().map((t) => t.id);
  const key = JSON.stringify([state.aiming?.kind, Boolean(state.aiming), state.map?.grid.kind, Boolean(fight), picked, state.dragAlone]);
  if (state.parts.asks.dataset.key === key) {
    return;
  }
  state.parts.asks.dataset.key = key;
  if (state.aiming?.kind === "path" && state.map.grid.kind === "measured") {
    buttons_.push(button("Go", goCorners));
  }
  if (state.aiming) {
    buttons_.push(button("Cancel", stopAiming));
  }
  if (session?.gm && picked.length > 0 && !state.aiming) {
    buttons_.push(...chosenChip(picked.length));
    buttons_.push(button("Move to map...", moveToMap));
    // What The world's ticks offer, for the same ones, here where they were
    // chosen and moved (the table of 2026-12-20: not found after a drag)
    const table = session.table;
    if (picked.length > 1 && table?.asks?.length) {
      buttons_.push(button("Ask...", () => askDialog("Ask for a roll", table.asks, picked, table)));
    }
    if (picked.length > 1 && table?.commands?.length) {
      buttons_.push(button("Commands...", () => commandsFor(table, { on: picked })));
    }
  }
  if (fight) {
    buttons_.push(button("Start a fight…", () => startEncounter(picked), "map-start-fight"));
  }
  state.parts.asks.replaceChildren(...buttons_);
}

/** What is chosen on this map, said where the GM moves tokens: how many, what
 * a drag does with them, and the ways to move one alone or choose none (see
 * Select many in docs/page/maps.md). */
function chosenChip(count) {
  const said = count > 1
    ? (state.dragAlone ? `${count} chosen: a drag moves only the one dragged.` : `${count} chosen: a drag moves all ${count}.`)
    : "1 chosen.";
  const out = [el("span", { className: "map-chosen", role: "status" }, said)];
  if (count > 1) {
    const alone = button(state.dragAlone ? "Drag them all" : "Drag one alone", () => {
      state.dragAlone = !state.dragAlone;
      state.parts.asks.dataset.key = "";
      showAsks();
    });
    alone.title = "Holding Alt as a token is dragged moves it alone too";
    out.push(alone);
  }
  out.push(button("Clear", clearPicked));
  return out;
}

/** Says something in the bar's status, as the aim's coverage no longer is. */
function say(text) {
  const { status } = state.parts;
  status.textContent = text;
  status.removeAttribute("title");
  delete status.dataset.aim;
}

export function stopAiming() {
  if (!state.aiming) {
    return;
  }
  state.aiming = null;
  clearTools();
  state.parts.flashes.querySelector(".map-cursor")?.remove();
  showAsks();
  say("");
  draw(false);
}

/** Follows the pointer, with no button down. */
export function hovered(point) {
  const at = pointIn(point);
  if (state.ruler && state.tool === "ruler") {
    rulerTo(at);
  }
  if (drawing.from) {
    showRun(point);
  }
  if (!state.aiming || !at || same(at, state.aiming.over)) {
    return;
  }
  state.aiming.over = at;
  if (state.aiming.kind === "path") {
    if (state.aiming.corners.length || state.map.grid.kind === "measured") {
      showCorners(at);
    } else {
      showRoute(at);
    }
  } else if (state.aiming.kind === "area") {
    showArea(at);
  }
}

/** The area under the pointer, and what it takes in. An answer which comes
 * after the pointer has moved on is dropped. */
async function showArea(at) {
  const held = state.aiming;
  const { token, option } = held;
  const area = await Promise.resolve(worked("area", token, option, { at })
    ?? fromServer(`/maps/${state.map.id}/area`, {
      method: "POST",
      body: { entity: token.id, action: option.action, at, inputs: earlier(option) },
    })).catch(() => null);
  if (held !== state.aiming || !same(at, held.over) || !area) {
    return;
  }
  held.area = area;
  state.parts.tools.replaceChildren(svg("g", { class: "map-area" }, ...area.cells.map((c) => cellShade(c, "map-covered"))));
  if (area.refused) {
    say(area.refused);
  } else {
    const names = area.entities.map((e) => e.name).join(", ") || "nothing";
    state.parts.status.textContent = `${option.label}: covers ${names}. Click to confirm.`;
    // Whole, in the bar's height, over two lines: who the area covers is what
    // a player aims by, and it was cut at "Burning Hands (DC 13): c..."
    state.parts.status.title = state.parts.status.textContent;
    state.parts.status.dataset.aim = "covers";
  }
}

/** A click while the map is asking. */
export function aimAt(point) {
  return aimOn(pointIn(point));
}

export async function aimOn(at) {
  if (!at || !state.aiming) {
    return;
  }
  const { kind, option, token, reach } = state.aiming;
  if (kind === "path" && state.map.grid.kind === "measured") {
    state.aiming.corners.push(at);
    return showCorners(at);
  }
  if (kind === "path" && same(at, token.at)) {
    // The token itself again: leave off, as a tap on it began
    stopAiming();
    return;
  }
  if (kind === "path") {
    const route = reach ? routeIn(reach, at) : null;
    if (!route) {
      say(whyNot(token, reach, at));
      return;
    }
    return send({ kind: "path", points: route.path });
  }
  if (kind === "point") {
    if (!state.aiming.cells.some((c) => same(c, at)) && state.map.grid.kind !== "measured") {
      say("That cannot be chosen.");
      return;
    }
    return send({ kind: "point", at });
  }
  showArea(at);
  // What the game asks first, of who the area catches (see `ask` of an area
  // in DSL.md): the server works it out, not the module
  const held = state.aiming;
  const question = Object.values(option.wants)[0]?.asks ? await areaAsk(held, at) : null;
  if (question && !(await ask(question, "Yes", "Cancel", { title: "Are you sure?" }))) {
    return;
  }
  if (held !== state.aiming) {
    return;
  }
  return send({ kind: "area", at }, option);
}

/** The question the game puts before the area at `at` is taken, if it asks
 * one. A server which cannot say asks none, and judges the action as ever. */
async function areaAsk({ token, option }, at) {
  const area = await fromServer(`/maps/${state.map.id}/area`, {
    method: "POST",
    body: { entity: token.id, action: option.action, at, inputs: earlier(option) },
  }).catch(() => null);
  return area?.ask ?? null;
}

/** Takes the action with what was chosen. The server decides. */
function send(given) {
  const { option, input, character } = state.aiming;
  stopAiming();
  // One of several inputs: the rest are asked for before it is taken
  if (option.chosen) {
    return option.chosen(sendable(given));
  }
  return finish(() => fromServer("/actions", {
    method: "POST",
    character,
    body: { action: option.action, inputs: { ...option.inputs, [input]: given }, ...(option.actor ? { actor: option.actor } : {}) },
  }));
}

async function showCorners(at) {
  const held = state.aiming;
  const spots = [held.token.at, ...held.corners, at];
  const drawn = spots.map(state.shape.centre);
  const line = svg("polyline", { points: drawn.map((p) => `${p.x},${p.y}`).join(" ") });
  state.parts.tools.replaceChildren(svg("g", { class: "map-route" }, line));
  try {
    const { text } = await measured(spots);
    if (held === state.aiming && same(at, held.over ?? at)) {
      state.parts.tools.querySelector(".map-route")?.append(routeLabel(drawn[drawn.length - 1], text));
    }
  } catch {
    // The line still shows.
  }
}

function goCorners() {
  if (state.aiming?.corners.length) {
    send({ kind: "path", points: state.aiming.corners });
  }
}
