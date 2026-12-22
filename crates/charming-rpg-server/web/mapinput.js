// The pointer: what a press, a move and a release do, by the tool in hand.
import { refresh } from "./actions.js";
import { session } from "./app.js";
import { choose } from "./entities.js";
import { tableChanged } from "./listen.js";
import { render } from "./play.js";
import { cardFor } from "./map.js";
import { aim, aimAt, hovered, stopAiming } from "./mapaim.js";
import { doorAt, doorDropped, doorParts, doorsHome, doorStretched, showStretch } from "./mapdoors.js";
import { penDown, penMoved, penUp } from "./mapdrawings.js";
import { distanceWords, DRAG_PIXELS } from "./mapgeometry.js";
import { markAt } from "./maplayers.js";
import { cancelDrag, dragTo, finishDrag, goBack, later, pathOptions, startDrag } from "./mapmoving.js";
import { boxCells, floodFrom, paintAt, paintCells, paintDone, paintHow, wallClick } from "./mappaint.js";
import { boxDone, boxTo, togglePicked } from "./mappicked.js";
import { pingAt, rulerDown, rulerTo, rulerUp, same } from "./mapruler.js";
import { drawing, pinch, state, view } from "./mapstate.js";
import { siteAt } from "./mapsites.js";
import { remindMe } from "./maptriggers.js";
import { onDrawing, showView, zoomTo } from "./mapview.js";

// The pointer.

export function pressed(event) {
  state.heardAt = Date.now();
  pinch.set(event.pointerId, { x: event.clientX, y: event.clientY });
  state.parts.stage.setPointerCapture(event.pointerId);
  if (pinch.size === 2) {
    cancelDrag();
    state.press = null;
    const [a, b] = [...pinch.values()];
    state.press = { pinch: true, apart: Math.hypot(a.x - b.x, a.y - b.y), k: view.k };
    return;
  }
  if (state.tool === "ruler" && !state.aiming) {
    const at = pointIn(onDrawing(event));
    state.press = { ruling: true, startX: event.clientX, startY: event.clientY, dragging: false };
    rulerDown(at);
    return;
  }
  if ((state.tool === "land" || state.tool === "areas" || state.tool === "fog") && !state.aiming) {
    state.press = { painting: true, startX: event.clientX, startY: event.clientY, dragging: true };
    drawing.painted = [];
    const how = paintHow();
    const at = pointIn(onDrawing(event));
    if (how === "fill") {
      state.press.once = true;
      paintCells(at ? floodFrom(at) : []);
    } else if (how === "box") {
      state.press.corner = at;
      state.press.from = onDrawing(event);
      paintCells(at ? [at] : []);
    } else {
      paintAt(onDrawing(event));
    }
    return;
  }
  if (state.tool === "draw" && !state.aiming) {
    state.press = { penning: true, startX: event.clientX, startY: event.clientY, dragging: true };
    penDown(onDrawing(event));
    return;
  }
  const doorEnd = state.tool === "doors" && session.gm && !state.aiming ? event.target.closest(".barrier-end") : null;
  if (doorEnd) {
    const barrier = state.map?.barriers.find((b) => b.id === Number(doorEnd.dataset.id));
    if (barrier) {
      state.press = { stretching: true, token: barrier, end: Number(doorEnd.dataset.end), startX: event.clientX, startY: event.clientY, dragging: false };
      return;
    }
  }
  const wall = state.tool === "walls" ? event.target.closest("[data-wall]") : null;
  const node = tokenUnder(event, ".token, .barrier-knob");
  const id = node ? Number(node.dataset.id) : null;
  const token = state.map?.tokens.find((t) => t.id === id) ?? state.map?.barriers.find((b) => b.id === id) ?? null;
  const free = (state.tool === "select" || state.tool === "many") && !state.aiming;
  if (state.tool === "many" && !token && !state.aiming) {
    state.press = { boxing: true, from: onDrawing(event), startX: event.clientX, startY: event.clientY, dragging: true };
    return;
  }
  state.press = {
    door: (free || (state.tool === "doors" && !state.aiming)) && session.gm && token && !token.cells,
    from: onDrawing(event),
    wall: wall ? Number(wall.dataset.wall) : null,
    startX: event.clientX,
    startY: event.clientY,
    lastX: event.clientX,
    lastY: event.clientY,
    token,
    alone: event.altKey,
    dragging: false,
    moves: free && token?.cells ? canMove(token) : false,
  };
}

/** The token under the pointer, `which` of them, before a mark drawn over
 * it, as a site's or the way out's, which says what it is when pointed at:
 * a creature is chosen before what it stands on (see Drawing the map in
 * docs/page/maps.md). */
function tokenUnder(event, which) {
  const direct = event.target.closest?.(which);
  if (direct || !event.target.closest?.(".map-edges")) {
    return direct ?? null;
  }
  return document.elementsFromPoint(event.clientX, event.clientY).map((n) => n.closest?.(which)).find(Boolean) ?? null;
}

/** Where a point on the drawing is, as the map has it. */
export function pointIn({ x, y }) {
  return state.shape?.at(x, y) ?? null;
}

export function canMove(token) {
  return session.gm || token.yours || token.commanded;
}

export function pointed(event) {
  state.heardAt = Date.now();
  // No button down while a press is: its release went elsewhere.
  if (state.press && !state.press.chip && event.buttons === 0 && event.pointerType !== "touch") {
    cancelled(event);
  }
  if (pinch.has(event.pointerId)) {
    pinch.set(event.pointerId, { x: event.clientX, y: event.clientY });
  }
  // A chip from the tray is followed by `grabChip`.
  if (state.press?.chip) {
    return;
  }
  if (!state.press) {
    hovered(onDrawing(event));
    // A finger does not hover: its card, which stayed over the cells beside
    // the player with no Close, is for a pointer which can move away
    cardFor(event.pointerType === "touch" ? null : tokenUnder(event, ".token"), event.pointerType === "touch" ? null : event);
    return;
  }
  if (state.press.painting) {
    if (state.press.corner) {
      paintCells(boxCells(state.press.corner, state.press.from, onDrawing(event)));
    } else if (!state.press.once) {
      paintAt(onDrawing(event));
    }
    return;
  }
  if (state.press.penning) {
    penMoved(onDrawing(event));
    return;
  }
  if (state.press.boxing) {
    boxTo(state.press, onDrawing(event));
    return;
  }
  if (state.press.stretching) {
    state.press.dragging ||= Math.hypot(event.clientX - state.press.startX, event.clientY - state.press.startY) >= DRAG_PIXELS;
    if (state.press.dragging) {
      showStretch(state.press, onDrawing(event));
    }
    return;
  }
  if (state.press.ruling) {
    const far = Math.hypot(event.clientX - state.press.startX, event.clientY - state.press.startY);
    state.press.dragging ||= far >= DRAG_PIXELS;
    rulerTo(pointIn(onDrawing(event)));
    return;
  }
  if (state.press.pinch) {
    if (pinch.size === 2) {
      const [a, b] = [...pinch.values()];
      const box = state.parts.stage.getBoundingClientRect();
      const apart = Math.hypot(a.x - b.x, a.y - b.y);
      zoomTo(state.press.k * (apart / state.press.apart), (a.x + b.x) / 2 - box.left, (a.y + b.y) / 2 - box.top);
    }
    return;
  }
  const far = Math.hypot(event.clientX - state.press.startX, event.clientY - state.press.startY);
  if (!state.press.dragging && far >= DRAG_PIXELS) {
    state.press.dragging = true;
    if (state.press.moves) {
      startDrag(state.press.token);
    }
  }
  if (!state.press.dragging) {
    return;
  }
  if (state.press.door) {
    const point = onDrawing(event);
    for (const node of doorParts(state.press.token.id)) {
      node.style.translate = `${point.x - state.press.from.x}px ${point.y - state.press.from.y}px`;
    }
  } else if (state.press.moves) {
    dragTo(onDrawing(event));
  } else {
    view.x += event.clientX - state.press.lastX;
    view.y += event.clientY - state.press.lastY;
    view.adjusted = true;
    showView();
  }
  state.press.lastX = event.clientX;
  state.press.lastY = event.clientY;
}

/** What letting go of a press does, as pairs of what it fits and what it
 * does: the first which fits is done. The press's own kinds come first, then a
 * door or a token dragged, then a click by the tool in hand, which an action
 * asking for a point (aiming) takes for its own. */
const RELEASES = [
  [(done) => done.ruling, (done) => rulerUp(done.dragging)],
  [(done) => done.painting, () => paintDone()],
  [(done) => done.penning, (done) => penUp(done)],
  [(done) => done.boxing, (done, event) => boxDone(done, onDrawing(event), event.shiftKey)],
  [(done) => done.stretching, (done, event) => done.dragging && doorStretched(done, onDrawing(event))],
  [(done) => done.dragging && done.door, (done, event) => doorDropped(done, onDrawing(event))],
  [(done) => clicking(done) && state.tool === "doors" && done.token && !done.token.cells, (done) => clicked(done.token)],
  [(done, event) => clicking(done) && event.shiftKey && session.gm && done.token?.cells, (done) => togglePicked(done.token)],
  [(done) => clicking(done) && state.tool === "doors", (done, event) => doorAt(onDrawing(event))],
  [(done) => clicking(done) && state.tool === "walls", (done, event) => wallClick(onDrawing(event), done.wall)],
  [(done) => clicking(done) && state.tool === "layers" && session.gm, (done, event) => markAt(onDrawing(event))],
  [(done) => clicking(done) && state.tool === "triggers", (done, event) => remindMe(onDrawing(event), event.target)],
  [(done) => clicking(done) && state.tool === "sites" && session.gm, (done, event) => siteAt(onDrawing(event))],
  [(done) => done.dragging && done.moves, (done, event) => finishDrag(done, event)],
  [(done) => !done.dragging && state.aiming, (done, event) => aimAt(onDrawing(event))],
  [(done) => !done.dragging && state.tool === "ping", (done, event) => pingAt(onDrawing(event), event.shiftKey)],
  [(done) => !done.dragging, (done) => clicked(done.token)],
];

/** A press which was not dragged, with no action asking for a point. */
const clicking = (done) => !done.dragging && !state.aiming;

export function released(event) {
  pinch.delete(event.pointerId);
  if (state.press?.chip) {
    return;
  }
  const done = state.press;
  state.press = null;
  if (!done || done.pinch) {
    return;
  }
  RELEASES.find(([fits]) => fits(done, event))?.[1](done, event);
  later();
}

export function cancelled(event) {
  pinch.delete(event.pointerId);
  if (state.press?.chip) {
    // Only a chip dragged and not heard of is let go, by `MapPanel.letGo`
    // (the stage's own cancel is not the chip's: it is on the window).
    if (event.letGo) {
      state.press.abandon();
      later();
    }
    return;
  }
  if (state.press?.dragging && state.press.moves) {
    goBack(state.press.token);
  }
  if (state.press?.door) {
    doorsHome(state.press.token);
  }
  if (state.press?.stretching) {
    state.parts.tools.replaceChildren();
  }
  state.press = null;
  later();
}

export function clicked(token) {
  if (session.gm) {
    if (token) {
      const row = session.table?.entities.find((e) => e.id === token.id);
      if (row) {
        choose(row);
      }
    } else if (session.chosen != null && session.chosen !== undefined) {
      session.chosen = null;
      tableChanged();
      refresh();
    }
    return;
  }
  // Tapping your own token, or what you command, is Move: the map asks
  // where to, as pressing Move does, for a phone, which has no drag to spare.
  // Tapping it again while asking leaves off. On a measured map a route is
  // corners, so a tap there stays a tap
  if (token && canMove(token) && state.map.grid.kind !== "measured") {
    if (state.aiming?.token.id === token.id) {
      stopAiming();
      return;
    }
    const option = pathOptions(token).find((o) => o.unavailable == null);
    if (!state.aiming && option && aim(option)) {
      return;
    }
  }
  session.mapChosen = token ? token.id : null;
  render();
}

/** Why a token cannot get to a cell, from what its reach says: someone
 * there, off the map, further than it can go, or the way shut. */
export function whyNot(token, reach, at) {
  if (!at) {
    return "That is off the map.";
  }
  const here = reach?.cells.find((c) => same(c.at, at));
  if (here && !here.can_stop) {
    return `${token.name} cannot stop there: something stands in the way.`;
  }
  const scale = Number(state.map.grid.scale ?? 0);
  if (reach?.start && reach.limit != null && reach.limit !== undefined && state.map.grid.kind === "square" && scale > 0) {
    const steps = Math.max(Math.abs(Number(at[0]) - Number(reach.start[0])), Math.abs(Number(at[1]) - Number(reach.start[1])));
    if (steps * scale > Number(reach.limit)) {
      return `${token.name} cannot get there: it is ${distanceWords(state.map, steps * scale)} away, and ${token.name} has ${reach.limit} to move.`;
    }
  }
  return `${token.name} cannot get there: a wall, a shut door, or something unseen is in the way.`;
}
